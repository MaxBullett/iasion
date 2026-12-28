//! Test support for the API tests: test key pairs, tokens, fakes for the ports, and a
//! capture of the logs (ADR-0037, decision 13: API tests use a test key pair).
//!
//! Key pairs are generated at runtime and never committed (ADR-0038).

#![allow(dead_code)]

use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use iasion_api::access::{self, Clock, KeySource, KeySourceError, Keys};
use iasion_api::{Settings, router};
use iasion_app::{
    AccountId, AccountInstitution, AccountOwner, AddMember, AddMemberError, Application, BoxFuture,
    ChangeCurrency, ChangeCurrencyError, CheckpointId, CorrectOpeningBalance,
    CorrectOpeningBalanceError, CorrectTransaction, CorrectTransactionError, Counterparty,
    CounterpartyKind, End, Endpoint, FirstSetup, FirstSetupError, FlowId, Household, Member,
    MemberId, Money, OpeningBalance, OpeningBalanceId, PartyId, PartyKind, Place,
    RecordOpeningBalance, RecordOpeningBalanceError, RecordTransaction, RecordTransactionError,
    RecordedCursor, RecordedFlow, RecordedTransaction, RecordedTransactions, RegisterAccount,
    RegisterAccountError, RegisterCounterparty, RegisterCounterpartyError, RegisteredAccount,
    Session, SignedIn, StartingPoint, StatusError, SystemStatus, TimeZone, TransactionAccount,
    TransactionId, TransactionPage, Unavailable, Unit, Version, VoidOpeningBalance,
    VoidOpeningBalanceError, VoidTransaction, VoidTransactionError,
};
use jsonwebtoken::jwk::{Jwk, JwkSet};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use rsa::pkcs1::EncodeRsaPrivateKey;
use rsa::{Generate, PrivateKey};
use serde_json::{Map, Value, json};
use tower::ServiceExt;

pub const TEAM_DOMAIN: &str = "example-team.cloudflareaccess.com";
pub const ISSUER: &str = "https://example-team.cloudflareaccess.com";
pub const AUD: &str = "test-aud-tag";
pub const PUBLIC_ORIGIN: &str = "https://iasion.example.com";
pub const SETUP_EMAIL: &str = "first.member@example.com";
/// A member of the reference household (`fixtures/README.md`) who is not the setup
/// email.
pub const OTHER_EMAIL: &str = "alex@example.com";
pub const SCHEMA_VERSION: i64 = 20261126000004;
/// The build's commit, as `server` passes it in.
pub const REVISION: &str = "0123456789abcdef0123456789abcdef01234567";

/// A test signing key with its `kid`.
pub struct TestKey {
    pub kid: &'static str,
    pub encoding: EncodingKey,
    pub jwk: Jwk,
}

fn generate(kid: &'static str) -> TestKey {
    let private = PrivateKey::generate();
    let der = private.to_pkcs1_der().unwrap();
    let encoding = EncodingKey::from_rsa_der(der.as_bytes());
    let mut jwk = Jwk::from_encoding_key(&encoding, Algorithm::RS256).unwrap();
    jwk.common.key_id = Some(kid.to_string());
    TestKey { kid, encoding, jwk }
}

/// The key the tests' key source serves first.
pub static KEY_A: LazyLock<TestKey> = LazyLock::new(|| generate("key-a"));
/// The key a rotation adds.
pub static KEY_B: LazyLock<TestKey> = LazyLock::new(|| generate("key-b"));
/// A key nobody serves, presented under KEY_A's `kid`.
pub static IMPOSTOR: LazyLock<TestKey> = LazyLock::new(|| generate("key-a"));

/// The body of a certs endpoint serving `keys`, in Cloudflare's format: the JWK set
/// under `keys`, and the same keys as certificates under `public_cert(s)`, which
/// Iasion does not read.
pub fn certs(keys: &[&TestKey]) -> Vec<u8> {
    let set = JwkSet {
        keys: keys.iter().map(|key| key.jwk.clone()).collect(),
    };
    let mut body = serde_json::to_value(set).unwrap();
    body["public_certs"] = json!([]);
    serde_json::to_vec(&body).unwrap()
}

pub fn now() -> u64 {
    jsonwebtoken::get_current_timestamp()
}

/// Claims of a valid token for `email`, issued a minute ago, expiring in ten minutes.
pub fn claims(email: &str) -> Map<String, Value> {
    let now = now();
    let mut claims = Map::new();
    claims.insert("aud".into(), json!([AUD]));
    claims.insert("iss".into(), json!(ISSUER));
    claims.insert("sub".into(), json!("00000000-0000-0000-0000-000000000001"));
    claims.insert("email".into(), json!(email));
    claims.insert("type".into(), json!("app"));
    claims.insert("iat".into(), json!(now - 60));
    claims.insert("nbf".into(), json!(now - 60));
    claims.insert("exp".into(), json!(now + 600));
    claims
}

/// A token with `claims`, signed with `key` under its `kid` with RS256.
pub fn sign(key: &TestKey, claims: &Map<String, Value>) -> String {
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some(key.kid.to_string());
    jsonwebtoken::encode(&header, claims, &key.encoding).unwrap()
}

/// A valid token for `email`, signed with KEY_A.
pub fn token(email: &str) -> String {
    sign(&KEY_A, &claims(email))
}

