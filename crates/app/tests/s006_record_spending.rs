//! S-006: Record spending (`docs/story-map.md`), through the application layer
//! (ADR-0034, decision 13), on a fresh database as the application role.
//!
//! Each test names the acceptance criterion it covers, or the ADR or rule it verifies.
//! Money out is one movement from the account to the counterparty, money in one the
//! other way round, and the Ledger builds each movement's two flows (ADR-0072). Money in and money out take a date or an
//! interval (ADR-0009, ADR-0065). The rules money out shares with money in (the amount,
//! the account, the counterparty) are S-005's, tested in `s005_record_income.rs`; here
//! one test checks that money out runs them too.
//!
//! Positions are read with `position`, which carries the approximate flag (ADR-0021);
//! no view shows them before S-012.
//!
//! Today: the support clock says noon UTC on 2026-11-28 and the household's time zone
//! is Asia/Tokyo, so today is 2026-11-28 (ADR-0030).

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use iasion_app::{
    AccountId, AddMember, CounterpartyKind, End, Endpoint, FirstSetup, MemberId, Money, Movement,
    Owner, OwnershipShare, PartyId, PgApp, Place, Position, RecordOpeningBalance,
    RecordTransaction, RecordTransactionError, RecordedTransaction, RegisterAccount,
    RegisterCounterparty, StartingPoint, TransactionAccount, ValidTime,
};
use jiff::civil::{Date, date};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use support::*;

/// The reference household (`fixtures/README.md`): members Alex and Sam, Corner Grocer,
/// the aggregate party Grocery merchants, and the joint current account (Alex 1/2, Sam
/// 1/2) with an opening balance of EUR 2,450.00 at the end of 2026-09-30.
struct Household {
    alex: MemberId,
    grocer: PartyId,
    merchants: PartyId,
    joint: AccountId,
}

