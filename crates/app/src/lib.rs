//! Application layer: commands that span contexts as one unit of work, today and the
//! acting member (ADR-0032). With `server`, the only crate that may read the clock
//! (ADR-0034).

// Computes today from the clock, so it may read it (ADR-0030, ADR-0034, decision 6).
#![allow(clippy::disallowed_methods)]

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use jiff::Timestamp;
use jiff::civil::Date;
use sqlx::{PgConnection, PgPool};

use iasion_access::{normalize_email, pg as access};
use iasion_household::pg as household;
use iasion_ledger::{
    AmountError, AttributedFlow, Attribution, FlowAccount, FlowDateError, NewFlow, OwnersError,
    pg as ledger,
};
use iasion_shared_kernel::{LoginIdentityId, MoneyError, Name};
use rust_decimal::Decimal;
use uuid::Uuid;

pub use iasion_access::LoginIdentity;
pub use iasion_household::{CounterpartyKind, Household, Party, PartyKind};
pub use iasion_ledger::{
    Account, Checkpoint, Direction, Flow, MemberFigures, OpeningBalance, Owner, OwnershipShare,
    Position, ShareSum, Transaction, ValidTime,
};
pub use iasion_shared_kernel::{
    AccountId, CheckpointId, FlowId, HouseholdId, MemberId, Money, OpeningBalanceId, PartyId,
    TimeZone, TransactionId, Unit, Version,
};

/// A boxed future that can be sent between threads, for ports used behind `dyn`.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The state of the installation, for the walking skeleton's round trip from the API
/// to the database. `server` implements it on the database.
pub trait SystemStatus: Send + Sync {
    /// The version of the latest applied migration, or `None` if none is applied.
    fn schema_version(&self) -> BoxFuture<'_, Result<Option<i64>, StatusError>>;
}

/// The status could not be read. Carries no detail that could hold a secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusError;

/// Where the current instant comes from. `server` uses [`SystemClock`]; tests set it.
pub trait Clock: Send + Sync {
    fn now(&self) -> Timestamp;
}

/// The system's clock.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }
}

/// Settings of the application layer, read from the environment by `server`.
#[derive(Debug, Clone)]
pub struct Settings {
    /// The email allowed to run first setup while no household exists
    /// (`IASION_SETUP_EMAIL`, ADR-0024). Compared trimmed and lowercased (ADR-0037,
    /// decision 8). Not read once a household exists (ADR-0026).
    pub setup_email: String,
}

/// First setup: the first member and the household's time zone (S-001, ADR-0030).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstSetup {
    /// As entered; stored trimmed (ADR-0029).
    pub member_name: String,
    /// An IANA time zone name (ADR-0049, decision 4).
    pub time_zone: String,
    /// The ISO 4217 code of the reporting currency (S-017).
    pub currency: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FirstSetupError {
    /// The request is not from the email named for first setup (ADR-0024).
    NotTheSetupEmail,
    /// An instance holds one household (ADR-0024).
    HouseholdExists,
    /// Not one of the IANA time zones (ADR-0049, decision 4).
    UnknownTimeZone,
    /// Not one of the national currencies of ISO 4217 (S-017).
    UnknownCurrency,
    /// The name is empty after trimming (ADR-0029, ADR-0048).
    EmptyName,
    Unavailable,
}

/// Changing the reporting currency (S-017), while no amount counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeCurrency {
    /// The number of the household's version this one replaces (ADR-0031).
    pub version: u32,
    /// An ISO 4217 code.
    pub currency: String,
}

/// Why a change of the currency is rejected, in the order of the checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeCurrencyError {
    /// Not one of the national currencies of ISO 4217.
    UnknownCurrency,
    /// The version named is not the current one, which is `current`.
    VersionNotCurrent {
        current: Box<Household>,
    },
    /// A transaction that is not void has an amount in the current currency.
    AmountsRecorded,
    Unavailable,
}

/// Adding a member (S-001).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddMember {
    /// As entered; stored trimmed (ADR-0029).
    pub name: String,
    /// Proceed although a party with the same name exists (ADR-0048).
    pub despite_same_name: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddMemberError {
    /// The name is empty after trimming (ADR-0029, ADR-0048).
    EmptyName,
    /// Current parties with the same name; a warning, overridden with
    /// `despite_same_name` (ADR-0048).
    SameName {
        parties: Vec<PartyId>,
    },
    Unavailable,
}

/// Registering a counterparty (S-002).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterCounterparty {
    /// As entered; stored trimmed (ADR-0029).
    pub name: String,
    pub kind: CounterpartyKind,
    /// Proceed although a party with the same name exists (ADR-0029, ADR-0048).
    pub despite_same_name: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterCounterpartyError {
    /// The name is empty after trimming (ADR-0029, ADR-0048).
    EmptyName,
    /// Current parties with the same name, members included; a warning, overridden
    /// with `despite_same_name` (ADR-0029, ADR-0048).
    SameName {
        parties: Vec<PartyId>,
    },
    Unavailable,
}

/// A registered counterparty: a party outside the boundary that is not a system party
/// (S-002).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counterparty {
    pub id: PartyId,
    pub name: String,
    pub kind: CounterpartyKind,
}

/// Registering an account (S-003).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterAccount {
    /// As entered; stored trimmed (ADR-0029, ADR-0055).
    pub name: String,
    /// Each with an exact share; the shares sum to exactly 1 (ADR-0019).
    pub owners: Vec<Owner>,
    /// A party of kind institution, or none, as for cash (ADR-0027).
    pub institution: Option<PartyId>,
    /// Proceed although a registered account with the same name exists (ADR-0055).
    pub despite_same_name: bool,
    /// When to start tracking it: its opening balance, recorded with it as one command
    /// (S-004, ADR-0015), or `None` to record it later.
    pub starting_point: Option<StartingPoint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterAccountError {
    /// The name is empty after trimming (ADR-0055).
    EmptyName,
    /// Current registered accounts with the same name; a warning, overridden with
    /// `despite_same_name` (ADR-0029, ADR-0055).
    SameName {
        accounts: Vec<AccountId>,
    },
    /// The shares do not sum to exactly 1; `sum` is their actual sum (ADR-0019).
    SharesDoNotSumToOne {
        sum: ShareSum,
    },
    /// A share or the sum of the shares is too precise to store or state.
    SharesTooPrecise,
    /// The institution is not a party of kind institution (ADR-0027).
    NotAnInstitution {
        party: PartyId,
    },
    /// An owner that is not a member, the first in the order given; an unknown party
    /// before it is `UnknownParty` instead. A registered account is owned by members
    /// only, so no system party owns one either (ADR-0055, ADR-0056).
    OwnerNotAMember {
        party: PartyId,
    },
    /// An owner or the institution is no current party of the household.
    UnknownParty {
        party: PartyId,
    },
    /// A party is an owner more than once.
    DuplicateOwner {
        party: PartyId,
    },
    /// The starting point's opening balance would be dated after `today`, as when
    /// recording it later (S-004, ADR-0030).
    AfterToday {
        today: Date,
    },
    /// The starting point's balance is in another currency than the household's,
    /// `currency` (S-017).
    NotTheHouseholdCurrency {
        currency: Unit,
    },
    /// The starting point's balance is not in whole cents (ADR-0019).
    NotWholeMinorUnits,
    /// The starting point's balance is 10^18 or more in magnitude.
    AmountOutOfRange,
    Unavailable,
}

/// Recording an opening balance (S-004).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordOpeningBalance {
    pub account: AccountId,
    pub starting_point: StartingPoint,
}

/// "From a day" (ADR-0069): tracked from `first_day`, with `balance` at its start, 0.00
/// for a new account. The Ledger sees an opening balance at the end of the day before
/// (ADR-0014). The first day is today at the latest, whatever the balance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartingPoint {
    pub first_day: Date,
    pub balance: Decimal,
    /// What `balance` is in: the household's currency (S-017).
    pub unit: Unit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordOpeningBalanceError {
    /// No current account has this ID.
    UnknownAccount,
    /// An implicit account never takes an opening balance (ADR-0056, decision 3).
    ImplicitAccount,
    /// The account has a non-void opening balance already (ADR-0015, decision 4).
    OpeningBalanceExists { opening_balance: OpeningBalanceId },
    /// The opening balance would be dated after `today` (ADR-0030, decision 2).
    AfterToday { today: Date },
    /// The balance is in another currency than the household's, `currency` (S-017).
    NotTheHouseholdCurrency { currency: Unit },
    /// The balance is not in whole cents (ADR-0019, ADR-0033, decision 11).
    NotWholeMinorUnits,
    /// The balance is 10^18 or more in magnitude (`docs/conventions.md`).
    AmountOutOfRange,
    /// Also before first setup: there is no account yet.
    Unavailable,
}

/// Recording a transaction (S-005 to S-007): a date or an interval, the flows, and an
/// optional note (ADR-0013, decision 2; ADR-0072).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordTransaction {
    /// A date or an interval (ADR-0065), shared by every flow.
    pub valid_time: ValidTime,
    /// At least one, in the order they are stored and answered.
    pub flows: Vec<EnteredFlow>,
    /// Stored trimmed; one that is empty after trimming is no note (ADR-0061, decision 7).
    pub note: Option<String>,
}

/// A flow as entered: an amount from one account or counterparty to another (ADR-0013). It
/// has no sign and is more than zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnteredFlow {
    pub from: Endpoint,
    pub to: Endpoint,
    pub amount: Decimal,
    /// What `amount` is in: the household's currency (S-017).
    pub unit: Unit,
}

/// One side of a flow as entered: a registered account, or a counterparty standing for its
/// implicit account (ADR-0072, decision 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endpoint {
    Account(AccountId),
    Counterparty(PartyId),
}

/// Which side of a flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    From,
    To,
}

/// Where in the command something is named: a side of the flow at `flow`, counted
/// from 0 (ADR-0072, decision 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub flow: usize,
    pub end: End,
}

