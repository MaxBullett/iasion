//! Household context: the household, its members, boundary and time zone, and all
//! parties with their kinds (ADR-0032). See `SPEC.md`.

#[cfg(feature = "postgres")]
mod pg;

use iasion_shared_kernel::{PartyId, TimeZone, Version};

/// What sort of party it is (glossary).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartyKind {
    NaturalPerson,
    LegalEntity,
    Institution,
    PublicBody,
    Aggregate,
    /// For bookkeeping, not in the world: the opening party (ADR-0011).
    System,
}

/// A party as currently known: its latest version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Party {
    pub id: PartyId,
    pub kind: PartyKind,
    /// `None` for system parties only (ADR-0048).
    pub name: Option<String>,
    pub inside_boundary: bool,
    pub version: Version,
}

/// The household as currently known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Household {
    pub time_zone: TimeZone,
    /// The members' parties: the boundary is the set of members (ADR-0023).
    pub boundary: Vec<PartyId>,
    pub opening_party: PartyId,
    pub version: Version,
}
