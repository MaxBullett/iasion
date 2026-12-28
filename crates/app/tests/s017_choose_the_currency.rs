//! S-017: Choose the household's currency
//! (`docs/stories/s-017-choose-the-currency.md`), through the application layer, on a
//! fresh database as the application role.
//!
//! Each test names the acceptance criterion it covers. What a flow or an opening balance
//! has to obey besides its currency is tested with S-004 to S-008.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use iasion_app::{
    AccountId, AddMember, ChangeCurrency, ChangeCurrencyError, CorrectOpeningBalance,
    CorrectOpeningBalanceError, CorrectTransaction, CorrectTransactionError, CorrectedFlow,
    CounterpartyKind, Endpoint, EnteredFlow, FirstSetup, FirstSetupError, MemberId, Money, Owner,
    OwnershipShare, PartyId, PgApp, RecordOpeningBalance, RecordOpeningBalanceError,
    RecordTransaction, RecordTransactionError, RecordedTransaction, RecordedTransactions,
    RegisterAccount, RegisterAccountError, RegisterCounterparty, Session, StartingPoint, Unit,
    ValidTime, VoidOpeningBalance, VoidTransaction,
};
use jiff::civil::{Date, date};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use support::*;

/// Members Alex and Sam, Corner Grocer, and the joint current account, half each and not
/// tracked yet.
struct Household {
    alex: MemberId,
    grocer: PartyId,
    joint: AccountId,
}

fn setup_in(currency: &str) -> FirstSetup {
    FirstSetup {
        member_name: "Alex".into(),
        time_zone: "Asia/Tokyo".into(),
        currency: currency.into(),
    }
}

async fn set_up(app: &PgApp, currency: &str) -> Household {
    let alex = app
        .first_setup(SETUP_EMAIL.into(), setup_in(currency))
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
    let grocer = app
        .register_counterparty(
            alex,
            RegisterCounterparty {
                name: "Corner Grocer".into(),
                kind: CounterpartyKind::LegalEntity,
                despite_same_name: false,
            },
        )
        .await
        .unwrap();
    let joint = app
        .register_account(alex, joint_account(&[alex, sam], None))
        .await
        .unwrap();
    Household {
        alex,
        grocer,
        joint,
    }
}

fn joint_account(owners: &[MemberId], starting_point: Option<StartingPoint>) -> RegisterAccount {
    let share = OwnershipShare::new(1, owners.len() as u64).unwrap();
    RegisterAccount {
        name: "Joint current account".into(),
        owners: owners
            .iter()
            .map(|member| Owner {
                party: member.party(),
                share,
            })
            .collect(),
        institution: None,
        despite_same_name: true,
        starting_point,
    }
}

/// Tracked from 1 October 2026 with `balance` of `unit`.
fn from_october(balance: &str, unit: Unit) -> StartingPoint {
    StartingPoint {
        first_day: october(1),
        balance: balance.parse().unwrap(),
        unit,
    }
}

async fn track(app: &PgApp, household: &Household, balance: &str, unit: Unit) {
    app.record_opening_balance(household.alex, opening(household, balance, unit))
        .await
        .unwrap();
}

fn opening(household: &Household, balance: &str, unit: Unit) -> RecordOpeningBalance {
    RecordOpeningBalance {
        account: household.joint,
        starting_point: from_october(balance, unit),
    }
}

/// `amount` of `unit` from the joint account to Corner Grocer.
fn to_the_grocer(household: &Household, amount: &str, unit: Unit) -> EnteredFlow {
    EnteredFlow {
        from: Endpoint::Account(household.joint),
        to: Endpoint::Counterparty(household.grocer),
        amount: amount.parse().unwrap(),
        unit,
    }
}

/// Spending on 14 October 2026.
fn groceries(household: &Household, amount: &str, unit: Unit) -> RecordTransaction {
    RecordTransaction {
        valid_time: ValidTime::Date(october(14)),
        flows: vec![to_the_grocer(household, amount, unit)],
        note: None,
    }
}

