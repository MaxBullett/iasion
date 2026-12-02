//! The route of S-004: `POST /api/accounts/{id}/opening-balance`; the opening balance
//! an account is registered with, `POST /api/accounts` with `opening_balance`; and the
//! opening balance in the accounts `GET /api/accounts` shows (ADR-0036, decision 17: routes,
//! status codes and problem types). The domain rules behind them are covered by
//! `crates/app/tests/s004_record_an_opening_balance.rs`; here the application layer is
//! a fake.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use axum::body::Body;
use http::{Method, Request, StatusCode, header};
use iasion_api::access::TOKEN_HEADER;
use iasion_api::problem::{self, ProblemType};
use iasion_app::{
    AccountId, CounterpartyKind, MemberId, Money, PartyId, RecordOpeningBalanceError,
    RegisterAccountError, StartingPoint,
};
use jiff::civil::date;
use serde_json::{Value, json};
use support::*;

fn record(email: &str, account: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method(Method::POST)
        .uri(format!("/api/accounts/{account}/opening-balance"))
        .header(TOKEN_HEADER, token(email))
        .header(header::ORIGIN, PUBLIC_ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn register(email: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method(Method::POST)
        .uri("/api/accounts")
        .header(TOKEN_HEADER, token(email))
        .header(header::ORIGIN, PUBLIC_ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn list(email: &str) -> Request<Body> {
    Request::get("/api/accounts")
        .header(TOKEN_HEADER, token(email))
        .body(Body::empty())
        .unwrap()
}

/// EUR `amount`, a decimal string.
fn eur(amount: &str) -> Money {
    Money::eur(amount.parse().unwrap()).unwrap()
}

fn share(numerator: u64, denominator: u64) -> Value {
    json!({ "numerator": numerator, "denominator": denominator })
}

/// The reference household: Alex (the setup email) and Sam, Example Bank, and the
/// joint current account at Example Bank, half each.
fn household() -> (FakeApp, AccountId) {
    let app = FakeApp::with_household();
    let sam = app.add_existing_member("Sam").party();
    let bank = app.add_existing_counterparty("Example Bank", CounterpartyKind::Institution);
    let joint = app.add_existing_account(
        "Joint current account",
        &[(alex().party(), 1, 2), (sam, 1, 2)],
        Some(bank),
    );
    (app, joint)
}

/// "Existing account": EUR 2,450.00 at the end of 2026-09-30, as in S-004.
fn existing_account() -> Value {
    json!({
        "starting_point": "existing_account",
        "date": "2026-09-30",
        "balance": { "amount": "2450.00", "unit": "EUR" },
    })
}

/// "New account", opened on 2026-10-15, as in S-004.
fn new_account() -> Value {
    json!({ "starting_point": "new_account", "opened_on": "2026-10-15" })
}

/// The joint account as the API shows it, with `opening_balance`.
fn joint_shown(opening_balance: Value) -> Value {
    json!({
        "id": account_id(0),
        "name": "Joint current account",
        "owners": [
            { "party": ALEX_ID, "name": "Alex", "share": share(1, 2) },
            { "party": member_id(1), "name": "Sam", "share": share(1, 2) },
        ],
        "institution": { "party": counterparty_id(0), "name": "Example Bank" },
        "units": ["EUR"],
        "opening_balance": opening_balance,
    })
}

/// An opening balance as the API shows it.
fn opening_balance_shown(date: &str, amount: &str) -> Value {
    json!({ "date": date, "balance": { "amount": amount, "unit": "EUR" } })
}

/// Sam's login identity, where a test gives Sam one.
const SAM_EMAIL: &str = "sam@example.com";

/// The ID of ACME GmbH's implicit account in these tests.
const ACME_IMPLICIT_ACCOUNT: &str = "019acb3e-0000-7000-a000-0000000000ff";

// --- POST /api/accounts/{id}/opening-balance --------------------------------------

/// S-004: "Given an account without an opening balance, when I record an opening
/// balance of EUR 2,450.00 for the end of 2026-09-30, then …" The API passes on an
/// "existing account" starting point with its date and balance, and answers 201 with
/// the account, which now shows its opening balance. ADR-0036, decision 8: the acting
/// member is the signed-in one, never something in the body.
#[tokio::test]
async fn records_an_existing_accounts_balance_as_the_signed_in_member() {
    let (app, joint) = household();
    let api = TestApi::start_with_app(app).await;
    let mut body = existing_account();
    body["recorded_by"] = json!(member_id(1));

    let reply = api.send(record(SETUP_EMAIL, &account_id(0), body)).await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(
        reply.json(),
        joint_shown(opening_balance_shown("2026-09-30", "2450.00"))
    );
    let recorded = api.app.recorded_opening_balances();
    assert_eq!(recorded.len(), 1);
    let (acting, command) = &recorded[0];
    assert_eq!(acting.to_string(), ALEX_ID);
    assert_eq!(command.account, joint);
    match &command.starting_point {
        StartingPoint::ExistingAccount { date: at, balance } => {
            assert_eq!(*at, date(2026, 9, 30));
            assert_eq!(Money::eur(*balance).unwrap(), eur("2450.00"));
        }
        other => panic!("expected an existing account, got {other:?}"),
    }
}

/// S-004: "Given a new account opened on 2026-10-15, when I record its starting point
/// as "new account", then an opening balance of EUR 0.00 is recorded for the end of
/// 2026-10-14 (ADR-0015)." The API passes on the day the account was opened; the app
/// works out the day before, and the account shows it.
#[tokio::test]
async fn records_a_new_accounts_starting_point() {
    let (app, joint) = household();
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(record(SETUP_EMAIL, &account_id(0), new_account()))
        .await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(
        reply.json(),
        joint_shown(opening_balance_shown("2026-10-14", "0.00"))
    );
    let recorded = api.app.recorded_opening_balances();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].1.account, joint);
    match &recorded[0].1.starting_point {
        StartingPoint::NewAccount { opened_on } => assert_eq!(*opened_on, date(2026, 10, 15)),
        other => panic!("expected a new account, got {other:?}"),
    }
}

/// ADR-0036, decision 8; ADR-0028: the opening balance is recorded by whoever signed
/// in through Access, here Sam, whatever the body says.
#[tokio::test]
async fn the_acting_member_comes_from_the_access_identity() {
    let (app, _) = household();
    let sam = MemberId::from_party(party(&member_id(1)));
    app.add_identity(SAM_EMAIL, sam);
    let api = TestApi::start_with_app(app).await;
    let mut body = existing_account();
    body["recorded_by"] = json!(ALEX_ID);
    body["acting"] = json!(ALEX_ID);

    let reply = api.send(record(SAM_EMAIL, &account_id(0), body)).await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    let recorded = api.app.recorded_opening_balances();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].0, sam);
}

