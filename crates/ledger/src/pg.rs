//! Persistence of this context: its repositories and SQL, schema `ledger` only
//! (ADR-0033, ADR-0034). Functions take the connection of the command's transaction
//! (ADR-0033, decision 4).

use iasion_shared_kernel::{
    AccountId, CheckpointId, FlowId, MemberId, Money, Name, OpeningBalanceId, PartyId,
    TransactionId, Unit, Version,
};
use jiff::civil::Date;
use rust_decimal::Decimal;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    Account, Checkpoint, Flow, OpeningBalance, Owner, OwnershipShare, Transaction, ValidTime,
};

/// The kind of aggregate in an advisory lock key (ADR-0051, decision 2).
const LOCK_ACCOUNT: i32 = 301;

/// Locks the Account `id` for the rest of the transaction (ADR-0051): commands that
/// check one of its invariants, such as at most one opening balance (ADR-0015), take it
/// before they read. The second key is a hash of the ID; a collision only serialises.
pub async fn lock_account(connection: &mut PgConnection, id: AccountId) -> sqlx::Result<()> {
    lock_key(connection, account_key(id)).await
}

/// Locks the Accounts `ids` for the rest of the transaction (ADR-0051), as
/// `lock_account` does each, in the order of their keys, so that two commands locking
/// the same accounts never wait for each other in a circle (S-007: a transfer locks
/// both of its accounts).
pub async fn lock_accounts(connection: &mut PgConnection, ids: &[AccountId]) -> sqlx::Result<()> {
    let mut keys: Vec<i32> = ids.iter().copied().map(account_key).collect();
    keys.sort_unstable();
    keys.dedup();
    for key in keys {
        lock_key(connection, key).await?;
    }
    Ok(())
}

/// The second key of an account's lock: a hash of its ID.
fn account_key(id: AccountId) -> i32 {
    let bits = id.as_uuid().as_u128();
    #[allow(clippy::cast_possible_truncation)]
    let key = (bits ^ (bits >> 32) ^ (bits >> 64) ^ (bits >> 96)) as u32 as i32;
    key
}

async fn lock_key(connection: &mut PgConnection, key: i32) -> sqlx::Result<()> {
    sqlx::query!(
        "SELECT 1 AS locked FROM (SELECT pg_advisory_xact_lock($1, $2)) AS lock",
        LOCK_ACCOUNT,
        key
    )
    .fetch_one(connection)
    .await?;
    Ok(())
}

/// What an account is, for the commands that treat registered and implicit accounts
/// differently (ADR-0013, ADR-0056).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKind {
    /// Registered by a member: a household account (ADR-0056).
    Registered,
    /// The implicit account of `party`, a party outside the boundary (ADR-0013).
    Implicit { party: PartyId },
}

/// The kind of the current, non-void account `id`, or `None` if there is none.
pub async fn account_kind(
    connection: &mut PgConnection,
    id: AccountId,
) -> sqlx::Result<Option<AccountKind>> {
    let row = sqlx::query!(
        r#"SELECT a.implicit_for
           FROM ledger.accounts a
           JOIN LATERAL (
               SELECT voids FROM ledger.account_versions v
               WHERE v.account_id = a.id
               ORDER BY v.version DESC LIMIT 1
           ) current ON NOT current.voids
           WHERE a.id = $1"#,
        id.as_uuid()
    )
    .fetch_optional(connection)
    .await?;
    Ok(row.map(|row| match row.implicit_for {
        Some(party) => AccountKind::Implicit {
            party: PartyId::from_uuid(party),
        },
        None => AccountKind::Registered,
    }))
}

/// What recording an opening balance writes: the fact, its checkpoint and its
/// transaction with two flows, all as first versions recorded by `recorded_by` at the
/// time of the command's transaction (ADR-0015, ADR-0028, ADR-0033, decision 10). The
/// flows are [`opening_flows`](crate::opening_flows); the caller checks the invariants.
pub struct NewOpeningBalance {
    pub id: OpeningBalanceId,
    pub account: AccountId,
    pub date: Date,
    pub balance: Money,
    pub checkpoint: CheckpointId,
    pub transaction: TransactionId,
    /// Each flow with its ID: the balance on the account, its opposite on the opening
    /// party's implicit account.
    pub flows: [(FlowId, AccountId, Money); 2],
    pub recorded_by: MemberId,
}