/// Why a recording is rejected (ADR-0061, decision 6; ADR-0072), in the order of the
/// checks: the shape of the command (every flow's amount, then flow by flow a registered
/// account on one side and two sides that differ), then what each flow names, `from`
/// before `to`, flow by flow, then the dates, account by account in the order first named
/// (`crates/ledger/SPEC.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordTransactionError {
    /// No flow at all. The API never passes an empty list on.
    NoFlows,
    /// The amount of the flow at `flow` is in another currency than the household's,
    /// `currency` (S-017).
    NotTheHouseholdCurrency { flow: usize, currency: Unit },
    /// The amount of the flow at `flow` is not in whole cents (ADR-0019, ADR-0033,
    /// decision 11).
    NotWholeMinorUnits { flow: usize },
    /// The amount is 10^18 or more in magnitude (`docs/conventions.md`).
    AmountOutOfRange { flow: usize },
    /// The amount is zero (ADR-0030).
    ZeroAmount { flow: usize },
    /// The amount is negative: the direction comes from `from` and `to` (ADR-0013). The API
    /// never passes one on.
    NegativeAmount { flow: usize },
    /// The flow at `flow` names a registered account on neither side (ADR-0013, decision 6).
    NoHouseholdAccount { flow: usize },
    /// The flow at `flow` names the same account on both sides (ADR-0013, decision 1).
    SameAccount { flow: usize },
    /// No current account has this ID.
    UnknownAccount { at: Place, account: AccountId },
    /// The account is an implicit account: flows are recorded on a registered one, and a
    /// counterparty's implicit account is found from the counterparty (ADR-0061).
    ImplicitAccount { at: Place, account: AccountId },
    /// No current party has this ID.
    UnknownParty { at: Place, party: PartyId },
    /// The party is a member or a system party (ADR-0013; glossary, System party).
    NotACounterparty { at: Place, party: PartyId },
    /// The account has no opening balance (ADR-0015), named where it is first named.
    NotTracked { at: Place, account: AccountId },
    /// The date is on or before the account's opening balance (ADR-0014).
    BeforeOpeningBalance {
        at: Place,
        account: AccountId,
        opening_balance: Date,
    },
    /// The date, or an interval's last day, is after `today` in the household's time zone
    /// (ADR-0030; ADR-0065, decision 6).
    AfterToday { today: Date },
    /// The interval's last day is before its first (ADR-0065, decision 6). Checked first
    /// among the dates.
    EndsBeforeItStarts,
    /// Also before first setup: there is no account yet.
    Unavailable,
}

/// A recorded transaction with the accounts of its flows named, as the API answers it
/// and the status line names it (ADR-0059, ADR-0061, decision 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedTransaction {
    pub id: TransactionId,
    pub valid_time: ValidTime,
    pub note: Option<String>,
    /// In the order of the transaction's flows.
    pub flows: Vec<RecordedFlow>,
    pub version: Version,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedFlow {
    pub id: FlowId,
    pub from: TransactionAccount,
    pub to: TransactionAccount,
    /// Without a sign (ADR-0013).
    pub amount: Money,
}

/// Correcting a transaction (S-008): the whole of it restated (ADR-0010), naming the
/// version it replaces (ADR-0031).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectTransaction {
    pub transaction: TransactionId,
    /// The number of the version this one replaces.
    pub version: u32,
    pub valid_time: ValidTime,
    /// At least one, in the order they are stored and answered.
    pub flows: Vec<CorrectedFlow>,
    /// As when recording (ADR-0061, decision 7).
    pub note: Option<String>,
}

/// A flow of a correction, with the flow of the replaced version it continues, whose ID it
/// keeps, or `None` for a new one (ADR-0016; ADR-0075, decision 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CorrectedFlow {
    pub flow: EnteredFlow,
    pub continues: Option<FlowId>,
}

/// Why a correction is rejected, in the order of the checks (ADR-0075, decision 17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorrectTransactionError {
    /// No transaction has this ID, or it is an opening balance's (ADR-0015, decision 3).
    UnknownTransaction,
    /// The transaction is void; no version follows (ADR-0010). `voided` says who voided it,
    /// when.
    AlreadyVoid {
        voided: Version,
    },
    /// The version named is not the current one, which is `current` (ADR-0031;
    /// ADR-0075, decision 9).
    VersionNotCurrent {
        current: Box<RecordedTransaction>,
    },
    /// The flow at `flow` continues one the replaced version does not have, or one that is
    /// continued already.
    UnknownFlow {
        flow: usize,
        continues: FlowId,
    },
    /// The new version breaks a rule of recording.
    Rejected(RecordTransactionError),
    Unavailable,
}

/// Voiding a transaction (S-008): a final version (ADR-0010).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoidTransaction {
    pub transaction: TransactionId,
    /// The number of the version the void replaces (ADR-0031).
    pub version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoidTransactionError {
    /// No transaction has this ID, or it is an opening balance's (ADR-0015, decision 3).
    UnknownTransaction,
    AlreadyVoid {
        voided: Version,
    },
    VersionNotCurrent {
        current: Box<RecordedTransaction>,
    },
    Unavailable,
}

/// Correcting an opening balance (S-008; ADR-0015, decision 6; ADR-0069).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectOpeningBalance {
    pub opening_balance: OpeningBalanceId,
    /// The number of the version this one replaces (ADR-0031).
    pub version: u32,
    pub starting_point: StartingPoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorrectOpeningBalanceError {
    UnknownOpeningBalance,
    AlreadyVoid {
        voided: Version,
    },
    /// The version named is not the current one, which `current` shows.
    VersionNotCurrent {
        current: Box<RegisteredAccount>,
    },
    /// These transactions on the account are before the first day given, each with its
    /// date or its interval's first day, earliest first (ADR-0015, decision 5).
    FactsBeforeFirstDay {
        transactions: Vec<(TransactionId, Date)>,
    },
    AfterToday {
        today: Date,
    },
    /// The balance is in another currency than the household's, `currency` (S-017).
    NotTheHouseholdCurrency {
        currency: Unit,
    },
    NotWholeMinorUnits,
    AmountOutOfRange,
    Unavailable,
}

/// Voiding an opening balance (S-008; ADR-0015, decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoidOpeningBalance {
    pub opening_balance: OpeningBalanceId,
    pub version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoidOpeningBalanceError {
    UnknownOpeningBalance,
    AlreadyVoid {
        voided: Version,
    },
    VersionNotCurrent {
        current: Box<RegisteredAccount>,
    },
    /// These transactions on the account need it, earliest first.
    InUse {
        transactions: Vec<(TransactionId, Date)>,
    },
    Unavailable,
}

/// Which transactions to list: the ones `recorded_by` recorded, latest first, at most
/// `limit`, after `after` if given (ADR-0074, decision 8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedTransactions {
    pub recorded_by: MemberId,
    pub after: Option<RecordedCursor>,
    /// From 1; the API takes at most 50.
    pub limit: u32,
}

/// Where a page of recorded transactions ended: when its last one was recorded, and its
/// ID for ties. The API hands it out opaque.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordedCursor {
    /// When its first version was recorded, whatever corrected it since (ADR-0075,
    /// decision 14).
    pub recorded_at: jiff::Timestamp,
    pub transaction: TransactionId,
}

/// A page of recorded transactions, each as recording answers it, with the cursor for
/// the next page; `None` on the last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionPage {
    pub transactions: Vec<RecordedTransaction>,
    pub next: Option<RecordedCursor>,
}

/// The account a flow is on, named: a registered account by its name, an implicit
/// account by its party (ADR-0055: implicit accounts have no name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransactionAccount {
    Registered {
        id: AccountId,
        name: String,
    },
    Implicit {
        id: AccountId,
        party: PartyId,
        /// `None` for a system party (ADR-0048).
        name: Option<String>,
    },
}

/// A registered account with the names of its parties, as lists show it (S-003), and
/// its opening balance, if it has one (S-004).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredAccount {
    pub id: AccountId,
    pub name: String,
    /// In the order of their parties' IDs, so in the order the parties were created.
    pub owners: Vec<AccountOwner>,
    pub institution: Option<AccountInstitution>,
    /// `None`: no starting point, which is unknown, not zero (ADR-0007, ADR-0015).
    pub opening_balance: Option<OpeningBalance>,
    /// Whether the opening balance can be voided: it has one, and no other current flow
    /// or checkpoint (ADR-0015, decision 6; ADR-0075, decision 4).
    pub can_void_opening_balance: bool,
    pub version: Version,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountOwner {
    pub party: PartyId,
    pub name: String,
    pub share: OwnershipShare,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountInstitution {
    pub party: PartyId,
    pub name: String,
}

/// The database could not be read or written. Carries no detail that could hold a
/// secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unavailable;

/// A member, as lists and the session show them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub id: MemberId,
    pub name: String,
    pub kind: PartyKind,
}

/// Who a verified email is (ADR-0024, ADR-0026, ADR-0037, decision 9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Session {
    /// No household exists and this is the setup email: only first setup is served.
    FirstSetupPending,
    /// The email is a login identity of this member.
    Member(SignedIn),
    /// Neither.
    Denied,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedIn {
    pub member: Member,
    pub time_zone: TimeZone,
    /// Today in the household's time zone (ADR-0030).
    pub today: Date,
    /// The reporting currency (S-017).
    pub currency: Unit,
    /// The household's version, which a change of the currency names.
    pub household_version: Version,
}