/// Amounts are decimal strings, never JSON numbers (ADR-0036, decision 12), and always
/// shown with two decimals, the minor units of EUR (ADR-0019): what was entered as
/// "2450" is shown as "2450.00". Negative and zero balances are allowed (ADR-0030).
#[tokio::test]
async fn amounts_are_shown_with_two_decimals() {
    for (entered, shown) in [
        ("2450", "2450.00"),
        ("2450.5", "2450.50"),
        ("-120.5", "-120.50"),
        ("0", "0.00"),
        ("1234567.89", "1234567.89"),
    ] {
        let (app, _) = household();
        let api = TestApi::start_with_app(app).await;
        let mut body = existing_account();
        body["balance"]["amount"] = json!(entered);

        let reply = api.send(record(SETUP_EMAIL, &account_id(0), body)).await;

        assert_eq!(
            reply.status,
            StatusCode::CREATED,
            "{entered}: {}",
            reply.body
        );
        assert_eq!(
            reply.json()["opening_balance"],
            opening_balance_shown("2026-09-30", shown),
            "{entered}"
        );
    }
}

/// S-004: "Given an account with an opening balance, when I record a second one, then
/// it is rejected." The problem names the opening balance it has (ADR-0015,
/// decision 4).
#[tokio::test]
async fn a_second_opening_balance_is_a_conflict_that_names_the_first() {
    let (app, joint) = household();
    let first = app.add_existing_opening_balance(joint, date(2026, 9, 30), "2450.00");
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(record(SETUP_EMAIL, &account_id(0), new_account()))
        .await;

    reply.assert_problem(StatusCode::CONFLICT, problem::OPENING_BALANCE_EXISTS);
    assert_eq!(reply.json()["title"], "The account has an opening balance");
    assert_eq!(reply.json()["opening_balance"], json!(first.to_string()));
    assert_eq!(
        reply.json()["opening_balance"],
        json!(opening_balance_id(0))
    );
}

