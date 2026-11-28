//! Shared kernel used by every context: IDs, exact amounts and minor units, civil dates
//! and intervals, UTC instants, versions, figure flags and name comparison
//! (`architecture.md`, ADR-0032, ADR-0034).

use std::fmt;

use chrono::{DateTime, Utc};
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

/// One recorded state of a fact: its number, its recorded time and the member who
/// recorded it (ADR-0010, ADR-0028, ADR-0033, decision 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// 1 for the first version.
    pub number: u32,
    pub recorded_at: DateTime<Utc>,
    pub recorded_by: MemberId,
}

/// An IANA time zone, from the database compiled into the binary (ADR-0030,
/// ADR-0049).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeZone(chrono_tz::Tz);

impl TimeZone {
    /// The zone of this IANA name, spelt exactly as the database spells it, or `None`.
    pub fn from_name(name: &str) -> Option<Self> {
        name.parse().ok().map(Self)
    }

    /// The zone's IANA name.
    pub fn name(&self) -> &'static str {
        self.0.name()
    }

    pub fn tz(&self) -> chrono_tz::Tz {
        self.0
    }
}
