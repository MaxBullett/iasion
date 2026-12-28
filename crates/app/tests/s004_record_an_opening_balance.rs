//! S-004: Record an opening balance
//! (`docs/stories/s-004-record-an-opening-balance.md`), through the application layer
//! (ADR-0034, decision 13), on a fresh database as the application role.
//!
//! Each test names the acceptance criterion it covers, or the ADR or rule it verifies.
//! "Shown as having no starting point, with a way to record one" is the frontend's;
//! here, the accounts list and the derived position say "unknown", never zero. How in
//! and out shows the opening party's flows is S-013's; here, they do not count.
//!
//! Registering an account can record its starting point in the same step: from a
//! balance, from its opening day, or later (no opening balance). The rules of S-003
//! for the account itself are in `s003_register_an_account.rs`.
//!
//! Today: the support clock says noon UTC on 2026-11-28 and the household's time zone
//! is Asia/Tokyo, so today is 2026-11-28 (ADR-0030).

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use iasion_app::{
    AccountId, AddMember, CounterpartyKind, FirstSetup, MemberId, Money, OpeningBalance,
    OpeningBalanceId, Owner, OwnershipShare, PartyId, PgApp, RecordOpeningBalance,
    RecordOpeningBalanceError, RegisterAccount, RegisterAccountError, RegisterCounterparty,
    RegisteredAccount, StartingPoint, Unit, ValidTime,
};
use jiff::civil::{Date, date};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use support::*;

/// The reference household (`fixtures/README.md`): members Alex and Sam, Example Bank,
/// the joint current account (Alex 1/2, Sam 1/2, at Example Bank) and Alex's cash
/// wallet.
struct Household {
    alex: MemberId,
    sam: MemberId,
    bank: PartyId,
    joint: AccountId,
    wallet: AccountId,
}

async fn set_up(app: &PgApp) -> Household {
    set_up_in(app, "Asia/Tokyo").await
}

async fn set_up_in(app: &PgApp, time_zone: &str) -> Household {
    let alex = app
        .first_setup(
            SETUP_EMAIL.into(),
            FirstSetup {
                member_name: "Alex".into(),
                time_zone: time_zone.into(),
                currency: "EUR".into(),
            },
        )
        .await
        .unwrap();
    let sam = app
        .add_member(
            alex,
            AddMember {
                name: "Sam".into(),
                despite_same_name: false,
            },
        )
        .await
        .unwrap();
    let bank = counterparty(app, alex, "Example Bank", CounterpartyKind::Institution).await;
    let joint = register(
        app,
        alex,
        "Joint current account",
        vec![owner(alex.party(), 1, 2), owner(sam.party(), 1, 2)],
        Some(bank),
    )
    .await;
    let wallet = register(
        app,
        alex,
        "Alex's cash wallet",
        vec![owner(alex.party(), 1, 1)],
        None,
    )
    .await;
    Household {
        alex,
        sam,
        bank,
        joint,
        wallet,
    }
}

async fn counterparty(
    app: &PgApp,
    acting: MemberId,
    name: &str,
    kind: CounterpartyKind,
) -> PartyId {
    app.register_counterparty(
        acting,
        RegisterCounterparty {
            name: name.into(),
            kind,
            despite_same_name: false,
        },
    )
    .await
    .unwrap()
}

fn owner(party: PartyId, numerator: u64, denominator: u64) -> Owner {
    Owner {
        party,
        share: OwnershipShare::new(numerator, denominator).unwrap(),
    }
}

async fn register(
    app: &PgApp,
    acting: MemberId,
    name: &str,
    owners: Vec<Owner>,
    institution: Option<PartyId>,
) -> AccountId {
    app.register_account(
        acting,
        RegisterAccount {
            name: name.into(),
            owners,
            institution,
            despite_same_name: false,
            starting_point: None,
        },
    )
    .await
    .unwrap()
}

/// "Mortgage" at Example Bank, Alex and Sam half each.
async fn mortgage(app: &PgApp, household: &Household) -> AccountId {
    register(
        app,
        household.alex,
        "Mortgage",
        vec![
            owner(household.alex.party(), 1, 2),
            owner(household.sam.party(), 1, 2),
        ],
        Some(household.bank),
    )
    .await
}

/// The implicit account of `party`: exactly one for a party outside the boundary
/// (ADR-0013).
async fn implicit_account(app: &PgApp, party: PartyId) -> AccountId {
    let accounts = app.implicit_accounts(party).await.unwrap();
    assert_eq!(accounts.len(), 1);
    accounts[0].id
}

/// The implicit account of the household's opening party (ADR-0011).
async fn opening_account(app: &PgApp) -> AccountId {
    let opening = app.household().await.unwrap().unwrap().opening_party;
    implicit_account(app, opening).await
}

fn eur(text: &str) -> Money {
    Money::eur(text.parse().unwrap()).unwrap()
}

/// "From a day": tracked from `first_day`, with `balance` at its start (ADR-0069).
fn from_day(account: AccountId, first_day: Date, balance: &str) -> RecordOpeningBalance {
    RecordOpeningBalance {
        account,
        starting_point: starting_point(first_day, balance),
    }
}

fn starting_point(first_day: Date, balance: &str) -> StartingPoint {
    StartingPoint {
        first_day,
        // A decimal (ADR-0033, decision 11), inferred from the command's field type:
        // iasion-app does not depend on rust_decimal directly.
        balance: balance.parse().unwrap(),
        unit: Unit::Eur,
    }
}