/// S-004: "Given counterparty "ACME GmbH", when I record an opening balance on its
/// implicit account, then it is rejected: implicit accounts never take one
/// (ADR-0056)."
#[tokio::test]
async fn an_implicit_account_takes_no_opening_balance() {
    let (app, _) = household();
    app.add_existing_counterparty("ACME GmbH", CounterpartyKind::LegalEntity);
    app.fail_record_opening_balance(RecordOpeningBalanceError::ImplicitAccount);
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(record(
            SETUP_EMAIL,
            ACME_IMPLICIT_ACCOUNT,
            existing_account(),
        ))
        .await;

    reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem::IMPLICIT_ACCOUNT);
    assert_eq!(
        reply.json()["title"],
        "An implicit account takes no opening balance"
    );
    let recorded = api.app.recorded_opening_balances();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].1.account.to_string(), ACME_IMPLICIT_ACCOUNT);
}

/// ADR-0030, decision 2: an opening balance's date is not after today in the
/// household's time zone. The problem names today, as a date.
#[tokio::test]
async fn a_date_after_today_names_today() {
    let (app, _) = household();
    app.fail_record_opening_balance(RecordOpeningBalanceError::AfterToday {
        today: date(2026, 11, 29),
    });
    let api = TestApi::start_with_app(app).await;
    let mut body = existing_account();
    body["date"] = json!("2026-11-30");

    let reply = api.send(record(SETUP_EMAIL, &account_id(0), body)).await;

    reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem::AFTER_TODAY);
    assert_eq!(reply.json()["title"], "The date is after today");
    assert_eq!(reply.json()["today"], "2026-11-29");
    match &api.app.recorded_opening_balances()[0].1.starting_point {
        StartingPoint::ExistingAccount { date: at, .. } => assert_eq!(*at, date(2026, 11, 30)),
        other => panic!("expected an existing account, got {other:?}"),
    }
}

/// ADR-0019, ADR-0033 decision 11: an amount that is not in whole cents is the app's
/// to reject; the API passes it on as entered, never rounded.
#[tokio::test]
async fn an_amount_not_in_whole_cents_is_passed_on_and_rejected() {
    let (app, _) = household();
    app.fail_record_opening_balance(RecordOpeningBalanceError::NotWholeMinorUnits);
    let api = TestApi::start_with_app(app).await;
    let mut body = existing_account();
    body["balance"]["amount"] = json!("2450.001");

    let reply = api.send(record(SETUP_EMAIL, &account_id(0), body)).await;

    reply.assert_problem(
        StatusCode::UNPROCESSABLE_ENTITY,
        problem::NOT_WHOLE_MINOR_UNITS,
    );
    assert_eq!(reply.json()["title"], "The amount is not in whole cents");
    match &api.app.recorded_opening_balances()[0].1.starting_point {
        StartingPoint::ExistingAccount { balance, .. } => {
            assert_eq!(balance.to_string(), "2450.001");
        }
        other => panic!("expected an existing account, got {other:?}"),
    }
}

/// An amount whose absolute value is 10^18 or more is out of range (S-004 contract,
/// ADR-0033 decision 11). The app decides; the API maps it.
#[tokio::test]
async fn an_amount_out_of_range_is_a_problem() {
    let (app, _) = household();
    app.fail_record_opening_balance(RecordOpeningBalanceError::AmountOutOfRange);
    let api = TestApi::start_with_app(app).await;
    let mut body = existing_account();
    body["balance"]["amount"] = json!("1000000000000000000.00");

    let reply = api.send(record(SETUP_EMAIL, &account_id(0), body)).await;

    reply.assert_problem(
        StatusCode::UNPROCESSABLE_ENTITY,
        problem::AMOUNT_OUT_OF_RANGE,
    );
    assert_eq!(reply.json()["title"], "The amount is too large");
}