/// What the API needs of the application layer. [`PgApp`] implements it; the API's
/// tests use a fake (ADR-0036, decision 17).
pub trait Application: Send + Sync {
    /// `email` is the verified one.
    fn session(&self, email: String) -> BoxFuture<'_, Result<Session, Unavailable>>;
    fn first_setup(
        &self,
        email: String,
        setup: FirstSetup,
    ) -> BoxFuture<'_, Result<MemberId, FirstSetupError>>;
    /// Answers with the household as it is then.
    fn change_currency(
        &self,
        acting: MemberId,
        change: ChangeCurrency,
    ) -> BoxFuture<'_, Result<Household, ChangeCurrencyError>>;
    fn add_member(
        &self,
        acting: MemberId,
        member: AddMember,
    ) -> BoxFuture<'_, Result<MemberId, AddMemberError>>;
    fn members(&self) -> BoxFuture<'_, Result<Vec<Member>, Unavailable>>;
    fn register_counterparty(
        &self,
        acting: MemberId,
        counterparty: RegisterCounterparty,
    ) -> BoxFuture<'_, Result<PartyId, RegisterCounterpartyError>>;
    fn counterparties(&self) -> BoxFuture<'_, Result<Vec<Counterparty>, Unavailable>>;
    fn register_account(
        &self,
        acting: MemberId,
        account: RegisterAccount,
    ) -> BoxFuture<'_, Result<AccountId, RegisterAccountError>>;
    fn accounts(&self) -> BoxFuture<'_, Result<Vec<RegisteredAccount>, Unavailable>>;
    fn record_opening_balance(
        &self,
        acting: MemberId,
        command: RecordOpeningBalance,
    ) -> BoxFuture<'_, Result<OpeningBalanceId, RecordOpeningBalanceError>>;
    fn record_transaction(
        &self,
        acting: MemberId,
        command: RecordTransaction,
    ) -> BoxFuture<'_, Result<RecordedTransaction, RecordTransactionError>>;
    fn transactions_recorded_by(
        &self,
        query: RecordedTransactions,
    ) -> BoxFuture<'_, Result<TransactionPage, Unavailable>>;
    fn correct_transaction(
        &self,
        acting: MemberId,
        command: CorrectTransaction,
    ) -> BoxFuture<'_, Result<RecordedTransaction, CorrectTransactionError>>;
    fn void_transaction(
        &self,
        acting: MemberId,
        command: VoidTransaction,
    ) -> BoxFuture<'_, Result<(), VoidTransactionError>>;
    fn correct_opening_balance(
        &self,
        acting: MemberId,
        command: CorrectOpeningBalance,
    ) -> BoxFuture<'_, Result<RegisteredAccount, CorrectOpeningBalanceError>>;
    fn void_opening_balance(
        &self,
        acting: MemberId,
        command: VoidOpeningBalance,
    ) -> BoxFuture<'_, Result<RegisteredAccount, VoidOpeningBalanceError>>;
}

/// The application layer on PostgreSQL. Each command is one transaction across the
/// contexts it touches (ADR-0033, decision 4).
#[derive(Clone)]
pub struct PgApp {
    pool: PgPool,
    settings: Arc<Settings>,
    clock: Arc<dyn Clock>,
}

impl PgApp {
    pub fn new(pool: PgPool, settings: Settings, clock: Arc<dyn Clock>) -> Self {
        Self {
            pool,
            settings: Arc::new(settings),
            clock,
        }
    }