fn change_to(currency: &str, version: u32) -> ChangeCurrency {
    ChangeCurrency {
        version,
        currency: currency.into(),
    }
}

fn october(day: i8) -> Date {
    date(2026, 10, day)
}

fn money(amount: &str, unit: Unit) -> Money {
    Money::new(amount.parse().unwrap(), unit).unwrap()
}

async fn currency(app: &PgApp) -> Unit {
    app.household().await.unwrap().unwrap().currency
}

async fn balance(app: &PgApp, household: &Household) -> Option<Money> {
    app.derived_position(household.joint, october(31))
        .await
        .unwrap()
}

async fn recorded(app: &PgApp, household: &Household) -> Vec<RecordedTransaction> {
    app.transactions_recorded_by(RecordedTransactions {
        recorded_by: household.alex,
        after: None,
        limit: 50,
    })
    .await
    .unwrap()
    .transactions
}

async fn void(app: &PgApp, household: &Household, transaction: &RecordedTransaction) {
    app.void_transaction(
        household.alex,
        VoidTransaction {
            transaction: transaction.id,
            version: transaction.version.number,
        },
    )
    .await
    .unwrap();
}

async fn void_the_opening_balance(app: &PgApp, household: &Household) {
    let opening = app.opening_balance(household.joint).await.unwrap().unwrap();
    app.void_opening_balance(
        household.alex,
        VoidOpeningBalance {
            opening_balance: opening.id,
            version: opening.version.number,
        },
    )
    .await
    .unwrap();
}

// --- Choosing it --------------------------------------------------------------------

/// First setup stores the currency, and the session of a member names it.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn first_setup_chooses_the_currency(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;

    app.first_setup(SETUP_EMAIL.into(), setup_in("JPY"))
        .await
        .unwrap();

    let household = app.household().await.unwrap().unwrap();
    assert_eq!(household.currency, Unit::Jpy);
    assert_eq!(household.version.number, 1);
    let Session::Member(signed_in) = app.session(SETUP_EMAIL.into()).await.unwrap() else {
        panic!("not served as a member");
    };
    assert_eq!(signed_in.currency, Unit::Jpy);
    assert_eq!(signed_in.household_version, household.version);
}

/// Given first setup, when the currency is not one of the national currencies in ISO 4217,
/// such as "XAU" (gold) or "ABC", then it is rejected with a typed error. An empty one is
/// none: first setup cannot be completed without a currency.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn first_setup_rejects_what_is_no_national_currency(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;

    for currency in ["", "XAU", "ABC", "eur", "EUR "] {
        assert_eq!(
            app.first_setup(SETUP_EMAIL.into(), setup_in(currency))
                .await,
            Err(FirstSetupError::UnknownCurrency),
            "{currency:?}"
        );
    }
    assert_eq!(app.household().await.unwrap(), None);
}

// --- Using it -----------------------------------------------------------------------

/// Given a household in USD, when I record an opening balance or a flow, then it is stored
/// in USD.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn amounts_are_recorded_in_the_households_currency(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app, "USD").await;
    track(&app, &household, "2450.00", Unit::Usd).await;

    let bought = app
        .record_transaction(household.alex, groceries(&household, "54.20", Unit::Usd))
        .await
        .unwrap();

    let opening = app.opening_balance(household.joint).await.unwrap().unwrap();
    assert_eq!(opening.balance, money("2450.00", Unit::Usd));
    assert_eq!(bought.flows[0].amount, money("54.20", Unit::Usd));
    assert_eq!(recorded(&app, &household).await, vec![bought]);
    assert_eq!(
        balance(&app, &household).await,
        Some(money("2395.80", Unit::Usd))
    );
}

