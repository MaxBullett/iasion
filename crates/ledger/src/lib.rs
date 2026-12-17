//! Ledger context: accounts, opening balances, transactions and flows, checkpoints,
//! and the figures derived from them alone (ADR-0032). See `SPEC.md`.

#[cfg(feature = "postgres")]
pub mod pg;

use iasion_shared_kernel::{
    AccountId, CheckpointId, FlowId, Money, OpeningBalanceId, PartyId, TransactionId, Unit, Version,
};
use jiff::civil::Date;
use rust_decimal::Decimal;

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

/// A transaction's valid time: a civil date, or for an aggregate flow an interval of
/// dates whose ends both count (ADR-0009, ADR-0014). An interval of one day is a date
/// (ADR-0065, decision 4): `check_valid_time` makes it one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidTime {
    Date(Date),
    Interval { first: Date, last: Date },
}

impl ValidTime {
    /// The first day: the date itself, or the interval's first.
    pub fn first(&self) -> Date {
        match *self {
            Self::Date(date) => date,
            Self::Interval { first, .. } => first,
        }
    }

    /// The last day: the date itself, or the interval's last. A flow counts from the end
    /// of it (ADR-0009, ADR-0014).
    pub fn last(&self) -> Date {
        match *self {
            Self::Date(date) => date,
            Self::Interval { last, .. } => last,
        }
    }
}

/// A signed change to the position of one account (ADR-0013).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flow {
    pub id: FlowId,
    pub account: AccountId,
    pub amount: Money,
}

/// A transaction as currently known: flows that net to zero per unit (ADR-0013), and an
/// optional note, stored trimmed and never empty (ADR-0061, decision 7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub id: TransactionId,
    pub valid_time: ValidTime,
    pub flows: Vec<Flow>,
    pub note: Option<String>,
    pub version: Version,
}

/// A position observed at the end of a date (ADR-0007, ADR-0014).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkpoint {
    pub id: CheckpointId,
    pub account: AccountId,
    pub date: Date,
    pub balance: Money,
    pub version: Version,
}

/// An account's positions at the end of `date`, taken as given: one fact whose parts,
/// a checkpoint and a transaction against the opening party, are written together
/// (ADR-0011, ADR-0015).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningBalance {
    pub id: OpeningBalanceId,
    pub account: AccountId,
    pub date: Date,
    pub balance: Money,
    pub checkpoint: CheckpointId,
    pub transaction: TransactionId,
    pub version: Version,
}

impl OpeningBalance {
    /// The first day tracked: the day after the opening balance's date, whose balance it
    /// is at the end of (ADR-0014, ADR-0069). The last civil date has no day after it,
    /// and no opening balance is dated after today, so it is never that day.
    pub fn first_day(&self) -> Date {
        self.date.tomorrow().unwrap_or(self.date)
    }
}

/// Why flows are no transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlowsError {
    /// The flows of `unit` sum to `sum`, not to zero (ADR-0013).
    DoNotNetToZero { unit: Unit, sum: Decimal },
}

/// The Transaction's invariant: its flows net to zero per unit (ADR-0013).
pub fn check_flows(flows: &[(AccountId, Money)]) -> Result<(), FlowsError> {
    let mut units: Vec<Unit> = Vec::new();
    for (_, money) in flows {
        if !units.contains(&money.unit()) {
            units.push(money.unit());
        }
    }
    for unit in units {
        let sum = Money::total(unit, flows.iter().map(|(_, money)| money)).amount();
        if !sum.is_zero() {
            return Err(FlowsError::DoNotNetToZero { unit, sum });
        }
    }
    Ok(())
}

/// The flows of an opening balance: the balance on the account, its opposite on the
/// opening party's implicit account (ADR-0011, ADR-0013).
pub fn opening_flows(
    account: AccountId,
    opening_account: AccountId,
    balance: Money,
) -> [(AccountId, Money); 2] {
    [(account, balance), (opening_account, balance.negated())]
}

/// The flows of money in (S-005, ADR-0061, decision 4): the amount on the household
/// account, its opposite on the counterparty's implicit account (ADR-0013).
pub fn money_in_flows(
    account: AccountId,
    counterparty_account: AccountId,
    amount: Money,
) -> [(AccountId, Money); 2] {
    [(account, amount), (counterparty_account, amount.negated())]
}

/// The flows of money out (S-006, ADR-0065, decision 1): money in the other way round,
/// the amount's negation on the household account and the amount on the counterparty's
/// implicit account (ADR-0013).
pub fn money_out_flows(
    account: AccountId,
    counterparty_account: AccountId,
    amount: Money,
) -> [(AccountId, Money); 2] {
    [(account, amount.negated()), (counterparty_account, amount)]
}

/// Why an amount entered is not one a flow is recorded with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmountError {
    /// No flow of zero is recorded (ADR-0030).
    Zero,
    /// The direction comes from what is recorded, never from a sign (ADR-0060,
    /// decision 3; ADR-0061, decision 3).
    Negative,
}

/// The amount entered for what is recorded has no sign and is more than zero.
pub fn check_amount(amount: &Money) -> Result<(), AmountError> {
    if amount.amount().is_zero() {
        Err(AmountError::Zero)
    } else if amount.amount().is_sign_negative() {
        Err(AmountError::Negative)
    } else {
        Ok(())
    }
}

/// Why a date is not one a flow on a registered account may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowDateError {
    /// The account has no opening balance, so it takes no flow (ADR-0015).
    NotTracked,
    /// The date is on or before the account's opening balance, an end-of-day balance
    /// (ADR-0014).
    OnOrBeforeOpeningBalance { opening_balance: Date },
    /// No fact is dated after today (ADR-0030).
    AfterToday { today: Date },
    /// The interval's last day is before its first (ADR-0065, decision 6).
    EndsBeforeItStarts,
}

