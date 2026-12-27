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

/// Units going from one account to another, as a transaction is recorded (glossary:
/// Movement; ADR-0072). A counterparty is named by its implicit account here: the
/// application resolves it before the Ledger builds the flows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Movement {
    pub from: AccountId,
    pub to: AccountId,
    /// Without a sign and more than zero, as checked by `check_amount`.
    pub amount: Money,
}

/// The flows of a transaction recorded as `movements` (ADR-0072, decision 3): each
/// movement is exactly two flows, its amount negated on `from` and the amount on `to`,
/// in the order of the movements. Nothing is merged, so two movements to one account
/// stay two flows, each of which can carry its own purpose (S-010). The flows net to
/// zero per unit by construction (ADR-0013).
pub fn movement_flows(movements: &[Movement]) -> Vec<(AccountId, Money)> {
    movements
        .iter()
        .flat_map(|movement| {
            [
                (movement.from, movement.amount.negated()),
                (movement.to, movement.amount),
            ]
        })
        .collect()
}

/// The first flow named by a correction's movements that they cannot continue: one the
/// replaced version, whose flows are `replaced`, does not have, or one named before
/// (ADR-0075, decision 12). Each movement names the flow on its `from` and the one on its
/// `to`, or neither. The answer is the movement, 0 for `from` or 1 for `to`, and the flow.
pub fn not_continued(
    replaced: &[FlowId],
    continues: &[Option<[FlowId; 2]>],
) -> Option<(usize, usize, FlowId)> {
    let mut named: Vec<FlowId> = Vec::new();
    for (movement, flows) in continues.iter().enumerate() {
        for (side, flow) in flows.iter().flatten().enumerate() {
            if !replaced.contains(flow) || named.contains(flow) {
                return Some((movement, side, *flow));
            }
            named.push(*flow);
        }
    }
    None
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

/// Whose account a flow is on, as attribution to members sees it (ADR-0018, ADR-0019).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attribution<'a> {
    /// A household account, with its owners and their shares.
    Household(&'a [Owner]),
    /// The implicit account of a party outside the boundary that is not a system party.
    Counterparty,
    /// The implicit account of a system party, such as the opening party.
    SystemParty,
}

/// A flow of one transaction, as attribution to members takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttributedFlow<'a> {
    /// The tie-break for minor units left over derives from it (ADR-0019, decision 4).
    pub id: FlowId,
    pub account: Attribution<'a>,
    pub amount: Money,
}

/// What one transaction moves for one member, in one unit (ADR-0012, ADR-0018,
/// ADR-0020): the change in the member's attributed positions, in, out, between members
/// and opening balances. For each member, change = in - out + between members + opening
/// balances.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberMovement {
    pub member: PartyId,
    pub change: Money,
    pub in_: Money,
    pub out: Money,
    pub between_members: Money,
    pub opening_balances: Money,
}