/// Given a household in USD, when a request names an amount in EUR, then it is rejected with
/// a typed error and nothing is recorded: for an opening balance, with its account or later.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_opening_balance_in_another_currency_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app, "USD").await;
    let currency = Unit::Usd;

    assert_eq!(
        app.register_account(
            household.alex,
            joint_account(&[household.alex], Some(from_october("0.00", Unit::Eur)))
        )
        .await,
        Err(RegisterAccountError::NotTheHouseholdCurrency { currency })
    );
    assert_eq!(
        app.record_opening_balance(household.alex, opening(&household, "10.00", Unit::Eur))
            .await,
        Err(RecordOpeningBalanceError::NotTheHouseholdCurrency { currency })
    );
    let accounts = app.accounts().await.unwrap();
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0].opening_balance, None);

    track(&app, &household, "10.00", Unit::Usd).await;
    let before = app.opening_balance(household.joint).await.unwrap().unwrap();
    assert_eq!(
        app.correct_opening_balance(
            household.alex,
            CorrectOpeningBalance {
                opening_balance: before.id,
                version: 1,
                starting_point: from_october("10.00", Unit::Eur),
            }
        )
        .await,
        Err(CorrectOpeningBalanceError::NotTheHouseholdCurrency { currency })
    );
    assert_eq!(
        app.opening_balance(household.joint).await.unwrap(),
        Some(before)
    );
}

/// The same for a flow, recorded or corrected. The error names the flow and the household's
/// currency.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_flow_in_another_currency_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app, "USD").await;
    track(&app, &household, "2450.00", Unit::Usd).await;
    let mixed = RecordTransaction {
        flows: vec![
            to_the_grocer(&household, "54.20", Unit::Usd),
            to_the_grocer(&household, "2.00", Unit::Eur),
        ],
        ..groceries(&household, "54.20", Unit::Usd)
    };

    assert_eq!(
        app.record_transaction(household.alex, mixed).await,
        Err(RecordTransactionError::NotTheHouseholdCurrency {
            flow: 1,
            currency: Unit::Usd
        })
    );
    assert_eq!(recorded(&app, &household).await, vec![]);

    let bought = app
        .record_transaction(household.alex, groceries(&household, "54.20", Unit::Usd))
        .await
        .unwrap();
    let corrected = app
        .correct_transaction(
            household.alex,
            CorrectTransaction {
                transaction: bought.id,
                version: 1,
                valid_time: bought.valid_time,
                flows: vec![CorrectedFlow {
                    flow: to_the_grocer(&household, "54.20", Unit::Eur),
                    continues: Some(bought.flows[0].id),
                }],
                note: None,
            },
        )
        .await;
    assert_eq!(
        corrected,
        Err(CorrectTransactionError::Rejected(
            RecordTransactionError::NotTheHouseholdCurrency {
                flow: 0,
                currency: Unit::Usd
            }
        ))
    );
    assert_eq!(recorded(&app, &household).await, vec![bought]);
}

// --- Decimals -----------------------------------------------------------------------

/// Given a household in JPY, when I record a flow of JPY 1,200, then it is stored without
/// decimals, and JPY 1,200.50 is rejected: the yen has no smaller unit.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn yen_have_no_decimals(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app, "JPY").await;

    assert_eq!(
        app.record_opening_balance(household.alex, opening(&household, "0.5", Unit::Jpy))
            .await,
        Err(RecordOpeningBalanceError::NotWholeMinorUnits)
    );
    track(&app, &household, "300000", Unit::Jpy).await;
    assert_eq!(
        app.record_transaction(household.alex, groceries(&household, "1200.50", Unit::Jpy))
            .await,
        Err(RecordTransactionError::NotWholeMinorUnits { flow: 0 })
    );
    let bought = app
        .record_transaction(household.alex, groceries(&household, "1200", Unit::Jpy))
        .await
        .unwrap();

    assert_eq!(bought.flows[0].amount.amount().to_string(), "1200");
    let left = balance(&app, &household).await.unwrap();
    assert_eq!(left, money("298800", Unit::Jpy));
    assert_eq!(left.amount().to_string(), "298800");
}