    /// Who `email` is: before first setup only the setup email is let in, afterwards
    /// only login identities (ADR-0024, ADR-0026).
    pub async fn session(&self, email: String) -> Result<Session, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        let Some(household) = household::household(&mut connection)
            .await
            .map_err(unavailable)?
        else {
            return Ok(if self.is_setup_email(&email) {
                Session::FirstSetupPending
            } else {
                Session::Denied
            });
        };
        let Some(member) = access::member_for(&mut connection, &email)
            .await
            .map_err(unavailable)?
        else {
            return Ok(Session::Denied);
        };
        let Some(party) = household::party(&mut connection, member.party())
            .await
            .map_err(unavailable)?
        else {
            return Ok(Session::Denied);
        };
        Ok(Session::Member(SignedIn {
            member: Member {
                id: member,
                name: party.name.unwrap_or_default(),
                kind: party.kind,
            },
            today: self.today_in(&household.time_zone),
            time_zone: household.time_zone,
            currency: household.currency,
            household_version: household.version,
        }))
    }

    /// Creates the household with its first member, its opening party and that
    /// party's implicit account, and maps `email` to the first member (S-001).
    pub async fn first_setup(
        &self,
        email: String,
        setup: FirstSetup,
    ) -> Result<MemberId, FirstSetupError> {
        let mut transaction = self.pool.begin().await.map_err(setup_unavailable)?;
        if household::household_exists(&mut transaction)
            .await
            .map_err(setup_unavailable)?
        {
            return Err(FirstSetupError::HouseholdExists);
        }
        if !self.is_setup_email(&email) {
            return Err(FirstSetupError::NotTheSetupEmail);
        }
        let name = Name::new(&setup.member_name).ok_or(FirstSetupError::EmptyName)?;
        let time_zone =
            TimeZone::from_name(&setup.time_zone).ok_or(FirstSetupError::UnknownTimeZone)?;
        let currency = Unit::from_code(&setup.currency).ok_or(FirstSetupError::UnknownCurrency)?;
        let member = MemberId::from_party(PartyId::from_uuid(Uuid::now_v7()));
        let opening_party = PartyId::from_uuid(Uuid::now_v7());
        let created = household::create_household(
            &mut transaction,
            household::NewHousehold {
                id: HouseholdId::from_uuid(Uuid::now_v7()),
                time_zone,
                currency,
                first_member: member,
                first_member_name: &name,
                opening_party,
            },
        )
        .await;
        match created {
            Ok(()) => {}
            Err(household::CreateError::HouseholdExists) => {
                return Err(FirstSetupError::HouseholdExists);
            }
            Err(household::CreateError::Database(error)) => return Err(setup_unavailable(error)),
        }
        ledger::create_implicit_account(
            &mut transaction,
            AccountId::from_uuid(Uuid::now_v7()),
            opening_party,
            member,
        )
        .await
        .map_err(setup_unavailable)?;
        access::map(
            &mut transaction,
            LoginIdentityId::from_uuid(Uuid::now_v7()),
            &email,
            member,
            member,
        )
        .await
        .map_err(setup_unavailable)?;
        transaction.commit().await.map_err(setup_unavailable)?;
        Ok(member)
    }

    /// Changes the reporting currency (S-017): a new version of the household, while no
    /// amount counts, with the checks in the order of [`ChangeCurrencyError`]. One that
    /// changes nothing stores nothing. Under the household's lock, which every command that
    /// writes an amount shares, so that no amount is written in the currency it leaves.
    pub async fn change_currency(
        &self,
        acting: MemberId,
        change: ChangeCurrency,
    ) -> Result<Household, ChangeCurrencyError> {
        let currency =
            Unit::from_code(&change.currency).ok_or(ChangeCurrencyError::UnknownCurrency)?;
        let mut transaction = self.pool.begin().await.map_err(unavailable)?;
        household::lock_household(&mut transaction)
            .await
            .map_err(unavailable)?;
        let current = household::household(&mut transaction)
            .await
            .map_err(unavailable)?
            .ok_or(ChangeCurrencyError::Unavailable)?;
        if current.version.number != change.version {
            return Err(ChangeCurrencyError::VersionNotCurrent {
                current: Box::new(current),
            });
        }
        if current.currency == currency {
            return Ok(current);
        }
        if ledger::has_amounts(&mut transaction)
            .await
            .map_err(unavailable)?
        {
            return Err(ChangeCurrencyError::AmountsRecorded);
        }
        household::change_currency(&mut transaction, &current, currency, acting)
            .await
            .map_err(unavailable)?;
        let changed = household::household(&mut transaction)
            .await
            .map_err(unavailable)?
            .ok_or(ChangeCurrencyError::Unavailable)?;
        transaction.commit().await.map_err(unavailable)?;
        Ok(changed)
    }

    /// Adds a member, recorded by `acting` (S-001, ADR-0028). A name that a current
    /// party has already is a warning unless `despite_same_name` (ADR-0048).
    pub async fn add_member(
        &self,
        acting: MemberId,
        member: AddMember,
    ) -> Result<MemberId, AddMemberError> {
        let name = Name::new(&member.name).ok_or(AddMemberError::EmptyName)?;
        let mut transaction = self.pool.begin().await.map_err(add_unavailable)?;
        household::lock_household(&mut transaction)
            .await
            .map_err(add_unavailable)?;
        let Some(current) = household::household(&mut transaction)
            .await
            .map_err(add_unavailable)?
        else {
            return Err(AddMemberError::Unavailable);
        };
        if !member.despite_same_name {
            let parties = parties_named(&mut transaction, &name)
                .await
                .map_err(add_unavailable)?;
            if !parties.is_empty() {
                return Err(AddMemberError::SameName { parties });
            }
        }
        let id = MemberId::from_party(PartyId::from_uuid(Uuid::now_v7()));
        household::add_member(&mut transaction, current.id, id, &name, acting)
            .await
            .map_err(add_unavailable)?;
        transaction.commit().await.map_err(add_unavailable)?;
        Ok(id)
    }

    /// The members, in the order they were added.
    pub async fn members(&self) -> Result<Vec<Member>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        let parties = household::current_parties(&mut connection)
            .await
            .map_err(unavailable)?;
        Ok(parties
            .into_iter()
            .filter(|party| party.inside_boundary)
            .map(|party| Member {
                id: MemberId::from_party(party.id),
                name: party.name.unwrap_or_default(),
                kind: party.kind,
            })
            .collect())
    }

    /// Registers a counterparty with its implicit account, recorded by `acting` (S-002,
    /// ADR-0013, ADR-0028). A name that a current party has already, a member's
    /// included, is a warning unless `despite_same_name` (ADR-0029, ADR-0048).
    pub async fn register_counterparty(
        &self,
        acting: MemberId,
        counterparty: RegisterCounterparty,
    ) -> Result<PartyId, RegisterCounterpartyError> {
        let name = Name::new(&counterparty.name).ok_or(RegisterCounterpartyError::EmptyName)?;
        let mut transaction = self.pool.begin().await.map_err(register_unavailable)?;
        household::lock_household(&mut transaction)
            .await
            .map_err(register_unavailable)?;
        let Some(current) = household::household(&mut transaction)
            .await
            .map_err(register_unavailable)?
        else {
            return Err(RegisterCounterpartyError::Unavailable);
        };
        if !counterparty.despite_same_name {
            let parties = parties_named(&mut transaction, &name)
                .await
                .map_err(register_unavailable)?;
            if !parties.is_empty() {
                return Err(RegisterCounterpartyError::SameName { parties });
            }
        }
        let id = PartyId::from_uuid(Uuid::now_v7());
        household::register_counterparty(
            &mut transaction,
            current.id,
            id,
            &name,
            counterparty.kind,
            acting,
        )
        .await
        .map_err(register_unavailable)?;
        ledger::create_implicit_account(
            &mut transaction,
            AccountId::from_uuid(Uuid::now_v7()),
            id,
            acting,
        )
        .await
        .map_err(register_unavailable)?;
        transaction.commit().await.map_err(register_unavailable)?;
        Ok(id)
    }

    /// The registered counterparties, in the order they were registered. System
    /// parties are not among them (S-002, ADR-0048).
    pub async fn counterparties(&self) -> Result<Vec<Counterparty>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        let parties = household::current_parties(&mut connection)
            .await
            .map_err(unavailable)?;
        Ok(parties
            .into_iter()
            .filter(|party| !party.inside_boundary)
            .filter_map(|party| {
                Some(Counterparty {
                    id: party.id,
                    kind: CounterpartyKind::from_party_kind(party.kind)?,
                    name: party.name?,
                })
            })
            .collect())
    }

    /// Registers an account, recorded by `acting` (S-003, ADR-0028). Its owners are each
    /// named once with shares summing to exactly 1 (ADR-0019), and all members
    /// (ADR-0023, ADR-0056), which leaves out system parties (ADR-0055). Its institution
    /// is of kind institution (ADR-0027). A name that a current registered account has
    /// already is a warning unless `despite_same_name` (ADR-0029, ADR-0055). With a
    /// starting point, its opening balance is recorded in the same command, under the
    /// rules of recording it later (S-004): both or neither. Errors come before the
    /// warning, so confirming the warning never ends in an error that could have been
    /// fixed first.
    pub async fn register_account(
        &self,
        acting: MemberId,
        account: RegisterAccount,
    ) -> Result<AccountId, RegisterAccountError> {
        let name = Name::new(&account.name).ok_or(RegisterAccountError::EmptyName)?;
        iasion_ledger::check_owners(&account.owners).map_err(|error| match error {
            OwnersError::DuplicateOwner { party } => RegisterAccountError::DuplicateOwner { party },
            OwnersError::SharesTooPrecise => RegisterAccountError::SharesTooPrecise,
            OwnersError::SharesDoNotSumToOne { sum } => {
                RegisterAccountError::SharesDoNotSumToOne { sum }
            }
        })?;
        let mut transaction = self.pool.begin().await.map_err(account_unavailable)?;
        household::lock_household(&mut transaction)
            .await
            .map_err(account_unavailable)?;
        let Some(household) = household::household(&mut transaction)
            .await
            .map_err(account_unavailable)?
        else {
            return Err(RegisterAccountError::Unavailable);
        };
        let opening = account
            .starting_point
            .map(|starting_point| opening_of(starting_point, household.currency))
            .transpose()
            .map_err(|error| match error {
                Unfit::OtherCurrency { currency } => {
                    RegisterAccountError::NotTheHouseholdCurrency { currency }
                }
                Unfit::NotWholeMinorUnits => RegisterAccountError::NotWholeMinorUnits,
                Unfit::OutOfRange => RegisterAccountError::AmountOutOfRange,
            })?;
        let parties = household::current_parties(&mut transaction)
            .await
            .map_err(account_unavailable)?;
        let find = |id: PartyId| {
            parties
                .iter()
                .find(|party| party.id == id)
                .ok_or(RegisterAccountError::UnknownParty { party: id })
        };
        for owner in &account.owners {
            if !find(owner.party)?.inside_boundary {
                return Err(RegisterAccountError::OwnerNotAMember { party: owner.party });
            }
        }
        if let Some(institution) = account.institution
            && find(institution)?.kind != PartyKind::Institution
        {
            return Err(RegisterAccountError::NotAnInstitution { party: institution });
        }
        let opening = match opening {
            None => None,
            Some(opening) => {
                let today = self.today_in(&household.time_zone);
                match opening.date_by(today) {
                    Some(date) => Some((date, opening.balance)),
                    None => return Err(RegisterAccountError::AfterToday { today }),
                }
            }
        };
        if !account.despite_same_name {
            let accounts: Vec<AccountId> = ledger::registered_accounts(&mut transaction)
                .await
                .map_err(account_unavailable)?
                .into_iter()
                .filter(|existing| {
                    existing
                        .name
                        .as_deref()
                        .is_some_and(|other| name.is_same_as(other))
                })
                .map(|existing| existing.id)
                .collect();
            if !accounts.is_empty() {
                return Err(RegisterAccountError::SameName { accounts });
            }
        }
        let id = AccountId::from_uuid(Uuid::now_v7());
        ledger::register_account(
            &mut transaction,
            ledger::NewAccount {
                id,
                name: &name,
                owners: &account.owners,
                institution: account.institution,
                recorded_by: acting,
            },
        )
        .await
        .map_err(account_unavailable)?;
        if let Some((date, balance)) = opening {
            write_opening_balance(
                &mut transaction,
                acting,
                household.opening_party,
                id,
                date,
                balance,
            )
            .await
            .map_err(account_unavailable)?
            .ok_or(RegisterAccountError::Unavailable)?;
        }
        transaction.commit().await.map_err(account_unavailable)?;
        Ok(id)
    }

    /// The registered accounts, in the order they were registered, with the names of
    /// their owners and institution. Implicit accounts are not among them (ADR-0013).
    pub async fn accounts(&self) -> Result<Vec<RegisteredAccount>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        registered_accounts(&mut connection)
            .await
            .map_err(unavailable)
    }

    /// Records an account's opening balance, recorded by `acting` (S-004, ADR-0028): a
    /// checkpoint and a transaction against the opening party, written together as one
    /// fact (ADR-0011, ADR-0015). Only a registered account takes one, and at most one
    /// non-void (ADR-0015, ADR-0056); it is not dated after today in the household's
    /// time zone (ADR-0030). Checked under the account's lock (ADR-0051), in this order:
    /// the balance, the account, the date, an opening balance it has already.
    pub async fn record_opening_balance(
        &self,
        acting: MemberId,
        command: RecordOpeningBalance,
    ) -> Result<OpeningBalanceId, RecordOpeningBalanceError> {
        let mut transaction = self.pool.begin().await.map_err(opening_unavailable)?;
        household::hold_currency(&mut transaction)
            .await
            .map_err(opening_unavailable)?;
        let Some(household) = household::household(&mut transaction)
            .await
            .map_err(opening_unavailable)?
        else {
            return Err(RecordOpeningBalanceError::Unavailable);
        };
        let opening =
            opening_of(command.starting_point, household.currency).map_err(
                |error| match error {
                    Unfit::OtherCurrency { currency } => {
                        RecordOpeningBalanceError::NotTheHouseholdCurrency { currency }
                    }
                    Unfit::NotWholeMinorUnits => RecordOpeningBalanceError::NotWholeMinorUnits,
                    Unfit::OutOfRange => RecordOpeningBalanceError::AmountOutOfRange,
                },
            )?;
        ledger::lock_account(&mut transaction, command.account)
            .await
            .map_err(opening_unavailable)?;
        match ledger::account_kind(&mut transaction, command.account)
            .await
            .map_err(opening_unavailable)?
        {
            None => return Err(RecordOpeningBalanceError::UnknownAccount),
            Some(ledger::AccountKind::Implicit { .. }) => {
                return Err(RecordOpeningBalanceError::ImplicitAccount);
            }
            Some(ledger::AccountKind::Registered) => {}
        }
        let today = self.today_in(&household.time_zone);
        let Some(date) = opening.date_by(today) else {
            return Err(RecordOpeningBalanceError::AfterToday { today });
        };
        if let Some(existing) = ledger::opening_balance(&mut transaction, command.account)
            .await
            .map_err(opening_unavailable)?
        {
            return Err(RecordOpeningBalanceError::OpeningBalanceExists {
                opening_balance: existing.id,
            });
        }
        let id = write_opening_balance(
            &mut transaction,
            acting,
            household.opening_party,
            command.account,
            date,
            opening.balance,
        )
        .await
        .map_err(opening_unavailable)?
        .ok_or(RecordOpeningBalanceError::Unavailable)?;
        transaction.commit().await.map_err(opening_unavailable)?;
        Ok(id)
    }

    /// Records money in, money out or a transfer (S-005 to S-007) under the lock of its
    /// accounts (ADR-0051), with the checks in the order of [`RecordTransactionError`].
    /// The transaction and its flows are first versions with one recorded time and the
    /// acting member (ADR-0028, ADR-0033, decision 10).
    pub async fn record_transaction(
        &self,
        acting: MemberId,
        command: RecordTransaction,
    ) -> Result<RecordedTransaction, RecordTransactionError> {
        let mut transaction = self.pool.begin().await.map_err(transaction_unavailable)?;
        household::hold_currency(&mut transaction)
            .await
            .map_err(transaction_unavailable)?;
        let Some(household) = household::household(&mut transaction)
            .await
            .map_err(transaction_unavailable)?
        else {
            return Err(RecordTransactionError::Unavailable);
        };
        let today = self.today_in(&household.time_zone);
        let (valid_time, flows) = checked_flows(
            &mut transaction,
            command.valid_time,
            &command.flows,
            &[],
            &household,
            today,
        )
        .await?;
        let note = stored_note(command.note.as_deref());
        let id = TransactionId::from_uuid(Uuid::now_v7());
        let flows: Vec<Flow> = flows
            .into_iter()
            .map(|flow| flow.with_id(new_flow_id()))
            .collect();
        ledger::record_transaction(
            &mut transaction,
            ledger::NewTransaction {
                id,
                valid_time,
                note,
                flows: &flows,
                recorded_by: acting,
            },
        )
        .await
        .map_err(transaction_unavailable)?;
        let Some(stored) = ledger::transaction(&mut transaction, id)
            .await
            .map_err(transaction_unavailable)?
        else {
            return Err(RecordTransactionError::Unavailable);
        };
        let recorded = named_transaction(&mut transaction, stored)
            .await
            .map_err(|Unavailable| RecordTransactionError::Unavailable)?;
        transaction
            .commit()
            .await
            .map_err(transaction_unavailable)?;
        Ok(recorded)
    }

    /// The transactions `query.recorded_by` recorded, latest first, as recording answers
    /// them, a page at a time (ADR-0074, decision 8). Opening balances are not among
    /// them. A member who recorded nothing, or an ID that is no member, has none.
    pub async fn transactions_recorded_by(
        &self,
        query: RecordedTransactions,
    ) -> Result<TransactionPage, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        let limit = query.limit.max(1);
        // One more than asked tells whether there is a next page.
        let mut stored = ledger::transactions_recorded_by(
            &mut connection,
            query.recorded_by,
            query.after.map(|cursor| ledger::RecordedPlace {
                recorded_at: cursor.recorded_at,
                transaction: cursor.transaction,
            }),
            i64::from(limit) + 1,
        )
        .await
        .map_err(unavailable)?;
        let more = stored.len() > limit as usize;
        stored.truncate(limit as usize);
        let next = more
            .then(|| stored.last())
            .flatten()
            .map(|(recorded_at, last)| RecordedCursor {
                recorded_at: *recorded_at,
                transaction: last.id,
            });
        let mut transactions = Vec::with_capacity(stored.len());
        for (_, found) in stored {
            transactions.push(named_transaction(&mut connection, found).await?);
        }
        Ok(TransactionPage { transactions, next })
    }

    /// Corrects a transaction (S-008): a new version of the whole of it (ADR-0010), with
    /// the checks in the order of [`CorrectTransactionError`]. A flow that continues
    /// one keeps its ID; every other one is new (ADR-0016; ADR-0075, decisions 11 and 12). One that changes nothing stores nothing and answers with the current
    /// version (decision 8). Under the lock of the transaction, then those of the accounts
    /// of both versions (decision 18).
    pub async fn correct_transaction(
        &self,
        acting: MemberId,
        command: CorrectTransaction,
    ) -> Result<RecordedTransaction, CorrectTransactionError> {
        let mut transaction = self.pool.begin().await.map_err(unavailable)?;
        household::hold_currency(&mut transaction)
            .await
            .map_err(unavailable)?;
        let Some(household) = household::household(&mut transaction)
            .await
            .map_err(unavailable)?
        else {
            return Err(CorrectTransactionError::Unavailable);
        };
        let replaced =
            replaced_transaction(&mut transaction, command.transaction, command.version).await?;
        let replaced_flows: Vec<FlowId> = replaced.flows.iter().map(|flow| flow.id).collect();
        let continues: Vec<Option<FlowId>> =
            command.flows.iter().map(|flow| flow.continues).collect();
        if let Some((flow, continues)) = iasion_ledger::not_continued(&replaced_flows, &continues) {
            return Err(CorrectTransactionError::UnknownFlow { flow, continues });
        }
        let accounts = registered_accounts_of(&mut transaction, &replaced).await?;
        let entered: Vec<EnteredFlow> = command.flows.iter().map(|flow| flow.flow).collect();
        let today = self.today_in(&household.time_zone);
        let (valid_time, flows) = checked_flows(
            &mut transaction,
            command.valid_time,
            &entered,
            &accounts,
            &household,
            today,
        )
        .await
        .map_err(|error| match error {
            RecordTransactionError::Unavailable => CorrectTransactionError::Unavailable,
            rejected => CorrectTransactionError::Rejected(rejected),
        })?;
        let flows: Vec<Flow> = flows
            .into_iter()
            .zip(continues)
            .map(|(flow, id)| flow.with_id(id.unwrap_or_else(new_flow_id)))
            .collect();
        let note = stored_note(command.note.as_deref());
        let unchanged = valid_time == replaced.valid_time
            && note == replaced.note.as_deref()
            && flows == replaced.flows;
        if unchanged {
            return Ok(named_transaction(&mut transaction, replaced).await?);
        }
        ledger::correct_transaction(
            &mut transaction,
            ledger::NewTransaction {
                id: replaced.id,
                valid_time,
                note,
                flows: &flows,
                recorded_by: acting,
            },
            replaced.version.number,
        )
        .await
        .map_err(unavailable)?;
        let stored = ledger::transaction(&mut transaction, replaced.id)
            .await
            .map_err(unavailable)?
            .ok_or(CorrectTransactionError::Unavailable)?;
        let corrected = named_transaction(&mut transaction, stored).await?;
        transaction.commit().await.map_err(unavailable)?;
        Ok(corrected)
    }

    /// Voids a transaction (S-008): a final version (ADR-0010), under the same locks as a
    /// correction (ADR-0075, decision 18).
    pub async fn void_transaction(
        &self,
        acting: MemberId,
        command: VoidTransaction,
    ) -> Result<(), VoidTransactionError> {
        let mut transaction = self.pool.begin().await.map_err(unavailable)?;
        let replaced =
            replaced_transaction(&mut transaction, command.transaction, command.version).await?;
        let accounts = registered_accounts_of(&mut transaction, &replaced).await?;
        ledger::lock_accounts(&mut transaction, &accounts)
            .await
            .map_err(unavailable)?;
        ledger::void_transaction(
            &mut transaction,
            replaced.id,
            replaced.version.number,
            acting,
        )
        .await
        .map_err(unavailable)?;
        transaction.commit().await.map_err(unavailable)?;
        Ok(())
    }

    /// Corrects an opening balance (S-008), its checkpoint and its transaction with it
    /// (ADR-0015), under its account's lock. The balance may always change, the first day
    /// only so that no flow on the account is before it. One that changes nothing stores
    /// nothing (ADR-0075, decision 8). Answers with the account as it is then.
    pub async fn correct_opening_balance(
        &self,
        acting: MemberId,
        command: CorrectOpeningBalance,
    ) -> Result<RegisteredAccount, CorrectOpeningBalanceError> {
        let mut transaction = self.pool.begin().await.map_err(unavailable)?;
        household::hold_currency(&mut transaction)
            .await
            .map_err(unavailable)?;
        let Some(household) = household::household(&mut transaction)
            .await
            .map_err(unavailable)?
        else {
            return Err(CorrectOpeningBalanceError::Unavailable);
        };
        let replaced =
            replaced_opening_balance(&mut transaction, command.opening_balance, command.version)
                .await?;
        let opening =
            opening_of(command.starting_point, household.currency).map_err(
                |error| match error {
                    Unfit::OtherCurrency { currency } => {
                        CorrectOpeningBalanceError::NotTheHouseholdCurrency { currency }
                    }
                    Unfit::NotWholeMinorUnits => CorrectOpeningBalanceError::NotWholeMinorUnits,
                    Unfit::OutOfRange => CorrectOpeningBalanceError::AmountOutOfRange,
                },
            )?;
        let today = self.today_in(&household.time_zone);
        let Some(date) = opening.date_by(today) else {
            return Err(CorrectOpeningBalanceError::AfterToday { today });
        };
        let before: Vec<(TransactionId, Date)> =
            ledger::transactions_on(&mut transaction, replaced.account)
                .await
                .map_err(unavailable)?
                .into_iter()
                .map(|(id, valid_time)| (id, valid_time.first()))
                .filter(|(_, first)| *first < opening.entered)
                .collect();
        if !before.is_empty() {
            return Err(CorrectOpeningBalanceError::FactsBeforeFirstDay {
                transactions: before,
            });
        }
        if date != replaced.date || opening.balance != replaced.balance {
            let stored = ledger::transaction(&mut transaction, replaced.transaction)
                .await
                .map_err(unavailable)?
                .ok_or(CorrectOpeningBalanceError::Unavailable)?;
            let [flow] = stored.flows.as_slice() else {
                return Err(CorrectOpeningBalanceError::Unavailable);
            };
            let opening_account = if flow.from == replaced.account {
                flow.to
            } else {
                flow.from
            };
            let flow =
                iasion_ledger::opening_flow(replaced.account, opening_account, opening.balance)
                    .with_id(flow.id);
            ledger::correct_opening_balance(
                &mut transaction,
                &replaced,
                date,
                flow,
                opening.balance,
                acting,
            )
            .await
            .map_err(unavailable)?;
        }
        let account = registered_account(&mut transaction, replaced.account)
            .await
            .map_err(unavailable)?;
        transaction.commit().await.map_err(unavailable)?;
        Ok(account)
    }

    /// Voids an opening balance (S-008), its checkpoint and its transaction with it, while
    /// no other fact on the account needs it (ADR-0015, decision 6), under its account's
    /// lock. Answers with the account as it is then.
    pub async fn void_opening_balance(
        &self,
        acting: MemberId,
        command: VoidOpeningBalance,
    ) -> Result<RegisteredAccount, VoidOpeningBalanceError> {
        let mut transaction = self.pool.begin().await.map_err(unavailable)?;
        let replaced =
            replaced_opening_balance(&mut transaction, command.opening_balance, command.version)
                .await?;
        let transactions: Vec<(TransactionId, Date)> =
            ledger::transactions_on(&mut transaction, replaced.account)
                .await
                .map_err(unavailable)?
                .into_iter()
                .map(|(id, valid_time)| (id, valid_time.first()))
                .collect();
        if !transactions.is_empty() {
            return Err(VoidOpeningBalanceError::InUse { transactions });
        }
        ledger::void_opening_balance(&mut transaction, &replaced, acting)
            .await
            .map_err(unavailable)?;
        let account = registered_account(&mut transaction, replaced.account)
            .await
            .map_err(unavailable)?;
        transaction.commit().await.map_err(unavailable)?;
        Ok(account)
    }

    /// The transaction as known on `known_on`: its latest version recorded at or before
    /// it, `None` if there was none or it was void (ADR-0010, OQ-031).
    pub async fn transaction_as_known_on(
        &self,
        id: TransactionId,
        known_on: Timestamp,
    ) -> Result<Option<Transaction>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        ledger::transaction_known_on(&mut connection, id, Some(known_on))
            .await
            .map_err(unavailable)
    }

    /// The current, non-void opening balance of `account`, if it has one.
    pub async fn opening_balance(
        &self,
        account: AccountId,
    ) -> Result<Option<OpeningBalance>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        ledger::opening_balance(&mut connection, account)
            .await
            .map_err(unavailable)
    }

    pub async fn transaction(&self, id: TransactionId) -> Result<Option<Transaction>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        ledger::transaction(&mut connection, id)
            .await
            .map_err(unavailable)
    }

    pub async fn checkpoint(&self, id: CheckpointId) -> Result<Option<Checkpoint>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        ledger::checkpoint(&mut connection, id)
            .await
            .map_err(unavailable)
    }

    /// The derived position of `account` at the end of `as_of` (ADR-0014): the amount of
    /// [`PgApp::position`].
    pub async fn derived_position(
        &self,
        account: AccountId,
        as_of: Date,
    ) -> Result<Option<Money>, Unavailable> {
        Ok(self
            .position(account, as_of)
            .await?
            .map(|position| position.amount))
    }

    /// The derived position of `account` at the end of `as_of` as a figure (ADR-0021):
    /// its amount, an aggregate flow counting from its last day, and whether it is
    /// approximate (ADR-0009, ADR-0014). `None` for a registered account that is not
    /// tracked then, without an opening balance or before its date: unknown, never zero
    /// (ADR-0007, ADR-0020). An implicit account needs no opening balance (ADR-0013): its
    /// position is what arrived on it less what left. `None` as well for an account that does not
    /// exist.
    pub async fn position(
        &self,
        account: AccountId,
        as_of: Date,
    ) -> Result<Option<Position>, Unavailable> {
        self.position_known_on(account, as_of, None).await
    }

    /// [`position`](Self::position) as known on `known_on`: from the versions recorded at
    /// or before it (S-008, OQ-031).
    pub async fn position_as_known_on(
        &self,
        account: AccountId,
        as_of: Date,
        known_on: Timestamp,
    ) -> Result<Option<Position>, Unavailable> {
        self.position_known_on(account, as_of, Some(known_on)).await
    }

    async fn position_known_on(
        &self,
        account: AccountId,
        as_of: Date,
        known_on: Option<Timestamp>,
    ) -> Result<Option<Position>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        match ledger::account_kind(&mut connection, account)
            .await
            .map_err(unavailable)?
        {
            None => return Ok(None),
            Some(ledger::AccountKind::Registered) => {
                let opening = ledger::opening_balance_known_on(&mut connection, account, known_on)
                    .await
                    .map_err(unavailable)?;
                if !opening.is_some_and(|opening| opening.date <= as_of) {
                    return Ok(None);
                }
            }
            Some(ledger::AccountKind::Implicit { .. }) => {}
        }
        let changes = ledger::changes_on(&mut connection, account, known_on)
            .await
            .map_err(unavailable)?;
        let currency = household::currency_known_on(&mut connection, known_on)
            .await
            .map_err(unavailable)?;
        Ok(currency.map(|currency| iasion_ledger::position(&changes, as_of, currency)))
    }

    /// The flows of `transaction` that are in or out, each with which it is, in their order
    /// (ADR-0011; ADR-0013, decision 7). None for a transaction that does not exist or is
    /// void.
    pub async fn in_and_out_flows(
        &self,
        transaction: TransactionId,
    ) -> Result<Vec<(FlowId, Direction)>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        let sided = sided_flows(&mut connection, transaction).await?;
        let kind = |side: &Side| match side {
            Side::Household(_) => FlowAccount::Household,
            Side::Counterparty => FlowAccount::Counterparty,
            Side::SystemParty => FlowAccount::SystemParty,
        };
        Ok(sided
            .iter()
            .filter_map(|(flow, from, to)| {
                iasion_ledger::direction(kind(from), kind(to)).map(|way| (flow.id, way))
            })
            .collect())
    }

    /// What `transaction` moves for each member who owns one of its household accounts
    /// (ADR-0012, ADR-0018, ADR-0019, ADR-0020), in the order of the members' IDs. None
    /// for a transaction that does not exist or is void. S-013 shows it; until then it
    /// is read here, for S-007's per-member criterion.
    pub async fn member_figures(
        &self,
        transaction: TransactionId,
    ) -> Result<Vec<MemberFigures>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        let sided = sided_flows(&mut connection, transaction).await?;
        let flows: Vec<AttributedFlow<'_>> = sided
            .iter()
            .map(|(flow, from, to)| AttributedFlow {
                id: flow.id,
                from: from.attribution(),
                to: to.attribution(),
                amount: flow.amount,
            })
            .collect();
        Ok(iasion_ledger::member_figures(&flows))
    }

    /// The household, or `None` before first setup.
    pub async fn household(&self) -> Result<Option<Household>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        household::household(&mut connection)
            .await
            .map_err(unavailable)
    }

    pub async fn party(&self, id: PartyId) -> Result<Option<Party>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        household::party(&mut connection, id)
            .await
            .map_err(unavailable)
    }

    /// The implicit accounts of `party`: exactly one for a party outside the boundary,
    /// none for a member (ADR-0013).
    pub async fn implicit_accounts(&self, party: PartyId) -> Result<Vec<Account>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        ledger::implicit_accounts(&mut connection, party)
            .await
            .map_err(unavailable)
    }

    pub async fn login_identities(&self) -> Result<Vec<LoginIdentity>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        access::current(&mut connection).await.map_err(unavailable)
    }

    /// Today in the household's time zone, or `None` before first setup (ADR-0030).
    pub async fn today(&self) -> Result<Option<Date>, Unavailable> {
        Ok(self
            .household()
            .await?
            .map(|household| self.today_in(&household.time_zone)))
    }

    fn today_in(&self, time_zone: &TimeZone) -> Date {
        time_zone.date_at(self.clock.now())
    }

    /// The setup email is compared trimmed and lowercased (ADR-0037, decision 8). An
    /// empty setting admits nobody.
    fn is_setup_email(&self, email: &str) -> bool {
        let setup = normalize_email(&self.settings.setup_email);
        !setup.is_empty() && normalize_email(email) == setup
    }
}