/// The movements of one transaction's flows for each member who owns one of its
/// household accounts, in the order of the members' IDs, per unit. In whole minor units,
/// by largest remainder (ADR-0019):
///
/// - a flow on a household account is allocated by its account's ownership shares;
/// - a flow on a counterparty's account is in (negative) or out (positive), weighted by
///   the amounts allocated to each member from the household flows of the opposite sign,
///   or of the same sign if there are none (ADR-0018, decisions 2 and 3);
/// - a flow on a system party's account is weighted the same way and is on the opening
///   balances line, seen from the household (ADR-0020);
/// - between members is the remainder (ADR-0018, decision 4).
///
/// A transaction without a flow on a household account moves nothing for any member.
pub fn member_movements(flows: &[AttributedFlow<'_>]) -> Vec<MemberMovement> {
    let mut units: Vec<Unit> = Vec::new();
    for flow in flows {
        if !units.contains(&flow.amount.unit()) {
            units.push(flow.amount.unit());
        }
    }
    let mut movements: Vec<MemberMovement> = units
        .into_iter()
        .flat_map(|unit| {
            let in_unit: Vec<&AttributedFlow<'_>> = flows
                .iter()
                .filter(|flow| flow.amount.unit() == unit)
                .collect();
            movements_in(unit, &in_unit)
        })
        .collect();
    movements.sort_by_key(|movement| movement.member);
    movements
}

/// `member_movements` for the flows of one unit.
fn movements_in(unit: Unit, flows: &[&AttributedFlow<'_>]) -> Vec<MemberMovement> {
    // Each household flow allocated to its owners, in signed minor units.
    let mut household: Vec<(i128, Vec<(PartyId, i128)>)> = Vec::new();
    for flow in flows {
        if let Attribution::Household(owners) = flow.account {
            let cents = minor_units(&flow.amount);
            let weights: Vec<(PartyId, u128, u128)> = owners
                .iter()
                .map(|owner| {
                    (
                        owner.party,
                        u128::from(owner.share.numerator()),
                        u128::from(owner.share.denominator()),
                    )
                })
                .collect();
            household.push((cents, allocate(cents, &weights, flow.id)));
        }
    }
    if household.is_empty() {
        return Vec::new();
    }
    let mut members: Vec<PartyId> = Vec::new();
    for (_, parts) in &household {
        for (member, _) in parts {
            if !members.contains(member) {
                members.push(*member);
            }
        }
    }
    let piece = |cents: i128| {
        let mut amount = Decimal::from_i128_with_scale(cents, unit.minor_unit_decimals());
        amount.rescale(unit.minor_unit_decimals());
        // A part of one flow, so within the bounds of a recorded amount.
        Money::new(amount, unit).unwrap_or(Money::zero(unit))
    };
    let mut figures: Vec<(PartyId, [Vec<Money>; 4])> = members
        .iter()
        .map(|member| (*member, [Vec::new(), Vec::new(), Vec::new(), Vec::new()]))
        .collect();
    let mut add = |member: PartyId, line: usize, cents: i128| {
        if let Some((_, lines)) = figures.iter_mut().find(|(known, _)| *known == member) {
            lines[line].push(piece(cents));
        }
    };
    const CHANGE: usize = 0;
    const IN: usize = 1;
    const OUT: usize = 2;
    const OPENING: usize = 3;
    for (_, parts) in &household {
        for (member, cents) in parts {
            add(*member, CHANGE, *cents);
        }
    }
    for flow in flows {
        let line = match flow.account {
            Attribution::Household(_) => continue,
            Attribution::Counterparty if flow.amount.amount().is_sign_negative() => IN,
            Attribution::Counterparty => OUT,
            Attribution::SystemParty => OPENING,
        };
        let cents = minor_units(&flow.amount);
        if cents == 0 {
            continue;
        }
        let weights = |opposite: bool| -> Vec<(PartyId, u128, u128)> {
            members
                .iter()
                .map(|member| {
                    let weight: u128 = household
                        .iter()
                        .filter(|(total, _)| {
                            *total != 0 && ((*total < 0) == (cents > 0)) == opposite
                        })
                        .flat_map(|(_, parts)| parts)
                        .filter(|(owner, _)| owner == member)
                        .map(|(_, part)| part.unsigned_abs())
                        .sum();
                    (*member, weight, 1)
                })
                .collect()
        };
        let total =
            |weights: &[(PartyId, u128, u128)]| weights.iter().map(|(_, w, _)| w).sum::<u128>();
        let mut chosen = weights(true);
        if total(&chosen) == 0 {
            chosen = weights(false);
        }
        if total(&chosen) == 0 {
            // Every household flow is zero: no member's money moved, so none is favoured.
            chosen = members.iter().map(|member| (*member, 1, 1)).collect();
        }
        let sum = total(&chosen);
        let shares: Vec<(PartyId, u128, u128)> = chosen
            .into_iter()
            .map(|(member, weight, _)| (member, weight, sum))
            .collect();
        for (member, part) in allocate(cents.abs(), &shares, flow.id) {
            // In and out are amounts; the opening balances line is seen from the
            // household, the opposite of the flow on the system party's account.
            let signed = if line == OPENING {
                -part * cents.signum()
            } else {
                part
            };
            add(member, line, signed);
        }
    }
    figures
        .into_iter()
        .map(|(member, lines)| {
            let [change, in_, out, opening] = lines.map(|pieces| Money::total(unit, &pieces));
            let between_members =
                Money::total(unit, &[change, in_.negated(), out, opening.negated()]);
            MemberMovement {
                member,
                change,
                in_,
                out,
                between_members,
                opening_balances: opening,
            }
        })
        .collect()
}

/// The amount in whole minor units, signed.
fn minor_units(money: &Money) -> i128 {
    let mut amount = money.amount();
    amount.rescale(money.unit().minor_unit_decimals());
    amount.mantissa()
}

/// `cents` split by `weights` (party, numerator, denominator, each fraction at most 1)
/// in whole minor units by largest remainder, the sign applied afterwards (ADR-0019,
/// decision 3). The leftover units go to the largest remainders; ties are broken by a
/// key derived from `id` (decision 4). Weights summing to less than 1 leave units over
/// that go the same way.
fn allocate(cents: i128, weights: &[(PartyId, u128, u128)], id: FlowId) -> Vec<(PartyId, i128)> {
    let magnitude = cents.unsigned_abs();
    let mut parts: Vec<(PartyId, u128, u128, u128)> = weights
        .iter()
        .map(|&(party, numerator, denominator)| {
            let (quotient, remainder) = mul_div(magnitude, numerator, denominator);
            (party, quotient, remainder, denominator)
        })
        .collect();
    let allocated: u128 = parts.iter().map(|(_, quotient, _, _)| quotient).sum();
    let mut left = magnitude.saturating_sub(allocated);
    let mut order: Vec<usize> = (0..parts.len()).collect();
    // Largest remainder first: r_a / d_a > r_b / d_b, compared exactly.
    order.sort_by(|&a, &b| {
        let (_, _, ra, da) = parts[a];
        let (_, _, rb, db) = parts[b];
        wide_mul(rb, da)
            .cmp(&wide_mul(ra, db))
            .then_with(|| tie_break(id, parts[b].0).cmp(&tie_break(id, parts[a].0)))
    });
    while left > 0 && !order.is_empty() {
        for &index in &order {
            if left == 0 {
                break;
            }
            parts[index].1 += 1;
            left -= 1;
        }
    }
    let sign = if cents < 0 { -1 } else { 1 };
    parts
        .into_iter()
        .map(|(party, quotient, _, _)| {
            // At most the flow's own amount, so it fits.
            (party, sign * i128::try_from(quotient).unwrap_or(i128::MAX))
        })
        .collect()
}

/// A key for breaking ties between members over one flow: deterministic, but not a fixed
/// order of members (ADR-0019, decision 4).
fn tie_break(id: FlowId, member: PartyId) -> u64 {
    let mix = |mut x: u64| {
        // SplitMix64's finaliser.
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    };
    let fold = |bits: u128| (bits as u64) ^ ((bits >> 64) as u64);
    mix(mix(fold(id.as_uuid().as_u128())) ^ fold(member.as_uuid().as_u128()))
}

/// `a * b` as a 256-bit number, high and low halves.
fn wide_mul(a: u128, b: u128) -> (u128, u128) {
    let mask = u128::from(u64::MAX);
    let (a_hi, a_lo) = (a >> 64, a & mask);
    let (b_hi, b_lo) = (b >> 64, b & mask);
    let lo_lo = a_lo * b_lo;
    let hi_lo = a_hi * b_lo;
    let lo_hi = a_lo * b_hi;
    let hi_hi = a_hi * b_hi;
    let middle = (lo_lo >> 64) + (hi_lo & mask) + (lo_hi & mask);
    let low = (lo_lo & mask) | (middle << 64);
    let high = hi_hi + (hi_lo >> 64) + (lo_hi >> 64) + (middle >> 64);
    (high, low)
}

/// `a * b / c` and its remainder, exactly, for a quotient that fits 128 bits (`b <= c`).
fn mul_div(a: u128, b: u128, c: u128) -> (u128, u128) {
    if c == 0 {
        return (0, 0);
    }
    let (high, low) = wide_mul(a, b);
    // Long division of the 256-bit product, one bit at a time.
    let mut remainder: u128 = 0;
    let mut quotient: u128 = 0;
    for bit in (0..256).rev() {
        let next = if bit >= 128 {
            (high >> (bit - 128)) & 1
        } else {
            (low >> bit) & 1
        };
        let carry = remainder >> 127;
        remainder = (remainder << 1) | next;
        if carry == 1 || remainder >= c {
            remainder = remainder.wrapping_sub(c);
            if bit < 128 {
                quotient |= 1 << bit;
            }
        }
    }
    (quotient, remainder)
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

    /// Money in: one movement from the counterparty's implicit account into the
    /// household account (ADR-0072, decision 1).
    fn money_in(
        account: AccountId,
        counterparty: AccountId,
        amount: Money,
    ) -> Vec<(AccountId, Money)> {
        movement_flows(&[Movement {
            from: counterparty,
            to: account,
            amount,
        }])
    }

    /// S-005: "when I record income of EUR 3,800.00 from ACME GmbH into the account at
    /// 2026-10-28, then one transaction is stored with two flows, EUR +3,800.00 on the
    /// account and EUR -3,800.00 on ACME GmbH's implicit account" (ADR-0013). The
    /// movement's `from` comes first (ADR-0072, decision 3).
    #[test]
    fn money_in_is_the_amount_on_the_account_and_its_opposite_on_the_counterparty() {
        let flows = money_in(joint(), acme(), eur("3800.00"));
        assert_eq!(
            flows,
            [(acme(), eur("-3800.00")), (joint(), eur("3800.00"))]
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
        let flows = money_in(joint(), acme(), eur("3800.00"));
        // Negative on the counterparty's account is in (glossary: In, out).
        assert_eq!(flows[0].0, acme());
        assert!(flows[0].1.amount().is_sign_negative());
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
                let flows = money_in(joint(), acme(), amount);
                prop_assert_eq!(check_flows(&flows), Ok(()));
                prop_assert_eq!(flows[0], (acme(), amount.negated()));
                prop_assert_eq!(flows[1], (joint(), amount));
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

    /// Money out: one movement from the household account to the counterparty's implicit
    /// account (ADR-0072, decision 1).
    fn money_out(
        account: AccountId,
        counterparty: AccountId,
        amount: Money,
    ) -> Vec<(AccountId, Money)> {
        movement_flows(&[Movement {
            from: account,
            to: counterparty,
            amount,
        }])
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
        let flows = money_out(joint(), grocer(), eur("54.20"));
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
        let flows = money_out(joint(), grocer(), eur("54.20"));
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
                let flows = money_out(joint(), grocer(), amount);
                prop_assert_eq!(check_flows(&flows), Ok(()));
                prop_assert_eq!(flows[0], (joint(), amount.negated()));
                prop_assert_eq!(flows[1], (grocer(), amount));
            }

            /// Money out is money in the other way round: the same movement with its
            /// sides swapped negates every flow.
            #[test]
            fn money_out_mirrors_money_in(amount in any_amount()) {
                let out = money_out(joint(), grocer(), amount);
                let into = movement_flows(&[Movement { from: grocer(), to: joint(), amount }]);
                prop_assert_eq!(out[0], (into[1].0, into[1].1.negated()));
                prop_assert_eq!(out[1], (into[0].0, into[0].1.negated()));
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

#[cfg(test)]
mod movement_tests {
    //! ADR-0072: a transaction is recorded as movements, each making two flows. S-007's
    //! transfer and its fee are two movements.
    use super::*;
    use iasion_shared_kernel::Money;
    use uuid::Uuid;

    fn eur(text: &str) -> Money {
        Money::eur(text.parse().unwrap()).unwrap()
    }

    fn account(n: u128) -> AccountId {
        AccountId::from_uuid(Uuid::from_u128(n))
    }

    /// Alex's current account, Alex's cash wallet and Example Bank's implicit account
    /// (`fixtures/README.md`).
    fn current() -> AccountId {
        account(1)
    }

    fn wallet() -> AccountId {
        account(2)
    }

    fn bank() -> AccountId {
        account(3)
    }

    fn movement(from: AccountId, to: AccountId, amount: Money) -> Movement {
        Movement { from, to, amount }
    }

    /// S-007: "when I record a cash withdrawal of EUR 200.00 at 2026-10-10, then it is
    /// one transaction with two flows: EUR -200.00 on the current account and EUR
    /// +200.00 on the wallet."
    #[test]
    fn a_movement_is_its_amount_off_from_and_onto_to() {
        assert_eq!(
            movement_flows(&[movement(current(), wallet(), eur("200.00"))]),
            vec![(current(), eur("-200.00")), (wallet(), eur("200.00"))]
        );
    }

    /// S-007: "Given the same withdrawal with a EUR 2.00 fee, ... four flows: EUR -200.00
    /// and EUR -2.00 on the current account, EUR +200.00 on the wallet and EUR +2.00 on
    /// Example Bank's implicit account." The fee is a second movement; nothing is
    /// merged, and the flows follow the movements (ADR-0072, decision 3).
    #[test]
    fn a_fee_is_a_movement_of_its_own_and_nothing_is_merged() {
        let flows = movement_flows(&[
            movement(current(), wallet(), eur("200.00")),
            movement(current(), bank(), eur("2.00")),
        ]);
        assert_eq!(
            flows,
            vec![
                (current(), eur("-200.00")),
                (wallet(), eur("200.00")),
                (current(), eur("-2.00")),
                (bank(), eur("2.00")),
            ]
        );
        assert_eq!(check_flows(&flows), Ok(()));
    }

    /// S-010: two flows on one counterparty's account in one transaction stay two, so
    /// each can carry its own purpose (ADR-0072, decision 3).
    #[test]
    fn two_movements_to_one_counterparty_stay_two_flows() {
        let flows = movement_flows(&[
            movement(current(), bank(), eur("50.00")),
            movement(current(), bank(), eur("30.00")),
        ]);
        assert_eq!(flows.len(), 4);
        assert_eq!(flows[1], (bank(), eur("50.00")));
        assert_eq!(flows[3], (bank(), eur("30.00")));
    }

    mod properties {
        use super::*;
        use proptest::prelude::*;

        fn any_cents() -> impl Strategy<Value = Money> {
            (1i64..=1_000_000_000_000i64)
                .prop_map(|cents| Money::eur(Decimal::new(cents, 2)).unwrap())
        }

        fn any_account() -> impl Strategy<Value = AccountId> {
            (1u128..=4).prop_map(account)
        }

        proptest! {
            /// ADR-0013, ADR-0072: any list of movements nets to zero, makes exactly two
            /// flows per movement, in order, the amount off `from` and onto `to`.
            #[test]
            fn movements_make_two_flows_each_and_net_to_zero(
                movements in proptest::collection::vec(
                    (any_account(), any_account(), any_cents()),
                    1..6,
                ),
            ) {
                let movements: Vec<Movement> = movements
                    .into_iter()
                    .map(|(from, to, amount)| movement(from, to, amount))
                    .collect();
                let flows = movement_flows(&movements);
                prop_assert_eq!(check_flows(&flows), Ok(()));
                prop_assert_eq!(flows.len(), 2 * movements.len());
                for (i, m) in movements.iter().enumerate() {
                    prop_assert_eq!(flows[2 * i], (m.from, m.amount.negated()));
                    prop_assert_eq!(flows[2 * i + 1], (m.to, m.amount));
                }
            }
        }
    }
}

#[cfg(test)]
mod member_movement_tests {
    //! The allocation of a transaction's flows to members (ADR-0012, ADR-0018, ADR-0019,
    //! ADR-0020), verified here for S-007's per-member criterion until S-013 shows it
    //! (S-007).
    use super::*;
    use iasion_shared_kernel::{Money, Unit};
    use uuid::Uuid;

    fn eur(text: &str) -> Money {
        Money::eur(text.parse().unwrap()).unwrap()
    }

    fn zero() -> Money {
        Money::zero(Unit::Eur)
    }

    fn party(n: u128) -> PartyId {
        PartyId::from_uuid(Uuid::from_u128(n))
    }

    fn flow_id(n: u128) -> FlowId {
        FlowId::from_uuid(Uuid::from_u128(n))
    }

    /// The reference household's members (`fixtures/README.md`).
    fn alex() -> PartyId {
        party(1)
    }

    fn sam() -> PartyId {
        party(2)
    }

    fn owner(party: PartyId, numerator: u64, denominator: u64) -> Owner {
        Owner {
            party,
            share: OwnershipShare::new(numerator, denominator).unwrap(),
        }
    }

    fn alex_alone() -> Vec<Owner> {
        vec![owner(alex(), 1, 1)]
    }

    /// The joint current account, half each.
    fn joint() -> Vec<Owner> {
        vec![owner(alex(), 1, 2), owner(sam(), 1, 2)]
    }

    fn household<'a>(id: u128, owners: &'a [Owner], amount: &str) -> AttributedFlow<'a> {
        AttributedFlow {
            id: flow_id(id),
            account: Attribution::Household(owners),
            amount: eur(amount),
        }
    }

    fn counterparty(id: u128, amount: &str) -> AttributedFlow<'static> {
        AttributedFlow {
            id: flow_id(id),
            account: Attribution::Counterparty,
            amount: eur(amount),
        }
    }

    fn system_party(id: u128, amount: &str) -> AttributedFlow<'static> {
        AttributedFlow {
            id: flow_id(id),
            account: Attribution::SystemParty,
            amount: eur(amount),
        }
    }

    /// A member's figures for one transaction, in EUR.
    fn movement(
        member: PartyId,
        change: &str,
        in_: &str,
        out: &str,
        between_members: &str,
        opening_balances: &str,
    ) -> MemberMovement {
        MemberMovement {
            member,
            change: eur(change),
            in_: eur(in_),
            out: eur(out),
            between_members: eur(between_members),
            opening_balances: eur(opening_balances),
        }
    }

    fn of(movements: &[MemberMovement], member: PartyId) -> MemberMovement {
        *movements
            .iter()
            .find(|movement| movement.member == member)
            .unwrap_or_else(|| panic!("no movement for {member:?}"))
    }

    /// S-007: "Given a transfer of EUR 1,000.00 from Alex's account to the joint 50/50
    /// account, when I view per member, then Alex shows EUR -500.00 and Sam EUR +500.00
    /// under 'between members', and neither shows it as in or out (ADR-0012)."
    #[test]
    fn a_transfer_into_the_joint_account_is_between_members() {
        let alex_alone = alex_alone();
        let joint = joint();
        let movements = member_movements(&[
            household(1, &alex_alone, "-1000.00"),
            household(2, &joint, "1000.00"),
        ]);

        assert_eq!(
            movements,
            vec![
                movement(alex(), "-500.00", "0.00", "0.00", "-500.00", "0.00"),
                movement(sam(), "500.00", "0.00", "0.00", "500.00", "0.00"),
            ]
        );
    }

    /// ADR-0018, second example: joint -202.00, Alex's cash wallet +200.00, Example Bank
    /// +2.00. Out Alex 1.00, Sam 1.00; between members Alex +100.00, Sam -100.00.
    #[test]
    fn a_withdrawal_from_the_joint_account_with_a_fee() {
        let joint = joint();
        let alex_alone = alex_alone();
        let movements = member_movements(&[
            household(1, &joint, "-202.00"),
            household(2, &alex_alone, "200.00"),
            counterparty(3, "2.00"),
        ]);

        assert_eq!(
            movements,
            vec![
                movement(alex(), "99.00", "0.00", "1.00", "100.00", "0.00"),
                movement(sam(), "-101.00", "0.00", "1.00", "-100.00", "0.00"),
            ]
        );
    }

    /// S-007: the withdrawal with a fee from Alex's current account to Alex's wallet:
    /// the fee is Alex's out, and nothing is between members (ADR-0012, decision 5).
    #[test]
    fn a_withdrawal_between_accounts_of_one_owner_is_out_by_its_fee_only() {
        let alex_alone = alex_alone();
        let movements = member_movements(&[
            household(1, &alex_alone, "-202.00"),
            household(2, &alex_alone, "200.00"),
            counterparty(3, "2.00"),
        ]);

        assert_eq!(
            movements,
            vec![movement(alex(), "-2.00", "0.00", "2.00", "0.00", "0.00")]
        );
    }

    /// ADR-0018, first example: ACME GmbH -3,800.00, Alex's current account +3,000.00,
    /// joint +800.00. In Alex 3,400.00, Sam 400.00; nothing between members.
    #[test]
    fn in_follows_the_accounts_that_received_it() {
        let alex_alone = alex_alone();
        let joint = joint();
        let movements = member_movements(&[
            counterparty(1, "-3800.00"),
            household(2, &alex_alone, "3000.00"),
            household(3, &joint, "800.00"),
        ]);

        assert_eq!(
            movements,
            vec![
                movement(alex(), "3400.00", "3400.00", "0.00", "0.00", "0.00"),
                movement(sam(), "400.00", "400.00", "0.00", "0.00", "0.00"),
            ]
        );
    }

    /// ADR-0018, third example and decision 3: a fee withheld from an incoming payment
    /// has no household flow of the opposite sign, so it follows those of the same sign.
    #[test]
    fn without_a_household_flow_of_the_opposite_sign_the_same_sign_is_used() {
        let alex_alone = alex_alone();
        let movements = member_movements(&[
            counterparty(1, "-3800.00"),
            counterparty(2, "5.00"),
            household(3, &alex_alone, "3795.00"),
        ]);

        assert_eq!(
            movements,
            vec![movement(
                alex(),
                "3795.00",
                "3800.00",
                "5.00",
                "0.00",
                "0.00"
            )]
        );
    }

    /// ADR-0019's example: EUR 54.21 from the joint account is -27.11 and -27.10, and
    /// the out follows the same split, so nothing is between members.
    #[test]
    fn out_is_weighted_by_the_cents_allocated() {
        let joint = joint();
        let movements =
            member_movements(&[household(1, &joint, "-54.21"), counterparty(2, "54.21")]);

        assert_eq!(movements.len(), 2);
        let mut changes: Vec<Money> = movements.iter().map(|movement| movement.change).collect();
        changes.sort_by_key(|money| money.amount());
        assert_eq!(changes, vec![eur("-27.11"), eur("-27.10")]);
        for movement in &movements {
            assert_eq!(movement.out, movement.change.negated(), "{movement:?}");
            assert_eq!(movement.between_members, zero(), "{movement:?}");
        }
    }

    /// ADR-0019, decision 4: the cent left over goes to a member derived from the flow's
    /// ID, the same for the same ID, and not always the same member.
    #[test]
    fn the_cent_left_over_follows_the_flows_id() {
        let joint = joint();
        let extra_cent = |id: u128| {
            let movements = member_movements(&[
                household(id, &joint, "-0.01"),
                counterparty(id + 1_000, "0.01"),
            ]);
            if of(&movements, alex()).change == eur("-0.01") {
                alex()
            } else {
                assert_eq!(of(&movements, sam()).change, eur("-0.01"));
                sam()
            }
        };

        let receivers: Vec<PartyId> = (1..=32).map(extra_cent).collect();
        assert_eq!(receivers, (1..=32).map(extra_cent).collect::<Vec<_>>());
        assert!(receivers.contains(&alex()), "{receivers:?}");
        assert!(receivers.contains(&sam()), "{receivers:?}");
    }

    /// ADR-0020: an opening balance is on a line of its own, neither in, out nor between
    /// members.
    #[test]
    fn an_opening_balance_is_on_its_own_line() {
        let joint = joint();
        let movements =
            member_movements(&[household(1, &joint, "2450.00"), system_party(2, "-2450.00")]);

        assert_eq!(
            movements,
            vec![
                movement(alex(), "1225.00", "0.00", "0.00", "0.00", "1225.00"),
                movement(sam(), "1225.00", "0.00", "0.00", "0.00", "1225.00"),
            ]
        );
    }

    /// A transaction without a flow on a household account is nobody's (glossary: In,
    /// out).
    #[test]
    fn a_transaction_without_a_household_flow_moves_nothing_for_any_member() {
        assert_eq!(
            member_movements(&[counterparty(1, "-5.00"), counterparty(2, "5.00")]),
            vec![]
        );
    }

    mod properties {
        use super::*;
        use proptest::prelude::*;

        fn carol() -> PartyId {
            party(3)
        }

        /// The ownerships an account of the reference household can have, with a third
        /// member for shares that do not split evenly.
        fn ownerships() -> Vec<Vec<Owner>> {
            vec![
                vec![owner(alex(), 1, 1)],
                vec![owner(sam(), 1, 1)],
                vec![owner(alex(), 1, 2), owner(sam(), 1, 2)],
                vec![
                    owner(alex(), 1, 3),
                    owner(sam(), 1, 3),
                    owner(carol(), 1, 3),
                ],
                vec![owner(alex(), 2, 3), owner(carol(), 1, 3)],
            ]
        }

        /// Which account a generated flow is on: a household account with one of the
        /// ownerships, a counterparty's or a system party's.
        #[derive(Debug, Clone, Copy)]
        enum On {
            Household(usize),
            Counterparty,
            SystemParty,
        }

        fn any_on() -> impl Strategy<Value = On> {
            prop_oneof![
                3 => (0..5usize).prop_map(On::Household),
                2 => Just(On::Counterparty),
                1 => Just(On::SystemParty),
            ]
        }

        fn any_cents() -> impl Strategy<Value = i64> {
            prop_oneof![
                -10_000i64..=10_000,
                -1_000_000_000_000i64..=1_000_000_000_000
            ]
        }

        /// Up to five flows and one more that balances them, with distinct IDs.
        fn any_transaction() -> impl Strategy<Value = Vec<(u128, On, i64)>> {
            (
                proptest::collection::vec((any_on(), any_cents()), 1..=5),
                any_on(),
                any::<u64>(),
            )
                .prop_map(|(mut flows, balancing, seed)| {
                    let total: i64 = flows.iter().map(|(_, cents)| cents).sum();
                    flows.push((balancing, -total));
                    flows
                        .into_iter()
                        .enumerate()
                        .map(|(n, (on, cents))| (u128::from(seed) * 8 + n as u128, on, cents))
                        .collect()
                })
                .prop_filter(
                    "no flow of zero (ADR-0030)",
                    |flows: &Vec<(u128, On, i64)>| flows.iter().all(|(_, _, cents)| *cents != 0),
                )
        }

        fn flows<'a>(
            generated: &[(u128, On, i64)],
            ownerships: &'a [Vec<Owner>],
        ) -> Vec<AttributedFlow<'a>> {
            generated
                .iter()
                .map(|(id, on, cents)| AttributedFlow {
                    id: flow_id(*id),
                    account: match on {
                        On::Household(n) => Attribution::Household(&ownerships[*n]),
                        On::Counterparty => Attribution::Counterparty,
                        On::SystemParty => Attribution::SystemParty,
                    },
                    amount: Money::eur(Decimal::new(*cents, 2)).unwrap(),
                })
                .collect()
        }

        fn total(amounts: impl Iterator<Item = Decimal>) -> Decimal {
            amounts.fold(Decimal::ZERO, |sum, amount| sum + amount)
        }

        proptest! {
            /// ADR-0012, decision 3, with ADR-0020's line: for each member, the change
            /// in attributed positions is in - out + between members + opening balances.
            #[test]
            fn each_member_reconciles(generated in any_transaction()) {
                let ownerships = ownerships();
                for movement in member_movements(&flows(&generated, &ownerships)) {
                    prop_assert_eq!(
                        movement.change.amount(),
                        movement.in_.amount() - movement.out.amount()
                            + movement.between_members.amount()
                            + movement.opening_balances.amount(),
                        "{:?}", movement
                    );
                }
            }

            /// ADR-0012, decision 4: between members sums to zero across the household,
            /// and members' in and out sum to the household's (glossary: In, out).
            #[test]
            fn members_sum_to_the_household(generated in any_transaction()) {
                let ownerships = ownerships();
                let flows = flows(&generated, &ownerships);
                let movements = member_movements(&flows);
                let counts = counts_in_in_and_out(
                    &flows
                        .iter()
                        .map(|flow| match flow.account {
                            Attribution::Household(_) => FlowAccount::Household,
                            Attribution::Counterparty => FlowAccount::Counterparty,
                            Attribution::SystemParty => FlowAccount::SystemParty,
                        })
                        .collect::<Vec<_>>(),
                );
                let counted = || flows.iter().zip(&counts).filter(|(_, counts)| **counts).map(|(flow, _)| flow.amount.amount());
                let household_in = -total(counted().filter(|amount| amount.is_sign_negative()));
                let household_out = total(counted().filter(|amount| amount.is_sign_positive()));
                let household_change = total(
                    flows
                        .iter()
                        .filter(|flow| matches!(flow.account, Attribution::Household(_)))
                        .map(|flow| flow.amount.amount()),
                );

                prop_assert_eq!(total(movements.iter().map(|m| m.between_members.amount())), Decimal::ZERO);
                prop_assert_eq!(total(movements.iter().map(|m| m.in_.amount())), household_in);
                prop_assert_eq!(total(movements.iter().map(|m| m.out.amount())), household_out);
                prop_assert_eq!(total(movements.iter().map(|m| m.change.amount())), household_change);
            }

            /// ADR-0019, decision 2: every figure is in whole cents; in and out are never
            /// negative; the same flows give the same figures (decision 4).
            #[test]
            fn figures_are_whole_cents_and_deterministic(generated in any_transaction()) {
                let ownerships = ownerships();
                let flows = flows(&generated, &ownerships);
                let movements = member_movements(&flows);
                prop_assert_eq!(&movements, &member_movements(&flows));
                for movement in &movements {
                    for figure in [movement.change, movement.in_, movement.out, movement.between_members, movement.opening_balances] {
                        prop_assert_eq!(figure.amount().round_dp(2), figure.amount());
                    }
                    prop_assert!(!movement.in_.amount().is_sign_negative() || movement.in_.amount().is_zero());
                    prop_assert!(!movement.out.amount().is_sign_negative() || movement.out.amount().is_zero());
                }
            }
        }
    }
}
