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

/// The exact sum of ownership shares, reduced, with a positive denominator. No shares
/// sum to 0, written 0/1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShareSum {
    numerator: u128,
    denominator: u128,
}

impl ShareSum {
    /// The exact sum of `shares`, or `None` if it does not fit 128 bits. Over the least
    /// common denominator, so that equal and related denominators stay small.
    pub fn of(shares: impl IntoIterator<Item = OwnershipShare>) -> Option<Self> {
        let mut sum = Self {
            numerator: 0,
            denominator: 1,
        };
        for share in shares {
            let denominator = u128::from(share.denominator);
            let common = sum.denominator / gcd(sum.denominator, denominator);
            let lcm = common.checked_mul(denominator)?;
            let numerator = sum
                .numerator
                .checked_mul(lcm / sum.denominator)?
                .checked_add(u128::from(share.numerator).checked_mul(lcm / denominator)?)?;
            let divisor = gcd(numerator, lcm);
            sum = Self {
                numerator: numerator / divisor,
                denominator: lcm / divisor,
            };
        }
        Some(sum)
    }

    pub fn numerator(&self) -> u128 {
        self.numerator
    }

    pub fn denominator(&self) -> u128 {
        self.denominator
    }

    /// Whether the sum is exactly 1, the whole account (ADR-0019).
    pub fn is_one(&self) -> bool {
        self.numerator == 1 && self.denominator == 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub party: PartyId,
    pub share: OwnershipShare,
}

/// Why owners cannot own an account together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnersError {
    /// A party is an owner once, with one share.
    DuplicateOwner { party: PartyId },
    /// A share's denominator does not fit the signed 64 bits it is stored in (ADR-0033,
    /// decision 12), or the exact sum of the shares does not fit 128 bits, so it cannot
    /// be stated.
    SharesTooPrecise,
    /// The shares do not sum to exactly 1 (ADR-0019). No owners sum to 0.
    SharesDoNotSumToOne { sum: ShareSum },
}

/// The Account's invariant on its owners: each named once, their shares summing to
/// exactly 1 (ADR-0019), each one storable. Who may own an account together is the application layer's
/// to check, as it needs the parties (ADR-0023, ADR-0055).
pub fn check_owners(owners: &[Owner]) -> Result<(), OwnersError> {
    for (index, owner) in owners.iter().enumerate() {
        if owners[..index]
            .iter()
            .any(|other| other.party == owner.party)
        {
            return Err(OwnersError::DuplicateOwner { party: owner.party });
        }
    }
    if owners
        .iter()
        .any(|owner| i64::try_from(owner.share.denominator).is_err())
    {
        return Err(OwnersError::SharesTooPrecise);
    }
    let sum = ShareSum::of(owners.iter().map(|owner| owner.share))
        .ok_or(OwnersError::SharesTooPrecise)?;
    if sum.is_one() {
        Ok(())
    } else {
        Err(OwnersError::SharesDoNotSumToOne { sum })
    }
}

/// An account as currently known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: AccountId,
    /// `None` for an implicit account, which has no name of its own (ADR-0055).
    pub name: Option<String>,
    pub owners: Vec<Owner>,
    /// A party of kind institution, or none (ADR-0027). Implicit accounts have none.
    pub institution: Option<PartyId>,
    pub version: Version,
}

fn gcd<T>(mut a: T, mut b: T) -> T
where
    T: Copy + PartialEq + Default + std::ops::Rem<Output = T>,
{
    while b != T::default() {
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

    fn share(numerator: u64, denominator: u64) -> OwnershipShare {
        OwnershipShare::new(numerator, denominator).unwrap()
    }

    fn sum_of(shares: &[OwnershipShare]) -> (u128, u128) {
        let sum = ShareSum::of(shares.iter().copied()).expect("a sum that fits");
        (sum.numerator(), sum.denominator())
    }

    fn is_one(shares: &[OwnershipShare]) -> bool {
        ShareSum::of(shares.iter().copied())
            .expect("a sum that fits")
            .is_one()
    }

    /// S-003: the sum named when shares do not sum to 1 is exact and reduced.
    #[test]
    fn a_sum_is_exact_and_reduced() {
        assert_eq!(sum_of(&[share(1, 2), share(1, 3)]), (5, 6));
        assert_eq!(sum_of(&[share(2, 3), share(2, 3)]), (4, 3));
        assert_eq!(sum_of(&[share(1, 4), share(1, 4)]), (1, 2));
        assert!(is_one(&[share(1, 3), share(2, 3)]));
    }

    /// S-003: no owners sum to 0, written 0/1.
    #[test]
    fn nothing_sums_to_zero() {
        assert_eq!(sum_of(&[]), (0, 1));
        assert!(!is_one(&[]));
    }

    /// Two shares as large as they are stored (ADR-0033, decision 12) sum exactly.
    #[test]
    fn large_denominators_sum_exactly() {
        let big = u64::MAX;
        assert!(is_one(&[share(1, big), share(big - 1, big)]));
        assert_eq!(
            sum_of(&[share(1, big), share(1, big - 1)]),
            (
                u128::from(big) + u128::from(big - 1),
                u128::from(big) * u128::from(big - 1)
            )
        );
    }

    /// A sum whose exact value does not fit 128 bits is not stated, rather than wrong:
    /// three shares over large, pairwise coprime denominators.
    #[test]
    fn a_sum_too_large_to_state_is_none() {
        let shares = [
            share(1, u64::MAX),
            share(1, u64::MAX - 1),
            share(1, u64::MAX - 2),
        ];
        assert_eq!(ShareSum::of(shares), None);
    }

    mod properties {
        use super::*;
        use proptest::prelude::*;

        fn any_share() -> impl Strategy<Value = OwnershipShare> {
            (1..=1_000_000u64)
                .prop_flat_map(|denominator| (1..=denominator, Just(denominator)))
                .prop_map(|(numerator, denominator)| share(numerator, denominator))
        }

        proptest! {
            /// ADR-0019: n equal shares of 1/n sum to exactly 1, for any n.
            #[test]
            fn equal_shares_sum_to_one(n in 1..=200u64) {
                let shares = vec![share(1, n); usize::try_from(n).unwrap()];
                prop_assert!(is_one(&shares));
            }

            /// A share and what is left of the whole sum to exactly 1.
            #[test]
            fn a_share_and_the_rest_sum_to_one(denominator in 2..=u64::MAX, pick in any::<u64>()) {
                let numerator = 1 + pick % (denominator - 1);
                let shares = [share(numerator, denominator), share(denominator - numerator, denominator)];
                prop_assert!(is_one(&shares));
            }

            /// The sum does not depend on the order of the owners, and is reduced. Up to
            /// four denominators of at most 10^6 always fit.
            #[test]
            fn the_sum_is_reduced_and_independent_of_order(
                shares in proptest::collection::vec(any_share(), 0..=4),
            ) {
                let forward = sum_of(&shares);
                let mut reversed = shares.clone();
                reversed.reverse();
                prop_assert_eq!(sum_of(&reversed), forward);
                let (numerator, denominator) = forward;
                prop_assert!(denominator > 0);
                prop_assert_eq!(gcd_u128(numerator, denominator), if numerator == 0 { denominator } else { 1 });
            }
        }

        fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
            while b != 0 {
                (a, b) = (b, a % b);
            }
            a
        }
    }
}