async fn set_up(app: &PgApp) -> Household {
    let alex = app
        .first_setup(
            SETUP_EMAIL.into(),
            FirstSetup {
                member_name: "Alex".into(),
                time_zone: "Asia/Tokyo".into(),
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
    let grocer = counterparty(app, alex, "Corner Grocer", CounterpartyKind::LegalEntity).await;
    let merchants = counterparty(app, alex, "Grocery merchants", CounterpartyKind::Aggregate).await;
    let joint = tracked(
        app,
        alex,
        "Joint current account",
        vec![owner(alex.party(), 1, 2), owner(sam.party(), 1, 2)],
        "2450.00",
    )
    .await;
    Household {
        alex,
        grocer,
        merchants,
        joint,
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

/// An account registered with an opening balance of EUR `balance` at the end of
/// 2026-09-30.
async fn tracked(
    app: &PgApp,
    acting: MemberId,
    name: &str,
    owners: Vec<Owner>,
    balance: &str,
) -> AccountId {
    let account = app
        .register_account(
            acting,
            RegisterAccount {
                name: name.into(),
                owners,
                institution: None,
                despite_same_name: false,
                starting_point: None,
            },
        )
        .await
        .unwrap();
    app.record_opening_balance(
        acting,
        RecordOpeningBalance {
            account,
            // The balance at the end of 2026-09-30: tracked from 2026-10-01 (ADR-0069).
            starting_point: StartingPoint {
                first_day: september_30().tomorrow().unwrap(),
                balance: balance.parse().unwrap(),
            },
        },
    )
    .await
    .unwrap();
    account
}

async fn implicit_account(app: &PgApp, party: PartyId) -> AccountId {
    let accounts = app.implicit_accounts(party).await.unwrap();
    assert_eq!(accounts.len(), 1);
    accounts[0].id
}

fn eur(text: &str) -> Money {
    Money::eur(text.parse().unwrap()).unwrap()
}

/// Money out of EUR `amount` (a decimal string) from `account` to `counterparty` over
/// `valid_time`, without a note.
fn money_out(
    account: AccountId,
    counterparty: PartyId,
    valid_time: ValidTime,
    amount: &str,
) -> RecordTransaction {
    RecordTransaction {
        valid_time,
        movements: vec![Movement {
            from: Endpoint::Account(account),
            to: Endpoint::Counterparty(counterparty),
            amount: amount.parse().unwrap(),
        }],
        note: None,
    }
}

/// Where money out names its account: its one movement's `from` (ADR-0072, decision 7).
const ACCOUNT: Place = Place {
    movement: 0,
    end: End::From,
};

/// Where money out names its counterparty: its one movement's `to`.
const COUNTERPARTY: Place = Place {
    movement: 0,
    end: End::To,
};

/// Money in of EUR `amount` from `counterparty` into `account` over `valid_time`.
fn money_in(
    account: AccountId,
    counterparty: PartyId,
    valid_time: ValidTime,
    amount: &str,
) -> RecordTransaction {
    RecordTransaction {
        valid_time,
        movements: vec![Movement {
            from: Endpoint::Counterparty(counterparty),
            to: Endpoint::Account(account),
            amount: amount.parse().unwrap(),
        }],
        note: None,
    }
}

fn on(day: Date) -> ValidTime {
    ValidTime::Date(day)
}

fn interval(first: Date, last: Date) -> ValidTime {
    ValidTime::Interval { first, last }
}

/// S-006's spending: EUR 54.20 at Corner Grocer from the joint current account at
/// 2026-10-14.
fn groceries(household: &Household) -> RecordTransaction {
    money_out(household.joint, household.grocer, on(october(14)), "54.20")
}

/// S-006's aggregate flow: EUR 640.00 to Grocery merchants for 2026-10-01 to
/// 2026-10-31.
fn a_month_of_groceries(household: &Household) -> RecordTransaction {
    money_out(
        household.joint,
        household.merchants,
        interval(october(1), october(31)),
        "640.00",
    )
}

fn september_30() -> Date {
    date(2026, 9, 30)
}

fn october(day: i8) -> Date {
    date(2026, 10, day)
}

/// Today with the support clock in Asia/Tokyo.
fn today() -> Date {
    date(2026, 11, 28)
}

fn exact(amount: &str) -> Option<Position> {
    Some(Position {
        amount: eur(amount),
        approximate: false,
    })
}

fn approximate(amount: &str) -> Option<Position> {
    Some(Position {
        amount: eur(amount),
        approximate: true,
    })
}

/// The flows of `transaction` as stored: accounts and amounts, in order.
async fn stored_flows(app: &PgApp, transaction: &RecordedTransaction) -> Vec<(AccountId, Money)> {
    app.transaction(transaction.id)
        .await
        .unwrap()
        .unwrap()
        .flows
        .iter()
        .map(|flow| (flow.account, flow.amount))
        .collect()
}

// --- Money out ------------------------------------------------------------------------

/// Given an account and party "Corner Grocer", when I record spending of EUR 54.20 at
/// Corner Grocer at 2026-10-14, then one transaction is stored with two flows, EUR
/// -54.20 on the account and EUR +54.20 on Corner Grocer's implicit account, and the
/// derived position decreases by EUR 54.20 from that date.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn money_out_is_one_transaction_of_two_flows_that_lowers_the_position(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let grocers = implicit_account(&app, household.grocer).await;

    let recorded = app
        .record_transaction(household.alex, groceries(&household))
        .await
        .unwrap();

    assert_eq!(recorded.valid_time, on(october(14)));
    assert_eq!(
        stored_flows(&app, &recorded).await,
        vec![(household.joint, eur("-54.20")), (grocers, eur("54.20"))]
    );
    assert_eq!(
        app.position(household.joint, october(13)).await.unwrap(),
        exact("2450.00")
    );
    assert_eq!(
        app.position(household.joint, october(14)).await.unwrap(),
        exact("2395.80")
    );
    assert_eq!(
        app.position(grocers, october(14)).await.unwrap(),
        exact("54.20")
    );
}

/// The answer names both accounts, and the counterparty's flow is the one that counts,
/// as out (glossary: In, out; ADR-0061, decision 5).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_counterpartys_flow_of_money_out_is_visible_and_counts_as_out(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let grocers = implicit_account(&app, household.grocer).await;

    let recorded = app
        .record_transaction(household.alex, groceries(&household))
        .await
        .unwrap();

    assert_eq!(
        recorded.flows[0].account,
        TransactionAccount::Registered {
            id: household.joint,
            name: "Joint current account".into(),
        }
    );
    assert_eq!(recorded.flows[0].amount, eur("-54.20"));
    assert_eq!(
        recorded.flows[1].account,
        TransactionAccount::Implicit {
            id: grocers,
            party: household.grocer,
            name: Some("Corner Grocer".into()),
        }
    );
    assert_eq!(recorded.flows[1].amount, eur("54.20"));
    assert_eq!(
        app.in_and_out_flows(recorded.id).await.unwrap(),
        vec![recorded.flows[1].id]
    );
}

/// Given Alex's cash wallet with a derived position of EUR 20.00, when I record spending
/// of EUR 30.00 from it, then it is accepted and the derived position is EUR -10.00.
/// Negative positions are allowed on every account (ADR-0030).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn spending_more_than_the_position_is_accepted(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let wallet = tracked(
        &app,
        household.alex,
        "Alex's cash wallet",
        vec![owner(household.alex.party(), 1, 1)],
        "20.00",
    )
    .await;

    app.record_transaction(
        household.alex,
        money_out(wallet, household.grocer, on(october(14)), "30.00"),
    )
    .await
    .unwrap();

    assert_eq!(
        app.position(wallet, october(14)).await.unwrap(),
        exact("-10.00")
    );
}