/// A key source whose response the test controls, counting its fetches.
pub struct FakeKeySource {
    response: Mutex<Result<Vec<u8>, KeySourceError>>,
    fetches: AtomicUsize,
}

impl FakeKeySource {
    pub fn serving(body: Vec<u8>) -> Arc<Self> {
        Arc::new(Self {
            response: Mutex::new(Ok(body)),
            fetches: AtomicUsize::new(0),
        })
    }

    pub fn failing() -> Arc<Self> {
        let source = Self::serving(Vec::new());
        source.fail();
        source
    }

    pub fn serve(&self, body: Vec<u8>) {
        *self.response.lock().unwrap() = Ok(body);
    }

    pub fn fail(&self) {
        *self.response.lock().unwrap() = Err(KeySourceError("connection refused".into()));
    }

    pub fn fetches(&self) -> usize {
        self.fetches.load(Ordering::SeqCst)
    }
}

impl KeySource for FakeKeySource {
    fn fetch(&self) -> BoxFuture<'_, Result<Vec<u8>, KeySourceError>> {
        self.fetches.fetch_add(1, Ordering::SeqCst);
        let response = self.response.lock().unwrap().clone();
        Box::pin(async move { response })
    }
}

/// A clock that moves only when the test advances it.
#[derive(Default)]
pub struct FakeClock {
    elapsed: Mutex<Duration>,
}

impl FakeClock {
    pub fn advance(&self, by: Duration) {
        *self.elapsed.lock().unwrap() += by;
    }
}

impl Clock for FakeClock {
    fn elapsed(&self) -> Duration {
        *self.elapsed.lock().unwrap()
    }
}

/// Reports the migrations as applied up to SCHEMA_VERSION.
pub struct FakeStatus;

impl SystemStatus for FakeStatus {
    fn schema_version(&self) -> BoxFuture<'_, Result<Option<i64>, StatusError>> {
        Box::pin(async { Ok(Some(SCHEMA_VERSION)) })
    }
}

pub fn settings() -> Settings {
    Settings {
        access: access::Settings {
            team_domain: TEAM_DOMAIN.into(),
            aud: AUD.into(),
        },
        public_origin: PUBLIC_ORIGIN.into(),
        revision: REVISION.into(),
    }
}

/// Alex's member ID in the fake, as the API shows it.
pub const ALEX_ID: &str = "019acb3e-0000-7000-8000-000000000001";

pub fn alex() -> MemberId {
    MemberId::from_party(PartyId::from_uuid(uuid::Uuid::parse_str(ALEX_ID).unwrap()))
}

/// The application layer as the API sees it, in memory. It knows the rules only as
/// far as the API's tests need them: before first setup, the setup email is pending
/// and everyone else denied; afterwards, the login identities decide. Errors are
/// scripted with `fail_*`. The rules themselves are tested in `app` (ADR-0036,
/// decision 17).
#[derive(Default)]
pub struct FakeApp {
    state: Mutex<FakeState>,
}

#[derive(Default)]
struct FakeState {
    household: bool,
    /// EUR unless a test says otherwise.
    currency: Option<Unit>,
    changed_currencies: Vec<(MemberId, ChangeCurrency)>,
    change_currency_error: Option<ChangeCurrencyError>,
    members: Vec<Member>,
    /// Login identities, by email.
    identities: Vec<(String, MemberId)>,
    sessions_asked: Vec<String>,
    first_setups: Vec<(String, FirstSetup)>,
    added_members: Vec<(MemberId, AddMember)>,
    counterparties: Vec<Counterparty>,
    registered: Vec<(MemberId, RegisterCounterparty)>,
    accounts: Vec<RegisteredAccount>,
    registered_accounts: Vec<(MemberId, RegisterAccount)>,
    register_account_error: Option<RegisterAccountError>,
    recorded_opening_balances: Vec<(MemberId, RecordOpeningBalance)>,
    record_opening_balance_error: Option<RecordOpeningBalanceError>,
    recorded_transactions: Vec<(MemberId, RecordTransaction)>,
    record_transaction_error: Option<RecordTransactionError>,
    /// What recording answered, in the order recorded.
    answered_transactions: Vec<RecordedTransaction>,
    /// The cursor the next page of recorded transactions answers, scripted.
    next_cursor: Option<RecordedCursor>,
    recorded_queries: Vec<RecordedTransactions>,
    recorded_unavailable: bool,
    corrected_transactions: Vec<(MemberId, CorrectTransaction)>,
    correct_transaction_error: Option<CorrectTransactionError>,
    voided_transactions: Vec<(MemberId, VoidTransaction)>,
    void_transaction_error: Option<VoidTransactionError>,
    corrected_opening_balances: Vec<(MemberId, CorrectOpeningBalance)>,
    correct_opening_balance_error: Option<CorrectOpeningBalanceError>,
    voided_opening_balances: Vec<(MemberId, VoidOpeningBalance)>,
    void_opening_balance_error: Option<VoidOpeningBalanceError>,
    first_setup_error: Option<FirstSetupError>,
    add_member_error: Option<AddMemberError>,
    register_error: Option<RegisterCounterpartyError>,
}