pub async fn record_opening_balance(
    connection: &mut PgConnection,
    new: NewOpeningBalance,
) -> sqlx::Result<()> {
    let recorded_by = new.recorded_by.party().as_uuid();
    let date = jiff_sqlx::Date::from(new.date);
    insert_transaction(
        connection,
        NewTransaction {
            id: new.transaction,
            valid_time: ValidTime::Date(new.date),
            note: None,
            flows: &new.flows,
            recorded_by: new.recorded_by,
        },
    )
    .await?;
    sqlx::query!(
        "INSERT INTO ledger.checkpoints (id, account_id) VALUES ($1, $2)",
        new.checkpoint.as_uuid(),
        new.account.as_uuid()
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO ledger.checkpoint_versions
             (checkpoint_id, version, recorded_by, date, balance, unit)
         VALUES ($1, 1, $2, $3, $4, $5)",
        new.checkpoint.as_uuid(),
        recorded_by,
        date as _,
        new.balance.amount(),
        new.balance.unit().code()
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO ledger.opening_balances (id, account_id, checkpoint_id, transaction_id)
         VALUES ($1, $2, $3, $4)",
        new.id.as_uuid(),
        new.account.as_uuid(),
        new.checkpoint.as_uuid(),
        new.transaction.as_uuid()
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO ledger.opening_balance_versions (opening_balance_id, version, recorded_by)
         VALUES ($1, 1, $2)",
        new.id.as_uuid(),
        recorded_by
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// What recording a transaction writes: its first version, dated `date`, with its flows
/// and its note, recorded by `recorded_by` at the time of the command's transaction
/// (ADR-0028, ADR-0033, decision 10). The caller checks the invariants: the flows net
/// to zero (`check_flows`), their dates (`check_flow_date`), and the note is trimmed
/// and not empty (ADR-0061, decision 7).
pub struct NewTransaction<'a> {
    pub id: TransactionId,
    /// Checked already: an interval does not end before it starts, and one of a single
    /// day is a date (`check_valid_time`).
    pub valid_time: ValidTime,
    pub note: Option<&'a str>,
    /// Each flow with its ID, in the order given; their IDs keep it (UUIDv7).
    pub flows: &'a [(FlowId, AccountId, Money)],
    pub recorded_by: MemberId,
}

/// Records a transaction (S-005, S-006): a first version with its valid time, a date or
/// an interval, and its flows.
pub async fn record_transaction(
    connection: &mut PgConnection,
    new: NewTransaction<'_>,
) -> sqlx::Result<()> {
    insert_transaction(connection, new).await
}

async fn insert_transaction(
    connection: &mut PgConnection,
    new: NewTransaction<'_>,
) -> sqlx::Result<()> {
    let first = jiff_sqlx::Date::from(new.valid_time.first());
    let last = jiff_sqlx::Date::from(new.valid_time.last());
    sqlx::query!(
        "INSERT INTO ledger.transactions (id) VALUES ($1)",
        new.id.as_uuid()
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO ledger.transaction_versions
             (transaction_id, version, recorded_by, valid_first, valid_last, note)
         VALUES ($1, 1, $2, $3, $4, $5)",
        new.id.as_uuid(),
        new.recorded_by.party().as_uuid(),
        first as _,
        last as _,
        new.note
    )
    .execute(&mut *connection)
    .await?;
    let ids: Vec<Uuid> = new.flows.iter().map(|(id, _, _)| id.as_uuid()).collect();
    let accounts: Vec<Uuid> = new
        .flows
        .iter()
        .map(|(_, account, _)| account.as_uuid())
        .collect();
    let amounts: Vec<Decimal> = new
        .flows
        .iter()
        .map(|(_, _, money)| money.amount())
        .collect();
    let units: Vec<String> = new
        .flows
        .iter()
        .map(|(_, _, money)| money.unit().code().to_owned())
        .collect();
    sqlx::query!(
        "INSERT INTO ledger.flows (transaction_id, version, flow_id, account_id, amount, unit)
         SELECT $1, 1, flow_id, account_id, amount, unit
         FROM UNNEST($2::uuid[], $3::uuid[], $4::numeric[], $5::text[])
             AS f (flow_id, account_id, amount, unit)",
        new.id.as_uuid(),
        &ids,
        &accounts,
        &amounts,
        &units
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// The current, non-void opening balances, by account. Their date and balance are their
/// checkpoint's current version's (ADR-0015).
pub async fn opening_balances(connection: &mut PgConnection) -> sqlx::Result<Vec<OpeningBalance>> {
    let rows = sqlx::query_as!(
        OpeningBalanceRow,
        r#"SELECT o.id, o.account_id, o.checkpoint_id, o.transaction_id,
                  current.version AS "version!",
                  current.recorded_at AS "recorded_at!: jiff_sqlx::Timestamp",
                  current.recorded_by AS "recorded_by!",
                  c.date AS "date!: jiff_sqlx::Date", c.balance AS "balance!", c.unit AS "unit!"
           FROM ledger.opening_balances o
           JOIN LATERAL (
               SELECT version, recorded_at, recorded_by, voids
               FROM ledger.opening_balance_versions v
               WHERE v.opening_balance_id = o.id
               ORDER BY v.version DESC LIMIT 1
           ) current ON NOT current.voids
           JOIN LATERAL (
               SELECT date, balance, unit
               FROM ledger.checkpoint_versions v
               WHERE v.checkpoint_id = o.checkpoint_id
               ORDER BY v.version DESC LIMIT 1
           ) c ON true
           ORDER BY o.account_id, o.id"#
    )
    .fetch_all(connection)
    .await?;
    rows.into_iter().map(OpeningBalanceRow::decode).collect()
}

/// The current, non-void opening balance of `account`, if it has one.
pub async fn opening_balance(
    connection: &mut PgConnection,
    account: AccountId,
) -> sqlx::Result<Option<OpeningBalance>> {
    let rows = sqlx::query_as!(
        OpeningBalanceRow,
        r#"SELECT o.id, o.account_id, o.checkpoint_id, o.transaction_id,
                  current.version AS "version!",
                  current.recorded_at AS "recorded_at!: jiff_sqlx::Timestamp",
                  current.recorded_by AS "recorded_by!",
                  c.date AS "date!: jiff_sqlx::Date", c.balance AS "balance!", c.unit AS "unit!"
           FROM ledger.opening_balances o
           JOIN LATERAL (
               SELECT version, recorded_at, recorded_by, voids
               FROM ledger.opening_balance_versions v
               WHERE v.opening_balance_id = o.id
               ORDER BY v.version DESC LIMIT 1
           ) current ON NOT current.voids
           JOIN LATERAL (
               SELECT date, balance, unit
               FROM ledger.checkpoint_versions v
               WHERE v.checkpoint_id = o.checkpoint_id
               ORDER BY v.version DESC LIMIT 1
           ) c ON true
           WHERE o.account_id = $1
           ORDER BY o.id"#,
        account.as_uuid()
    )
    .fetch_all(connection)
    .await?;
    Ok(rows
        .into_iter()
        .map(OpeningBalanceRow::decode)
        .collect::<sqlx::Result<Vec<_>>>()?
        .into_iter()
        .next())
}

struct OpeningBalanceRow {
    id: Uuid,
    account_id: Uuid,
    checkpoint_id: Uuid,
    transaction_id: Uuid,
    version: i32,
    recorded_at: jiff_sqlx::Timestamp,
    recorded_by: Uuid,
    date: jiff_sqlx::Date,
    balance: Decimal,
    unit: String,
}

impl OpeningBalanceRow {
    fn decode(self) -> sqlx::Result<OpeningBalance> {
        Ok(OpeningBalance {
            id: OpeningBalanceId::from_uuid(self.id),
            account: AccountId::from_uuid(self.account_id),
            date: self.date.to_jiff(),
            balance: money(self.balance, &self.unit)?,
            checkpoint: CheckpointId::from_uuid(self.checkpoint_id),
            transaction: TransactionId::from_uuid(self.transaction_id),
            version: version(self.version, self.recorded_at, self.recorded_by)?,
        })
    }
}

/// The current version of checkpoint `id`, unless it is void.
pub async fn checkpoint(
    connection: &mut PgConnection,
    id: CheckpointId,
) -> sqlx::Result<Option<Checkpoint>> {
    let row = sqlx::query!(
        r#"SELECT c.account_id, current.version AS "version!",
                  current.recorded_at AS "recorded_at!: jiff_sqlx::Timestamp",
                  current.recorded_by AS "recorded_by!",
                  current.date AS "date!: jiff_sqlx::Date",
                  current.balance AS "balance!", current.unit AS "unit!"
           FROM ledger.checkpoints c
           JOIN LATERAL (
               SELECT version, recorded_at, recorded_by, voids, date, balance, unit
               FROM ledger.checkpoint_versions v
               WHERE v.checkpoint_id = c.id
               ORDER BY v.version DESC LIMIT 1
           ) current ON NOT current.voids
           WHERE c.id = $1"#,
        id.as_uuid()
    )
    .fetch_optional(connection)
    .await?;
    row.map(|row| {
        Ok(Checkpoint {
            id,
            account: AccountId::from_uuid(row.account_id),
            date: row.date.to_jiff(),
            balance: money(row.balance, &row.unit)?,
            version: version(row.version, row.recorded_at, row.recorded_by)?,
        })
    })
    .transpose()
}

/// The current version of transaction `id` with its flows, unless it is void. Flows are
/// in the order of their IDs.
pub async fn transaction(
    connection: &mut PgConnection,
    id: TransactionId,
) -> sqlx::Result<Option<Transaction>> {
    let rows = sqlx::query!(
        r#"SELECT current.version AS "version!",
                  current.recorded_at AS "recorded_at!: jiff_sqlx::Timestamp",
                  current.recorded_by AS "recorded_by!",
                  current.valid_first AS "valid_first!: jiff_sqlx::Date",
                  current.valid_last AS "valid_last!: jiff_sqlx::Date",
                  current.note AS "note?",
                  f.flow_id, f.account_id, f.amount, f.unit
           FROM ledger.transactions t
           JOIN LATERAL (
               SELECT version, recorded_at, recorded_by, voids, valid_first, valid_last, note
               FROM ledger.transaction_versions v
               WHERE v.transaction_id = t.id
               ORDER BY v.version DESC LIMIT 1
           ) current ON NOT current.voids
           JOIN ledger.flows f
             ON f.transaction_id = t.id AND f.version = current.version
           WHERE t.id = $1
           ORDER BY f.flow_id"#,
        id.as_uuid()
    )
    .fetch_all(connection)
    .await?;
    let Some(first) = rows.first() else {
        return Ok(None);
    };
    let version = version(first.version, first.recorded_at, first.recorded_by)?;
    let valid_time = valid_time(first.valid_first.to_jiff(), first.valid_last.to_jiff());
    let note = first.note.clone();
    let flows = rows
        .into_iter()
        .map(|row| {
            Ok(Flow {
                id: FlowId::from_uuid(row.flow_id),
                account: AccountId::from_uuid(row.account_id),
                amount: money(row.amount, &row.unit)?,
            })
        })
        .collect::<sqlx::Result<Vec<_>>>()?;
    Ok(Some(Transaction {
        id,
        valid_time,
        flows,
        note,
        version,
    }))
}

/// Where a page of [`transactions_recorded_by`] ended: when its last transaction's
/// current version was recorded, and the transaction's ID for ties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordedPlace {
    pub recorded_at: jiff::Timestamp,
    pub transaction: TransactionId,
}

/// At most `limit` current, non-void transactions whose current version `member`
/// recorded, latest recorded first, ties by ID, after `after` if given (ADR-0074,
/// decision 8). Opening balances are left out: they are recorded with their checkpoint
/// in the accounts section (ADR-0015). Which version of a corrected transaction orders
/// it is S-008's to decide; until then each has one.
pub async fn transactions_recorded_by(
    connection: &mut PgConnection,
    member: MemberId,
    after: Option<RecordedPlace>,
    limit: i64,
) -> sqlx::Result<Vec<Transaction>> {
    let after_at = after.map(|place| jiff_sqlx::Timestamp::from(place.recorded_at));
    let after_id = after.map(|place| place.transaction.as_uuid());
    let ids = sqlx::query_scalar!(
        r#"SELECT v.transaction_id
           FROM ledger.transaction_versions v
           WHERE v.recorded_by = $1
             AND NOT v.voids
             AND NOT EXISTS (
                 SELECT 1 FROM ledger.transaction_versions later
                 WHERE later.transaction_id = v.transaction_id AND later.version > v.version
             )
             AND NOT EXISTS (
                 SELECT 1 FROM ledger.opening_balances o
                 WHERE o.transaction_id = v.transaction_id
             )
             AND ($2::timestamptz IS NULL
                  OR (v.recorded_at, v.transaction_id) < ($2::timestamptz, $3::uuid))
           ORDER BY v.recorded_at DESC, v.transaction_id DESC
           LIMIT $4"#,
        member.party().as_uuid(),
        after_at as _,
        after_id,
        limit
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut transactions = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(found) = transaction(&mut *connection, TransactionId::from_uuid(id)).await? {
            transactions.push(found);
        }
    }
    Ok(transactions)
}

/// The flows on `account` in current, non-void transactions, each with its
/// transaction's valid time (ADR-0009, ADR-0014).
pub async fn flows_on(
    connection: &mut PgConnection,
    account: AccountId,
) -> sqlx::Result<Vec<(ValidTime, Money)>> {
    let rows = sqlx::query!(
        r#"SELECT current.valid_first AS "valid_first!: jiff_sqlx::Date",
                  current.valid_last AS "valid_last!: jiff_sqlx::Date",
                  f.amount, f.unit
           FROM ledger.transactions t
           JOIN LATERAL (
               SELECT version, voids, valid_first, valid_last
               FROM ledger.transaction_versions v
               WHERE v.transaction_id = t.id
               ORDER BY v.version DESC LIMIT 1
           ) current ON NOT current.voids
           JOIN ledger.flows f
             ON f.transaction_id = t.id AND f.version = current.version
           WHERE f.account_id = $1"#,
        account.as_uuid()
    )
    .fetch_all(connection)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok((
                valid_time(row.valid_first.to_jiff(), row.valid_last.to_jiff()),
                money(row.amount, &row.unit)?,
            ))
        })
        .collect()
}