/// The balance at the end of `date`: tracked from the day after (ADR-0069, decision 3).
fn existing(account: AccountId, date: Date, balance: &str) -> RecordOpeningBalance {
    from_day(account, date.tomorrow().unwrap(), balance)
}

/// A new account opened on `opened_on`: tracked from that day, at 0.00 (ADR-0069).
fn new_account(account: AccountId, opened_on: Date) -> RecordOpeningBalance {
    from_day(account, opened_on, "0.00")
}

/// The date of the criteria: EUR 2,450.00 for the end of 2026-09-30.
fn september_30() -> Date {
    date(2026, 9, 30)
}

/// Today with the support clock in Asia/Tokyo.
fn today() -> Date {
    date(2026, 11, 28)
}

/// The account has no opening balance, its derived position is unknown, and the
/// opening party's implicit account holds `opening_position` as of today: a rejected
/// recording wrote nothing.
async fn assert_no_opening_balance(app: &PgApp, account: AccountId, opening_position: &str) {
    assert_eq!(app.opening_balance(account).await.unwrap(), None);
    assert_eq!(app.derived_position(account, today()).await.unwrap(), None);
    let opening = opening_account(app).await;
    assert_eq!(
        app.derived_position(opening, today()).await.unwrap(),
        Some(eur(opening_position))
    );
}

fn listed(accounts: &[RegisteredAccount], id: AccountId) -> &RegisteredAccount {
    accounts.iter().find(|account| account.id == id).unwrap()
}

// --- Recording ----------------------------------------------------------------------

/// Given an account without an opening balance, when I record an opening balance of
/// EUR 2,450.00 for the end of 2026-09-30, then the derived position at 2026-09-30 is
/// EUR 2,450.00. The day before, the account is not tracked: unknown, never zero
/// (ADR-0007, ADR-0014).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_opening_balance_is_the_derived_position_at_its_date(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let id = app
        .record_opening_balance(
            household.alex,
            existing(household.joint, september_30(), "2450.00"),
        )
        .await
        .unwrap();

    let opening_balance = app.opening_balance(household.joint).await.unwrap().unwrap();
    assert_eq!(opening_balance.id, id);
    assert_eq!(opening_balance.account, household.joint);
    assert_eq!(opening_balance.date, september_30());
    assert_eq!(opening_balance.balance, eur("2450.00"));
    // Stored as entered, in whole cents: the API states it with two decimals.
    assert_eq!(opening_balance.balance.amount().to_string(), "2450.00");
    assert_eq!(
        app.derived_position(household.joint, september_30())
            .await
            .unwrap(),
        Some(eur("2450.00"))
    );
    assert_eq!(
        app.derived_position(household.joint, date(2026, 9, 29))
            .await
            .unwrap(),
        None
    );
    // Later dates without other flows: the same position.
    assert_eq!(
        app.derived_position(household.joint, today())
            .await
            .unwrap(),
        Some(eur("2450.00"))
    );
}

/// Given an account with an opening balance, when I record a second one, then it is
/// rejected (ADR-0015, decision 4), naming the first. The first is unchanged. Changing
/// it is a correction, S-008.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_second_opening_balance_is_rejected_naming_the_first(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let first = app
        .record_opening_balance(
            household.alex,
            existing(household.joint, september_30(), "2450.00"),
        )
        .await
        .unwrap();
    let before = app.opening_balance(household.joint).await.unwrap();

    let as_existing = app
        .record_opening_balance(
            household.sam,
            existing(household.joint, date(2026, 10, 31), "1200.00"),
        )
        .await;
    let as_new = app
        .record_opening_balance(
            household.sam,
            new_account(household.joint, date(2026, 10, 15)),
        )
        .await;

    for rejected in [as_existing, as_new] {
        assert_eq!(
            rejected,
            Err(RecordOpeningBalanceError::OpeningBalanceExists {
                opening_balance: first
            })
        );
    }
    assert_eq!(app.opening_balance(household.joint).await.unwrap(), before);
    assert_eq!(
        app.derived_position(household.joint, today())
            .await
            .unwrap(),
        Some(eur("2450.00"))
    );
    let opening = opening_account(&app).await;
    assert_eq!(
        app.derived_position(opening, today()).await.unwrap(),
        Some(eur("-2450.00"))
    );
}

/// At most one opening balance per account, not per household: another account still
/// takes one (ADR-0015, decision 4).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn each_account_takes_its_own_opening_balance(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let joint = app
        .record_opening_balance(
            household.alex,
            existing(household.joint, september_30(), "2450.00"),
        )
        .await
        .unwrap();

    let wallet = app
        .record_opening_balance(
            household.alex,
            existing(household.wallet, september_30(), "85.50"),
        )
        .await
        .unwrap();

    assert_ne!(joint, wallet);
    assert_eq!(
        app.derived_position(household.wallet, september_30())
            .await
            .unwrap(),
        Some(eur("85.50"))
    );
    let opening = opening_account(&app).await;
    assert_eq!(
        app.derived_position(opening, september_30()).await.unwrap(),
        Some(eur("-2535.50"))
    );
}