impl FakeApp {
    /// No household exists yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// First setup ran: Alex is the only member, mapped to the setup email; the
    /// household is in Tokyo, where it is 2026-11-29.
    pub fn with_household() -> Self {
        let app = Self::new();
        {
            let mut state = app.lock();
            state.household = true;
            state.members.push(member(alex(), "Alex"));
            state.identities.push((SETUP_EMAIL.into(), alex()));
        }
        app
    }

    /// The household counts in `currency` (S-017).
    pub fn count_in(&self, currency: Unit) {
        self.lock().currency = Some(currency);
    }

    pub fn fail_change_currency(&self, error: ChangeCurrencyError) {
        self.lock().change_currency_error = Some(error);
    }

    /// The changes of the currency the API passed on, with the acting member.
    pub fn changed_currencies(&self) -> Vec<(MemberId, ChangeCurrency)> {
        self.lock().changed_currencies.clone()
    }

    pub fn add_existing_member(&self, name: &str) -> MemberId {
        let mut state = self.lock();
        let id = next_member(state.members.len());
        state.members.push(member(id, name));
        id
    }

    /// An account registered before the test by Alex, with the next account ID. Owners
    /// and institution are named after the members and counterparties already added.
    pub fn add_existing_account(
        &self,
        name: &str,
        owners: &[(PartyId, u64, u64)],
        institution: Option<PartyId>,
    ) -> AccountId {
        let mut state = self.lock();
        let register = RegisterAccount {
            name: name.into(),
            owners: owners
                .iter()
                .map(|&(party, numerator, denominator)| iasion_app::Owner {
                    party,
                    share: iasion_app::OwnershipShare::new(numerator, denominator).unwrap(),
                })
                .collect(),
            institution,
            despite_same_name: false,
            starting_point: None,
        };
        state.push_account(alex(), &register)
    }

    pub fn fail_register_account(&self, error: RegisterAccountError) {
        self.lock().register_account_error = Some(error);
    }

    /// The account registrations the API passed on, with the acting member.
    pub fn registered_accounts(&self) -> Vec<(MemberId, RegisterAccount)> {
        self.lock().registered_accounts.clone()
    }

    /// An opening balance recorded before the test by Alex, of EUR `balance` (a decimal
    /// string) at the end of `date`, with the next opening balance ID.
    pub fn add_existing_opening_balance(
        &self,
        account: AccountId,
        date: jiff::civil::Date,
        balance: &str,
    ) -> OpeningBalanceId {
        let mut state = self.lock();
        let balance = Money::eur(balance.parse().unwrap()).unwrap();
        state.push_opening_balance(alex(), account, date, balance)
    }

    pub fn fail_record_opening_balance(&self, error: RecordOpeningBalanceError) {
        self.lock().record_opening_balance_error = Some(error);
    }

    /// The opening balances the API passed on, with the acting member.
    pub fn recorded_opening_balances(&self) -> Vec<(MemberId, RecordOpeningBalance)> {
        self.lock().recorded_opening_balances.clone()
    }

    pub fn fail_record_transaction(&self, error: RecordTransactionError) {
        self.lock().record_transaction_error = Some(error);
    }

    /// The transactions the API passed on, with the acting member (S-005, ADR-0061).
    /// The cursor the fake answers with the next page of recorded transactions.
    pub fn answer_next_cursor(&self, cursor: RecordedCursor) {
        self.lock().next_cursor = Some(cursor);
    }

    /// The queries for recorded transactions, as the API made them (ADR-0074).
    pub fn recorded_queries(&self) -> Vec<RecordedTransactions> {
        self.lock().recorded_queries.clone()
    }

    pub fn fail_transactions_recorded_by(&self) {
        self.lock().recorded_unavailable = true;
    }

    pub fn recorded_transactions(&self) -> Vec<(MemberId, RecordTransaction)> {
        self.lock().recorded_transactions.clone()
    }

    pub fn fail_correct_transaction(&self, error: CorrectTransactionError) {
        self.lock().correct_transaction_error = Some(error);
    }

    pub fn fail_void_transaction(&self, error: VoidTransactionError) {
        self.lock().void_transaction_error = Some(error);
    }

    pub fn fail_correct_opening_balance(&self, error: CorrectOpeningBalanceError) {
        self.lock().correct_opening_balance_error = Some(error);
    }

    pub fn fail_void_opening_balance(&self, error: VoidOpeningBalanceError) {
        self.lock().void_opening_balance_error = Some(error);
    }

    /// The corrections and voids the API passed on, with the acting member (S-008).
    pub fn corrected_transactions(&self) -> Vec<(MemberId, CorrectTransaction)> {
        self.lock().corrected_transactions.clone()
    }

    pub fn voided_transactions(&self) -> Vec<(MemberId, VoidTransaction)> {
        self.lock().voided_transactions.clone()
    }

    pub fn corrected_opening_balances(&self) -> Vec<(MemberId, CorrectOpeningBalance)> {
        self.lock().corrected_opening_balances.clone()
    }

    pub fn voided_opening_balances(&self) -> Vec<(MemberId, VoidOpeningBalance)> {
        self.lock().voided_opening_balances.clone()
    }

    /// The transaction last recorded, in its current version.
    pub fn last_answered_transaction(&self) -> RecordedTransaction {
        self.lock().answered_transactions.last().unwrap().clone()
    }