/// A stored valid time: one date when both ends are the same (crates/ledger/SPEC.md).
fn valid_time(first: Date, last: Date) -> ValidTime {
    if first == last {
        ValidTime::Date(first)
    } else {
        ValidTime::Interval { first, last }
    }
}

/// A stored amount as `Money`. It was checked before it was written.
fn money(amount: Decimal, unit: &str) -> sqlx::Result<Money> {
    let unit = match unit {
        "EUR" => Unit::Eur,
        _ => return Err(sqlx::Error::Decode("unknown unit".into())),
    };
    Money::new(amount, unit).map_err(|_| sqlx::Error::Decode("invalid amount".into()))
}

fn version(
    number: i32,
    recorded_at: jiff_sqlx::Timestamp,
    recorded_by: Uuid,
) -> sqlx::Result<Version> {
    Ok(Version {
        number: u32::try_from(number)
            .map_err(|_| sqlx::Error::Decode("negative version".into()))?,
        recorded_at: recorded_at.to_jiff(),
        recorded_by: MemberId::from_party(PartyId::from_uuid(recorded_by)),
    })
}

/// Creates the implicit account of `party`, owned by it alone (ADR-0013), recorded by
/// `recorded_by` (ADR-0028). It has no name and no institution (ADR-0055).
pub async fn create_implicit_account(
    connection: &mut PgConnection,
    id: AccountId,
    party: PartyId,
    recorded_by: MemberId,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO ledger.accounts (id, implicit_for) VALUES ($1, $2)",
        id.as_uuid(),
        party.as_uuid()
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO ledger.account_versions (account_id, version, recorded_by)
         VALUES ($1, 1, $2)",
        id.as_uuid(),
        recorded_by.party().as_uuid()
    )
    .execute(&mut *connection)
    .await?;
    insert_owners(
        connection,
        id,
        &[Owner {
            party,
            share: OwnershipShare::WHOLE,
        }],
    )
    .await
}