/// Given counterparty "ACME GmbH", when I record an opening balance on its implicit
/// account, then it is rejected: implicit accounts never take one (ADR-0056).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_counterpartys_implicit_account_takes_no_opening_balance(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let acme = counterparty(
        &app,
        household.alex,
        "ACME GmbH",
        CounterpartyKind::LegalEntity,
    )
    .await;
    let acmes = implicit_account(&app, acme).await;

    let as_existing = app
        .record_opening_balance(household.alex, existing(acmes, september_30(), "2450.00"))
        .await;
    let as_new = app
        .record_opening_balance(household.alex, new_account(acmes, date(2026, 10, 15)))
        .await;

    for rejected in [as_existing, as_new] {
        assert_eq!(rejected, Err(RecordOpeningBalanceError::ImplicitAccount));
    }
    assert_eq!(app.opening_balance(acmes).await.unwrap(), None);
    // An implicit account needs no opening balance (ADR-0013): its position is the
    // sum of its flows, and nothing was recorded on it.
    assert_eq!(
        app.derived_position(acmes, today()).await.unwrap(),
        Some(eur("0.00"))
    );
    let opening = opening_account(&app).await;
    assert_eq!(
        app.derived_position(opening, today()).await.unwrap(),
        Some(eur("0.00"))
    );
}

/// The same for the opening party's own implicit account: a system party's implicit
/// account is an implicit account too (ADR-0056, decision 3).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_opening_partys_implicit_account_takes_no_opening_balance(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let opening = opening_account(&app).await;

    let rejected = app
        .record_opening_balance(household.alex, existing(opening, september_30(), "2450.00"))
        .await;

    assert_eq!(rejected, Err(RecordOpeningBalanceError::ImplicitAccount));
    assert_eq!(app.opening_balance(opening).await.unwrap(), None);
    assert_eq!(
        app.derived_position(opening, today()).await.unwrap(),
        Some(eur("0.00"))
    );
}

/// Given a new account opened on 2026-10-15, when I record its starting point as "new
/// account", then an opening balance of EUR 0.00 is recorded for the end of 2026-10-14
/// (ADR-0015, decision 2). Before that, the account is not tracked.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_new_account_opens_with_zero_the_day_before(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let id = app
        .record_opening_balance(
            household.alex,
            new_account(household.wallet, date(2026, 10, 15)),
        )
        .await
        .unwrap();

    let opening_balance = app
        .opening_balance(household.wallet)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(opening_balance.id, id);
    assert_eq!(opening_balance.date, date(2026, 10, 14));
    assert_eq!(opening_balance.balance, eur("0.00"));
    assert_eq!(opening_balance.balance.amount().to_string(), "0.00");
    assert_eq!(
        app.derived_position(household.wallet, date(2026, 10, 14))
            .await
            .unwrap(),
        Some(eur("0.00"))
    );
    assert_eq!(
        app.derived_position(household.wallet, date(2026, 10, 13))
            .await
            .unwrap(),
        None
    );
    // The one flow that may be zero (ADR-0013, decision 1).
    let transaction = app
        .transaction(opening_balance.transaction)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(transaction.valid_time, ValidTime::Date(date(2026, 10, 14)));
    assert_eq!(transaction.flows.len(), 1);
    assert_eq!(transaction.flows[0].amount, eur("0.00"));
}

/// Given an account without an opening balance, when I view the accounts, then it is
/// shown as having no starting point, not as zero: the accounts list has no opening
/// balance for it, and its derived position is unknown at every date (ADR-0007,
/// ADR-0015, decision 1).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_account_without_an_opening_balance_is_unknown_not_zero(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let accounts = app.accounts().await.unwrap();

    for account in [household.joint, household.wallet] {
        assert_eq!(listed(&accounts, account).opening_balance, None);
        assert_eq!(app.opening_balance(account).await.unwrap(), None);
        for as_of in [september_30(), today(), date(2030, 1, 1)] {
            assert_eq!(app.derived_position(account, as_of).await.unwrap(), None);
        }
    }
}

/// The accounts list carries each account's opening balance, the same one
/// `opening_balance` answers, and none for an account without one.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_accounts_list_carries_the_opening_balance(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    app.record_opening_balance(
        household.alex,
        existing(household.joint, september_30(), "2450.00"),
    )
    .await
    .unwrap();

    let accounts = app.accounts().await.unwrap();

    let joint = listed(&accounts, household.joint);
    let opening_balance = app.opening_balance(household.joint).await.unwrap();
    assert!(opening_balance.is_some());
    assert_eq!(joint.opening_balance, opening_balance);
    assert_eq!(listed(&accounts, household.wallet).opening_balance, None);
}

/// Given an opening balance of EUR 2,450.00, then it is stored as a checkpoint and a
/// transaction with one flow of EUR 2,450.00 from the opening party's implicit account to
/// the account, and the derived position is what arrived minus what left (ADR-0011,
/// ADR-0013, ADR-0014, ADR-0015, decision 3).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_opening_balance_is_a_checkpoint_and_a_transaction_of_one_flow(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let opening = opening_account(&app).await;

    app.record_opening_balance(
        household.alex,
        existing(household.joint, september_30(), "2450.00"),
    )
    .await
    .unwrap();

    let opening_balance = app.opening_balance(household.joint).await.unwrap().unwrap();
    let checkpoint = app
        .checkpoint(opening_balance.checkpoint)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(checkpoint.id, opening_balance.checkpoint);
    assert_eq!(checkpoint.account, household.joint);
    assert_eq!(checkpoint.date, september_30());
    assert_eq!(checkpoint.balance, eur("2450.00"));

    let transaction = app
        .transaction(opening_balance.transaction)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(transaction.id, opening_balance.transaction);
    assert_eq!(transaction.valid_time, ValidTime::Date(september_30()));
    let flows: Vec<(AccountId, AccountId, Money)> = transaction
        .flows
        .iter()
        .map(|flow| (flow.from, flow.to, flow.amount))
        .collect();
    assert_eq!(flows, vec![(opening, household.joint, eur("2450.00"))]);

    for (account, position) in [(household.joint, "2450.00"), (opening, "-2450.00")] {
        assert_eq!(
            app.derived_position(account, september_30()).await.unwrap(),
            Some(eur(position))
        );
    }
}