/// Money out runs the checks money in runs (ADR-0065, decision 1; S-005): here a zero
/// amount, an implicit account as the account, a member as the counterparty and an
/// account without an opening balance.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn money_out_runs_the_checks_of_money_in(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let grocers = implicit_account(&app, household.grocer).await;
    let untracked = app
        .register_account(
            household.alex,
            RegisterAccount {
                name: "Savings account".into(),
                owners: vec![owner(household.alex.party(), 1, 1)],
                institution: None,
                despite_same_name: false,
                starting_point: None,
            },
        )
        .await
        .unwrap();

    for (command, error) in [
        (
            money_out(household.joint, household.grocer, on(october(14)), "0.00"),
            RecordTransactionError::ZeroAmount { movement: 0 },
        ),
        (
            money_out(grocers, household.grocer, on(october(14)), "54.20"),
            RecordTransactionError::ImplicitAccount {
                at: ACCOUNT,
                account: grocers,
            },
        ),
        (
            money_out(
                household.joint,
                household.alex.party(),
                on(october(14)),
                "54.20",
            ),
            RecordTransactionError::NotACounterparty {
                at: COUNTERPARTY,
                party: household.alex.party(),
            },
        ),
        (
            money_out(untracked, household.grocer, on(october(14)), "54.20"),
            RecordTransactionError::NotTracked {
                at: ACCOUNT,
                account: untracked,
            },
        ),
    ] {
        assert_eq!(
            app.record_transaction(household.alex, command).await,
            Err(error.clone()),
            "{error:?}"
        );
    }
    assert_eq!(
        app.position(household.joint, today()).await.unwrap(),
        exact("2450.00")
    );
}

// --- Aggregate flows ------------------------------------------------------------------

/// Given an account and aggregate party "Grocery merchants", when I record an aggregate
/// flow of EUR 640.00 for 2026-10-01 to 2026-10-31, then it is stored as one
/// transaction with that valid-time interval and two flows, EUR -640.00 on the account
/// and EUR +640.00 on the implicit account of Grocery merchants.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_aggregate_flow_is_one_transaction_with_its_interval(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let merchants = implicit_account(&app, household.merchants).await;

    let recorded = app
        .record_transaction(household.alex, a_month_of_groceries(&household))
        .await
        .unwrap();

    let stored = app.transaction(recorded.id).await.unwrap().unwrap();
    assert_eq!(stored.valid_time, interval(october(1), october(31)));
    assert_eq!(recorded.valid_time, stored.valid_time);
    assert_eq!(
        stored_flows(&app, &recorded).await,
        vec![
            (household.joint, eur("-640.00")),
            (merchants, eur("640.00"))
        ]
    );
}