/// What registering an account writes (S-003). The owners satisfy
/// [`check_owners`](crate::check_owners) and the institution is of kind institution:
/// the caller checks both.
pub struct NewAccount<'a> {
    pub id: AccountId,
    pub name: &'a Name,
    pub owners: &'a [Owner],
    pub institution: Option<PartyId>,
    pub recorded_by: MemberId,
}

/// Registers an account: its first version, recorded by `recorded_by` (S-003,
/// ADR-0028).
pub async fn register_account(
    connection: &mut PgConnection,
    new: NewAccount<'_>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO ledger.accounts (id) VALUES ($1)",
        new.id.as_uuid()
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO ledger.account_versions (account_id, version, recorded_by, name, institution)
         VALUES ($1, 1, $2, $3, $4)",
        new.id.as_uuid(),
        new.recorded_by.party().as_uuid(),
        new.name.as_str(),
        new.institution.map(|party| party.as_uuid())
    )
    .execute(&mut *connection)
    .await?;
    insert_owners(connection, new.id, new.owners).await
}

/// The owners of an account's first version.
async fn insert_owners(
    connection: &mut PgConnection,
    id: AccountId,
    owners: &[Owner],
) -> sqlx::Result<()> {
    let parties: Vec<Uuid> = owners.iter().map(|owner| owner.party.as_uuid()).collect();
    let numerators = owners
        .iter()
        .map(|owner| i64::try_from(owner.share.numerator()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| encode_error())?;
    let denominators = owners
        .iter()
        .map(|owner| i64::try_from(owner.share.denominator()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| encode_error())?;
    sqlx::query!(
        "INSERT INTO ledger.account_owners (account_id, version, party, numerator, denominator)
         SELECT $1, 1, party, numerator, denominator
         FROM UNNEST($2::uuid[], $3::bigint[], $4::bigint[]) AS o (party, numerator, denominator)",
        id.as_uuid(),
        &parties,
        &numerators,
        &denominators
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// The current implicit accounts of `party`: one for a party outside the boundary,
/// none for a member (ADR-0013).
pub async fn implicit_accounts(
    connection: &mut PgConnection,
    party: PartyId,
) -> sqlx::Result<Vec<Account>> {
    let rows = sqlx::query_as!(
        AccountRow,
        r#"SELECT a.id, current.version AS "version!", current.name AS "name?",
                  current.institution AS "institution?",
                  current.recorded_at AS "recorded_at!: jiff_sqlx::Timestamp",
                  current.recorded_by AS "recorded_by!",
                  o.party, o.numerator, o.denominator
           FROM ledger.accounts a
           JOIN LATERAL (
               SELECT version, recorded_at, recorded_by, voids, name, institution
               FROM ledger.account_versions v
               WHERE v.account_id = a.id
               ORDER BY v.version DESC LIMIT 1
           ) current ON NOT current.voids
           JOIN ledger.account_owners o
             ON o.account_id = a.id AND o.version = current.version
           WHERE a.implicit_for = $1
           ORDER BY a.id, o.party"#,
        party.as_uuid()
    )
    .fetch_all(connection)
    .await?;
    accounts(rows)
}

/// The current registered accounts, in the order they were registered: their IDs are
/// UUIDv7 (ADR-0049). Implicit accounts are created, not registered, and are not among
/// them (ADR-0013). Owners are in the order of their parties' IDs.
pub async fn registered_accounts(connection: &mut PgConnection) -> sqlx::Result<Vec<Account>> {
    let rows = sqlx::query_as!(
        AccountRow,
        r#"SELECT a.id, current.version AS "version!", current.name AS "name?",
                  current.institution AS "institution?",
                  current.recorded_at AS "recorded_at!: jiff_sqlx::Timestamp",
                  current.recorded_by AS "recorded_by!",
                  o.party, o.numerator, o.denominator
           FROM ledger.accounts a
           JOIN LATERAL (
               SELECT version, recorded_at, recorded_by, voids, name, institution
               FROM ledger.account_versions v
               WHERE v.account_id = a.id
               ORDER BY v.version DESC LIMIT 1
           ) current ON NOT current.voids
           JOIN ledger.account_owners o
             ON o.account_id = a.id AND o.version = current.version
           WHERE a.implicit_for IS NULL
           ORDER BY a.id, o.party"#
    )
    .fetch_all(connection)
    .await?;
    accounts(rows)
}

/// The current, non-void account `id`, registered or implicit, if there is one.
pub async fn account(
    connection: &mut PgConnection,
    id: AccountId,
) -> sqlx::Result<Option<Account>> {
    let rows = sqlx::query_as!(
        AccountRow,
        r#"SELECT a.id, current.version AS "version!", current.name AS "name?",
                  current.institution AS "institution?",
                  current.recorded_at AS "recorded_at!: jiff_sqlx::Timestamp",
                  current.recorded_by AS "recorded_by!",
                  o.party, o.numerator, o.denominator
           FROM ledger.accounts a
           JOIN LATERAL (
               SELECT version, recorded_at, recorded_by, voids, name, institution
               FROM ledger.account_versions v
               WHERE v.account_id = a.id
               ORDER BY v.version DESC LIMIT 1
           ) current ON NOT current.voids
           JOIN ledger.account_owners o
             ON o.account_id = a.id AND o.version = current.version
           WHERE a.id = $1
           ORDER BY o.party"#,
        id.as_uuid()
    )
    .fetch_all(connection)
    .await?;
    Ok(accounts(rows)?.into_iter().next())
}

/// One owner of an account's current version, with the version.
struct AccountRow {
    id: Uuid,
    version: i32,
    name: Option<String>,
    institution: Option<Uuid>,
    recorded_at: jiff_sqlx::Timestamp,
    recorded_by: Uuid,
    party: Uuid,
    numerator: i64,
    denominator: i64,
}

/// Rows ordered by account, one per owner, as accounts.
fn accounts(rows: Vec<AccountRow>) -> sqlx::Result<Vec<Account>> {
    let mut accounts: Vec<Account> = Vec::new();
    for row in rows {
        let share = u64::try_from(row.numerator)
            .ok()
            .zip(u64::try_from(row.denominator).ok())
            .and_then(|(numerator, denominator)| OwnershipShare::new(numerator, denominator))
            .ok_or_else(|| sqlx::Error::Decode("invalid ownership share".into()))?;
        let owner = Owner {
            party: PartyId::from_uuid(row.party),
            share,
        };
        let id = AccountId::from_uuid(row.id);
        match accounts.last_mut() {
            Some(account) if account.id == id => account.owners.push(owner),
            _ => accounts.push(Account {
                id,
                name: row.name,
                owners: vec![owner],
                institution: row.institution.map(PartyId::from_uuid),
                version: Version {
                    number: u32::try_from(row.version)
                        .map_err(|_| sqlx::Error::Decode("negative version".into()))?,
                    recorded_at: row.recorded_at.to_jiff(),
                    recorded_by: MemberId::from_party(PartyId::from_uuid(row.recorded_by)),
                },
            }),
        }
    }
    Ok(accounts)
}

/// A share is stored as two `bigint`s; one that does not fit is not stored.
fn encode_error() -> sqlx::Error {
    sqlx::Error::Encode("ownership share out of range".into())
}