    pub fn account(&self, id: AccountId) -> RegisteredAccount {
        let state = self.lock();
        state
            .accounts
            .iter()
            .find(|account| account.id == id)
            .unwrap()
            .clone()
    }

    /// `account` has a flow from now on, so its opening balance cannot be voided.
    pub fn use_account(&self, account: AccountId) {
        self.lock()
            .accounts
            .iter_mut()
            .find(|known| known.id == account)
            .unwrap()
            .can_void_opening_balance = false;
    }

    /// `email` becomes a login identity of `member`, who may then sign in with it.
    pub fn add_identity(&self, email: &str, member: MemberId) {
        self.lock().identities.push((email.into(), member));
    }

    /// A counterparty registered before the test, with the next counterparty ID.
    pub fn add_existing_counterparty(&self, name: &str, kind: CounterpartyKind) -> PartyId {
        let mut state = self.lock();
        let id = next_counterparty(state.counterparties.len());
        state.counterparties.push(Counterparty {
            id,
            name: name.into(),
            kind,
        });
        id
    }

    pub fn fail_register_counterparty(&self, error: RegisterCounterpartyError) {
        self.lock().register_error = Some(error);
    }

    /// The registrations the API passed on, with the acting member.
    pub fn registered(&self) -> Vec<(MemberId, RegisterCounterparty)> {
        self.lock().registered.clone()
    }

    pub fn fail_first_setup(&self, error: FirstSetupError) {
        self.lock().first_setup_error = Some(error);
    }

    pub fn fail_add_member(&self, error: AddMemberError) {
        self.lock().add_member_error = Some(error);
    }

    /// The emails the API asked about, in order.
    pub fn sessions_asked(&self) -> Vec<String> {
        self.lock().sessions_asked.clone()
    }

    pub fn first_setups(&self) -> Vec<(String, FirstSetup)> {
        self.lock().first_setups.clone()
    }

    pub fn added_members(&self) -> Vec<(MemberId, AddMember)> {
        self.lock().added_members.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, FakeState> {
        self.state.lock().unwrap()
    }
}

impl FakeState {
    /// The party's name among the members and counterparties, as the app would join it.
    fn name_of(&self, party: PartyId) -> String {
        self.members
            .iter()
            .find(|member| member.id.party() == party)
            .map(|member| member.name.clone())
            .or_else(|| {
                self.counterparties
                    .iter()
                    .find(|counterparty| counterparty.id == party)
                    .map(|counterparty| counterparty.name.clone())
            })
            .unwrap_or_default()
    }

    fn push_account(&mut self, acting: MemberId, register: &RegisterAccount) -> AccountId {
        let id = next_account(self.accounts.len());
        let account = RegisteredAccount {
            id,
            name: register.name.trim().into(),
            owners: register
                .owners
                .iter()
                .map(|owner| AccountOwner {
                    party: owner.party,
                    name: self.name_of(owner.party),
                    share: owner.share,
                })
                .collect(),
            institution: register.institution.map(|party| AccountInstitution {
                party,
                name: self.name_of(party),
            }),
            opening_balance: None,
            can_void_opening_balance: false,
            version: version(acting),
        };
        self.accounts.push(account);
        id
    }