/// No current account has the ID in the path: not found.
#[tokio::test]
async fn an_unknown_account_is_not_found() {
    let (app, _) = household();
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(record(SETUP_EMAIL, &account_id(7), existing_account()))
        .await;

    reply.assert_problem(StatusCode::NOT_FOUND, problem::NOT_FOUND);
    assert_eq!(api.app.recorded_opening_balances().len(), 1);
}

/// A path whose account ID is not an ID names no account: not found, and the app is
/// not asked.
#[tokio::test]
async fn a_path_id_that_is_not_an_id_is_not_found() {
    let (app, _) = household();
    let api = TestApi::start_with_app(app).await;

    for id in ["joint-current-account", "1", &member_id(0)[..35]] {
        let reply = api.send(record(SETUP_EMAIL, id, existing_account())).await;
        reply.assert_problem(StatusCode::NOT_FOUND, problem::NOT_FOUND);
    }
    assert!(api.app.recorded_opening_balances().is_empty());
}

/// No database: unavailable, as everywhere.
#[tokio::test]
async fn unavailable_is_a_problem() {
    let (app, _) = household();
    app.fail_record_opening_balance(RecordOpeningBalanceError::Unavailable);
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(record(SETUP_EMAIL, &account_id(0), existing_account()))
        .await;

    reply.assert_problem(
        StatusCode::SERVICE_UNAVAILABLE,
        problem::DATABASE_UNAVAILABLE,
    );
}

/// A body that is not a starting point is rejected before the app sees it: the
/// starting point is `existing_account` or `new_account`; amounts are decimal strings,
/// never JSON numbers (ADR-0036, decision 12), in EUR only in R1 (ADR-0055); dates are
/// `YYYY-MM-DD` (ADR-0036, decision 13).
#[tokio::test]
async fn a_malformed_starting_point_is_rejected() {
    let (app, _) = household();
    let api = TestApi::start_with_app(app).await;
    let existing = |date: Value, balance: Value| json!({ "starting_point": "existing_account", "date": date, "balance": balance });
    let eur = |amount: Value| json!({ "amount": amount, "unit": "EUR" });

    for body in [
        json!({}),
        json!({ "date": "2026-09-30", "balance": eur(json!("2450.00")) }),
        json!({ "starting_point": "opening_balance", "date": "2026-09-30", "balance": eur(json!("2450.00")) }),
        json!({ "starting_point": "existing", "date": "2026-09-30", "balance": eur(json!("2450.00")) }),
        json!({ "starting_point": "existing_account", "balance": eur(json!("2450.00")) }),
        json!({ "starting_point": "existing_account", "date": "2026-09-30" }),
        json!({ "starting_point": "existing_account", "opened_on": "2026-10-15" }),
        existing(json!("2026-09-30"), json!("2450.00")),
        existing(json!("2026-09-30"), json!({ "amount": "2450.00" })),
        existing(json!("2026-09-30"), json!({ "unit": "EUR" })),
        existing(json!("2026-09-30"), eur(json!(2450.00))),
        existing(json!("2026-09-30"), eur(json!(2450))),
        existing(json!("2026-09-30"), eur(json!("abc"))),
        existing(json!("2026-09-30"), eur(json!(""))),
        existing(json!("2026-09-30"), eur(json!("2,450.00"))),
        existing(json!("2026-09-30"), eur(Value::Null)),
        existing(
            json!("2026-09-30"),
            json!({ "amount": "2450.00", "unit": "USD" }),
        ),
        existing(
            json!("2026-09-30"),
            json!({ "amount": "2450.00", "unit": 978 }),
        ),
        existing(json!("30.09.2026"), eur(json!("2450.00"))),
        existing(json!("2026-9-30"), eur(json!("2450.00"))),
        existing(json!("2026-02-30"), eur(json!("2450.00"))),
        existing(json!("2026-09-30T00:00:00Z"), eur(json!("2450.00"))),
        existing(Value::Null, eur(json!("2450.00"))),
        json!({ "starting_point": "new_account" }),
        json!({ "starting_point": "new_account", "date": "2026-10-15" }),
        json!({ "starting_point": "new_account", "opened_on": "tomorrow" }),
        json!({ "starting_point": "new_account", "opened_on": "2026-13-01" }),
        json!({ "starting_point": "new_account", "opened_on": 20261015 }),
    ] {
        let reply = api
            .send(record(SETUP_EMAIL, &account_id(0), body.clone()))
            .await;
        assert_eq!(
            reply.status,
            StatusCode::BAD_REQUEST,
            "{body}: {}",
            reply.body
        );
        reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
    }
    assert!(api.app.recorded_opening_balances().is_empty());
}