/// Given that aggregate flow, when I view the derived position as of 2026-10-15, then
/// it excludes the EUR 640.00 and is marked approximate.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn inside_the_interval_the_position_excludes_the_aggregate_and_is_approximate(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    app.record_transaction(household.alex, a_month_of_groceries(&household))
        .await
        .unwrap();

    assert_eq!(
        app.position(household.joint, october(15)).await.unwrap(),
        approximate("2450.00")
    );
}

/// Given that aggregate flow, when I view the derived position as of 2026-10-01, the
/// first day of the interval, then it is marked approximate as well (ADR-0014).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn on_the_first_day_of_the_interval_the_position_is_approximate(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    app.record_transaction(household.alex, a_month_of_groceries(&household))
        .await
        .unwrap();

    assert_eq!(
        app.position(household.joint, october(1)).await.unwrap(),
        approximate("2450.00")
    );
    // The day before is exact.
    assert_eq!(
        app.position(household.joint, september_30()).await.unwrap(),
        exact("2450.00")
    );
}

/// Given that aggregate flow, when I view the derived position as of 2026-10-31 or
/// later, then it includes the full EUR 640.00 and is not marked approximate.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn from_the_last_day_on_the_position_includes_the_aggregate_exactly(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    app.record_transaction(household.alex, a_month_of_groceries(&household))
        .await
        .unwrap();

    for as_of in [october(31), date(2026, 11, 1), today()] {
        assert_eq!(
            app.position(household.joint, as_of).await.unwrap(),
            exact("1810.00"),
            "as of {as_of}"
        );
    }
}

/// `derived_position` is the amount of `position`: the aggregate counts from its last
/// day there too (ADR-0009, ADR-0014).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_derived_position_is_the_amount_of_the_position(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    app.record_transaction(household.alex, a_month_of_groceries(&household))
        .await
        .unwrap();

    for as_of in [october(15), october(31)] {
        assert_eq!(
            app.derived_position(household.joint, as_of).await.unwrap(),
            app.position(household.joint, as_of)
                .await
                .unwrap()
                .map(|position| position.amount),
        );
    }
}

/// Given an account and aggregate party "Tips", when I record an aggregate flow of
/// money in of EUR 120.00 for 2026-10-01 to 2026-10-31, then it is stored as one
/// transaction with that interval and two flows, EUR +120.00 on the account and EUR
/// -120.00 on the implicit account of Tips. Money in and money out take an interval
/// alike.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn money_in_takes_an_interval_too(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let tips = counterparty(&app, household.alex, "Tips", CounterpartyKind::Aggregate).await;
    let tips_account = implicit_account(&app, tips).await;

    let recorded = app
        .record_transaction(
            household.alex,
            money_in(
                household.joint,
                tips,
                interval(october(1), october(31)),
                "120.00",
            ),
        )
        .await
        .unwrap();

    let stored = app.transaction(recorded.id).await.unwrap().unwrap();
    assert_eq!(stored.valid_time, interval(october(1), october(31)));
    assert_eq!(
        stored_flows(&app, &recorded).await,
        vec![
            (tips_account, eur("-120.00")),
            (household.joint, eur("120.00"))
        ]
    );
    assert_eq!(
        app.position(household.joint, october(15)).await.unwrap(),
        approximate("2450.00")
    );
}

/// Given that aggregate flow and an individual flow of EUR 54.20 at Corner Grocer on the
/// same account at 2026-10-14, then both count. R1 does not detect that the same
/// spending may be recorded twice (ADR-0009).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_aggregate_and_an_individual_flow_in_its_interval_both_count(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    app.record_transaction(household.alex, a_month_of_groceries(&household))
        .await
        .unwrap();
    app.record_transaction(household.alex, groceries(&household))
        .await
        .unwrap();

    assert_eq!(
        app.position(household.joint, october(15)).await.unwrap(),
        approximate("2395.80")
    );
    assert_eq!(
        app.position(household.joint, october(31)).await.unwrap(),
        exact("1755.80")
    );
}

