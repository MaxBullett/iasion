//! Shared kernel used by every context: IDs, exact amounts and minor units, civil dates
//! and intervals, UTC instants, versions, figure flags and name comparison
//! (`architecture.md`, ADR-0032, ADR-0034).

mod unit;

use std::fmt;

use rust_decimal::Decimal;
use uuid::Uuid;

pub use unit::Unit;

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

/// An account's ID as text, the form `Display` writes (ADR-0049, decision 1).
impl std::str::FromStr for AccountId {
    type Err = InvalidId;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Uuid::try_parse(text).map(Self).map_err(|_| InvalidId)
    }
}

/// The ID of a fact of the Ledger: a UUIDv7 made in `app`, written and read as text
/// (ADR-0049, decision 1).
macro_rules! fact_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(Uuid);

        impl $name {
            pub fn from_uuid(uuid: Uuid) -> Self {
                Self(uuid)
            }

            pub fn as_uuid(&self) -> Uuid {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl std::str::FromStr for $name {
            type Err = InvalidId;

            fn from_str(text: &str) -> Result<Self, Self::Err> {
                Uuid::try_parse(text).map(Self).map_err(|_| InvalidId)
            }
        }
    };
}

fact_id!(
    /// An opening balance's ID: one fact with its own versions (ADR-0015).
    OpeningBalanceId
);
fact_id!(
    /// A transaction's ID, stable across its versions (ADR-0010).
    TransactionId
);
fact_id!(
    /// A checkpoint's ID (ADR-0007).
    CheckpointId
);
fact_id!(
    /// A flow's ID, stable within its transaction across versions (ADR-0016).
    FlowId
);

/// An exact amount of a unit (`docs/conventions.md`: Money is decimal + currency). In
/// whole minor units, and below 10^18 in magnitude, so that it fits the `NUMERIC(28, 10)`
/// it is stored as and sums of many stay within `Decimal` (ADR-0019, ADR-0033, decision
/// 11). Its amount is stated in the unit's minor-unit scale: EUR 2450 is EUR 2450.00.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Money {
    amount: Decimal,
    unit: Unit,
}

/// Why an amount is no `Money`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoneyError {
    /// Not a whole number of the unit's minor units, e.g. EUR 0.001 (ADR-0019, ADR-0033,
    /// decision 11). Trailing zeros do not count: EUR 2450.000 is whole cents.
    NotWholeMinorUnits,
    /// 10^18 or more in magnitude.
    OutOfRange,
}

impl Money {
    /// `amount` of `unit`, if it is in whole minor units and below 10^18 in magnitude.
    pub fn new(amount: Decimal, unit: Unit) -> Result<Self, MoneyError> {
        if amount.abs() >= Decimal::from(1_000_000_000_000_000_000_i64) {
            return Err(MoneyError::OutOfRange);
        }
        let decimals = unit.minor_unit_decimals();
        if amount.normalize().scale() > decimals {
            return Err(MoneyError::NotWholeMinorUnits);
        }
        let mut amount = amount;
        amount.rescale(decimals);
        // `-0.00` is `0.00`.
        if amount.is_zero() {
            amount.set_sign_positive(true);
        }
        Ok(Self { amount, unit })
    }

    /// `amount` in EUR.
    pub fn eur(amount: Decimal) -> Result<Self, MoneyError> {
        Self::new(amount, Unit::Eur)
    }

    /// Nothing of `unit`.
    pub fn zero(unit: Unit) -> Self {
        let mut amount = Decimal::ZERO;
        amount.rescale(unit.minor_unit_decimals());
        Self { amount, unit }
    }

    /// The amount, with the unit's minor-unit decimals: `2450.00`.
    pub fn amount(&self) -> Decimal {
        self.amount
    }

    pub fn unit(&self) -> Unit {
        self.unit
    }