/// Given a household in KWD, when I record a flow of KWD 1.250, then it is stored with three
/// decimals, and KWD 1.2505 is rejected.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn dinars_have_three_decimals(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app, "KWD").await;
    track(&app, &household, "100", Unit::Kwd).await;

    assert_eq!(
        app.record_transaction(household.alex, groceries(&household, "1.2505", Unit::Kwd))
            .await,
        Err(RecordTransactionError::NotWholeMinorUnits { flow: 0 })
    );
    let bought = app
        .record_transaction(household.alex, groceries(&household, "1.25", Unit::Kwd))
        .await
        .unwrap();

    assert_eq!(bought.flows[0].amount.amount().to_string(), "1.250");
    assert_eq!(
        balance(&app, &household)
            .await
            .unwrap()
            .amount()
            .to_string(),
        "98.750"
    );
}

/// Given a household in JPY and the joint account owned 50/50, when I record spending of
/// JPY 1,201 from it, then the members' parts are whole yen and sum to JPY 1,201.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn members_parts_are_whole_yen(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app, "JPY").await;
    track(&app, &household, "300000", Unit::Jpy).await;
    let bought = app
        .record_transaction(household.alex, groceries(&household, "1201", Unit::Jpy))
        .await
        .unwrap();

    let mut out: Vec<Money> = app
        .member_figures(bought.id)
        .await
        .unwrap()
        .into_iter()
        .map(|figures| figures.out)
        .collect();

    // One yen cannot be halved. Who gets it depends on the IDs, so that it is not always
    // the same member (ADR-0019, decision 3).
    out.sort_by_key(Money::amount);
    assert_eq!(out, vec![money("600", Unit::Jpy), money("601", Unit::Jpy)]);
}

// --- Changing it --------------------------------------------------------------------

/// Given a household in EUR with no recorded amount, when I change its currency to JPY, then
/// amounts are recorded in JPY from then on, and the version in EUR is still stored. The time
/// zone, the members and the accounts stay as they were.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_currency_can_change_while_nothing_is_recorded(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let stored = pool.clone().connect_with(connect.clone()).await.unwrap();
    let app = test_app(pool, connect).await;
    let household = set_up(&app, "EUR").await;
    let before = app.household().await.unwrap().unwrap();
    let accounts = app.accounts().await.unwrap();

    let changed = app
        .change_currency(household.alex, change_to("JPY", 1))
        .await
        .unwrap();

    assert_eq!(changed.currency, Unit::Jpy);
    assert_eq!(changed.version.number, 2);
    assert_eq!(changed.version.recorded_by, household.alex);
    assert_eq!(changed.time_zone, before.time_zone);
    assert_eq!(changed.boundary, before.boundary);
    assert_eq!(changed.opening_party, before.opening_party);
    assert_eq!(app.household().await.unwrap(), Some(changed));
    assert_eq!(app.accounts().await.unwrap(), accounts);
    assert_eq!(stored_currencies(&stored).await, ["EUR", "JPY"]);

    track(&app, &household, "300000", Unit::Jpy).await;
    assert_eq!(
        balance(&app, &household).await,
        Some(money("300000", Unit::Jpy))
    );
}

/// The currency of every version of the household, as stored.
async fn stored_currencies(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT currency FROM household.household_versions ORDER BY version")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// Given a household whose only recorded amounts are void, when I change its currency, then
/// it is accepted. What was void stays stored in the old currency and counts nowhere; an
/// account can be tracked again, in the new one.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn void_amounts_do_not_hold_the_currency(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app, "EUR").await;
    track(&app, &household, "2450.00", Unit::Eur).await;
    let bought = app
        .record_transaction(household.alex, groceries(&household, "54.20", Unit::Eur))
        .await
        .unwrap();
    let known = bought.version.recorded_at;
    void(&app, &household, &bought).await;
    void_the_opening_balance(&app, &household).await;

    app.change_currency(household.alex, change_to("JPY", 1))
        .await
        .unwrap();

    track(&app, &household, "300000", Unit::Jpy).await;
    assert_eq!(
        balance(&app, &household).await,
        Some(money("300000", Unit::Jpy))
    );
    // As known before the change, everything is as it was then.
    let then = app
        .transaction_as_known_on(bought.id, known)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(then.flows[0].amount, money("54.20", Unit::Eur));
    let position = app
        .position_as_known_on(household.joint, october(31), known)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(position.amount, money("2395.80", Unit::Eur));
}