    /// Records an opening balance on a known account, as the app would: its
    /// checkpoint and its transaction get IDs of their own (ADR-0015). The account shows
    /// it from then on.
    fn push_opening_balance(
        &mut self,
        acting: MemberId,
        account: AccountId,
        date: jiff::civil::Date,
        balance: Money,
    ) -> OpeningBalanceId {
        let index = self
            .accounts
            .iter()
            .filter(|account| account.opening_balance.is_some())
            .count();
        let id = next_opening_balance(index);
        let opening_balance = OpeningBalance {
            id,
            account,
            date,
            balance,
            checkpoint: CheckpointId::from_uuid(
                uuid::Uuid::parse_str(&format!("019acb3e-0000-7000-c000-{:012}", index + 1))
                    .unwrap(),
            ),
            transaction: TransactionId::from_uuid(
                uuid::Uuid::parse_str(&format!("019acb3e-0000-7000-d000-{:012}", index + 1))
                    .unwrap(),
            ),
            version: version(acting),
        };
        let known = self
            .accounts
            .iter_mut()
            .find(|known| known.id == account)
            .unwrap();
        known.opening_balance = Some(opening_balance);
        known.can_void_opening_balance = true;
        id
    }
}

/// The date and balance of the opening balance a starting point gives: its balance at
/// the end of the day before its first day (ADR-0069, decision 3).
fn opening(starting_point: StartingPoint) -> (jiff::civil::Date, Money) {
    (
        starting_point.first_day.yesterday().unwrap(),
        Money::new(starting_point.balance, starting_point.unit).unwrap(),
    )
}

/// The first version of a fact the fake records, by `acting`.
fn version(acting: MemberId) -> Version {
    Version {
        number: 1,
        recorded_at: "2026-11-29T03:00:00Z".parse().unwrap(),
        recorded_by: acting,
    }
}

fn member(id: MemberId, name: &str) -> Member {
    Member {
        id,
        name: name.into(),
        kind: PartyKind::NaturalPerson,
    }
}

/// The version of the fake's household: from first setup, by Alex.
pub fn household_version() -> Version {
    Version {
        number: 1,
        recorded_at: "2026-11-28T03:00:00Z".parse().unwrap(),
        recorded_by: alex(),
    }
}

/// The fake's household in `currency`, at `version`.
pub fn household_in(currency: Unit, version: Version) -> Household {
    Household {
        id: iasion_app::HouseholdId::from_uuid(uuid::Uuid::from_u128(1)),
        time_zone: tokyo(),
        currency,
        boundary: vec![alex().party()],
        opening_party: PartyId::from_uuid(uuid::Uuid::from_u128(2)),
        version,
    }
}

/// The ID of the member added as number `index + 1`, Alex being the first, as the API
/// shows it.
pub fn member_id(index: usize) -> String {
    format!("019acb3e-0000-7000-8000-{:012}", index + 1)
}

fn next_member(index: usize) -> MemberId {
    MemberId::from_party(PartyId::from_uuid(
        uuid::Uuid::parse_str(&member_id(index)).unwrap(),
    ))
}

/// The ID of the account registered as number `index + 1`, as the API shows it.
pub fn account_id(index: usize) -> String {
    format!("019acb3e-0000-7000-a000-{:012}", index + 1)
}

fn next_account(index: usize) -> AccountId {
    AccountId::from_uuid(uuid::Uuid::parse_str(&account_id(index)).unwrap())
}

/// The ID of the opening balance recorded as number `index + 1`, as the API shows it.
pub fn opening_balance_id(index: usize) -> String {
    format!("019acb3e-0000-7000-b000-{:012}", index + 1)
}

fn next_opening_balance(index: usize) -> OpeningBalanceId {
    OpeningBalanceId::from_uuid(uuid::Uuid::parse_str(&opening_balance_id(index)).unwrap())
}

/// The ID of the counterparty registered as number `index + 1`, as the API shows it.
pub fn counterparty_id(index: usize) -> String {
    format!("019acb3e-0000-7000-9000-{:012}", index + 1)
}

fn next_counterparty(index: usize) -> PartyId {
    PartyId::from_uuid(uuid::Uuid::parse_str(&counterparty_id(index)).unwrap())
}

/// The ID of the implicit account of the counterparty registered as number
/// `index + 1`, as the API shows it.
pub fn implicit_account_id(index: usize) -> String {
    format!("019acb3e-0000-7000-e000-{:012}", index + 1)
}

/// The ID of the transaction recorded as number `index + 1`, as the API shows it.
pub fn transaction_id(index: usize) -> String {
    format!("019acb3e-0000-7000-f000-{:012}", index + 1)
}

/// The ID of flow number `flow + 1` of the transaction recorded as number
/// `transaction + 1`, as the API shows it.
pub fn flow_id(transaction: usize, flow: usize) -> String {
    format!(
        "019acb3e-0000-7000-f{:03}-{:012}",
        flow + 1,
        transaction + 1
    )
}

fn tokyo() -> TimeZone {
    TimeZone::from_name("Asia/Tokyo").unwrap()
}

impl Application for FakeApp {
    fn session(&self, email: String) -> BoxFuture<'_, Result<Session, Unavailable>> {
        let mut state = self.lock();
        state.sessions_asked.push(email.clone());
        let session = if !state.household {
            if email == SETUP_EMAIL {
                Session::FirstSetupPending
            } else {
                Session::Denied
            }
        } else {
            match state.identities.iter().find(|(known, _)| *known == email) {
                Some((_, id)) => Session::Member(SignedIn {
                    member: state
                        .members
                        .iter()
                        .find(|member| member.id == *id)
                        .unwrap()
                        .clone(),
                    time_zone: tokyo(),
                    today: jiff::civil::date(2026, 11, 29),
                    currency: state.currency.unwrap_or(Unit::Eur),
                    household_version: household_version(),
                }),
                None => Session::Denied,
            }
        };
        Box::pin(async move { Ok(session) })
    }

