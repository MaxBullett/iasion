//! Shared kernel used by every context: IDs, exact amounts and minor units, civil dates
//! and intervals, UTC instants, versions, figure flags and name comparison
//! (`architecture.md`, ADR-0032, ADR-0034).

use std::fmt;

use uuid::Uuid;

/// A party's ID, a UUIDv7 made in `app` (ADR-0049, decision 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PartyId(Uuid);

impl PartyId {
    pub fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl fmt::Display for PartyId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A party's ID as text, the form `Display` writes (ADR-0049, decision 1).
impl std::str::FromStr for PartyId {
    type Err = InvalidId;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Uuid::try_parse(text).map(Self).map_err(|_| InvalidId)
    }
}

/// Text that is no ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidId;

/// The party of a member: a party inside the boundary (glossary). What a version
/// records as the member who recorded it (ADR-0028).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MemberId(PartyId);

impl MemberId {
    pub fn from_party(party: PartyId) -> Self {
        Self(party)
    }

    pub fn party(&self) -> PartyId {
        self.0
    }
}

impl fmt::Display for MemberId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The household's ID. An instance holds one (ADR-0024).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HouseholdId(Uuid);

impl HouseholdId {
    pub fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

/// A login identity's ID (ADR-0049, decision 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LoginIdentityId(Uuid);

impl LoginIdentityId {
    pub fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

/// An account's ID (ADR-0049, decision 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AccountId(Uuid);

impl AccountId {
    pub fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl fmt::Display for AccountId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// One recorded state of a fact: its number, its recorded time and the member who
/// recorded it (ADR-0010, ADR-0028, ADR-0033, decision 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// 1 for the first version.
    pub number: u32,
    pub recorded_at: jiff::Timestamp,
    pub recorded_by: MemberId,
}

/// An IANA time zone, from the database compiled into the binary (ADR-0030,
/// ADR-0052).
#[derive(Debug, Clone)]
pub struct TimeZone {
    name: String,
    zone: jiff::tz::TimeZone,
}

impl TimeZone {
    /// The zone of this IANA name, looked up ignoring case, or `None` if the database
    /// does not know it or it is `Etc/Unknown` (ADR-0052, decision 4).
    pub fn from_name(name: &str) -> Option<Self> {
        let zone = jiff::tz::TimeZone::get(name).ok()?;
        if zone.is_unknown() {
            return None;
        }
        let name = zone.iana_name()?.to_string();
        Some(Self { name, zone })
    }

    /// The zone's canonical IANA name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The civil date at `instant` in this zone.
    pub fn date_at(&self, instant: jiff::Timestamp) -> jiff::civil::Date {
        self.zone.to_datetime(instant).date()
    }
}

/// Two zones are the same if they have the same name.
impl PartialEq for TimeZone {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for TimeZone {}

/// A name of a party or a purpose: stored trimmed, never empty (ADR-0029).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name(String);

impl Name {
    /// `text` trimmed, or `None` if nothing is left.
    pub fn new(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        (!trimmed.is_empty()).then(|| Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether `other` is the same name: equal after trimming, ignoring case by
    /// Unicode default case folding, independent of any locale (ADR-0029, decisions 2
    /// and 5).
    pub fn is_same_as(&self, other: &str) -> bool {
        caseless::default_case_fold_str(&self.0) == caseless::default_case_fold_str(other.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_stored_trimmed() {
        assert_eq!(Name::new("  Alex \t").unwrap().as_str(), "Alex");
    }

    #[test]
    fn an_empty_name_is_no_name() {
        for text in ["", "  ", "\t\n"] {
            assert_eq!(Name::new(text), None, "{text:?}");
        }
    }

    #[test]
    fn names_are_compared_ignoring_case_by_case_folding() {
        let name = Name::new("Straße").unwrap();
        assert!(name.is_same_as("STRASSE"));
        assert!(name.is_same_as(" strasse "));
        assert!(!name.is_same_as("Strasse Nord"));
        assert!(Name::new("Alex").unwrap().is_same_as("ALEX"));
    }

    #[test]
    fn a_time_zone_is_spelt_as_the_database_spells_it() {
        assert_eq!(
            TimeZone::from_name("Asia/Tokyo").unwrap().name(),
            "Asia/Tokyo"
        );
        for name in ["", "Mars/Olympus_Mons", "Asia/Tokyo ", "+01:00"] {
            assert_eq!(TimeZone::from_name(name), None, "{name:?}");
        }
    }

    /// ADR-0052, decision 4: looked up ignoring case, stored as the database spells it;
    /// jiff's "unknown" zone is no time zone.
    #[test]
    fn a_time_zone_is_looked_up_ignoring_case_and_unknown_is_rejected() {
        assert_eq!(
            TimeZone::from_name("asia/TOKYO").unwrap().name(),
            "Asia/Tokyo"
        );
        assert_eq!(TimeZone::from_name("Etc/Unknown"), None);
    }

    #[test]
    fn the_date_at_an_instant_depends_on_the_zone() {
        let late: jiff::Timestamp = "2026-11-28T23:30:00Z".parse().unwrap();
        let tokyo = TimeZone::from_name("Asia/Tokyo").unwrap();
        let new_york = TimeZone::from_name("America/New_York").unwrap();
        assert_eq!(tokyo.date_at(late), jiff::civil::date(2026, 11, 29));
        assert_eq!(new_york.date_at(late), jiff::civil::date(2026, 11, 28));
    }
}
