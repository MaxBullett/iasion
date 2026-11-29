//! Ledger context: accounts, opening balances, transactions and flows, checkpoints,
//! and the figures derived from them alone (ADR-0032). See `SPEC.md`.

#[cfg(feature = "postgres")]
pub mod pg;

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

    /// `numerator / denominator`, reduced, or `None` unless it is a fraction greater
    /// than 0 and at most 1.
    pub fn new(numerator: u64, denominator: u64) -> Option<Self> {
        if numerator == 0 || denominator == 0 || numerator > denominator {
            return None;
        }
        let divisor = gcd(numerator, denominator);
        Some(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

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

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_reduced() {
        let share = OwnershipShare::new(2, 4).unwrap();
        assert_eq!((share.numerator(), share.denominator()), (1, 2));
    }

    #[test]
    fn a_share_is_more_than_nothing_and_at_most_the_whole() {
        assert_eq!(OwnershipShare::new(0, 1), None);
        assert_eq!(OwnershipShare::new(1, 0), None);
        assert_eq!(OwnershipShare::new(3, 2), None);
        assert_eq!(OwnershipShare::new(5, 5), Some(OwnershipShare::WHOLE));
    }
}