/// Given an opening balance, then its flow counts as neither in nor out: it comes from a
/// system party's account (ADR-0011; ADR-0013, decision 7).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_opening_balance_is_neither_in_nor_out(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    app.record_opening_balance(
        household.alex,
        existing(household.joint, september_30(), "2450.00"),
    )
    .await
    .unwrap();
    let opening_balance = app.opening_balance(household.joint).await.unwrap().unwrap();

    let counted = app
        .in_and_out_flows(opening_balance.transaction)
        .await
        .unwrap();

    assert_eq!(counted, vec![]);
}

/// Given a household is created, then exactly one opening party exists for it, with
/// one implicit account. Every opening balance's flow comes from that account;
/// recording opening balances creates no other opening party or implicit account
/// (ADR-0011, ADR-0013).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn every_opening_balance_uses_the_one_opening_party(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let before = app.household().await.unwrap().unwrap();
    let opening = opening_account(&app).await;

    for (account, balance) in [(household.joint, "2450.00"), (household.wallet, "85.50")] {
        app.record_opening_balance(household.alex, existing(account, september_30(), balance))
            .await
            .unwrap();
    }

    let after = app.household().await.unwrap().unwrap();
    assert_eq!(after.opening_party, before.opening_party);
    assert_eq!(opening_account(&app).await, opening);
    for account in [household.joint, household.wallet] {
        let opening_balance = app.opening_balance(account).await.unwrap().unwrap();
        let transaction = app
            .transaction(opening_balance.transaction)
            .await
            .unwrap()
            .unwrap();
        let sides: Vec<_> = transaction
            .flows
            .iter()
            .map(|flow| (flow.from, flow.to))
            .collect();
        assert_eq!(sides, vec![(opening, account)]);
    }
}

/// ADR-0030, decision 4: negative positions are allowed. A mortgage's debt is a
/// negative opening balance (S-003): a flow from the account to the opening party, whose
/// amount has no sign (ADR-0013).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_negative_opening_balance_is_accepted(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let mortgage = mortgage(&app, &household).await;

    app.record_opening_balance(
        household.alex,
        existing(mortgage, september_30(), "-250000.00"),
    )
    .await
    .unwrap();

    let opening_balance = app.opening_balance(mortgage).await.unwrap().unwrap();
    assert_eq!(opening_balance.balance, eur("-250000.00"));
    assert_eq!(opening_balance.balance.amount().to_string(), "-250000.00");
    assert_eq!(
        app.derived_position(mortgage, september_30())
            .await
            .unwrap(),
        Some(eur("-250000.00"))
    );
    let opening = opening_account(&app).await;
    let transaction = app
        .transaction(opening_balance.transaction)
        .await
        .unwrap()
        .unwrap();
    let flows: Vec<_> = transaction
        .flows
        .iter()
        .map(|flow| (flow.from, flow.to, flow.amount))
        .collect();
    assert_eq!(flows, vec![(mortgage, opening, eur("250000.00"))]);
    assert_eq!(
        app.derived_position(opening, september_30()).await.unwrap(),
        Some(eur("250000.00"))
    );
}

/// ADR-0030, decision 3: an existing account may hold 0.00. Zero is a stated balance,
/// not unknown.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_zero_opening_balance_is_accepted(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    app.record_opening_balance(
        household.alex,
        existing(household.wallet, september_30(), "0"),
    )
    .await
    .unwrap();

    assert_eq!(
        app.derived_position(household.wallet, september_30())
            .await
            .unwrap(),
        Some(eur("0.00"))
    );
}

// --- Today ----------------------------------------------------------------------------

/// Given today is 2026-12-15, when I start tracking an account from 2026-12-16,
/// whatever its balance, then it is rejected: tracking starts today at the latest
/// (ADR-0058, ADR-0069, decision 4). Here today is 2026-11-28: a first day tomorrow
/// is rejected naming today, though its opening balance would be dated today; a first
/// day today is accepted, dated yesterday.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn tracking_starts_today_at_the_latest_whatever_the_balance(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let tomorrow = app
        .record_opening_balance(
            household.alex,
            from_day(household.joint, date(2026, 11, 29), "2450.00"),
        )
        .await;

    assert_eq!(
        tomorrow,
        Err(RecordOpeningBalanceError::AfterToday { today: today() })
    );
    assert_no_opening_balance(&app, household.joint, "0.00").await;

    app.record_opening_balance(
        household.alex,
        from_day(household.joint, today(), "2450.00"),
    )
    .await
    .unwrap();
    let opening_balance = app.opening_balance(household.joint).await.unwrap().unwrap();
    assert_eq!(opening_balance.date, date(2026, 11, 27));
    assert_eq!(opening_balance.first_day(), today());
}

/// Given an account holding EUR 2,450.00 at the start of 2026-10-01, when I start
/// tracking it from that day, then an opening balance of EUR 2,450.00 is recorded for
/// the end of 2026-09-30 (ADR-0069, decision 3).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_balance_at_the_start_of_a_day_is_the_end_of_the_day_before(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    app.record_opening_balance(
        household.alex,
        from_day(household.joint, date(2026, 10, 1), "2450.00"),
    )
    .await
    .unwrap();

    let opening_balance = app.opening_balance(household.joint).await.unwrap().unwrap();
    assert_eq!(opening_balance.date, september_30());
    assert_eq!(opening_balance.first_day(), date(2026, 10, 1));
    assert_eq!(opening_balance.balance, eur("2450.00"));
    assert_eq!(
        app.derived_position(household.joint, september_30())
            .await
            .unwrap(),
        Some(eur("2450.00"))
    );
}