    fn first_setup(
        &self,
        email: String,
        setup: FirstSetup,
    ) -> BoxFuture<'_, Result<MemberId, FirstSetupError>> {
        let mut state = self.lock();
        state.first_setups.push((email.clone(), setup.clone()));
        let result = match state.first_setup_error.take() {
            Some(error) => Err(error),
            None if state.household => Err(FirstSetupError::HouseholdExists),
            None => {
                state.household = true;
                state.members.push(member(alex(), setup.member_name.trim()));
                state.identities.push((email, alex()));
                Ok(alex())
            }
        };
        Box::pin(async move { result })
    }

    fn change_currency(
        &self,
        acting: MemberId,
        change: ChangeCurrency,
    ) -> BoxFuture<'_, Result<Household, ChangeCurrencyError>> {
        let mut state = self.lock();
        state.changed_currencies.push((acting, change.clone()));
        let result = match state.change_currency_error.take() {
            Some(error) => Err(error),
            None => {
                state.currency = Unit::from_code(&change.currency);
                Ok(household_in(
                    state.currency.unwrap(),
                    Version {
                        number: change.version + 1,
                        recorded_by: acting,
                        ..household_version()
                    },
                ))
            }
        };
        Box::pin(async move { result })
    }

    fn add_member(
        &self,
        acting: MemberId,
        add: AddMember,
    ) -> BoxFuture<'_, Result<MemberId, AddMemberError>> {
        let mut state = self.lock();
        state.added_members.push((acting, add.clone()));
        let result = match state.add_member_error.take() {
            Some(error) => Err(error),
            None => {
                let id = next_member(state.members.len());
                state.members.push(member(id, add.name.trim()));
                Ok(id)
            }
        };
        Box::pin(async move { result })
    }

    fn members(&self) -> BoxFuture<'_, Result<Vec<Member>, Unavailable>> {
        let members = self.lock().members.clone();
        Box::pin(async move { Ok(members) })
    }

    fn register_counterparty(
        &self,
        acting: MemberId,
        counterparty: RegisterCounterparty,
    ) -> BoxFuture<'_, Result<PartyId, RegisterCounterpartyError>> {
        let mut state = self.lock();
        state.registered.push((acting, counterparty.clone()));
        let result = match state.register_error.take() {
            Some(error) => Err(error),
            None => {
                let id = next_counterparty(state.counterparties.len());
                state.counterparties.push(Counterparty {
                    id,
                    name: counterparty.name.trim().into(),
                    kind: counterparty.kind,
                });
                Ok(id)
            }
        };
        Box::pin(async move { result })
    }

    fn counterparties(&self) -> BoxFuture<'_, Result<Vec<Counterparty>, Unavailable>> {
        let counterparties = self.lock().counterparties.clone();
        Box::pin(async move { Ok(counterparties) })
    }

    fn register_account(
        &self,
        acting: MemberId,
        account: RegisterAccount,
    ) -> BoxFuture<'_, Result<AccountId, RegisterAccountError>> {
        let mut state = self.lock();
        state.registered_accounts.push((acting, account.clone()));
        let result = match state.register_account_error.take() {
            Some(error) => Err(error),
            None => {
                let id = state.push_account(acting, &account);
                // Registered with its starting point: the account shows it from the start.
                if let Some(starting_point) = account.starting_point {
                    let (date, balance) = opening(starting_point);
                    state.push_opening_balance(acting, id, date, balance);
                }
                Ok(id)
            }
        };
        Box::pin(async move { result })
    }

    fn accounts(&self) -> BoxFuture<'_, Result<Vec<RegisteredAccount>, Unavailable>> {
        let accounts = self.lock().accounts.clone();
        Box::pin(async move { Ok(accounts) })
    }

    /// Knows only that an account must exist and takes one opening balance; the other
    /// rules are scripted with `fail_record_opening_balance`.
    fn record_opening_balance(
        &self,
        acting: MemberId,
        command: RecordOpeningBalance,
    ) -> BoxFuture<'_, Result<OpeningBalanceId, RecordOpeningBalanceError>> {
        let mut state = self.lock();
        state
            .recorded_opening_balances
            .push((acting, command.clone()));
        let result = match state.record_opening_balance_error.take() {
            Some(error) => Err(error),
            None => match state
                .accounts
                .iter()
                .find(|account| account.id == command.account)
            {
                None => Err(RecordOpeningBalanceError::UnknownAccount),
                Some(RegisteredAccount {
                    opening_balance: Some(existing),
                    ..
                }) => Err(RecordOpeningBalanceError::OpeningBalanceExists {
                    opening_balance: existing.id,
                }),
                Some(_) => {
                    let (date, balance) = opening(command.starting_point);
                    Ok(state.push_opening_balance(acting, command.account, date, balance))
                }
            },
        };
        Box::pin(async move { result })
    }

    /// Knows only that the accounts and counterparties named must exist; the other rules
    /// are scripted with `fail_record_transaction`. Each flow is answered as entered, a
    /// counterparty standing for its implicit account (ADR-0013). The valid time is passed
    /// through as given.
    fn record_transaction(
        &self,
        acting: MemberId,
        command: RecordTransaction,
    ) -> BoxFuture<'_, Result<RecordedTransaction, RecordTransactionError>> {
        let mut state = self.lock();
        state.recorded_transactions.push((acting, command.clone()));
        let index = state.recorded_transactions.len() - 1;
        let result = match state.record_transaction_error.take() {
            Some(error) => Err(error),
            None => state.recorded(acting, index, command),
        };
        if let Ok(recorded) = &result {
            state.answered_transactions.push(recorded.clone());
        }
        Box::pin(async move { result })
    }

    /// What was recorded through the fake by the queried member, latest first, at most
    /// `limit`, with the scripted cursor. Paging itself is the app's (ADR-0074).
    fn transactions_recorded_by(
        &self,
        query: RecordedTransactions,
    ) -> BoxFuture<'_, Result<TransactionPage, Unavailable>> {
        let mut state = self.lock();
        state.recorded_queries.push(query.clone());
        let result = if state.recorded_unavailable {
            Err(Unavailable)
        } else {
            let transactions = state
                .answered_transactions
                .iter()
                .rev()
                .filter(|transaction| transaction.version.recorded_by == query.recorded_by)
                .take(query.limit as usize)
                .cloned()
                .collect();
            Ok(TransactionPage {
                transactions,
                next: state.next_cursor,
            })
        };
        Box::pin(async move { result })
    }

    /// Knows only that the transaction must have been recorded through the fake; the other
    /// rules are scripted with `fail_correct_transaction`. Replaces what it answered by the
    /// next version, whose flows have the IDs continued.
    fn correct_transaction(
        &self,
        acting: MemberId,
        command: CorrectTransaction,
    ) -> BoxFuture<'_, Result<RecordedTransaction, CorrectTransactionError>> {
        let mut state = self.lock();
        state.corrected_transactions.push((acting, command.clone()));
        let index = state
            .answered_transactions
            .iter()
            .position(|known| known.id == command.transaction);
        let result = match (state.correct_transaction_error.take(), index) {
            (Some(error), _) => Err(error),
            (None, None) => Err(CorrectTransactionError::UnknownTransaction),
            (None, Some(index)) => {
                let continued: Vec<Option<FlowId>> =
                    command.flows.iter().map(|flow| flow.continues).collect();
                let recording = RecordTransaction {
                    valid_time: command.valid_time,
                    flows: command
                        .flows
                        .into_iter()
                        .map(|corrected| corrected.flow)
                        .collect(),
                    note: command.note,
                };
                state
                    .recorded(acting, index, recording)
                    .map(|mut corrected| {
                        for (flow, id) in corrected.flows.iter_mut().zip(continued) {
                            flow.id = id.unwrap_or(flow.id);
                        }
                        corrected.version.number = command.version + 1;
                        state.answered_transactions[index] = corrected.clone();
                        corrected
                    })
                    .map_err(CorrectTransactionError::Rejected)
            }
        };
        Box::pin(async move { result })
    }

    /// As [`correct_transaction`](Self::correct_transaction): the transaction is gone from
    /// what the fake lists.
    fn void_transaction(
        &self,
        acting: MemberId,
        command: VoidTransaction,
    ) -> BoxFuture<'_, Result<(), VoidTransactionError>> {
        let mut state = self.lock();
        state.voided_transactions.push((acting, command));
        let index = state
            .answered_transactions
            .iter()
            .position(|known| known.id == command.transaction);
        let result = match (state.void_transaction_error.take(), index) {
            (Some(error), _) => Err(error),
            (None, None) => Err(VoidTransactionError::UnknownTransaction),
            (None, Some(index)) => {
                state.answered_transactions.remove(index);
                Ok(())
            }
        };
        Box::pin(async move { result })
    }

    /// Knows only that the opening balance must exist; the other rules are scripted with
    /// `fail_correct_opening_balance`.
    fn correct_opening_balance(
        &self,
        acting: MemberId,
        command: CorrectOpeningBalance,
    ) -> BoxFuture<'_, Result<RegisteredAccount, CorrectOpeningBalanceError>> {
        let mut state = self.lock();
        state
            .corrected_opening_balances
            .push((acting, command.clone()));
        let error = state.correct_opening_balance_error.take();
        let result = match (error, state.account_opened_by(command.opening_balance)) {
            (Some(error), _) => Err(error),
            (None, None) => Err(CorrectOpeningBalanceError::UnknownOpeningBalance),
            (None, Some(account)) => {
                let (date, balance) = opening(command.starting_point);
                let current = account.opening_balance.as_mut().unwrap();
                current.date = date;
                current.balance = balance;
                current.version = version(acting);
                current.version.number = command.version + 1;
                Ok(account.clone())
            }
        };
        Box::pin(async move { result })
    }

    fn void_opening_balance(
        &self,
        acting: MemberId,
        command: VoidOpeningBalance,
    ) -> BoxFuture<'_, Result<RegisteredAccount, VoidOpeningBalanceError>> {
        let mut state = self.lock();
        state.voided_opening_balances.push((acting, command));
        let error = state.void_opening_balance_error.take();
        let result = match (error, state.account_opened_by(command.opening_balance)) {
            (Some(error), _) => Err(error),
            (None, None) => Err(VoidOpeningBalanceError::UnknownOpeningBalance),
            (None, Some(account)) => {
                account.opening_balance = None;
                account.can_void_opening_balance = false;
                Ok(account.clone())
            }
        };
        Box::pin(async move { result })
    }
}