// --- POST /api/accounts with an opening balance ----------------------------------

/// The reference household without accounts: Alex (the setup email) and Sam, and
/// Example Bank.
fn household_without_accounts() -> FakeApp {
    let app = FakeApp::with_household();
    app.add_existing_member("Sam");
    app.add_existing_counterparty("Example Bank", CounterpartyKind::Institution);
    app
}

/// The joint current account at Example Bank, half each, registered with
/// `opening_balance` as its starting point.
fn joint_from(opening_balance: Value) -> Value {
    json!({
        "name": "Joint current account",
        "owners": [
            { "party": ALEX_ID, "share": share(1, 2) },
            { "party": member_id(1), "share": share(1, 2) },
        ],
        "institution": counterparty_id(0),
        "opening_balance": opening_balance,
    })
}

/// S-004: "Given I register an account and start tracking it from a balance …, then the
/// account and its opening balance are recorded together." The registration carries
/// the starting point, in the shape of `POST /api/accounts/{id}/opening-balance`, and
/// answers 201 with the account showing its opening balance.
#[tokio::test]
async fn registers_an_account_from_a_balance() {
    let api = TestApi::start_with_app(household_without_accounts()).await;

    let reply = api
        .send(register(SETUP_EMAIL, joint_from(existing_account())))
        .await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(
        reply.json(),
        joint_shown(opening_balance_shown("2026-09-30", "2450.00"))
    );
    let registered = api.app.registered_accounts();
    assert_eq!(registered.len(), 1);
    match &registered[0].1.starting_point {
        Some(StartingPoint::ExistingAccount { date: at, balance }) => {
            assert_eq!(*at, date(2026, 9, 30));
            assert_eq!(Money::eur(*balance).unwrap(), eur("2450.00"));
        }
        other => panic!("expected a balance, got {other:?}"),
    }
    // One command: nothing is recorded separately.
    assert!(api.app.recorded_opening_balances().is_empty());
}

/// S-004: "… start tracking it from its opening day …": the registration passes on the
/// day it opened, and the account shows EUR 0.00 at the end of the day before.
#[tokio::test]
async fn registers_an_account_from_its_opening_day() {
    let api = TestApi::start_with_app(household_without_accounts()).await;

    let reply = api
        .send(register(SETUP_EMAIL, joint_from(new_account())))
        .await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(
        reply.json(),
        joint_shown(opening_balance_shown("2026-10-14", "0.00"))
    );
    match &api.app.registered_accounts()[0].1.starting_point {
        Some(StartingPoint::NewAccount { opened_on }) => {
            assert_eq!(*opened_on, date(2026, 10, 15));
        }
        other => panic!("expected an opening day, got {other:?}"),
    }
}

/// S-004: "Given I register an account and choose to start tracking it later, then it
/// is registered without an opening balance." Later is a missing or `null`
/// `opening_balance`, as for the clients of S-003.
#[tokio::test]
async fn registers_an_account_to_start_later() {
    for opening_balance in [None, Some(Value::Null)] {
        let api = TestApi::start_with_app(household_without_accounts()).await;
        let mut body = joint_from(Value::Null);
        match opening_balance {
            None => {
                body.as_object_mut().unwrap().remove("opening_balance");
            }
            Some(value) => body["opening_balance"] = value,
        }

        let reply = api.send(register(SETUP_EMAIL, body)).await;

        assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
        assert_eq!(reply.json(), joint_shown(Value::Null));
        assert_eq!(api.app.registered_accounts()[0].1.starting_point, None);
    }
}