/// ADR-0058, decision 5: an account opens today at the latest. "New account, opened on
/// D" is dated the day before D (ADR-0015, decision 2), so an account opened tomorrow,
/// though its opening balance would be dated today, is rejected naming today; one
/// opened today is accepted, dated yesterday.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_new_account_opens_today_at_the_latest(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let tomorrow = app
        .record_opening_balance(
            household.alex,
            new_account(household.wallet, date(2026, 11, 29)),
        )
        .await;

    assert_eq!(
        tomorrow,
        Err(RecordOpeningBalanceError::AfterToday { today: today() })
    );
    assert_no_opening_balance(&app, household.wallet, "0.00").await;

    app.record_opening_balance(household.alex, new_account(household.wallet, today()))
        .await
        .unwrap();
    let opening_balance = app
        .opening_balance(household.wallet)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(opening_balance.date, date(2026, 11, 27));
    assert_eq!(opening_balance.balance, eur("0.00"));
}

/// ADR-0030, decision 1: today is the date in the household's time zone, not in UTC.
/// At 20:00 UTC on 2026-11-28 it is already 2026-11-29 in Asia/Tokyo.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn today_is_in_the_households_time_zone_ahead_of_utc(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app_with(pool, connect, SETUP_EMAIL, instant("2026-11-28T20:00:00Z")).await;
    let household = set_up_in(&app, "Asia/Tokyo").await;

    let recorded = app
        .record_opening_balance(
            household.alex,
            from_day(household.joint, date(2026, 11, 29), "2450.00"),
        )
        .await;

    assert!(recorded.is_ok(), "got {recorded:?}");
}

/// ADR-0030, decision 1: at 03:00 UTC on 2026-11-28 it is still 2026-11-27 in
/// America/New_York, so 2026-11-28 is after today.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn today_is_in_the_households_time_zone_behind_utc(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app_with(pool, connect, SETUP_EMAIL, instant("2026-11-28T03:00:00Z")).await;
    let household = set_up_in(&app, "America/New_York").await;

    let rejected = app
        .record_opening_balance(
            household.alex,
            from_day(household.joint, date(2026, 11, 28), "2450.00"),
        )
        .await;

    assert_eq!(
        rejected,
        Err(RecordOpeningBalanceError::AfterToday {
            today: date(2026, 11, 27)
        })
    );
}

// --- Amounts --------------------------------------------------------------------------

/// ADR-0019, ADR-0033, decision 11: EUR amounts are in whole cents. A fraction of a
/// cent is rejected, and nothing is written.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_amount_in_fractions_of_a_cent_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    for balance in ["0.001", "2450.005", "-120.505"] {
        let rejected = app
            .record_opening_balance(
                household.alex,
                existing(household.joint, september_30(), balance),
            )
            .await;

        assert_eq!(
            rejected,
            Err(RecordOpeningBalanceError::NotWholeMinorUnits),
            "balance {balance}"
        );
    }
    assert_no_opening_balance(&app, household.joint, "0.00").await;
}

/// The code conventions (ADR-0033, decision 11): an amount whose absolute value is
/// 10^18 or more is out of range, on either side of zero, and nothing is written.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_amount_of_ten_to_the_eighteen_or_more_is_out_of_range(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    for balance in [
        "1000000000000000000",
        "-1000000000000000000",
        "1000000000000000000.00",
        "79228162514264337593543950335",
    ] {
        let rejected = app
            .record_opening_balance(
                household.alex,
                existing(household.joint, september_30(), balance),
            )
            .await;

        assert_eq!(
            rejected,
            Err(RecordOpeningBalanceError::AmountOutOfRange),
            "balance {balance}"
        );
    }
    assert_no_opening_balance(&app, household.joint, "0.00").await;
}

/// The largest amounts in range are stored exactly, on either side of zero.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_largest_amount_in_range_is_accepted(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let mortgage = mortgage(&app, &household).await;

    for (account, balance) in [
        (household.joint, "999999999999999999.99"),
        (mortgage, "-999999999999999999.99"),
    ] {
        app.record_opening_balance(household.alex, existing(account, september_30(), balance))
            .await
            .unwrap();

        assert_eq!(
            app.derived_position(account, september_30()).await.unwrap(),
            Some(eur(balance))
        );
    }
}

// --- Other rejections -----------------------------------------------------------------

/// An account that is no current account of the household is rejected as unknown.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_unknown_account_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    // A UUIDv7 that no account of the household has.
    let unknown = AccountId::from_uuid(uuid::Uuid::from_u128(
        0x019acb3e_0000_7000_8000_0000000000ff,
    ));

    let rejected = app
        .record_opening_balance(household.alex, existing(unknown, september_30(), "2450.00"))
        .await;

    assert_eq!(rejected, Err(RecordOpeningBalanceError::UnknownAccount));
    assert_eq!(app.opening_balance(unknown).await.unwrap(), None);
    let opening = opening_account(&app).await;
    assert_eq!(
        app.derived_position(opening, today()).await.unwrap(),
        Some(eur("0.00"))
    );
}