impl FakeState {
    /// The account whose current opening balance is `id`.
    fn account_opened_by(&mut self, id: OpeningBalanceId) -> Option<&mut RegisteredAccount> {
        self.accounts.iter_mut().find(|account| {
            account
                .opening_balance
                .as_ref()
                .is_some_and(|known| known.id == id)
        })
    }

    /// The transaction the fake records for `command`, its `index`th.
    fn recorded(
        &self,
        acting: MemberId,
        index: usize,
        command: RecordTransaction,
    ) -> Result<RecordedTransaction, RecordTransactionError> {
        let id = |text: String| uuid::Uuid::parse_str(&text).unwrap();
        let place = |flow: usize, end: End| Place { flow, end };
        let side = |endpoint: Endpoint, at: Place| match endpoint {
            Endpoint::Account(account) => self
                .accounts
                .iter()
                .find(|known| known.id == account)
                .map(|known| TransactionAccount::Registered {
                    id: known.id,
                    name: known.name.clone(),
                })
                .ok_or(RecordTransactionError::UnknownAccount { at, account }),
            Endpoint::Counterparty(party) => self
                .counterparties
                .iter()
                .position(|known| known.id == party)
                .map(|position| TransactionAccount::Implicit {
                    id: AccountId::from_uuid(id(implicit_account_id(position))),
                    party,
                    name: Some(self.counterparties[position].name.clone()),
                })
                .ok_or(RecordTransactionError::UnknownParty { at, party }),
        };
        let mut flows = Vec::new();
        for (n, flow) in command.flows.into_iter().enumerate() {
            flows.push(RecordedFlow {
                id: FlowId::from_uuid(id(flow_id(index, n))),
                from: side(flow.from, place(n, End::From))?,
                to: side(flow.to, place(n, End::To))?,
                // The app tells whole cents from the range; the fake needs neither.
                amount: Money::new(flow.amount, flow.unit)
                    .map_err(|_| RecordTransactionError::NotWholeMinorUnits { flow: n })?,
            });
        }
        let valid_time = command.valid_time;
        Ok(RecordedTransaction {
            id: TransactionId::from_uuid(id(transaction_id(index))),
            valid_time,
            note: command.note,
            flows,
            version: version(acting),
        })
    }
}