/// The dates a flow on a registered account may have: after the date of its opening
/// balance, if it has one, and not after `today`, checked in that order (ADR-0014,
/// ADR-0015, ADR-0030).
pub fn check_flow_date(
    date: Date,
    opening_balance: Option<Date>,
    today: Date,
) -> Result<(), FlowDateError> {
    let Some(opening_balance) = opening_balance else {
        return Err(FlowDateError::NotTracked);
    };
    if date <= opening_balance {
        return Err(FlowDateError::OnOrBeforeOpeningBalance { opening_balance });
    }
    if date > today {
        return Err(FlowDateError::AfterToday { today });
    }
    Ok(())
}

/// The valid times a flow on a registered account may have (ADR-0065, decision 6): an
/// interval that does not end before it starts, then as `check_flow_date` checks a date,
/// with the first day against the opening balance and the last against today, so the
/// whole interval is tracked and over. An interval of one day comes back as that date
/// (ADR-0065, decision 4).
pub fn check_valid_time(
    valid_time: ValidTime,
    opening_balance: Option<Date>,
    today: Date,
) -> Result<ValidTime, FlowDateError> {
    let (first, last) = (valid_time.first(), valid_time.last());
    if last < first {
        return Err(FlowDateError::EndsBeforeItStarts);
    }
    let Some(opening_balance) = opening_balance else {
        return Err(FlowDateError::NotTracked);
    };
    if first <= opening_balance {
        return Err(FlowDateError::OnOrBeforeOpeningBalance { opening_balance });
    }
    if last > today {
        return Err(FlowDateError::AfterToday { today });
    }
    Ok(if first == last {
        ValidTime::Date(first)
    } else {
        valid_time
    })
}

/// Whose account a flow is on, as far as in and out goes (ADR-0011, ADR-0013, ADR-0056).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowAccount {
    /// A household account: every registered account.
    Household,
    /// The implicit account of a party outside the boundary that is not a system party.
    Counterparty,
    /// The implicit account of a system party, such as the opening party.
    SystemParty,
}

/// For each flow of a transaction, in the order given, whether it counts in in and out:
/// a flow on a counterparty's account in a transaction that also has a flow on a
/// household account (glossary: In, out). Flows on a system party's account never count
/// (ADR-0011).
pub fn counts_in_in_and_out(flows: &[FlowAccount]) -> Vec<bool> {
    let touches_household = flows.contains(&FlowAccount::Household);
    flows
        .iter()
        .map(|flow| touches_household && *flow == FlowAccount::Counterparty)
        .collect()
}

/// The derived position in `unit` as of the end of `as_of`: the sum of the flows dated
/// on or before it (ADR-0011, ADR-0014).
pub fn derived_position(flows: &[(Date, Money)], as_of: Date, unit: Unit) -> Money {
    Money::total(
        unit,
        flows
            .iter()
            .filter(|(date, _)| *date <= as_of)
            .map(|(_, money)| money),
    )
}

/// A derived position as a figure (ADR-0021): its amount, and whether it is approximate
/// (glossary, Approximate (position)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub amount: Money,
    pub approximate: bool,
}