/// A starting point that is not one is rejected before the app sees it, as when
/// recording it later: nothing is registered.
#[tokio::test]
async fn registering_with_a_malformed_opening_balance_is_rejected() {
    let api = TestApi::start_with_app(household_without_accounts()).await;

    for opening_balance in [
        json!({}),
        json!("later"),
        json!({ "starting_point": "later" }),
        json!({ "starting_point": "existing_account", "date": "2026-09-30" }),
        json!({ "starting_point": "existing_account", "date": "30.09.2026", "balance": { "amount": "2450.00", "unit": "EUR" } }),
        json!({ "starting_point": "existing_account", "date": "2026-09-30", "balance": { "amount": 2450, "unit": "EUR" } }),
        json!({ "starting_point": "existing_account", "date": "2026-09-30", "balance": { "amount": "2,450.00", "unit": "EUR" } }),
        json!({ "starting_point": "existing_account", "date": "2026-09-30", "balance": { "amount": "2450.00", "unit": "USD" } }),
        json!({ "starting_point": "new_account" }),
        json!({ "starting_point": "new_account", "opened_on": "tomorrow" }),
    ] {
        let reply = api
            .send(register(SETUP_EMAIL, joint_from(opening_balance.clone())))
            .await;
        reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
        assert!(
            api.app.registered_accounts().is_empty(),
            "{opening_balance}"
        );
    }
}

/// An amount too large to be read at all is out of range, as when recording it later
/// (ADR-0033, decision 11), and nothing is registered.
#[tokio::test]
async fn registering_with_an_amount_too_large_to_read_is_out_of_range() {
    let api = TestApi::start_with_app(household_without_accounts()).await;
    let mut opening_balance = existing_account();
    opening_balance["balance"]["amount"] = json!("100000000000000000000000000000000");

    let reply = api
        .send(register(SETUP_EMAIL, joint_from(opening_balance)))
        .await;

    reply.assert_problem(
        StatusCode::UNPROCESSABLE_ENTITY,
        problem::AMOUNT_OUT_OF_RANGE,
    );
    assert!(api.app.registered_accounts().is_empty());
}

/// S-004: "… when the opening balance is rejected, the account is not registered
/// either." The errors of the starting point are those of recording it later, with the
/// same problem types (ADR-0036, decision 9).
#[tokio::test]
async fn a_rejected_starting_point_is_the_problem_of_recording_it() {
    for (error, problem_type) in [
        (
            RegisterAccountError::AfterToday {
                today: date(2026, 11, 29),
            },
            problem::AFTER_TODAY,
        ),
        (
            RegisterAccountError::NotWholeMinorUnits,
            problem::NOT_WHOLE_MINOR_UNITS,
        ),
        (
            RegisterAccountError::AmountOutOfRange,
            problem::AMOUNT_OUT_OF_RANGE,
        ),
    ] {
        let app = household_without_accounts();
        app.fail_register_account(error);
        let api = TestApi::start_with_app(app).await;

        let reply = api
            .send(register(SETUP_EMAIL, joint_from(existing_account())))
            .await;

        reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem_type);
        if problem_type == problem::AFTER_TODAY {
            assert_eq!(reply.json()["today"], "2026-11-29");
        }
        let listed = api.send(list(SETUP_EMAIL)).await;
        assert_eq!(listed.json(), json!([]), "{problem_type}");
    }
}

// --- GET /api/accounts ------------------------------------------------------------