/// The API as `server` starts it: keys fetched once at startup, at clock time zero.
pub struct TestApi {
    pub router: Router,
    pub keys: Arc<Keys>,
    pub source: Arc<FakeKeySource>,
    pub clock: Arc<FakeClock>,
    pub app: Arc<FakeApp>,
}

impl TestApi {
    /// Started with a key source serving KEY_A, before first setup.
    pub async fn start() -> Self {
        Self::start_with_app(FakeApp::new()).await
    }

    /// Started with a key source serving KEY_A, on `app`.
    pub async fn start_with_app(app: FakeApp) -> Self {
        Self::start_on(
            settings(),
            FakeKeySource::serving(certs(&[&KEY_A])),
            Arc::new(app),
        )
        .await
    }

    /// Started with `source`; the startup fetch may fail, as it does in production.
    pub async fn start_with(settings: Settings, source: Arc<FakeKeySource>) -> Self {
        Self::start_on(settings, source, Arc::new(FakeApp::new())).await
    }

    async fn start_on(settings: Settings, source: Arc<FakeKeySource>, app: Arc<FakeApp>) -> Self {
        let clock = Arc::new(FakeClock::default());
        let keys = Arc::new(Keys::new(source.clone(), clock.clone()));
        let _ = keys.refresh().await;
        let router = router(settings, keys.clone(), Arc::new(FakeStatus), app.clone());
        Self {
            router,
            keys,
            source,
            clock,
            app,
        }
    }

    pub async fn send(&self, request: Request<Body>) -> Reply {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        Reply {
            status,
            headers,
            body: String::from_utf8(bytes.to_vec()).unwrap(),
        }
    }

    /// `GET /api/session` with `token` in the Access header.
    pub async fn session(&self, token: &str) -> Reply {
        self.send(
            get_session()
                .header(access::TOKEN_HEADER, token)
                .body(Body::empty())
                .unwrap(),
        )
        .await
    }
}

pub fn get_session() -> http::request::Builder {
    Request::get("/api/session")
}

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap()
    }

    /// Asserts a problem response (RFC 9457, ADR-0036, decision 9) of `type`.
    pub fn assert_problem(&self, status: StatusCode, problem_type: &str) {
        assert_eq!(self.status, status, "body: {}", self.body);
        assert_eq!(
            self.headers.get(http::header::CONTENT_TYPE).unwrap(),
            iasion_api::problem::CONTENT_TYPE
        );
        let body = self.json();
        assert_eq!(body["type"], problem_type);
        assert_eq!(body["status"], status.as_u16());
        assert!(body["title"].is_string());
    }
}

/// Captures what the code under test logs on this thread while the returned guard
/// lives.
///
/// One global subscriber, installed once, writes each line to the buffer of the thread
/// that logged it. A subscriber per test (`set_default`) is not enough: tracing caches
/// per call site whether anyone listens, and a test on another thread without a
/// subscriber can leave that cache saying no one does. `#[tokio::test]` runs each test
/// on a thread of its own, so the buffers never mix.
pub fn capture_logs() -> (Logs, CaptureGuard) {
    static INSTALL: std::sync::Once = std::sync::Once::new();
    INSTALL.call_once(|| {
        let subscriber = tracing_subscriber::fmt()
            .with_writer(ThreadWriter)
            .with_ansi(false)
            .with_max_level(tracing::Level::TRACE)
            .finish();
        tracing::subscriber::set_global_default(subscriber).unwrap();
    });
    let logs = Logs::default();
    CAPTURE.with(|capture| *capture.borrow_mut() = Some(logs.clone()));
    (logs, CaptureGuard)
}

thread_local! {
    static CAPTURE: std::cell::RefCell<Option<Logs>> = const { std::cell::RefCell::new(None) };
}

/// Stops capturing on this thread when dropped.
pub struct CaptureGuard;

impl Drop for CaptureGuard {
    fn drop(&mut self) {
        CAPTURE.with(|capture| *capture.borrow_mut() = None);
    }
}

#[derive(Clone, Default)]
pub struct Logs(Arc<Mutex<Vec<u8>>>);

impl Logs {
    pub fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

/// Writes to the capturing buffer of the current thread, or nowhere.
struct ThreadWriter;

impl io::Write for ThreadWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        CAPTURE.with(|capture| {
            if let Some(Logs(buffer)) = capture.borrow().as_ref() {
                buffer.lock().unwrap().extend_from_slice(buf);
            }
        });
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for ThreadWriter {
    type Writer = ThreadWriter;

    fn make_writer(&'a self) -> Self::Writer {
        ThreadWriter
    }
}