/// The derived position in `unit` as of the end of `as_of`: the sum of the flows whose
/// last day is on or before it, an aggregate flow counting from the end of its last day
/// (ADR-0009, ADR-0014). Approximate when `as_of` is on or after the first day and
/// before the last day of an interval (glossary, Approximate (position)).
pub fn position(flows: &[(ValidTime, Money)], as_of: Date, unit: Unit) -> Position {
    let amount = Money::total(
        unit,
        flows
            .iter()
            .filter(|(valid_time, _)| valid_time.last() <= as_of)
            .map(|(_, money)| money),
    );
    let approximate = flows
        .iter()
        .any(|(valid_time, _)| valid_time.first() <= as_of && as_of < valid_time.last());
    Position {
        amount,
        approximate,
    }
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

/// S-004: Record an opening balance. The transaction's invariant, the flows of an opening
/// balance, which flows count in in and out, and the derived position, next to the code
/// (ADR-0034, decision 13).
#[cfg(test)]
mod flow_tests {
    use super::*;
    use iasion_shared_kernel::{Money, Unit};
    use jiff::civil::{Date, date};
    use rust_decimal::Decimal;
    use uuid::Uuid;

    fn eur(text: &str) -> Money {
        Money::eur(text.parse().unwrap()).unwrap()
    }

    fn decimal(text: &str) -> Decimal {
        text.parse().unwrap()
    }

    fn account(n: u128) -> AccountId {
        AccountId::from_uuid(Uuid::from_u128(n))
    }

    /// The joint current account, a household account (`fixtures/README.md`).
    fn joint() -> AccountId {
        account(1)
    }

    /// The opening party's implicit account (ADR-0011, ADR-0013).
    fn opening() -> AccountId {
        account(2)
    }

    /// Corner Grocer's implicit account.
    fn grocer() -> AccountId {
        account(3)
    }

    fn sum(amounts: impl IntoIterator<Item = Money>) -> Decimal {
        amounts
            .into_iter()
            .fold(Decimal::ZERO, |total, money| total + money.amount())
    }

    /// ADR-0013: a transaction's flows net to zero per unit.
    #[test]
    fn flows_that_net_to_zero_are_accepted() {
        assert_eq!(
            check_flows(&[(joint(), eur("2450.00")), (opening(), eur("-2450.00"))]),
            Ok(())
        );
        assert_eq!(
            check_flows(&[
                (joint(), eur("-54.20")),
                (grocer(), eur("34.20")),
                (grocer(), eur("20.00")),
            ]),
            Ok(())
        );
        assert_eq!(
            check_flows(&[(joint(), eur("0.00")), (opening(), eur("0.00"))]),
            Ok(())
        );
    }

    /// ADR-0013: flows that do not net to zero are rejected, naming the unit and the
    /// actual sum.
    #[test]
    fn flows_that_do_not_net_to_zero_are_rejected_naming_the_sum() {
        assert_eq!(
            check_flows(&[(joint(), eur("2450.00")), (opening(), eur("-2400.00"))]),
            Err(FlowsError::DoNotNetToZero {
                unit: Unit::Eur,
                sum: decimal("50.00"),
            })
        );
        assert_eq!(
            check_flows(&[(joint(), eur("-54.20"))]),
            Err(FlowsError::DoNotNetToZero {
                unit: Unit::Eur,
                sum: decimal("-54.20"),
            })
        );
    }

    /// S-004: "Given an opening balance of EUR 2,450.00, then it is stored as ... a
    /// transaction with two flows, EUR +2,450.00 on the account and EUR -2,450.00 on the
    /// opening party's implicit account" (ADR-0011, ADR-0013).
    #[test]
    fn an_opening_balance_has_the_balance_on_the_account_and_its_opposite_on_the_opening_party() {
        let flows = opening_flows(joint(), opening(), eur("2450.00"));
        assert_eq!(
            flows,
            [(joint(), eur("2450.00")), (opening(), eur("-2450.00"))]
        );
        assert_eq!(check_flows(&flows), Ok(()));
    }

    /// S-004: "Given a new account opened on 2026-10-15, ... an opening balance of
    /// EUR 0.00 is recorded" (ADR-0015): still two flows, netting to zero.
    #[test]
    fn an_opening_balance_of_zero_has_two_zero_flows() {
        let flows = opening_flows(joint(), opening(), Money::zero(Unit::Eur));
        assert_eq!(
            flows,
            [
                (joint(), Money::zero(Unit::Eur)),
                (opening(), Money::zero(Unit::Eur))
            ]
        );
        assert_eq!(check_flows(&flows), Ok(()));
    }

    /// ADR-0030: a negative opening balance (an overdrawn account) is the balance on the
    /// account, its opposite on the opening party's.
    #[test]
    fn a_negative_opening_balance_is_the_balance_on_the_account() {
        let flows = opening_flows(joint(), opening(), eur("-120.50"));
        assert_eq!(
            flows,
            [(joint(), eur("-120.50")), (opening(), eur("120.50"))]
        );
        assert_eq!(check_flows(&flows), Ok(()));
    }

    /// S-004: "Given an opening balance, then neither of its flows counts as in or out:
    /// the opposite flow is on a system party's account" (ADR-0011).
    #[test]
    fn neither_flow_of_an_opening_balance_counts_in_in_and_out() {
        assert_eq!(
            counts_in_in_and_out(&[FlowAccount::Household, FlowAccount::SystemParty]),
            vec![false, false]
        );
        assert_eq!(
            counts_in_in_and_out(&[FlowAccount::SystemParty, FlowAccount::Household]),
            vec![false, false]
        );
    }

    /// Glossary "In, out": a flow on a counterparty's account counts in a transaction
    /// that has a flow on a household account; the household's own flow does not. The
    /// answer is in the order given.
    #[test]
    fn a_purchase_counts_the_counterpartys_flow() {
        assert_eq!(
            counts_in_in_and_out(&[FlowAccount::Household, FlowAccount::Counterparty]),
            vec![false, true]
        );
        assert_eq!(
            counts_in_in_and_out(&[FlowAccount::Counterparty, FlowAccount::Household]),
            vec![true, false]
        );
        assert_eq!(
            counts_in_in_and_out(&[
                FlowAccount::Household,
                FlowAccount::Counterparty,
                FlowAccount::Counterparty,
            ]),
            vec![false, true, true]
        );
    }

    /// ADR-0013: a transfer between household accounts adds nothing to in and out.
    #[test]
    fn a_transfer_counts_no_flow() {
        assert_eq!(
            counts_in_in_and_out(&[FlowAccount::Household, FlowAccount::Household]),
            vec![false, false]
        );
    }

    /// ADR-0013: a transaction with no flow on a household account appears in no in and
    /// out.
    #[test]
    fn a_transaction_between_counterparties_only_counts_no_flow() {
        assert_eq!(
            counts_in_in_and_out(&[FlowAccount::Counterparty, FlowAccount::Counterparty]),
            vec![false, false]
        );
        assert_eq!(
            counts_in_in_and_out(&[FlowAccount::Counterparty, FlowAccount::SystemParty]),
            vec![false, false]
        );
    }

    /// Glossary "System party", "Opening party": flows on a system party's account never
    /// count as in or out, whatever else the transaction holds.
    #[test]
    fn a_flow_on_a_system_partys_account_never_counts() {
        assert_eq!(
            counts_in_in_and_out(&[
                FlowAccount::Household,
                FlowAccount::Counterparty,
                FlowAccount::SystemParty,
            ]),
            vec![false, true, false]
        );
        assert_eq!(counts_in_in_and_out(&[]), Vec::<bool>::new());
    }

    /// S-004: "when I record an opening balance of EUR 2,450.00 for the end of
    /// 2026-09-30, then the derived position at 2026-09-30 is EUR 2,450.00". End of day
    /// (ADR-0014): a flow dated on the as-of date counts.
    #[test]
    fn a_flow_on_the_as_of_date_counts() {
        let flows = [(date(2026, 9, 30), eur("2450.00"))];
        assert_eq!(
            derived_position(&flows, date(2026, 9, 30), Unit::Eur),
            eur("2450.00")
        );
    }

    /// ADR-0014: the derived position is the sum of the flows with a valid date on or
    /// before the as-of date; one dated the day after does not count yet.
    #[test]
    fn a_flow_after_the_as_of_date_does_not_count() {
        let flows = [
            (date(2026, 9, 30), eur("2450.00")),
            (date(2026, 10, 1), eur("-54.20")),
        ];
        assert_eq!(
            derived_position(&flows, date(2026, 9, 30), Unit::Eur),
            eur("2450.00")
        );
        assert_eq!(
            derived_position(&flows, date(2026, 10, 1), Unit::Eur),
            eur("2395.80")
        );
        assert_eq!(
            derived_position(&flows, date(2026, 9, 29), Unit::Eur),
            Money::zero(Unit::Eur)
        );
    }

    /// No flows sum to zero in the unit given. Whether an account is tracked at all is
    /// not this function's to say (ADR-0007, ADR-0020).
    #[test]
    fn no_flows_are_zero_in_the_unit_given() {
        assert_eq!(
            derived_position(&[], date(2026, 9, 30), Unit::Eur),
            Money::zero(Unit::Eur)
        );
    }

    mod properties {
        use super::*;
        use proptest::prelude::*;

        /// Whole cents, at most EUR 10^10 either way, so that sums of a few stay far in
        /// range.
        fn any_money() -> impl Strategy<Value = Money> {
            (-1_000_000_000_000i64..=1_000_000_000_000i64)
                .prop_map(|cents| Money::eur(Decimal::new(cents, 2)).unwrap())
        }

        fn any_account() -> impl Strategy<Value = AccountId> {
            (1..=4u128).prop_map(account)
        }

        fn any_flows(max: usize) -> impl Strategy<Value = Vec<(AccountId, Money)>> {
            proptest::collection::vec((any_account(), any_money()), 1..=max)
        }

        /// A day in October 2026.
        fn any_date() -> impl Strategy<Value = Date> {
            (1..=31i8).prop_map(|day| date(2026, 10, day))
        }

        proptest! {
            /// ADR-0013: every set of flows that nets to zero is accepted: any flows,
            /// balanced by one more.
            #[test]
            fn flows_netting_to_zero_are_accepted(
                mut flows in any_flows(6),
                balancing in any_account(),
            ) {
                let total = sum(flows.iter().map(|(_, money)| *money));
                flows.push((balancing, Money::eur(-total).unwrap()));
                prop_assert_eq!(check_flows(&flows), Ok(()));
            }

            /// ADR-0013: every other set is rejected, naming its actual sum.
            #[test]
            fn flows_not_netting_to_zero_are_rejected_naming_the_sum(flows in any_flows(7)) {
                let total = sum(flows.iter().map(|(_, money)| *money));
                prop_assume!(!total.is_zero());
                prop_assert_eq!(
                    check_flows(&flows),
                    Err(FlowsError::DoNotNetToZero { unit: Unit::Eur, sum: total })
                );
            }

            /// S-004, ADR-0011, ADR-0013: an opening balance's flows always net to zero,
            /// the balance first on the account, its opposite on the opening party's.
            #[test]
            fn opening_flows_always_net_to_zero(balance in any_money()) {
                let flows = opening_flows(joint(), opening(), balance);
                prop_assert_eq!(check_flows(&flows), Ok(()));
                prop_assert_eq!(flows[0], (joint(), balance));
                prop_assert_eq!(flows[1], (opening(), balance.negated()));
            }

            /// S-004: "the derived position equals the sum of flows"; ADR-0014: those
            /// with a valid date on or before the as-of date.
            #[test]
            fn the_derived_position_is_the_sum_of_flows_on_or_before_the_as_of_date(
                flows in proptest::collection::vec((any_date(), any_money()), 0..=8),
                as_of in any_date(),
            ) {
                let expected = sum(
                    flows
                        .iter()
                        .filter(|(day, _)| *day <= as_of)
                        .map(|(_, money)| *money),
                );
                let position = derived_position(&flows, as_of, Unit::Eur);
                prop_assert_eq!(position, Money::eur(expected).unwrap());
                prop_assert_eq!(position.unit(), Unit::Eur);
            }
        }
    }
}

/// S-005: Record income. The flows of money in, the amount entered, and the dates a
/// flow may have, next to the code (ADR-0034, decision 13). The transaction's invariant
/// itself, flows netting to zero per unit, is `check_flows`, tested above (ADR-0013):
/// what the form records never carries flows of its own, so an unbalanced transaction
/// can only come from the code, and is caught there (ADR-0061).
#[cfg(test)]
mod money_in_tests {
    use super::*;
    use iasion_shared_kernel::{Money, Unit};
    use jiff::civil::date;
    use uuid::Uuid;

    fn eur(text: &str) -> Money {
        Money::eur(text.parse().unwrap()).unwrap()
    }

    fn account(n: u128) -> AccountId {
        AccountId::from_uuid(Uuid::from_u128(n))
    }

    /// The joint current account, a household account (`fixtures/README.md`).
    fn joint() -> AccountId {
        account(1)
    }

    /// ACME GmbH's implicit account, the employer's.
    fn acme() -> AccountId {
        account(5)
    }

    /// S-005: "when I record income of EUR 3,800.00 from ACME GmbH into the account at
    /// 2026-10-28, then one transaction is stored with two flows, EUR +3,800.00 on the
    /// account and EUR -3,800.00 on ACME GmbH's implicit account" (ADR-0013).
    #[test]
    fn money_in_is_the_amount_on_the_account_and_its_opposite_on_the_counterparty() {
        let flows = money_in_flows(joint(), acme(), eur("3800.00"));
        assert_eq!(
            flows,
            [(joint(), eur("3800.00")), (acme(), eur("-3800.00"))]
        );
        assert_eq!(check_flows(&flows), Ok(()));
    }

    /// Glossary "In, out": the counterparty's flow of money in counts, as in; the
    /// account's does not.
    #[test]
    fn only_the_counterpartys_flow_of_money_in_counts_in_in_and_out() {
        assert_eq!(
            counts_in_in_and_out(&[FlowAccount::Household, FlowAccount::Counterparty]),
            vec![false, true]
        );
        let flows = money_in_flows(joint(), acme(), eur("3800.00"));
        // Negative on the counterparty's account is in (glossary: In, out).
        assert!(flows[1].1.amount().is_sign_negative());
    }

    /// ADR-0061, decision 3: the amount entered has no sign and is more than zero.
    #[test]
    fn an_amount_more_than_zero_is_accepted() {
        assert_eq!(check_amount(&eur("3800.00")), Ok(()));
        assert_eq!(check_amount(&eur("0.01")), Ok(()));
    }

    /// S-005: "when I record a flow of EUR 0.00, then it is rejected with a typed error"
    /// (ADR-0030). EUR 0 and EUR 0.00 are the same amount.
    #[test]
    fn a_zero_amount_is_rejected() {
        assert_eq!(check_amount(&eur("0.00")), Err(AmountError::Zero));
        assert_eq!(check_amount(&eur("0")), Err(AmountError::Zero));
        assert_eq!(
            check_amount(&Money::zero(Unit::Eur)),
            Err(AmountError::Zero)
        );
    }

    /// ADR-0060, decision 3, ADR-0061, decision 3: the direction comes from what is
    /// recorded, never from a sign, so a negative amount is no amount entered.
    #[test]
    fn a_negative_amount_is_rejected() {
        assert_eq!(check_amount(&eur("-3800.00")), Err(AmountError::Negative));
        assert_eq!(check_amount(&eur("-0.01")), Err(AmountError::Negative));
    }

    /// S-005: "Given an account with an opening balance at 2026-09-30, when I record a
    /// flow on it dated 2026-09-30 or earlier, then it is rejected": the opening balance
    /// is the end-of-day balance (ADR-0014), so the first day a flow may have is the
    /// next.
    #[test]
    fn a_flow_dated_on_or_before_the_opening_balance_is_rejected_naming_its_date() {
        let opening = date(2026, 9, 30);
        let today = date(2026, 11, 28);
        for day in [date(2026, 9, 30), date(2026, 9, 29), date(2025, 1, 1)] {
            assert_eq!(
                check_flow_date(day, Some(opening), today),
                Err(FlowDateError::OnOrBeforeOpeningBalance {
                    opening_balance: opening
                })
            );
        }
    }

    /// The day after the opening balance is the first a flow may have (ADR-0014); S-005's
    /// own date, 2026-10-28, is later still.
    #[test]
    fn a_flow_dated_after_the_opening_balance_is_accepted() {
        let opening = Some(date(2026, 9, 30));
        let today = date(2026, 11, 28);
        assert_eq!(check_flow_date(date(2026, 10, 1), opening, today), Ok(()));
        assert_eq!(check_flow_date(date(2026, 10, 28), opening, today), Ok(()));
    }

    /// S-005: "Given an account without an opening balance, when I record a flow on it,
    /// then it is rejected with a typed error (ADR-0015)", whatever its date.
    #[test]
    fn a_flow_on_an_account_without_an_opening_balance_is_rejected() {
        let today = date(2026, 11, 28);
        for day in [date(2026, 10, 28), today, date(2026, 11, 29)] {
            assert_eq!(
                check_flow_date(day, None, today),
                Err(FlowDateError::NotTracked)
            );
        }
    }

    /// S-005: "Given today is 2026-10-28 in the household's time zone, when I record a
    /// flow dated 2026-10-29, then it is rejected with a typed error: no fact is dated
    /// after today" (ADR-0030). Today itself is accepted.
    #[test]
    fn a_flow_dated_after_today_is_rejected_naming_today() {
        let opening = Some(date(2026, 9, 30));
        let today = date(2026, 10, 28);
        assert_eq!(check_flow_date(today, opening, today), Ok(()));
        assert_eq!(
            check_flow_date(date(2026, 10, 29), opening, today),
            Err(FlowDateError::AfterToday { today })
        );
    }

    /// An opening balance dated today leaves no date a flow may have yet: tomorrow is
    /// after today. Not tracked comes first, then the opening balance, then today.
    #[test]
    fn the_date_checks_run_in_order() {
        let today = date(2026, 11, 28);
        assert_eq!(
            check_flow_date(today, Some(today), today),
            Err(FlowDateError::OnOrBeforeOpeningBalance {
                opening_balance: today
            })
        );
        assert_eq!(
            check_flow_date(date(2026, 11, 29), Some(today), today),
            Err(FlowDateError::AfterToday { today })
        );
        assert_eq!(
            check_flow_date(date(2026, 11, 29), None, today),
            Err(FlowDateError::NotTracked)
        );
    }

    /// S-005: "the derived position at 2026-10-28 has increased by EUR 3,800.00": from
    /// the end of that day on, not before (ADR-0014).
    #[test]
    fn money_in_raises_the_derived_position_from_its_date() {
        let flows = [
            (date(2026, 9, 30), eur("2450.00")),
            (date(2026, 10, 28), eur("3800.00")),
        ];
        assert_eq!(
            derived_position(&flows, date(2026, 10, 27), Unit::Eur),
            eur("2450.00")
        );
        assert_eq!(
            derived_position(&flows, date(2026, 10, 28), Unit::Eur),
            eur("6250.00")
        );
    }

    mod properties {
        use super::*;
        use jiff::civil::Date;
        use proptest::prelude::*;

        /// Whole cents, more than zero, at most EUR 10^10.
        fn any_amount() -> impl Strategy<Value = Money> {
            (1i64..=1_000_000_000_000i64)
                .prop_map(|cents| Money::eur(Decimal::new(cents, 2)).unwrap())
        }

        /// A day in 2026.
        fn any_date() -> impl Strategy<Value = Date> {
            (0i32..365).prop_map(|days| {
                date(2026, 1, 1)
                    .checked_add(jiff::Span::new().days(days))
                    .unwrap()
            })
        }

        proptest! {
            /// S-005: "Given any recorded transaction, then its flows net to zero per
            /// unit and the flow on the counterparty's account is visible": money in
            /// always nets to zero, the amount on the account, its opposite on the
            /// counterparty's.
            #[test]
            fn money_in_always_nets_to_zero(amount in any_amount()) {
                let flows = money_in_flows(joint(), acme(), amount);
                prop_assert_eq!(check_flows(&flows), Ok(()));
                prop_assert_eq!(flows[0], (joint(), amount));
                prop_assert_eq!(flows[1], (acme(), amount.negated()));
            }

            /// ADR-0061, decision 3: every amount more than zero is accepted, and its
            /// negation rejected.
            #[test]
            fn every_amount_more_than_zero_is_accepted_and_its_negation_rejected(
                amount in any_amount(),
            ) {
                prop_assert_eq!(check_amount(&amount), Ok(()));
                prop_assert_eq!(check_amount(&amount.negated()), Err(AmountError::Negative));
            }

            /// ADR-0014, ADR-0015, ADR-0030: a tracked account takes exactly the dates
            /// after its opening balance up to today.
            #[test]
            fn a_flow_date_is_accepted_exactly_after_the_opening_balance_up_to_today(
                day in any_date(),
                opening in any_date(),
                today in any_date(),
            ) {
                prop_assume!(opening <= today);
                let checked = check_flow_date(day, Some(opening), today);
                if day <= opening {
                    prop_assert_eq!(
                        checked,
                        Err(FlowDateError::OnOrBeforeOpeningBalance { opening_balance: opening })
                    );
                } else if day > today {
                    prop_assert_eq!(checked, Err(FlowDateError::AfterToday { today }));
                } else {
                    prop_assert_eq!(checked, Ok(()));
                }
            }
        }
    }
}

/// S-006: Record spending, and aggregate flows over an interval for money in and money
/// out alike (`docs/story-map.md`; ADR-0009, ADR-0065).
#[cfg(test)]
mod money_out_tests {
    use super::*;
    use iasion_shared_kernel::{Money, Unit};
    use jiff::civil::date;
    use uuid::Uuid;

    fn eur(text: &str) -> Money {
        Money::eur(text.parse().unwrap()).unwrap()
    }

    fn account(n: u128) -> AccountId {
        AccountId::from_uuid(Uuid::from_u128(n))
    }

    /// The joint current account, a household account (`fixtures/README.md`).
    fn joint() -> AccountId {
        account(1)
    }

    /// Corner Grocer's implicit account.
    fn grocer() -> AccountId {
        account(6)
    }

    fn october(day: i8) -> Date {
        date(2026, 10, day)
    }

    /// S-006's aggregate flow: 2026-10-01 to 2026-10-31.
    fn october_interval() -> ValidTime {
        ValidTime::Interval {
            first: october(1),
            last: october(31),
        }
    }

    // --- Flows ------------------------------------------------------------------------

    /// S-006: "when I record spending of EUR 54.20 at Corner Grocer at 2026-10-14, then
    /// one transaction is stored with two flows, EUR -54.20 on the account and EUR
    /// +54.20 on Corner Grocer's implicit account" (ADR-0013; ADR-0065, decision 1).
    #[test]
    fn money_out_is_the_amounts_negation_on_the_account_and_the_amount_on_the_counterparty() {
        let flows = money_out_flows(joint(), grocer(), eur("54.20"));
        assert_eq!(flows, [(joint(), eur("-54.20")), (grocer(), eur("54.20"))]);
        assert_eq!(check_flows(&flows), Ok(()));
    }

    /// Glossary "In, out": the counterparty's flow of money out counts, as out (positive
    /// on its account); the account's does not.
    #[test]
    fn only_the_counterpartys_flow_of_money_out_counts_in_in_and_out() {
        assert_eq!(
            counts_in_in_and_out(&[FlowAccount::Household, FlowAccount::Counterparty]),
            vec![false, true]
        );
        let flows = money_out_flows(joint(), grocer(), eur("54.20"));
        assert!(flows[1].1.amount().is_sign_positive());
    }

    // --- Valid time -------------------------------------------------------------------

    /// ADR-0009: a valid time is a date or an interval of dates whose ends both count.
    #[test]
    fn a_valid_time_has_a_first_and_a_last_day() {
        let day = ValidTime::Date(october(14));
        assert_eq!((day.first(), day.last()), (october(14), october(14)));
        let month = october_interval();
        assert_eq!((month.first(), month.last()), (october(1), october(31)));
    }

    /// S-006: "Given an interval whose end is before its start, when I record the flow,
    /// then it is rejected" (ADR-0065, decision 6). It is the first date check.
    #[test]
    fn an_interval_that_ends_before_it_starts_is_rejected() {
        let reversed = ValidTime::Interval {
            first: october(31),
            last: october(1),
        };
        for opening in [Some(date(2026, 9, 30)), None] {
            assert_eq!(
                check_valid_time(reversed, opening, date(2026, 11, 28)),
                Err(FlowDateError::EndsBeforeItStarts)
            );
        }
    }

    /// ADR-0065, decision 4: an interval of one day is that date, so no aggregate flow of
    /// one day exists.
    #[test]
    fn an_interval_of_one_day_is_that_date() {
        let one_day = ValidTime::Interval {
            first: october(14),
            last: october(14),
        };
        assert_eq!(
            check_valid_time(one_day, Some(date(2026, 9, 30)), date(2026, 11, 28)),
            Ok(ValidTime::Date(october(14)))
        );
    }

    /// S-006's aggregate flow, after the opening balance and ending before today, is
    /// accepted as it is.
    #[test]
    fn an_interval_after_the_opening_balance_up_to_today_is_accepted() {
        assert_eq!(
            check_valid_time(
                october_interval(),
                Some(date(2026, 9, 30)),
                date(2026, 11, 28)
            ),
            Ok(october_interval())
        );
        // Ending today is accepted.
        assert_eq!(
            check_valid_time(october_interval(), Some(date(2026, 9, 30)), october(31)),
            Ok(october_interval())
        );
    }

    /// S-005: "An aggregate flow whose interval ends after today is rejected the same
    /// way" (ADR-0030; ADR-0065, decision 6): the last day is checked against today.
    #[test]
    fn an_interval_ending_after_today_is_rejected_naming_today() {
        let today = date(2026, 11, 28);
        let november = ValidTime::Interval {
            first: date(2026, 11, 1),
            last: date(2026, 11, 30),
        };
        assert_eq!(
            check_valid_time(november, Some(date(2026, 9, 30)), today),
            Err(FlowDateError::AfterToday { today })
        );
    }

    /// ADR-0065, decision 6: the whole interval is after the opening balance, so its
    /// first day is checked against it, naming its date (ADR-0014).
    #[test]
    fn an_interval_starting_on_or_before_the_opening_balance_is_rejected() {
        let opening = date(2026, 9, 30);
        for first in [opening, date(2026, 9, 1)] {
            let interval = ValidTime::Interval {
                first,
                last: october(31),
            };
            assert_eq!(
                check_valid_time(interval, Some(opening), date(2026, 11, 28)),
                Err(FlowDateError::OnOrBeforeOpeningBalance {
                    opening_balance: opening
                }),
                "starting {first}"
            );
        }
    }

    /// A date is checked as `check_flow_date` checks it (S-005).
    #[test]
    fn a_date_is_checked_as_before() {
        let opening = Some(date(2026, 9, 30));
        let today = date(2026, 11, 28);
        for day in [date(2026, 9, 30), october(14), date(2026, 11, 29)] {
            assert_eq!(
                check_valid_time(ValidTime::Date(day), opening, today),
                check_flow_date(day, opening, today).map(|()| ValidTime::Date(day)),
                "dated {day}"
            );
        }
        assert_eq!(
            check_valid_time(ValidTime::Date(october(14)), None, today),
            Err(FlowDateError::NotTracked)
        );
    }

    /// The checks run in order: the interval itself, then not tracked, the opening
    /// balance, today.
    #[test]
    fn the_valid_time_checks_run_in_order() {
        let today = date(2026, 11, 28);
        let reversed = ValidTime::Interval {
            first: date(2026, 12, 31),
            last: date(2026, 9, 1),
        };
        assert_eq!(
            check_valid_time(reversed, None, today),
            Err(FlowDateError::EndsBeforeItStarts)
        );
        let everything_wrong = ValidTime::Interval {
            first: date(2026, 9, 1),
            last: date(2026, 12, 31),
        };
        assert_eq!(
            check_valid_time(everything_wrong, None, today),
            Err(FlowDateError::NotTracked)
        );
        assert_eq!(
            check_valid_time(everything_wrong, Some(date(2026, 9, 30)), today),
            Err(FlowDateError::OnOrBeforeOpeningBalance {
                opening_balance: date(2026, 9, 30)
            })
        );
    }

    // --- Positions --------------------------------------------------------------------

    /// The joint current account: EUR 2,450.00 at the end of 2026-09-30 and S-006's
    /// aggregate flow of EUR 640.00 for October.
    fn with_aggregate() -> Vec<(ValidTime, Money)> {
        vec![
            (ValidTime::Date(date(2026, 9, 30)), eur("2450.00")),
            (october_interval(), eur("-640.00")),
        ]
    }

    fn exact(amount: &str) -> Position {
        Position {
            amount: eur(amount),
            approximate: false,
        }
    }

    fn approximate(amount: &str) -> Position {
        Position {
            amount: eur(amount),
            approximate: true,
        }
    }

    /// S-006: "when I record spending of EUR 54.20 ... the derived position decreases by
    /// EUR 54.20 from that date" (ADR-0014).
    #[test]
    fn money_out_lowers_the_derived_position_from_its_date() {
        let flows = [
            (ValidTime::Date(date(2026, 9, 30)), eur("2450.00")),
            (ValidTime::Date(october(14)), eur("-54.20")),
        ];
        assert_eq!(position(&flows, october(13), Unit::Eur), exact("2450.00"));
        assert_eq!(position(&flows, october(14), Unit::Eur), exact("2395.80"));
    }

    /// S-006: "Given that aggregate flow, when I view the derived position as of
    /// 2026-10-15, then it excludes the EUR 640.00 and is marked approximate" (ADR-0009).
    #[test]
    fn inside_the_interval_the_position_excludes_the_aggregate_and_is_approximate() {
        assert_eq!(
            position(&with_aggregate(), october(15), Unit::Eur),
            approximate("2450.00")
        );
    }

    /// S-006: "as of 2026-10-01, the first day of the interval, then it is marked
    /// approximate as well (ADR-0014)".
    #[test]
    fn on_the_first_day_of_the_interval_the_position_is_approximate() {
        assert_eq!(
            position(&with_aggregate(), october(1), Unit::Eur),
            approximate("2450.00")
        );
    }

    /// S-006: "as of 2026-10-31 or later, then it includes the full EUR 640.00 and is not
    /// marked approximate".
    #[test]
    fn from_the_last_day_on_the_position_includes_the_aggregate_exactly() {
        for as_of in [october(31), date(2026, 11, 1), date(2027, 1, 1)] {
            assert_eq!(
                position(&with_aggregate(), as_of, Unit::Eur),
                exact("1810.00"),
                "as of {as_of}"
            );
        }
    }

    /// Glossary "Approximate (position)": only on or after the first day and before the
    /// last. The day before the interval is exact.
    #[test]
    fn before_the_interval_the_position_is_exact() {
        assert_eq!(
            position(&with_aggregate(), date(2026, 9, 30), Unit::Eur),
            exact("2450.00")
        );
    }

    /// S-006: "Given Alex's cash wallet with a derived position of EUR 20.00, when I
    /// record spending of EUR 30.00 from it, then it is accepted and the derived position
    /// is EUR -10.00" (ADR-0030).
    #[test]
    fn a_position_may_be_negative() {
        let flows = [
            (ValidTime::Date(date(2026, 9, 30)), eur("20.00")),
            (ValidTime::Date(october(14)), eur("-30.00")),
        ];
        assert_eq!(position(&flows, october(14), Unit::Eur), exact("-10.00"));
    }

    /// S-006: "Given that aggregate flow and an individual flow of EUR 54.20 at Corner
    /// Grocer on the same account at 2026-10-14, then both count" (ADR-0009).
    #[test]
    fn an_aggregate_and_an_individual_flow_in_its_interval_both_count() {
        let mut flows = with_aggregate();
        flows.push((ValidTime::Date(october(14)), eur("-54.20")));
        assert_eq!(
            position(&flows, october(15), Unit::Eur),
            approximate("2395.80")
        );
        assert_eq!(position(&flows, october(31), Unit::Eur), exact("1755.80"));
    }

    /// The position's amount is `derived_position`'s with each flow on its last day:
    /// an aggregate flow counts from the last day (ADR-0009, ADR-0014).
    #[test]
    fn the_amount_is_the_derived_position_on_last_days() {
        let flows = with_aggregate();
        let on_last_days: Vec<(Date, Money)> = flows
            .iter()
            .map(|(valid_time, money)| (valid_time.last(), *money))
            .collect();
        for as_of in [october(1), october(15), october(31)] {
            assert_eq!(
                position(&flows, as_of, Unit::Eur).amount,
                derived_position(&on_last_days, as_of, Unit::Eur)
            );
        }
    }

    mod properties {
        use super::*;
        use proptest::prelude::*;

        /// Whole cents, more than zero, at most EUR 10^10.
        fn any_amount() -> impl Strategy<Value = Money> {
            (1i64..=1_000_000_000_000i64)
                .prop_map(|cents| Money::eur(Decimal::new(cents, 2)).unwrap())
        }

        /// A day in 2026.
        fn any_date() -> impl Strategy<Value = Date> {
            (0i32..365).prop_map(|days| {
                date(2026, 1, 1)
                    .checked_add(jiff::Span::new().days(days))
                    .unwrap()
            })
        }

        /// A date, or an interval whose ends may be in any order.
        fn any_valid_time() -> impl Strategy<Value = ValidTime> {
            prop_oneof![
                any_date().prop_map(ValidTime::Date),
                (any_date(), any_date())
                    .prop_map(|(first, last)| ValidTime::Interval { first, last }),
            ]
        }

        proptest! {
            /// S-006: money out always nets to zero, the amount's negation on the
            /// account, the amount on the counterparty's (ADR-0013).
            #[test]
            fn money_out_always_nets_to_zero(amount in any_amount()) {
                let flows = money_out_flows(joint(), grocer(), amount);
                prop_assert_eq!(check_flows(&flows), Ok(()));
                prop_assert_eq!(flows[0], (joint(), amount.negated()));
                prop_assert_eq!(flows[1], (grocer(), amount));
            }

            /// Money out is money in the other way round.
            #[test]
            fn money_out_mirrors_money_in(amount in any_amount()) {
                let out = money_out_flows(joint(), grocer(), amount);
                let into = money_in_flows(joint(), grocer(), amount);
                prop_assert_eq!(out[0].1, into[0].1.negated());
                prop_assert_eq!(out[1].1, into[1].1.negated());
            }

            /// ADR-0014, ADR-0015, ADR-0030, ADR-0065: a valid time is accepted exactly
            /// when it does not end before it starts, starts after the opening balance and
            /// ends on or before today; one of a single day is a date.
            #[test]
            fn a_valid_time_is_accepted_exactly_inside_the_tracked_days(
                valid_time in any_valid_time(),
                opening in any_date(),
                today in any_date(),
            ) {
                prop_assume!(opening <= today);
                let checked = check_valid_time(valid_time, Some(opening), today);
                let (first, last) = (valid_time.first(), valid_time.last());
                if last < first {
                    prop_assert_eq!(checked, Err(FlowDateError::EndsBeforeItStarts));
                } else if first <= opening {
                    prop_assert_eq!(
                        checked,
                        Err(FlowDateError::OnOrBeforeOpeningBalance { opening_balance: opening })
                    );
                } else if last > today {
                    prop_assert_eq!(checked, Err(FlowDateError::AfterToday { today }));
                } else if first == last {
                    prop_assert_eq!(checked, Ok(ValidTime::Date(first)));
                } else {
                    prop_assert_eq!(checked, Ok(valid_time));
                }
            }

            /// Glossary "Approximate (position)", ADR-0009, ADR-0014: a position sums the
            /// flows whose last day is on or before it, and is approximate exactly when
            /// it falls on or after the first day and before the last day of an
            /// interval.
            #[test]
            fn a_position_counts_last_days_and_is_approximate_inside_an_interval(
                flows in proptest::collection::vec((any_valid_time(), any_amount()), 0..8),
                as_of in any_date(),
            ) {
                let flows: Vec<(ValidTime, Money)> = flows
                    .into_iter()
                    .filter(|(valid_time, _)| valid_time.first() <= valid_time.last())
                    .collect();
                let figure = position(&flows, as_of, Unit::Eur);
                let counted = Money::total(
                    Unit::Eur,
                    flows
                        .iter()
                        .filter(|(valid_time, _)| valid_time.last() <= as_of)
                        .map(|(_, money)| money),
                );
                prop_assert_eq!(figure.amount, counted);
                let inside = flows.iter().any(|(valid_time, _)| {
                    valid_time.first() <= as_of && as_of < valid_time.last()
                });
                prop_assert_eq!(figure.approximate, inside);
            }
        }
    }
}