/// The current parties whose name is the same as `name` (ADR-0029): members and
/// parties outside the boundary alike. System parties have no name and never match
/// (ADR-0048).
async fn parties_named(
    connection: &mut sqlx::PgConnection,
    name: &Name,
) -> sqlx::Result<Vec<PartyId>> {
    Ok(household::current_parties(connection)
        .await?
        .into_iter()
        .filter(|party| {
            party
                .name
                .as_deref()
                .is_some_and(|other| name.is_same_as(other))
        })
        .map(|party| party.id)
        .collect())
}

/// Logs a database error by its kind only: the message can contain values, such as an
/// email in a constraint's detail, and logs carry none (ADR-0037, decision 14).
fn unavailable(error: sqlx::Error) -> Unavailable {
    let code = match &error {
        sqlx::Error::Database(database) => database.code().map(|code| code.into_owned()),
        _ => None,
    };
    tracing::error!(
        kind = error_kind(&error),
        code = code.as_deref().unwrap_or("-"),
        "database error"
    );
    Unavailable
}

fn error_kind(error: &sqlx::Error) -> &'static str {
    match error {
        sqlx::Error::Database(_) => "database",
        sqlx::Error::PoolTimedOut => "pool timed out",
        sqlx::Error::PoolClosed => "pool closed",
        sqlx::Error::Io(_) => "io",
        sqlx::Error::Decode(_) | sqlx::Error::ColumnDecode { .. } => "decode",
        sqlx::Error::RowNotFound => "row not found",
        _ => "other",
    }
}

