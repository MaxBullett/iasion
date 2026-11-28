//! Persistence of this context: its repositories and SQL, schema `ledger` only
//! (ADR-0033, ADR-0034). Functions take the connection of the command's transaction
//! (ADR-0033, decision 4).

use iasion_shared_kernel::{AccountId, MemberId, PartyId, Version};
use sqlx::PgConnection;

use crate::{Account, Owner, OwnershipShare};

/// Creates the implicit account of `party`, owned by it alone (ADR-0013), recorded by
/// `recorded_by` (ADR-0028).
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
    sqlx::query!(
        // The whole account: a share of 1/1.
        "INSERT INTO ledger.account_owners (account_id, version, party, numerator, denominator)
         VALUES ($1, 1, $2, 1, 1)",
        id.as_uuid(),
        party.as_uuid()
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
    let rows = sqlx::query!(
        r#"SELECT a.id, current.version,
                  current.recorded_at AS "recorded_at: jiff_sqlx::Timestamp", current.recorded_by,
                  o.party, o.numerator, o.denominator
           FROM ledger.accounts a
           JOIN LATERAL (
               SELECT version, recorded_at, recorded_by, voids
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
                owners: vec![owner],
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
