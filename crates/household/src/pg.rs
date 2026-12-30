//! Persistence of this context: its repositories and SQL, schema `household` only
//! (ADR-0033, ADR-0034). Functions take the connection of the command's transaction,
//! so that a command spanning contexts writes them all in one (ADR-0033, decision 4).

use iasion_shared_kernel::{HouseholdId, MemberId, Name, PartyId, TimeZone, Unit, Version};
use jiff::Timestamp;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{CounterpartyKind, Household, Party, PartyKind};

/// The kind of aggregate in an advisory lock key (ADR-0051, decision 2).
const LOCK_HOUSEHOLD: i32 = 101;

/// Locks the household for the rest of the transaction (ADR-0051). There is one, so
/// its key is fixed.
pub async fn lock_household(connection: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query!(
        "SELECT 1 AS locked FROM (SELECT pg_advisory_xact_lock($1, 0)) AS lock",
        LOCK_HOUSEHOLD
    )
    .fetch_one(connection)
    .await?;
    Ok(())
}

/// Holds the household's currency for the rest of the transaction (S-017): any number of
/// commands that write amounts hold it at once, and none while [`lock_household`] is held.
pub async fn hold_currency(connection: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query!(
        "SELECT 1 AS locked FROM (SELECT pg_advisory_xact_lock_shared($1, 0)) AS lock",
        LOCK_HOUSEHOLD
    )
    .fetch_one(connection)
    .await?;
    Ok(())
}

pub async fn household_exists(connection: &mut PgConnection) -> sqlx::Result<bool> {
    let exists =
        sqlx::query_scalar!(r#"SELECT EXISTS (SELECT 1 FROM household.households) AS "exists!""#)
            .fetch_one(connection)
            .await?;
    Ok(exists)
}

/// What first setup writes in this context (S-001).
pub struct NewHousehold<'a> {
    pub id: HouseholdId,
    pub time_zone: TimeZone,
    pub currency: Unit,
    pub first_member: MemberId,
    pub first_member_name: &'a Name,
    pub opening_party: PartyId,
}

#[derive(Debug)]
pub enum CreateError {
    /// An instance holds one household (ADR-0024, ADR-0051, decision 5).
    HouseholdExists,
    Database(sqlx::Error),
}

/// The household, its first member and its opening party, all recorded by the first
/// member (ADR-0028).
pub async fn create_household(
    connection: &mut PgConnection,
    new: NewHousehold<'_>,
) -> Result<(), CreateError> {
    let household = new.id.as_uuid();
    let member = new.first_member.party().as_uuid();
    let opening = new.opening_party.as_uuid();
    let inserted = sqlx::query!(
        "INSERT INTO household.households (id) VALUES ($1)",
        household
    )
    .execute(&mut *connection)
    .await;
    match inserted {
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            return Err(CreateError::HouseholdExists);
        }
        other => other.map_err(CreateError::Database)?,
    };
    sqlx::query!(
        "INSERT INTO household.parties (id, household_id, member, opening)
         VALUES ($1, $3, true, false), ($2, $3, false, true)",
        member,
        opening,
        household
    )
    .execute(&mut *connection)
    .await
    .map_err(CreateError::Database)?;
    sqlx::query!(
        "INSERT INTO household.household_versions
             (household_id, version, recorded_by, time_zone, currency)
         VALUES ($1, 1, $2, $3, $4)",
        household,
        member,
        new.time_zone.name(),
        new.currency.code()
    )
    .execute(&mut *connection)
    .await
    .map_err(CreateError::Database)?;
    sqlx::query!(
        "INSERT INTO household.party_versions (party_id, version, recorded_by, kind, name)
         VALUES ($1, 1, $1, $2, $3), ($4, 1, $1, $5, NULL)",
        member,
        PartyKind::NaturalPerson.as_str(),
        new.first_member_name.as_str(),
        opening,
        PartyKind::System.as_str()
    )
    .execute(&mut *connection)
    .await
    .map_err(CreateError::Database)?;
    Ok(())
}

