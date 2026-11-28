//! Ledger context: accounts, opening balances, transactions and flows, checkpoints,
//! and the figures derived from them alone (ADR-0032). See `SPEC.md`.

#[cfg(feature = "postgres")]
mod pg;

use iasion_shared_kernel::{AccountId, PartyId, Version};

/// A party's share of an account, an exact fraction, reduced, with a positive
/// denominator (ADR-0019, ADR-0033, decision 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnershipShare {
    numerator: u64,
    denominator: u64,
}

impl OwnershipShare {
    /// The whole account.
    pub const WHOLE: Self = Self {
        numerator: 1,
        denominator: 1,
    };

    pub fn numerator(&self) -> u64 {
        self.numerator
    }

    pub fn denominator(&self) -> u64 {
        self.denominator
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub party: PartyId,
    pub share: OwnershipShare,
}

/// An account as currently known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: AccountId,
    pub owners: Vec<Owner>,
    pub version: Version,
}