/// Before first setup there is no household, and so no today and no account: the
/// command is unavailable.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn before_first_setup_the_command_is_unavailable(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let nobody = MemberId::from_party(PartyId::from_uuid(uuid::Uuid::from_u128(
        0x019acb3e_0000_7000_8000_0000000000fe,
    )));
    let account = AccountId::from_uuid(uuid::Uuid::from_u128(
        0x019acb3e_0000_7000_8000_0000000000ff,
    ));

    let rejected = app
        .record_opening_balance(nobody, existing(account, september_30(), "2450.00"))
        .await;

    assert_eq!(rejected, Err(RecordOpeningBalanceError::Unavailable));
}

/// The checks run in the order the contract gives: the amount, then the account, then
/// today, then an existing opening balance. Each case but the last breaks two rules and
/// expects the earlier one.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_checks_run_in_order(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let acme = counterparty(
        &app,
        household.alex,
        "ACME GmbH",
        CounterpartyKind::LegalEntity,
    )
    .await;
    let acmes = implicit_account(&app, acme).await;
    let unknown = AccountId::from_uuid(uuid::Uuid::from_u128(
        0x019acb3e_0000_7000_8000_0000000000ff,
    ));
    let first = app
        .record_opening_balance(
            household.alex,
            existing(household.joint, september_30(), "2450.00"),
        )
        .await
        .unwrap();
    let tomorrow = date(2026, 11, 29);

    let cases = [
        (
            existing(unknown, september_30(), "0.001"),
            RecordOpeningBalanceError::NotWholeMinorUnits,
        ),
        (
            existing(acmes, september_30(), "1000000000000000000"),
            RecordOpeningBalanceError::AmountOutOfRange,
        ),
        (
            existing(acmes, tomorrow, "2450.00"),
            RecordOpeningBalanceError::ImplicitAccount,
        ),
        (
            existing(unknown, tomorrow, "2450.00"),
            RecordOpeningBalanceError::UnknownAccount,
        ),
        (
            existing(household.joint, tomorrow, "2450.00"),
            RecordOpeningBalanceError::AfterToday { today: today() },
        ),
        (
            existing(household.joint, september_30(), "1200.00"),
            RecordOpeningBalanceError::OpeningBalanceExists {
                opening_balance: first,
            },
        ),
    ];
    for (command, expected) in cases {
        let rejected = app.record_opening_balance(household.alex, command).await;
        assert_eq!(rejected, Err(expected));
    }
}

// --- Versions and other facts ---------------------------------------------------------

/// ADR-0028, ADR-0033, decision 10: the opening balance, its checkpoint and its
/// transaction are recorded by the acting member, as one command with one recorded
/// time (ADR-0015, decision 3).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_opening_balance_is_recorded_by_the_acting_member(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    app.record_opening_balance(
        household.sam,
        existing(household.joint, september_30(), "2450.00"),
    )
    .await
    .unwrap();

    let opening_balance = app.opening_balance(household.joint).await.unwrap().unwrap();
    let checkpoint = app
        .checkpoint(opening_balance.checkpoint)
        .await
        .unwrap()
        .unwrap();
    let transaction = app
        .transaction(opening_balance.transaction)
        .await
        .unwrap()
        .unwrap();
    for version in [
        &opening_balance.version,
        &checkpoint.version,
        &transaction.version,
    ] {
        assert_eq!(version.number, 1);
        assert_eq!(version.recorded_by, household.sam);
    }
    assert_eq!(
        checkpoint.version.recorded_at,
        opening_balance.version.recorded_at
    );
    assert_eq!(
        transaction.version.recorded_at,
        opening_balance.version.recorded_at
    );
}

/// Recording an opening balance changes no party, no member, no implicit account, not
/// the household, not the account's registration and no other account's opening
/// balance.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn recording_an_opening_balance_leaves_other_facts_unchanged(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let members = app.members().await.unwrap();
    let counterparties = app.counterparties().await.unwrap();
    let before = app.household().await.unwrap().unwrap();
    let bank_accounts = app.implicit_accounts(household.bank).await.unwrap();
    let opening_accounts = app.implicit_accounts(before.opening_party).await.unwrap();
    let accounts = app.accounts().await.unwrap();

    app.record_opening_balance(
        household.alex,
        existing(household.joint, september_30(), "2450.00"),
    )
    .await
    .unwrap();

    assert_eq!(app.members().await.unwrap(), members);
    assert_eq!(app.counterparties().await.unwrap(), counterparties);
    assert_eq!(app.household().await.unwrap().unwrap(), before);
    assert_eq!(
        app.implicit_accounts(household.bank).await.unwrap(),
        bank_accounts
    );
    assert_eq!(
        app.implicit_accounts(before.opening_party).await.unwrap(),
        opening_accounts
    );
    let after: Vec<RegisteredAccount> = app
        .accounts()
        .await
        .unwrap()
        .into_iter()
        .map(|account| RegisteredAccount {
            opening_balance: None,
            can_void_opening_balance: false,
            ..account
        })
        .collect();
    assert_eq!(after, accounts);
    assert_eq!(app.opening_balance(household.wallet).await.unwrap(), None);
}

/// A rejected recording writes nothing: no opening balance, no checkpoint, no
/// transaction, so no flow on the opening party's implicit account either.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_rejected_recording_writes_nothing(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let accounts = app.accounts().await.unwrap();

    for command in [
        existing(household.joint, september_30(), "0.001"),
        existing(household.joint, september_30(), "1000000000000000000"),
        existing(household.joint, date(2026, 11, 29), "2450.00"),
        new_account(household.joint, date(2026, 11, 30)),
    ] {
        assert!(
            app.record_opening_balance(household.alex, command)
                .await
                .is_err()
        );
    }

    assert_eq!(app.accounts().await.unwrap(), accounts);
    assert_no_opening_balance(&app, household.joint, "0.00").await;
}