/// S-004: "Given an account without an opening balance, when I view the accounts, then
/// it is shown as having no starting point, not as zero …" The API shows no opening
/// balance as `null`, never as 0.00; an account with one shows its date and balance.
#[tokio::test]
async fn lists_accounts_with_and_without_an_opening_balance() {
    let (app, joint) = household();
    app.add_existing_account("Alex's cash wallet", &[(alex().party(), 1, 1)], None);
    app.add_existing_opening_balance(joint, date(2026, 9, 30), "2450");
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(list(SETUP_EMAIL)).await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    let accounts = reply.json();
    assert_eq!(
        accounts[0],
        joint_shown(opening_balance_shown("2026-09-30", "2450.00"))
    );
    assert_eq!(accounts[1]["name"], "Alex's cash wallet");
    assert_eq!(accounts[1]["opening_balance"], Value::Null);
    assert!(
        accounts[1]
            .as_object()
            .unwrap()
            .contains_key("opening_balance")
    );
}

/// ADR-0030: a negative opening balance is shown with its minus sign and two decimals.
#[tokio::test]
async fn lists_a_negative_opening_balance() {
    let (app, joint) = household();
    app.add_existing_opening_balance(joint, date(2026, 9, 30), "-120.5");
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(list(SETUP_EMAIL)).await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    assert_eq!(
        reply.json()[0]["opening_balance"],
        opening_balance_shown("2026-09-30", "-120.50")
    );
}

// --- Who may ----------------------------------------------------------------------

/// ADR-0024: while no household exists, only first setup is served.
#[tokio::test]
async fn before_first_setup_no_opening_balance_is_recorded() {
    let api = TestApi::start().await;

    let reply = api
        .send(record(SETUP_EMAIL, &account_id(0), existing_account()))
        .await;

    reply.assert_problem(StatusCode::CONFLICT, problem::FIRST_SETUP_PENDING);
    assert!(api.app.recorded_opening_balances().is_empty());
}

/// S-014: once a household exists, an email that is no login identity may not record
/// an opening balance.
#[tokio::test]
async fn an_unknown_email_is_denied() {
    let (app, _) = household();
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(record(OTHER_EMAIL, &account_id(0), existing_account()))
        .await;

    reply.assert_problem(StatusCode::FORBIDDEN, problem::ACCESS_DENIED);
    assert!(api.app.recorded_opening_balances().is_empty());
}

// --- The API description ----------------------------------------------------------

/// ADR-0036, decisions 1 and 9: the route, the account's opening balance and the new
/// problem types are in the API description, and each type serializes as its constant.
#[tokio::test]
async fn the_route_and_its_problem_types_are_described() {
    let description: Value =
        serde_json::from_str(&iasion_api::openapi().to_json().unwrap()).unwrap();

    assert!(
        description["paths"]["/api/accounts/{id}/opening-balance"]["post"].is_object(),
        "no POST /api/accounts/{{id}}/opening-balance"
    );
    let new_account = &description["components"]["schemas"]["NewAccount"];
    assert!(
        new_account["properties"]["opening_balance"].is_object(),
        "{new_account}"
    );
    let account = &description["components"]["schemas"]["Account"];
    assert!(
        account["required"]
            .as_array()
            .unwrap()
            .contains(&json!("opening_balance")),
        "{account}"
    );
    let described = description["components"]["schemas"]["ProblemType"]["enum"]
        .as_array()
        .unwrap();
    for uri in [
        problem::IMPLICIT_ACCOUNT,
        problem::OPENING_BALANCE_EXISTS,
        problem::AFTER_TODAY,
        problem::NOT_WHOLE_MINOR_UNITS,
        problem::AMOUNT_OUT_OF_RANGE,
    ] {
        assert!(described.contains(&json!(uri)), "{uri} is not described");
        assert!(
            ProblemType::ALL.iter().any(|known| known.uri() == uri),
            "{uri} is not in ProblemType::ALL"
        );
    }
    assert_eq!(
        [
            problem::IMPLICIT_ACCOUNT,
            problem::OPENING_BALANCE_EXISTS,
            problem::AFTER_TODAY,
            problem::NOT_WHOLE_MINOR_UNITS,
            problem::AMOUNT_OUT_OF_RANGE,
        ],
        [
            "/problems/implicit-account",
            "/problems/opening-balance-exists",
            "/problems/after-today",
            "/problems/not-whole-minor-units",
            "/problems/amount-out-of-range",
        ]
    );
}

fn party(id: &str) -> PartyId {
    PartyId::from_uuid(uuid::Uuid::parse_str(id).unwrap())
}