/// ADR-0065, decision 4: an interval whose first and last day are the same is stored
/// as that date, so no aggregate flow of one day exists.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_interval_of_one_day_is_stored_as_a_date(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let recorded = app
        .record_transaction(
            household.alex,
            money_out(
                household.joint,
                household.grocer,
                interval(october(14), october(14)),
                "54.20",
            ),
        )
        .await
        .unwrap();

    assert_eq!(recorded.valid_time, on(october(14)));
    let stored = app.transaction(recorded.id).await.unwrap().unwrap();
    assert_eq!(stored.valid_time, on(october(14)));
    assert_eq!(
        app.position(household.joint, october(14)).await.unwrap(),
        exact("2395.80")
    );
}

// --- Rejected intervals ---------------------------------------------------------------

/// Given an interval whose end is before its start, when I record the flow, then it is
/// rejected (ADR-0065, decision 6). Nothing is written.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_interval_that_ends_before_it_starts_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let rejected = app
        .record_transaction(
            household.alex,
            money_out(
                household.joint,
                household.merchants,
                interval(october(31), october(1)),
                "640.00",
            ),
        )
        .await;

    assert_eq!(rejected, Err(RecordTransactionError::EndsBeforeItStarts));
    assert_eq!(
        app.position(household.joint, today()).await.unwrap(),
        exact("2450.00")
    );
}

/// S-005: "An aggregate flow whose interval ends after today is rejected the same way"
/// (ADR-0030; ADR-0065, decision 6): its last day is checked against today.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_interval_ending_after_today_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    for command in [
        money_out(
            household.joint,
            household.merchants,
            interval(date(2026, 11, 1), date(2026, 11, 30)),
            "640.00",
        ),
        money_in(
            household.joint,
            household.merchants,
            interval(date(2026, 11, 1), date(2026, 11, 30)),
            "120.00",
        ),
    ] {
        assert_eq!(
            app.record_transaction(household.alex, command).await,
            Err(RecordTransactionError::AfterToday { today: today() })
        );
    }
    // Ending today is accepted.
    app.record_transaction(
        household.alex,
        money_out(
            household.joint,
            household.merchants,
            interval(date(2026, 11, 1), today()),
            "600.00",
        ),
    )
    .await
    .unwrap();
}

/// ADR-0065, decision 6: the whole interval is after the opening balance, so an
/// interval starting on or before its date is rejected, naming it (ADR-0014).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_interval_starting_on_or_before_the_opening_balance_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    for first in [september_30(), date(2026, 9, 1)] {
        assert_eq!(
            app.record_transaction(
                household.alex,
                money_out(
                    household.joint,
                    household.merchants,
                    interval(first, october(31)),
                    "640.00",
                ),
            )
            .await,
            Err(RecordTransactionError::BeforeOpeningBalance {
                at: ACCOUNT,
                account: household.joint,
                opening_balance: september_30()
            }),
            "starting {first}"
        );
    }
}

/// The interval is checked before the account's dates, after the amount, the account
/// and the counterparty (ADR-0061, decision 6; ADR-0065).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_interval_is_checked_with_the_dates(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let reversed = interval(date(2026, 12, 31), date(2026, 9, 1));

    assert_eq!(
        app.record_transaction(
            household.alex,
            money_out(household.joint, household.merchants, reversed, "0.00"),
        )
        .await,
        Err(RecordTransactionError::ZeroAmount { movement: 0 })
    );
    assert_eq!(
        app.record_transaction(
            household.alex,
            money_out(household.joint, household.merchants, reversed, "640.00"),
        )
        .await,
        Err(RecordTransactionError::EndsBeforeItStarts)
    );
}