    /// The exact total of the amounts of `unit` among `amounts`; amounts of other units
    /// are left out, never converted (`docs/conventions.md`). A total is a figure, not a
    /// recorded amount, so the bound of 10^18 does not apply to it. It saturates at the
    /// limit of `Decimal`, about 7.9 × 10^28, which no household reaches.
    pub fn total<'a>(unit: Unit, amounts: impl IntoIterator<Item = &'a Money>) -> Self {
        let mut total = Self::zero(unit);
        for money in amounts.into_iter().filter(|money| money.unit == unit) {
            total.amount = total.amount.saturating_add(money.amount);
        }
        if total.amount.is_zero() {
            total.amount.set_sign_positive(true);
        }
        total
    }

    /// The same amount with the opposite sign. Zero stays zero.
    pub fn negated(&self) -> Self {
        if self.amount.is_zero() {
            return *self;
        }
        Self {
            amount: -self.amount,
            unit: self.unit,
        }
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

    // S-004: Record an opening balance. Money is decimal + unit (docs/conventions.md),
    // EUR in whole cents (ADR-0019, ADR-0033 decision 11), magnitude below 10^18 (the
    // NUMERIC(28, 10) it is stored as).

    use rust_decimal::Decimal;

    fn decimal(text: &str) -> Decimal {
        text.parse().unwrap()
    }

    fn eur(text: &str) -> Result<Money, MoneyError> {
        Money::eur(decimal(text))
    }

    /// EUR is counted in cents (glossary: Unit, Minor unit; ADR-0019).
    #[test]
    fn eur_is_counted_in_cents() {
        assert_eq!(Unit::Eur.code(), "EUR");
        assert_eq!(Unit::Eur.minor_unit_decimals(), 2);
    }

    /// S-004: "an opening balance of EUR 2,450.00". Money keeps its amount and unit, and
    /// `Money::eur` is `Money::new` in EUR.
    #[test]
    fn money_keeps_its_amount_and_unit() {
        let money = eur("2450.00").unwrap();
        assert_eq!(money.amount(), decimal("2450.00"));
        assert_eq!(money.unit(), Unit::Eur);
        assert_eq!(Money::new(decimal("2450.00"), Unit::Eur), Ok(money));
    }

    /// Equality compares value and unit, not how the amount was written: EUR 2450 is
    /// EUR 2450.00, and its amount is stated in the unit's minor-unit scale.
    #[test]
    fn money_is_equal_by_value_and_its_amount_has_two_decimals() {
        assert_eq!(eur("2450").unwrap(), eur("2450.00").unwrap());
        assert_eq!(eur("2450").unwrap().amount().to_string(), "2450.00");
        assert_eq!(eur("-120.5").unwrap().amount().to_string(), "-120.50");
        assert_eq!(eur("0").unwrap().amount().to_string(), "0.00");
    }

    /// Whole minor units are a matter of value, not of how many decimals are written
    /// (ADR-0019): EUR 2450.000 is EUR 2450.00.
    #[test]
    fn trailing_zeros_beyond_the_cents_are_whole_cents() {
        assert_eq!(eur("2450.000").unwrap(), eur("2450.00").unwrap());
        assert_eq!(eur("-0.1000").unwrap().amount().to_string(), "-0.10");
    }

    /// ADR-0019, ADR-0033 decision 11: an amount in EUR is in whole cents; EUR 0.001 is
    /// rejected.
    #[test]
    fn an_amount_not_in_whole_cents_is_rejected() {
        for text in ["0.001", "2450.005", "-0.001", "-120.505"] {
            assert_eq!(eur(text), Err(MoneyError::NotWholeMinorUnits), "{text}");
        }
    }

    /// S-017: the yen has no smaller unit, and the Kuwaiti dinar has a thousand.
    #[test]
    fn money_is_in_whole_minor_units_of_its_currency() {
        let money = |text: &str, unit| Money::new(decimal(text), unit);
        assert_eq!(
            money("1200", Unit::Jpy).unwrap().amount().to_string(),
            "1200"
        );
        assert_eq!(money("1200.00", Unit::Jpy), money("1200", Unit::Jpy));
        assert_eq!(
            money("1200.50", Unit::Jpy),
            Err(MoneyError::NotWholeMinorUnits)
        );
        assert_eq!(
            money("1.25", Unit::Kwd).unwrap().amount().to_string(),
            "1.250"
        );
        assert_eq!(
            money("1.2505", Unit::Kwd),
            Err(MoneyError::NotWholeMinorUnits)
        );
        assert_ne!(money("5", Unit::Usd), money("5", Unit::Eur));
        assert_eq!(Money::zero(Unit::Jpy).amount().to_string(), "0");
    }

    /// S-004: "Given a new account opened on 2026-10-15 ... an opening balance of EUR 0.00"
    /// (ADR-0015). Zero is an amount, the same as `Money::zero`.
    #[test]
    fn zero_is_an_amount() {
        assert_eq!(eur("0.00").unwrap(), Money::zero(Unit::Eur));
        assert_eq!(Money::zero(Unit::Eur).amount(), Decimal::ZERO);
        assert_eq!(Money::zero(Unit::Eur).unit(), Unit::Eur);
    }

    /// ADR-0030: a balance may be negative (an overdrawn account, a loan).
    #[test]
    fn a_negative_amount_is_allowed() {
        let money = eur("-120.50").unwrap();
        assert_eq!(money.amount(), decimal("-120.50"));
    }

    /// An amount whose absolute value is 10^18 or more is out of range, of either sign;
    /// the largest one in whole cents below it is not.
    #[test]
    fn an_amount_of_ten_to_the_eighteen_or_more_is_out_of_range() {
        for text in [
            "1000000000000000000",
            "-1000000000000000000",
            "1000000000000000000.00",
            "12345678901234567890",
        ] {
            assert_eq!(eur(text), Err(MoneyError::OutOfRange), "{text}");
        }
        assert_eq!(Money::eur(Decimal::MAX), Err(MoneyError::OutOfRange));
        assert_eq!(Money::eur(Decimal::MIN), Err(MoneyError::OutOfRange));
        for text in ["999999999999999999.99", "-999999999999999999.99"] {
            assert_eq!(eur(text).unwrap().amount(), decimal(text), "{text}");
        }
    }

    /// S-004: "EUR +2,450.00 on the account and EUR -2,450.00 on the opening party's
    /// implicit account". Negating keeps the unit; zero negated is zero.
    #[test]
    fn negating_money_flips_its_sign_and_keeps_its_unit() {
        assert_eq!(eur("2450.00").unwrap().negated(), eur("-2450.00").unwrap());
        assert_eq!(eur("-120.50").unwrap().negated(), eur("120.50").unwrap());
        assert_eq!(Money::zero(Unit::Eur).negated(), Money::zero(Unit::Eur));
        assert_eq!(eur("2450.00").unwrap().negated().unit(), Unit::Eur);
    }

    /// The IDs of the facts S-004 records are UUIDs (ADR-0049, decision 1), written and
    /// read back as text like the others.
    macro_rules! id_round_trips {
        ($name:ident, $id:ty) => {
            #[test]
            fn $name() {
                let uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0004);
                let id = <$id>::from_uuid(uuid);
                assert_eq!(id.as_uuid(), uuid);
                assert_eq!(id.to_string(), uuid.to_string());
                assert_eq!(id.to_string().parse::<$id>(), Ok(id));
                assert_eq!("not an id".parse::<$id>(), Err(InvalidId));
                assert_eq!("".parse::<$id>(), Err(InvalidId));
            }
        };
    }

    id_round_trips!(an_opening_balance_id_round_trips_as_text, OpeningBalanceId);
    id_round_trips!(a_transaction_id_round_trips_as_text, TransactionId);
    id_round_trips!(a_checkpoint_id_round_trips_as_text, CheckpointId);
    id_round_trips!(a_flow_id_round_trips_as_text, FlowId);
}