// --- Starting point when registering ---------------------------------------------------

/// "Alex's current account" at Example Bank, Alex alone, tracked from `starting_point`.
fn alex_current(household: &Household, starting_point: Option<StartingPoint>) -> RegisterAccount {
    RegisterAccount {
        name: "Alex's current account".into(),
        owners: vec![owner(household.alex.party(), 1, 1)],
        institution: Some(household.bank),
        despite_same_name: false,
        starting_point,
    }
}

/// "From a day", with the balance at the end of `date`: tracked from the day after.
fn from_a_balance(date: Date, balance: &str) -> Option<StartingPoint> {
    Some(starting_point(date.tomorrow().unwrap(), balance))
}

/// "From a day", a new account opened on `opened_on`: 0.00 at its start.
fn from_its_opening_day(opened_on: Date) -> Option<StartingPoint> {
    Some(starting_point(opened_on, "0.00"))
}

/// Given I register an account and start tracking it from a balance, then the account
/// and its opening balance are recorded together: one command, by the acting member,
/// at one recorded time (ADR-0015, ADR-0028). The opening balance is the one recording
/// it later would give: the derived position at its date, against the opening party.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_account_registered_from_a_balance_has_that_opening_balance(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let id = app
        .register_account(
            household.sam,
            alex_current(&household, from_a_balance(september_30(), "2450.00")),
        )
        .await
        .unwrap();

    let opening_balance = app.opening_balance(id).await.unwrap().unwrap();
    assert_eq!(opening_balance.account, id);
    assert_eq!(opening_balance.date, september_30());
    assert_eq!(opening_balance.balance, eur("2450.00"));
    assert_eq!(
        app.derived_position(id, september_30()).await.unwrap(),
        Some(eur("2450.00"))
    );
    assert_eq!(
        app.derived_position(id, date(2026, 9, 29)).await.unwrap(),
        None
    );
    let opening = opening_account(&app).await;
    assert_eq!(
        app.derived_position(opening, today()).await.unwrap(),
        Some(eur("-2450.00"))
    );
    let accounts = app.accounts().await.unwrap();
    let account = listed(&accounts, id);
    assert_eq!(account.opening_balance.as_ref(), Some(&opening_balance));
    assert_eq!(account.version.recorded_by, household.sam);
    assert_eq!(opening_balance.version.recorded_by, household.sam);
    assert_eq!(
        opening_balance.version.recorded_at,
        account.version.recorded_at
    );
}

/// Given I register a new account opened on 2026-10-15 and start tracking it from its
/// opening day, then it is registered with an opening balance of EUR 0.00 for the end
/// of 2026-10-14 (ADR-0015, decision 2).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_account_registered_from_its_opening_day_starts_at_zero_the_day_before(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let id = app
        .register_account(
            household.alex,
            alex_current(&household, from_its_opening_day(date(2026, 10, 15))),
        )
        .await
        .unwrap();

    let opening_balance = app.opening_balance(id).await.unwrap().unwrap();
    assert_eq!(opening_balance.date, date(2026, 10, 14));
    assert_eq!(opening_balance.balance, eur("0.00"));
    assert_eq!(
        app.derived_position(id, date(2026, 10, 14)).await.unwrap(),
        Some(eur("0.00"))
    );
    assert_eq!(
        app.derived_position(id, date(2026, 10, 13)).await.unwrap(),
        None
    );
}

/// ADR-0058, decision 5, as when recording it later: an account registered from its
/// opening day opens today at the latest. Opened tomorrow, it is rejected and nothing
/// is registered; opened today, its opening balance is dated yesterday.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_account_registered_from_its_opening_day_opens_today_at_the_latest(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let accounts = app.accounts().await.unwrap();

    let tomorrow = app
        .register_account(
            household.alex,
            alex_current(&household, from_its_opening_day(date(2026, 11, 29))),
        )
        .await;

    assert_eq!(
        tomorrow,
        Err(RegisterAccountError::AfterToday { today: today() })
    );
    assert_eq!(app.accounts().await.unwrap(), accounts);

    let id = app
        .register_account(
            household.alex,
            alex_current(&household, from_its_opening_day(today())),
        )
        .await
        .unwrap();

    assert_eq!(
        app.opening_balance(id).await.unwrap().unwrap().date,
        date(2026, 11, 27)
    );
}

/// Given I register an account and choose to start tracking it later, then it is
/// registered without an opening balance: no starting point, unknown, not zero. Its
/// starting point can be recorded afterwards.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_account_registered_to_start_later_has_no_opening_balance(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let id = app
        .register_account(household.alex, alex_current(&household, None))
        .await
        .unwrap();

    assert_eq!(
        listed(&app.accounts().await.unwrap(), id).opening_balance,
        None
    );
    assert_no_opening_balance(&app, id, "0.00").await;
    app.record_opening_balance(household.alex, existing(id, september_30(), "2450.00"))
        .await
        .unwrap();
    assert_eq!(
        app.derived_position(id, september_30()).await.unwrap(),
        Some(eur("2450.00"))
    );
}

