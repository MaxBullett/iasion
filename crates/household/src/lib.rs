//! Household context: the household, its members, boundary and time zone, and all
//! parties with their kinds (ADR-0032). See `SPEC.md`.

#[cfg(feature = "postgres")]
pub mod pg;

use iasion_shared_kernel::{HouseholdId, PartyId, TimeZone, Version};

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

impl PartyKind {
    /// The name the database and the API use.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NaturalPerson => "natural_person",
            Self::LegalEntity => "legal_entity",
            Self::Institution => "institution",
            Self::PublicBody => "public_body",
            Self::Aggregate => "aggregate",
            Self::System => "system",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [
            Self::NaturalPerson,
            Self::LegalEntity,
            Self::Institution,
            Self::PublicBody,
            Self::Aggregate,
            Self::System,
        ]
        .into_iter()
        .find(|kind| kind.as_str() == name)
    }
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
    pub id: HouseholdId,
    pub time_zone: TimeZone,
    /// The members' parties: the boundary is the set of members (ADR-0023).
    pub boundary: Vec<PartyId>,
    pub opening_party: PartyId,
    pub version: Version,
}
