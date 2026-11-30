//! Persistence of this context: its repositories and SQL, schema `ledger` only
//! (ADR-0033, ADR-0034). Functions take the connection of the command's transaction
//! (ADR-0033, decision 4).

use iasion_shared_kernel::{AccountId, MemberId, Name, PartyId, Version};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{Account, Owner, OwnershipShare};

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
