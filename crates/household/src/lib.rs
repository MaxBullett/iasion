//! Household context: the household, its members, boundary and time zone, and all
//! parties with their kinds (ADR-0032). See `SPEC.md`.

#[cfg(feature = "postgres")]
pub mod pg;

use iasion_shared_kernel::{HouseholdId, PartyId, TimeZone, Unit, Version};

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

/// The kind of a counterparty a member registers (S-002): any party kind but system.
/// System parties exist for bookkeeping and are created by Iasion, never registered
/// (glossary, ADR-0048), so registering one cannot be expressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CounterpartyKind {
    NaturalPerson,
    LegalEntity,
    Institution,
    PublicBody,
    Aggregate,
}

impl CounterpartyKind {
    pub const ALL: [Self; 5] = [
        Self::NaturalPerson,
        Self::LegalEntity,
        Self::Institution,
        Self::PublicBody,
        Self::Aggregate,
    ];

    pub fn party_kind(self) -> PartyKind {
        match self {
            Self::NaturalPerson => PartyKind::NaturalPerson,
            Self::LegalEntity => PartyKind::LegalEntity,
            Self::Institution => PartyKind::Institution,
            Self::PublicBody => PartyKind::PublicBody,
            Self::Aggregate => PartyKind::Aggregate,
        }
    }

    /// `None` for a system party, which is never a registered counterparty.
    pub fn from_party_kind(kind: PartyKind) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|counterparty| counterparty.party_kind() == kind)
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
    /// The reporting currency: what every amount is recorded and shown in (S-017).
    pub currency: Unit,
    /// The members' parties: the boundary is the set of members (ADR-0023).
    pub boundary: Vec<PartyId>,
    pub opening_party: PartyId,
    pub version: Version,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// S-002: every party kind but system can be registered as a counterparty.
    #[test]
    fn every_kind_but_system_is_a_counterparty_kind() {
        for kind in [
            PartyKind::NaturalPerson,
            PartyKind::LegalEntity,
            PartyKind::Institution,
            PartyKind::PublicBody,
            PartyKind::Aggregate,
        ] {
            let counterparty = CounterpartyKind::from_party_kind(kind);
            assert_eq!(counterparty.map(CounterpartyKind::party_kind), Some(kind));
        }
        assert_eq!(CounterpartyKind::from_party_kind(PartyKind::System), None);
    }
}