fn setup_unavailable(error: sqlx::Error) -> FirstSetupError {
    unavailable(error);
    FirstSetupError::Unavailable
}

fn add_unavailable(error: sqlx::Error) -> AddMemberError {
    unavailable(error);
    AddMemberError::Unavailable
}

fn register_unavailable(error: sqlx::Error) -> RegisterCounterpartyError {
    unavailable(error);
    RegisterCounterpartyError::Unavailable
}

/// The registered accounts as [`PgApp::accounts`] lists them.
async fn registered_accounts(
    connection: &mut PgConnection,
) -> sqlx::Result<Vec<RegisteredAccount>> {
    let accounts = ledger::registered_accounts(connection).await?;
    let parties = household::current_parties(connection).await?;
    let mut opening_balances = ledger::opening_balances(connection).await?;
    let in_use = ledger::accounts_with_transactions(connection).await?;
    let name_of = |id: PartyId| {
        parties
            .iter()
            .find(|party| party.id == id)
            .and_then(|party| party.name.clone())
            .unwrap_or_default()
    };
    Ok(accounts
        .into_iter()
        .map(|account| {
            let opening_balance = opening_balances
                .iter()
                .position(|opening| opening.account == account.id)
                .map(|index| opening_balances.swap_remove(index));
            RegisteredAccount {
                id: account.id,
                name: account.name.unwrap_or_default(),
                owners: account
                    .owners
                    .into_iter()
                    .map(|owner| AccountOwner {
                        party: owner.party,
                        name: name_of(owner.party),
                        share: owner.share,
                    })
                    .collect(),
                institution: account.institution.map(|party| AccountInstitution {
                    party,
                    name: name_of(party),
                }),
                can_void_opening_balance: opening_balance.is_some()
                    && !in_use.contains(&account.id),
                opening_balance,
                version: account.version,
            }
        })
        .collect())
}

/// The registered account `id` as the list shows it.
async fn registered_account(
    connection: &mut PgConnection,
    id: AccountId,
) -> sqlx::Result<RegisteredAccount> {
    registered_accounts(connection)
        .await?
        .into_iter()
        .find(|account| account.id == id)
        .ok_or(sqlx::Error::RowNotFound)
}

/// `stored` with the accounts of its flows named, as recording answers it (ADR-0061,
/// decision 5).
async fn named_transaction(
    connection: &mut PgConnection,
    stored: Transaction,
) -> Result<RecordedTransaction, Unavailable> {
    let mut flows = Vec::with_capacity(stored.flows.len());
    for flow in stored.flows {
        flows.push(RecordedFlow {
            id: flow.id,
            from: transaction_account(connection, flow.from).await?,
            to: transaction_account(connection, flow.to).await?,
            amount: flow.amount,
        });
    }
    Ok(RecordedTransaction {
        id: stored.id,
        valid_time: stored.valid_time,
        note: stored.note,
        flows,
        version: stored.version,
    })
}

/// Whose account a side of a stored flow is, with the owners of a household account.
enum Side {
    Household(Vec<Owner>),
    Counterparty,
    SystemParty,
}

impl Side {
    fn attribution(&self) -> Attribution<'_> {
        match self {
            Self::Household(owners) => Attribution::Household(owners),
            Self::Counterparty => Attribution::Counterparty,
            Self::SystemParty => Attribution::SystemParty,
        }
    }
}

/// The flows of the current version of `transaction`, each with whose accounts its two
/// sides are, `from` then `to`. None if it does not exist or is void.
async fn sided_flows(
    connection: &mut PgConnection,
    transaction: TransactionId,
) -> Result<Vec<(Flow, Side, Side)>, Unavailable> {
    let Some(transaction) = ledger::transaction(connection, transaction)
        .await
        .map_err(unavailable)?
    else {
        return Ok(Vec::new());
    };
    let parties = household::current_parties(connection)
        .await
        .map_err(unavailable)?;
    let mut sided = Vec::with_capacity(transaction.flows.len());
    for flow in transaction.flows {
        let from = side_of(connection, &parties, flow.from).await?;
        let to = side_of(connection, &parties, flow.to).await?;
        sided.push((flow, from, to));
    }
    Ok(sided)
}

async fn side_of(
    connection: &mut PgConnection,
    parties: &[Party],
    account: AccountId,
) -> Result<Side, Unavailable> {
    let kind = ledger::account_kind(connection, account)
        .await
        .map_err(unavailable)?;
    Ok(match kind {
        Some(ledger::AccountKind::Implicit { party })
            if parties
                .iter()
                .any(|known| known.id == party && known.kind == PartyKind::System) =>
        {
            Side::SystemParty
        }
        Some(ledger::AccountKind::Implicit { .. }) => Side::Counterparty,
        _ => Side::Household(
            ledger::account(connection, account)
                .await
                .map_err(unavailable)?
                .map(|account| account.owners)
                .unwrap_or_default(),
        ),
    })
}