/// A new version of `replaced` with `currency`, recorded by `recorded_by` (S-017). The rest
/// stays as it was.
pub async fn change_currency(
    connection: &mut PgConnection,
    replaced: &Household,
    currency: Unit,
    recorded_by: MemberId,
) -> sqlx::Result<()> {
    let number = i32::try_from(replaced.version.number)
        .map_err(|_| decode_error("version out of range".into()))?;
    sqlx::query!(
        "INSERT INTO household.household_versions
             (household_id, version, recorded_by, time_zone, currency)
         VALUES ($1, $2, $3, $4, $5)",
        replaced.id.as_uuid(),
        number + 1,
        recorded_by.party().as_uuid(),
        replaced.time_zone.name(),
        currency.code()
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// The household's currency as known on `known_on`, or now without. `None` if there was no
/// household yet.
pub async fn currency_known_on(
    connection: &mut PgConnection,
    known_on: Option<Timestamp>,
) -> sqlx::Result<Option<Unit>> {
    let code = sqlx::query_scalar!(
        "SELECT currency FROM household.household_versions
         WHERE recorded_at <= COALESCE($1, 'infinity'::timestamptz)
         ORDER BY version DESC
         LIMIT 1",
        known_on.map(jiff_sqlx::Timestamp::from) as Option<jiff_sqlx::Timestamp>
    )
    .fetch_optional(connection)
    .await?;
    code.map(|code| unit(&code)).transpose()
}

/// Adds a member to the household, recorded by `recorded_by` (S-001, ADR-0028).
pub async fn add_member(
    connection: &mut PgConnection,
    household: HouseholdId,
    member: MemberId,
    name: &Name,
    recorded_by: MemberId,
) -> sqlx::Result<()> {
    let id = member.party().as_uuid();
    sqlx::query!(
        "INSERT INTO household.parties (id, household_id, member) VALUES ($1, $2, true)",
        id,
        household.as_uuid()
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO household.party_versions (party_id, version, recorded_by, kind, name)
         VALUES ($1, 1, $2, $3, $4)",
        id,
        recorded_by.party().as_uuid(),
        PartyKind::NaturalPerson.as_str(),
        name.as_str()
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Registers a party outside the boundary, recorded by `recorded_by` (S-002,
/// ADR-0028). It is never a member and never the opening party (ADR-0025).
pub async fn register_counterparty(
    connection: &mut PgConnection,
    household: HouseholdId,
    party: PartyId,
    name: &Name,
    kind: CounterpartyKind,
    recorded_by: MemberId,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO household.parties (id, household_id, member) VALUES ($1, $2, false)",
        party.as_uuid(),
        household.as_uuid()
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO household.party_versions (party_id, version, recorded_by, kind, name)
         VALUES ($1, 1, $2, $3, $4)",
        party.as_uuid(),
        recorded_by.party().as_uuid(),
        kind.party_kind().as_str(),
        name.as_str()
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// The household's current version, or `None` before first setup.
pub async fn household(connection: &mut PgConnection) -> sqlx::Result<Option<Household>> {
    let Some(row) = sqlx::query!(
        r#"SELECT h.id, v.version, v.recorded_at AS "recorded_at: jiff_sqlx::Timestamp",
                  v.recorded_by, v.time_zone, v.currency,
                  (SELECT p.id FROM household.parties p
                   WHERE p.household_id = h.id AND p.opening) AS "opening_party!"
           FROM household.households h
           JOIN household.household_versions v ON v.household_id = h.id
           ORDER BY v.version DESC
           LIMIT 1"#
    )
    .fetch_optional(&mut *connection)
    .await?
    else {
        return Ok(None);
    };
    let boundary = current_parties(connection)
        .await?
        .into_iter()
        .filter(|party| party.inside_boundary)
        .map(|party| party.id)
        .collect();
    let time_zone = TimeZone::from_name(&row.time_zone)
        .ok_or_else(|| decode_error(format!("unknown time zone {:?}", row.time_zone)))?;
    Ok(Some(Household {
        id: HouseholdId::from_uuid(row.id),
        time_zone,
        currency: unit(&row.currency)?,
        boundary,
        opening_party: PartyId::from_uuid(row.opening_party),
        version: version(row.version, row.recorded_at, row.recorded_by)?,
    }))
}

/// Every party whose current version does not void it, in the order they were
/// created (their IDs are UUIDv7, ADR-0049).
pub async fn current_parties(connection: &mut PgConnection) -> sqlx::Result<Vec<Party>> {
    let rows = sqlx::query!(
        r#"SELECT DISTINCT ON (p.id) p.id, p.member, v.version,
                  v.recorded_at AS "recorded_at: jiff_sqlx::Timestamp", v.recorded_by,
                  v.voids, v.kind, v.name
           FROM household.parties p
           JOIN household.party_versions v ON v.party_id = p.id
           ORDER BY p.id, v.version DESC"#
    )
    .fetch_all(connection)
    .await?;
    let mut parties = Vec::new();
    for row in rows.into_iter().filter(|row| !row.voids) {
        parties.push(Party {
            id: PartyId::from_uuid(row.id),
            kind: kind(&row.kind)?,
            name: row.name,
            inside_boundary: row.member,
            version: version(row.version, row.recorded_at, row.recorded_by)?,
        });
    }
    Ok(parties)
}

/// The party's current version, or `None` if there is none or it is void.
pub async fn party(connection: &mut PgConnection, id: PartyId) -> sqlx::Result<Option<Party>> {
    let row = sqlx::query!(
        r#"SELECT p.id, p.member, v.version,
                  v.recorded_at AS "recorded_at: jiff_sqlx::Timestamp", v.recorded_by, v.voids,
                  v.kind, v.name
           FROM household.parties p
           JOIN household.party_versions v ON v.party_id = p.id
           WHERE p.id = $1
           ORDER BY v.version DESC
           LIMIT 1"#,
        id.as_uuid()
    )
    .fetch_optional(connection)
    .await?;
    let Some(row) = row.filter(|row| !row.voids) else {
        return Ok(None);
    };
    Ok(Some(Party {
        id: PartyId::from_uuid(row.id),
        kind: kind(&row.kind)?,
        name: row.name,
        inside_boundary: row.member,
        version: version(row.version, row.recorded_at, row.recorded_by)?,
    }))
}

fn unit(code: &str) -> sqlx::Result<Unit> {
    Unit::from_code(code).ok_or_else(|| decode_error(format!("unknown currency {code:?}")))
}

fn kind(name: &str) -> sqlx::Result<PartyKind> {
    PartyKind::from_name(name).ok_or_else(|| decode_error(format!("unknown party kind {name:?}")))
}

fn version(
    number: i32,
    recorded_at: jiff_sqlx::Timestamp,
    recorded_by: Uuid,
) -> sqlx::Result<Version> {
    Ok(Version {
        number: u32::try_from(number).map_err(|_| decode_error("negative version".into()))?,
        recorded_at: recorded_at.to_jiff(),
        recorded_by: MemberId::from_party(PartyId::from_uuid(recorded_by)),
    })
}

fn decode_error(message: String) -> sqlx::Error {
    sqlx::Error::Decode(message.into())
}