/// Given I register an account with a starting point that is rejected, then the
/// account is not registered either: no account, no opening balance, no flow on the
/// opening party's implicit account. The errors are those of recording it later.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_rejected_starting_point_registers_no_account(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let accounts = app.accounts().await.unwrap();

    for (starting_point, expected) in [
        (
            from_a_balance(september_30(), "0.001"),
            RegisterAccountError::NotWholeMinorUnits,
        ),
        (
            from_a_balance(september_30(), "1000000000000000000"),
            RegisterAccountError::AmountOutOfRange,
        ),
        (
            from_a_balance(date(2026, 11, 29), "2450.00"),
            RegisterAccountError::AfterToday { today: today() },
        ),
        (
            from_its_opening_day(date(2026, 11, 29)),
            RegisterAccountError::AfterToday { today: today() },
        ),
    ] {
        let rejected = app
            .register_account(household.alex, alex_current(&household, starting_point))
            .await;
        assert_eq!(rejected, Err(expected));
    }

    assert_eq!(app.accounts().await.unwrap(), accounts);
    let opening = opening_account(&app).await;
    assert_eq!(
        app.derived_position(opening, today()).await.unwrap(),
        Some(eur("0.00"))
    );
}

/// The checks of registering with a starting point, in order: the name, the owners and
/// their shares, the amount, the parties, the institution, the date; and only then the
/// warning about a name that exists, which is the one a member may override
/// (ADR-0055). An error comes before a warning, so confirming the warning never ends in
/// an error the member could have fixed first.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn registering_with_a_starting_point_checks_in_order(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let alex = household.alex.party();
    let unknown = PartyId::from_uuid(uuid::Uuid::from_u128(
        0x019acb3e_0000_7000_8000_0000000000ff,
    ));
    let tomorrow = date(2026, 11, 29);
    let with = |name: &str, owners: Vec<Owner>, institution, starting_point| RegisterAccount {
        name: name.into(),
        owners,
        institution,
        despite_same_name: false,
        starting_point,
    };

    let cases = [
        (
            with(
                "  ",
                vec![owner(alex, 1, 1)],
                None,
                from_a_balance(september_30(), "0.001"),
            ),
            RegisterAccountError::EmptyName,
        ),
        (
            with(
                "Alex's current account",
                vec![owner(alex, 1, 2), owner(alex, 1, 2)],
                None,
                from_a_balance(september_30(), "0.001"),
            ),
            RegisterAccountError::DuplicateOwner { party: alex },
        ),
        (
            with(
                "Alex's current account",
                vec![owner(unknown, 1, 1)],
                None,
                from_a_balance(september_30(), "0.001"),
            ),
            RegisterAccountError::NotWholeMinorUnits,
        ),
        (
            with(
                "Alex's current account",
                vec![owner(unknown, 1, 1)],
                None,
                from_a_balance(tomorrow, "2450.00"),
            ),
            RegisterAccountError::UnknownParty { party: unknown },
        ),
        (
            with(
                "Alex's current account",
                vec![owner(alex, 1, 1)],
                Some(alex),
                from_a_balance(tomorrow, "2450.00"),
            ),
            RegisterAccountError::NotAnInstitution { party: alex },
        ),
        (
            with(
                "Joint current account",
                vec![owner(alex, 1, 1)],
                Some(household.bank),
                from_a_balance(tomorrow, "2450.00"),
            ),
            RegisterAccountError::AfterToday { today: today() },
        ),
        (
            with(
                "Joint current account",
                vec![owner(alex, 1, 1)],
                Some(household.bank),
                from_a_balance(september_30(), "2450.00"),
            ),
            RegisterAccountError::SameName {
                accounts: vec![household.joint],
            },
        ),
    ];
    for (command, expected) in cases {
        let rejected = app.register_account(household.alex, command).await;
        assert_eq!(rejected, Err(expected));
    }

    let id = app
        .register_account(
            household.alex,
            RegisterAccount {
                despite_same_name: true,
                ..with(
                    "Joint current account",
                    vec![owner(alex, 1, 1)],
                    Some(household.bank),
                    from_a_balance(september_30(), "2450.00"),
                )
            },
        )
        .await
        .unwrap();
    assert_eq!(
        app.opening_balance(id).await.unwrap().unwrap().balance,
        eur("2450.00")
    );
}

// --- Concurrency ----------------------------------------------------------------------

/// ADR-0051 with ADR-0015, decision 4: the check for an existing opening balance and
/// the recording are one step under the account's lock. Of two concurrent recordings
/// on one account, one is recorded and the other is rejected naming it.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn of_two_concurrent_opening_balances_on_one_account_one_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let (first, second) = tokio::join!(
        app.record_opening_balance(
            household.alex,
            existing(household.joint, september_30(), "2450.00"),
        ),
        app.record_opening_balance(
            household.sam,
            existing(household.joint, date(2026, 10, 31), "1200.00"),
        ),
    );

    let outcomes = [first, second];
    let recorded: Vec<OpeningBalanceId> = outcomes
        .iter()
        .filter_map(|outcome| outcome.clone().ok())
        .collect();
    assert_eq!(recorded.len(), 1);
    assert!(
        outcomes.contains(&Err(RecordOpeningBalanceError::OpeningBalanceExists {
            opening_balance: recorded[0]
        }))
    );
    let opening_balance: OpeningBalance =
        app.opening_balance(household.joint).await.unwrap().unwrap();
    assert_eq!(opening_balance.id, recorded[0]);
    // Only the recorded one's transaction was written.
    let opening = opening_account(&app).await;
    assert_eq!(
        app.derived_position(opening, today()).await.unwrap(),
        Some(opening_balance.balance.negated())
    );
}