/// The ID of a flow that continues none.
fn new_flow_id() -> FlowId {
    FlowId::from_uuid(Uuid::now_v7())
}

/// A note as stored: trimmed, and none if it is empty then (ADR-0061, decision 7).
fn stored_note(note: Option<&str>) -> Option<&str> {
    note.map(str::trim).filter(|note| !note.is_empty())
}

/// Why a correction or void of a transaction does not get as far as its content.
enum Replaced {
    Unknown,
    AlreadyVoid { voided: Version },
    NotCurrent(Box<RecordedTransaction>),
    Unavailable,
}

impl From<Unavailable> for Replaced {
    fn from(_: Unavailable) -> Self {
        Self::Unavailable
    }
}

impl From<Replaced> for CorrectTransactionError {
    fn from(error: Replaced) -> Self {
        match error {
            Replaced::Unknown => Self::UnknownTransaction,
            Replaced::AlreadyVoid { voided } => Self::AlreadyVoid { voided },
            Replaced::NotCurrent(current) => Self::VersionNotCurrent { current },
            Replaced::Unavailable => Self::Unavailable,
        }
    }
}

impl From<Replaced> for VoidTransactionError {
    fn from(error: Replaced) -> Self {
        match error {
            Replaced::Unknown => Self::UnknownTransaction,
            Replaced::AlreadyVoid { voided } => Self::AlreadyVoid { voided },
            Replaced::NotCurrent(current) => Self::VersionNotCurrent { current },
            Replaced::Unavailable => Self::Unavailable,
        }
    }
}

impl From<Unavailable> for CorrectTransactionError {
    fn from(_: Unavailable) -> Self {
        Self::Unavailable
    }
}

impl From<Unavailable> for ChangeCurrencyError {
    fn from(_: Unavailable) -> Self {
        Self::Unavailable
    }
}

impl From<Unavailable> for VoidTransactionError {
    fn from(_: Unavailable) -> Self {
        Self::Unavailable
    }
}

/// Locks transaction `id` and reads the version a command replaces, `version`, if it is
/// the current one (ADR-0031; ADR-0075, decisions 17 and 18).
async fn replaced_transaction(
    connection: &mut PgConnection,
    id: TransactionId,
    version: u32,
) -> Result<Transaction, Replaced> {
    ledger::lock_transaction(connection, id)
        .await
        .map_err(unavailable)?;
    let latest = ledger::latest_transaction_version(connection, id)
        .await
        .map_err(unavailable)?
        .ok_or(Replaced::Unknown)?;
    if latest.voids {
        return Err(Replaced::AlreadyVoid {
            voided: latest.version,
        });
    }
    let current = ledger::transaction(connection, id)
        .await
        .map_err(unavailable)?
        .ok_or(Replaced::Unavailable)?;
    if latest.version.number != version {
        let current = named_transaction(connection, current).await?;
        return Err(Replaced::NotCurrent(Box::new(current)));
    }
    Ok(current)
}

/// The registered accounts `transaction` has flows from or to.
async fn registered_accounts_of(
    connection: &mut PgConnection,
    transaction: &Transaction,
) -> Result<Vec<AccountId>, Unavailable> {
    let mut registered = Vec::new();
    for account in transaction
        .flows
        .iter()
        .flat_map(|flow| [flow.from, flow.to])
    {
        let kind = ledger::account_kind(connection, account)
            .await
            .map_err(unavailable)?;
        if kind == Some(ledger::AccountKind::Registered) {
            registered.push(account);
        }
    }
    Ok(registered)
}

/// Why a correction or void of an opening balance does not get as far as its content.
enum ReplacedOpening {
    Unknown,
    AlreadyVoid { voided: Version },
    NotCurrent(Box<RegisteredAccount>),
    Unavailable,
}

impl From<Unavailable> for ReplacedOpening {
    fn from(_: Unavailable) -> Self {
        Self::Unavailable
    }
}

impl From<ReplacedOpening> for CorrectOpeningBalanceError {
    fn from(error: ReplacedOpening) -> Self {
        match error {
            ReplacedOpening::Unknown => Self::UnknownOpeningBalance,
            ReplacedOpening::AlreadyVoid { voided } => Self::AlreadyVoid { voided },
            ReplacedOpening::NotCurrent(current) => Self::VersionNotCurrent { current },
            ReplacedOpening::Unavailable => Self::Unavailable,
        }
    }
}

impl From<ReplacedOpening> for VoidOpeningBalanceError {
    fn from(error: ReplacedOpening) -> Self {
        match error {
            ReplacedOpening::Unknown => Self::UnknownOpeningBalance,
            ReplacedOpening::AlreadyVoid { voided } => Self::AlreadyVoid { voided },
            ReplacedOpening::NotCurrent(current) => Self::VersionNotCurrent { current },
            ReplacedOpening::Unavailable => Self::Unavailable,
        }
    }
}

impl From<Unavailable> for CorrectOpeningBalanceError {
    fn from(_: Unavailable) -> Self {
        Self::Unavailable
    }
}

impl From<Unavailable> for VoidOpeningBalanceError {
    fn from(_: Unavailable) -> Self {
        Self::Unavailable
    }
}

/// Locks the account of opening balance `id` and reads the version a command replaces,
/// `version`, if it is the current one (ADR-0031; ADR-0075, decisions 17 and 18).
async fn replaced_opening_balance(
    connection: &mut PgConnection,
    id: OpeningBalanceId,
    version: u32,
) -> Result<OpeningBalance, ReplacedOpening> {
    let account = ledger::opening_balance_account(connection, id)
        .await
        .map_err(unavailable)?
        .ok_or(ReplacedOpening::Unknown)?;
    ledger::lock_account(connection, account)
        .await
        .map_err(unavailable)?;
    let latest = ledger::latest_opening_balance_version(connection, id)
        .await
        .map_err(unavailable)?
        .ok_or(ReplacedOpening::Unknown)?;
    if latest.voids {
        return Err(ReplacedOpening::AlreadyVoid {
            voided: latest.version,
        });
    }
    if latest.version.number != version {
        let current = registered_account(connection, account)
            .await
            .map_err(unavailable)?;
        return Err(ReplacedOpening::NotCurrent(Box::new(current)));
    }
    // An account has at most one that is not void (ADR-0015), so this is `id`.
    ledger::opening_balance(connection, account)
        .await
        .map_err(unavailable)?
        .ok_or(ReplacedOpening::Unavailable)
}

/// The opening balance a starting point gives (ADR-0069, decision 3): its balance at
/// the end of the day before the first day.
struct Opening {
    /// The first day as entered, which is not after today (ADR-0069, decision 4).
    entered: Date,
    /// The opening balance's date. `None` for a first day on the first civil date: no
    /// day before it can be dated.
    date: Option<Date>,
    balance: Money,
}

impl Opening {
    /// The opening balance's date, if what was entered is not after `today`.
    fn date_by(&self, today: Date) -> Option<Date> {
        self.date.filter(|_| self.entered <= today)
    }
}

/// Why an entered amount is not money of the household.
enum Unfit {
    /// It is not in `currency`, the household's (S-017).
    OtherCurrency {
        currency: Unit,
    },
    NotWholeMinorUnits,
    OutOfRange,
}

/// `amount` of `unit` as money, which is in the household's `currency` (S-017).
fn money_in(currency: Unit, amount: Decimal, unit: Unit) -> Result<Money, Unfit> {
    if unit != currency {
        return Err(Unfit::OtherCurrency { currency });
    }
    Money::new(amount, unit).map_err(|error| match error {
        MoneyError::NotWholeMinorUnits => Unfit::NotWholeMinorUnits,
        MoneyError::OutOfRange => Unfit::OutOfRange,
    })
}

fn opening_of(starting_point: StartingPoint, currency: Unit) -> Result<Opening, Unfit> {
    Ok(Opening {
        entered: starting_point.first_day,
        date: starting_point.first_day.yesterday().ok(),
        balance: money_in(currency, starting_point.balance, starting_point.unit)?,
    })
}

/// Writes `account`'s opening balance: a checkpoint, and a transaction of one flow
/// between it and the opening party's implicit account, as one fact (ADR-0011, ADR-0015). The
/// rules are checked before. `None` if the opening party has no implicit account, which
/// first setup always creates.
async fn write_opening_balance(
    connection: &mut PgConnection,
    acting: MemberId,
    opening_party: PartyId,
    account: AccountId,
    date: Date,
    balance: Money,
) -> sqlx::Result<Option<OpeningBalanceId>> {
    let Some(opening_account) = ledger::implicit_accounts(connection, opening_party)
        .await?
        .first()
        .map(|account| account.id)
    else {
        return Ok(None);
    };
    let id = OpeningBalanceId::from_uuid(Uuid::now_v7());
    ledger::record_opening_balance(
        connection,
        ledger::NewOpeningBalance {
            id,
            account,
            date,
            balance,
            checkpoint: CheckpointId::from_uuid(Uuid::now_v7()),
            transaction: TransactionId::from_uuid(Uuid::now_v7()),
            flow: iasion_ledger::opening_flow(account, opening_account, balance)
                .with_id(new_flow_id()),
            recorded_by: acting,
        },
    )
    .await?;
    Ok(Some(id))
}

fn account_unavailable(error: sqlx::Error) -> RegisterAccountError {
    unavailable(error);
    RegisterAccountError::Unavailable
}

fn opening_unavailable(error: sqlx::Error) -> RecordOpeningBalanceError {
    unavailable(error);
    RecordOpeningBalanceError::Unavailable
}

fn transaction_unavailable(error: sqlx::Error) -> RecordTransactionError {
    unavailable(error);
    RecordTransactionError::Unavailable
}