/// Given a household with an opening balance or a flow that is not void, when I try to change
/// its currency, then it is rejected with a typed error. An opening balance of zero is one
/// too.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_amount_that_counts_holds_the_currency(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app, "EUR").await;
    track(&app, &household, "0.00", Unit::Eur).await;
    let rejected = || app.change_currency(household.alex, change_to("JPY", 1));
    assert_eq!(rejected().await, Err(ChangeCurrencyError::AmountsRecorded));

    let bought = app
        .record_transaction(household.alex, groceries(&household, "54.20", Unit::Eur))
        .await
        .unwrap();
    assert_eq!(rejected().await, Err(ChangeCurrencyError::AmountsRecorded));

    void(&app, &household, &bought).await;
    assert_eq!(rejected().await, Err(ChangeCurrencyError::AmountsRecorded));
    assert_eq!(currency(&app).await, Unit::Eur);
}

/// A change that changes nothing stores nothing, as for every correction, also once amounts
/// are recorded.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn changing_to_the_same_currency_stores_nothing(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app, "EUR").await;
    track(&app, &household, "2450.00", Unit::Eur).await;
    let before = app.household().await.unwrap().unwrap();

    let same = app
        .change_currency(household.alex, change_to("EUR", 1))
        .await;

    assert_eq!(same, Ok(before.clone()));
    assert_eq!(app.household().await.unwrap(), Some(before));
}

/// A change names the version it replaces, and is rejected with the current one if that is
/// another (ADR-0010).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_change_of_an_older_version_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app, "EUR").await;
    let current = app
        .change_currency(household.alex, change_to("JPY", 1))
        .await
        .unwrap();

    assert_eq!(
        app.change_currency(household.alex, change_to("USD", 1))
            .await,
        Err(ChangeCurrencyError::VersionNotCurrent {
            current: Box::new(current.clone())
        })
    );
    assert_eq!(app.household().await.unwrap(), Some(current));
}

/// The currency to change to is one of the same list as at first setup.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_change_to_no_national_currency_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app, "EUR").await;

    for unknown in ["", "XAU", "ABC", "jpy"] {
        assert_eq!(
            app.change_currency(household.alex, change_to(unknown, 1))
                .await,
            Err(ChangeCurrencyError::UnknownCurrency),
            "{unknown:?}"
        );
    }
    assert_eq!(currency(&app).await, Unit::Eur);
}

/// Given two requests at the same moment, one that changes the currency and one that records
/// the first amount, then one of them is rejected.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_change_and_the_first_amount_exclude_each_other(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app, "EUR").await;

    let (changed, tracked) = tokio::join!(
        app.change_currency(household.alex, change_to("JPY", 1)),
        app.record_opening_balance(household.alex, opening(&household, "2450.00", Unit::Eur)),
    );

    match (changed, tracked) {
        (Ok(changed), Err(rejected)) => {
            assert_eq!(changed.currency, Unit::Jpy);
            assert_eq!(
                rejected,
                RecordOpeningBalanceError::NotTheHouseholdCurrency {
                    currency: Unit::Jpy
                }
            );
            assert_eq!(balance(&app, &household).await, None);
        }
        (Err(rejected), Ok(_)) => {
            assert_eq!(rejected, ChangeCurrencyError::AmountsRecorded);
            assert_eq!(currency(&app).await, Unit::Eur);
        }
        other => panic!("not one of each: {other:?}"),
    }
}
