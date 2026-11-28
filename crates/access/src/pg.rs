//! Persistence of this context: its repositories and SQL, schema `access` only
//! (ADR-0033, ADR-0034). Functions take the connection of the command's transaction
//! (ADR-0033, decision 4).

use iasion_shared_kernel::{LoginIdentityId, MemberId, PartyId, Version};
use sqlx::PgConnection;

use crate::{LoginIdentity, normalize_email};

/// Maps `email` to `member`, recorded by `recorded_by` (ADR-0024, ADR-0028).
pub async fn map(
    connection: &mut PgConnection,
    id: LoginIdentityId,
    email: &str,
    member: MemberId,
    recorded_by: MemberId,
) -> sqlx::Result<()> {
    let email = normalize_email(email);
    sqlx::query!(
        "INSERT INTO access.login_identities (id, email, member) VALUES ($1, $2, $3)",
        id.as_uuid(),
        email,
        member.party().as_uuid()
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO access.login_identity_versions (login_identity_id, version, recorded_by)
         VALUES ($1, 1, $2)",
        id.as_uuid(),
        recorded_by.party().as_uuid()
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// The member a current login identity with `email` maps to, if any (S-014).
pub async fn member_for(
    connection: &mut PgConnection,
    email: &str,
) -> sqlx::Result<Option<MemberId>> {
    let email = normalize_email(email);
    let member = sqlx::query_scalar!(
        r#"SELECT i.member
           FROM access.login_identities i
           JOIN LATERAL (
               SELECT voids FROM access.login_identity_versions v
               WHERE v.login_identity_id = i.id
               ORDER BY v.version DESC LIMIT 1
           ) current ON NOT current.voids
           WHERE i.email = $1"#,
        email
    )
    .fetch_optional(connection)
    .await?;
    Ok(member.map(|member| MemberId::from_party(PartyId::from_uuid(member))))
}

/// The current login identities, in the order they were mapped.
pub async fn current(connection: &mut PgConnection) -> sqlx::Result<Vec<LoginIdentity>> {
    let rows = sqlx::query!(
        r#"SELECT i.email, i.member, current.version,
                  current.recorded_at AS "recorded_at: jiff_sqlx::Timestamp", current.recorded_by
           FROM access.login_identities i
           JOIN LATERAL (
               SELECT version, recorded_at, recorded_by, voids
               FROM access.login_identity_versions v
               WHERE v.login_identity_id = i.id
               ORDER BY v.version DESC LIMIT 1
           ) current ON NOT current.voids
           ORDER BY i.id"#
    )
    .fetch_all(connection)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(LoginIdentity {
                email: row.email,
                member: MemberId::from_party(PartyId::from_uuid(row.member)),
                version: Version {
                    number: u32::try_from(row.version)
                        .map_err(|_| sqlx::Error::Decode("negative version".into()))?,
                    recorded_at: row.recorded_at.to_jiff(),
                    recorded_by: MemberId::from_party(PartyId::from_uuid(row.recorded_by)),
                },
            })
        })
        .collect()
}