/// The flows of `entered` over `valid_time`, after every check, in the order of
/// `crates/ledger/SPEC.md`: the shape of the command first (every amount, then flow by flow
/// a registered account on one side and two sides that differ), under the locks of the
/// registered accounts named, then what each flow names, then the dates of every
/// registered account in the order first named. `replaced` are the registered accounts of
/// the version a correction replaces, locked with them (ADR-0075, decision 18). Returns
/// the valid time as stored: an interval of one day is a date.
async fn checked_flows(
    connection: &mut PgConnection,
    valid_time: ValidTime,
    entered: &[EnteredFlow],
    replaced: &[AccountId],
    household: &Household,
    today: Date,
) -> Result<(ValidTime, Vec<NewFlow>), RecordTransactionError> {
    if entered.is_empty() {
        return Err(RecordTransactionError::NoFlows);
    }
    let amounts = entered
        .iter()
        .enumerate()
        .map(|(n, flow)| entered_amount(n, flow, household.currency))
        .collect::<Result<Vec<_>, _>>()?;
    // The registered accounts named, each once, with where it is first named.
    let mut accounts: Vec<(AccountId, Place)> = Vec::new();
    for (n, flow) in entered.iter().enumerate() {
        let sides = [(End::From, flow.from), (End::To, flow.to)];
        if !sides
            .iter()
            .any(|(_, side)| matches!(side, Endpoint::Account(_)))
        {
            return Err(RecordTransactionError::NoHouseholdAccount { flow: n });
        }
        if flow.from == flow.to {
            return Err(RecordTransactionError::SameAccount { flow: n });
        }
        for (end, side) in sides {
            if let Endpoint::Account(account) = side
                && !accounts.iter().any(|(known, _)| *known == account)
            {
                accounts.push((account, Place { flow: n, end }));
            }
        }
    }
    let ids: Vec<AccountId> = accounts
        .iter()
        .map(|(account, _)| *account)
        .chain(replaced.iter().copied())
        .collect();
    ledger::lock_accounts(connection, &ids)
        .await
        .map_err(transaction_unavailable)?;
    let mut flows = Vec::with_capacity(entered.len());
    for (n, (flow, amount)) in entered.iter().zip(amounts).enumerate() {
        let at = |end: End| Place { flow: n, end };
        flows.push(NewFlow {
            from: endpoint_account(connection, flow.from, at(End::From)).await?,
            to: endpoint_account(connection, flow.to, at(End::To)).await?,
            amount,
        });
    }
    let mut stored = valid_time;
    for (account, at) in accounts {
        stored = check_dates(connection, account, at, valid_time, today).await?;
    }
    Ok((stored, flows))
}

/// The amount of `entered`, the flow at `flow`, as money in the household's `currency`, more
/// than zero and without a sign (ADR-0013, ADR-0030).
fn entered_amount(
    flow: usize,
    entered: &EnteredFlow,
    currency: Unit,
) -> Result<Money, RecordTransactionError> {
    let amount = money_in(currency, entered.amount, entered.unit).map_err(|error| match error {
        Unfit::OtherCurrency { currency } => {
            RecordTransactionError::NotTheHouseholdCurrency { flow, currency }
        }
        Unfit::NotWholeMinorUnits => RecordTransactionError::NotWholeMinorUnits { flow },
        Unfit::OutOfRange => RecordTransactionError::AmountOutOfRange { flow },
    })?;
    iasion_ledger::check_amount(&amount).map_err(|error| match error {
        AmountError::Zero => RecordTransactionError::ZeroAmount { flow },
        AmountError::Negative => RecordTransactionError::NegativeAmount { flow },
    })?;
    Ok(amount)
}

/// The account a side of a flow is on (ADR-0072, decision 2): a current registered
/// account, or the implicit account of a current party outside the boundary that is not
/// a system party (ADR-0013).
async fn endpoint_account(
    connection: &mut PgConnection,
    endpoint: Endpoint,
    at: Place,
) -> Result<AccountId, RecordTransactionError> {
    match endpoint {
        Endpoint::Account(account) => {
            match ledger::account_kind(connection, account)
                .await
                .map_err(transaction_unavailable)?
            {
                None => Err(RecordTransactionError::UnknownAccount { at, account }),
                Some(ledger::AccountKind::Implicit { .. }) => {
                    Err(RecordTransactionError::ImplicitAccount { at, account })
                }
                Some(ledger::AccountKind::Registered) => Ok(account),
            }
        }
        Endpoint::Counterparty(party) => {
            let Some(found) = household::party(connection, party)
                .await
                .map_err(transaction_unavailable)?
            else {
                return Err(RecordTransactionError::UnknownParty { at, party });
            };
            if found.inside_boundary || found.kind == PartyKind::System {
                return Err(RecordTransactionError::NotACounterparty { at, party });
            }
            ledger::implicit_accounts(connection, party)
                .await
                .map_err(transaction_unavailable)?
                .first()
                .map(|implicit| implicit.id)
                // Registering a counterparty creates its implicit account (S-002).
                .ok_or(RecordTransactionError::Unavailable)
        }
    }
}

/// `valid_time` checked against `account`'s opening balance and today (ADR-0014,
/// ADR-0015, ADR-0030, ADR-0065), an interval of one day made a date. `at` is where the
/// account is first named.
async fn check_dates(
    connection: &mut PgConnection,
    account: AccountId,
    at: Place,
    valid_time: ValidTime,
    today: Date,
) -> Result<ValidTime, RecordTransactionError> {
    let opening_balance = ledger::opening_balance(connection, account)
        .await
        .map_err(transaction_unavailable)?
        .map(|opening| opening.date);
    iasion_ledger::check_valid_time(valid_time, opening_balance, today).map_err(|error| match error
    {
        FlowDateError::NotTracked => RecordTransactionError::NotTracked { at, account },
        FlowDateError::OnOrBeforeOpeningBalance { opening_balance } => {
            RecordTransactionError::BeforeOpeningBalance {
                at,
                account,
                opening_balance,
            }
        }
        FlowDateError::AfterToday { today } => RecordTransactionError::AfterToday { today },
        FlowDateError::EndsBeforeItStarts => RecordTransactionError::EndsBeforeItStarts,
    })
}

/// The account a recorded flow is on, named: a registered account by its name, an
/// implicit account by its party (ADR-0055, ADR-0061, decision 5).
async fn transaction_account(
    connection: &mut PgConnection,
    id: AccountId,
) -> Result<TransactionAccount, Unavailable> {
    match ledger::account_kind(connection, id)
        .await
        .map_err(unavailable)?
    {
        Some(ledger::AccountKind::Implicit { party }) => {
            let name = household::party(connection, party)
                .await
                .map_err(unavailable)?
                .and_then(|party| party.name);
            Ok(TransactionAccount::Implicit { id, party, name })
        }
        _ => {
            let name = ledger::account(connection, id)
                .await
                .map_err(unavailable)?
                .and_then(|registered| registered.name)
                .unwrap_or_default();
            Ok(TransactionAccount::Registered { id, name })
        }
    }
}

impl Application for PgApp {
    fn session(&self, email: String) -> BoxFuture<'_, Result<Session, Unavailable>> {
        Box::pin(PgApp::session(self, email))
    }

    fn first_setup(
        &self,
        email: String,
        setup: FirstSetup,
    ) -> BoxFuture<'_, Result<MemberId, FirstSetupError>> {
        Box::pin(PgApp::first_setup(self, email, setup))
    }

    fn change_currency(
        &self,
        acting: MemberId,
        change: ChangeCurrency,
    ) -> BoxFuture<'_, Result<Household, ChangeCurrencyError>> {
        Box::pin(PgApp::change_currency(self, acting, change))
    }

    fn add_member(
        &self,
        acting: MemberId,
        member: AddMember,
    ) -> BoxFuture<'_, Result<MemberId, AddMemberError>> {
        Box::pin(PgApp::add_member(self, acting, member))
    }

    fn members(&self) -> BoxFuture<'_, Result<Vec<Member>, Unavailable>> {
        Box::pin(PgApp::members(self))
    }

    fn register_counterparty(
        &self,
        acting: MemberId,
        counterparty: RegisterCounterparty,
    ) -> BoxFuture<'_, Result<PartyId, RegisterCounterpartyError>> {
        Box::pin(PgApp::register_counterparty(self, acting, counterparty))
    }

    fn counterparties(&self) -> BoxFuture<'_, Result<Vec<Counterparty>, Unavailable>> {
        Box::pin(PgApp::counterparties(self))
    }

    fn register_account(
        &self,
        acting: MemberId,
        account: RegisterAccount,
    ) -> BoxFuture<'_, Result<AccountId, RegisterAccountError>> {
        Box::pin(PgApp::register_account(self, acting, account))
    }

    fn accounts(&self) -> BoxFuture<'_, Result<Vec<RegisteredAccount>, Unavailable>> {
        Box::pin(PgApp::accounts(self))
    }

    fn record_opening_balance(
        &self,
        acting: MemberId,
        command: RecordOpeningBalance,
    ) -> BoxFuture<'_, Result<OpeningBalanceId, RecordOpeningBalanceError>> {
        Box::pin(PgApp::record_opening_balance(self, acting, command))
    }

    fn record_transaction(
        &self,
        acting: MemberId,
        command: RecordTransaction,
    ) -> BoxFuture<'_, Result<RecordedTransaction, RecordTransactionError>> {
        Box::pin(PgApp::record_transaction(self, acting, command))
    }

    fn transactions_recorded_by(
        &self,
        query: RecordedTransactions,
    ) -> BoxFuture<'_, Result<TransactionPage, Unavailable>> {
        Box::pin(PgApp::transactions_recorded_by(self, query))
    }

    fn correct_transaction(
        &self,
        acting: MemberId,
        command: CorrectTransaction,
    ) -> BoxFuture<'_, Result<RecordedTransaction, CorrectTransactionError>> {
        Box::pin(PgApp::correct_transaction(self, acting, command))
    }

    fn void_transaction(
        &self,
        acting: MemberId,
        command: VoidTransaction,
    ) -> BoxFuture<'_, Result<(), VoidTransactionError>> {
        Box::pin(PgApp::void_transaction(self, acting, command))
    }

    fn correct_opening_balance(
        &self,
        acting: MemberId,
        command: CorrectOpeningBalance,
    ) -> BoxFuture<'_, Result<RegisteredAccount, CorrectOpeningBalanceError>> {
        Box::pin(PgApp::correct_opening_balance(self, acting, command))
    }

    fn void_opening_balance(
        &self,
        acting: MemberId,
        command: VoidOpeningBalance,
    ) -> BoxFuture<'_, Result<RegisteredAccount, VoidOpeningBalanceError>> {
        Box::pin(PgApp::void_opening_balance(self, acting, command))
    }
}
