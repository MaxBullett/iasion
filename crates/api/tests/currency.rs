//! The household's currency (S-017) in the API: the currencies to choose from, changing the
//! one of the household, and amounts that name it (ADR-0036, decision 17: routes, status
//! codes and problem types). Choosing it at first setup is in `household.rs`. The rules are
//! covered by `crates/app/tests/s017_choose_the_currency.rs`; here the application layer is
//! a fake.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use axum::body::Body;
use http::{Method, Request, StatusCode, header};
use iasion_api::access::TOKEN_HEADER;
use iasion_api::problem;
use iasion_app::{
    ChangeCurrency, ChangeCurrencyError, CorrectOpeningBalanceError, CorrectTransactionError,
    CounterpartyKind, RecordOpeningBalanceError, RecordTransactionError, RegisterAccountError,
    Unit, Version,
};
use jiff::civil::date;
use serde_json::{Value, json};
use support::*;

fn post(path: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method(Method::POST)
        .uri(path)
        .header(TOKEN_HEADER, token(SETUP_EMAIL))
        .header(header::ORIGIN, PUBLIC_ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn get(path: &str) -> Request<Body> {
    Request::get(path)
        .header(TOKEN_HEADER, token(SETUP_EMAIL))
        .body(Body::empty())
        .unwrap()
}

/// A household that counts in yen, with Alex's cash wallet, tracked from 2026-10-01 at
/// JPY 30,000, and Corner Grocer.
fn in_yen() -> FakeApp {
    let app = FakeApp::with_household();
    app.count_in(Unit::Jpy);
    app.add_existing_counterparty("Corner Grocer", CounterpartyKind::LegalEntity);
    app.add_existing_account("Alex's cash wallet", &[(alex().party(), 1, 1)], None);
    app
}

fn yen(amount: &str) -> Value {
    json!({ "amount": amount, "unit": "JPY" })
}

fn starting_point(balance: Value) -> Value {
    json!({ "first_day": "2026-10-01", "balance": balance })
}

fn flow(amount: Value) -> Value {
    json!({
        "from": { "account": account_id(0) },
        "to": { "counterparty": counterparty_id(0) },
        "amount": amount,
    })
}

fn groceries(amount: Value) -> Value {
    json!({ "date": "2026-10-14", "flows": [flow(amount)] })
}

fn change() -> Value {
    json!({ "currency": "JPY", "version": 1 })
}

const CHANGE: &str = "/api/household/currency";

// --- GET /api/currencies -------------------------------------------------------------

/// First setup, "it asks for the currency": the ones to choose from, by code, each with the
/// decimals it is written with. First setup needs them, so they are served before a household
/// exists, and afterwards to change it.
#[tokio::test]
async fn lists_the_currencies_before_and_after_first_setup() {
    for app in [FakeApp::new(), FakeApp::with_household()] {
        let api = TestApi::start_with_app(app).await;

        let reply = api.send(get("/api/currencies")).await;

        assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
        let currencies = reply.json();
        let currencies = currencies.as_array().unwrap();
        assert_eq!(currencies.len(), Unit::ALL.len());
        assert_eq!(currencies[0], json!({ "code": "AED", "decimals": 2 }));
        for known in [
            json!({ "code": "EUR", "decimals": 2 }),
            json!({ "code": "JPY", "decimals": 0 }),
            json!({ "code": "KWD", "decimals": 3 }),
        ] {
            assert!(currencies.contains(&known), "{known}");
        }
    }
}

// --- The session -----------------------------------------------------------------------

/// The session names the household's currency with its decimals, and the version a change of
/// it replaces.
#[tokio::test]
async fn the_session_names_the_currency() {
    let api = TestApi::start_with_app(in_yen()).await;

    let reply = api.session(&token(SETUP_EMAIL)).await;

    assert_eq!(
        reply.json()["household"],
        json!({
            "time_zone": "Asia/Tokyo",
            "today": "2026-11-29",
            "currency": { "code": "JPY", "decimals": 0 },
            "version": {
                "number": 1,
                "recorded_at": "2026-11-28T03:00:00Z",
                "recorded_by": ALEX_ID,
            },
        })
    );
}

// --- POST /api/household/currency --------------------------------------------------------

/// Changes it as the signed-in member, and answers with the household as the session shows
/// it.
#[tokio::test]
async fn changes_the_currency_as_the_signed_in_member() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;
    let mut body = change();
    body["recorded_by"] = json!(member_id(1));

    let reply = api.send(post(CHANGE, body)).await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    assert_eq!(
        reply.json(),
        json!({
            "time_zone": "Asia/Tokyo",
            "today": "2026-11-29",
            "currency": { "code": "JPY", "decimals": 0 },
            "version": {
                "number": 2,
                "recorded_at": "2026-11-28T03:00:00Z",
                "recorded_by": ALEX_ID,
            },
        })
    );
    assert_eq!(
        api.app.changed_currencies(),
        vec![(
            alex(),
            ChangeCurrency {
                version: 1,
                currency: "JPY".into()
            }
        )]
    );
}

/// The typed errors of a change, each with its problem type.
#[tokio::test]
async fn the_errors_of_a_change_are_problems() {
    for (error, status, problem_type) in [
        (
            ChangeCurrencyError::UnknownCurrency,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::UNKNOWN_CURRENCY,
        ),
        (
            ChangeCurrencyError::AmountsRecorded,
            StatusCode::CONFLICT,
            problem::CURRENCY_IN_USE,
        ),
        (
            ChangeCurrencyError::Unavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            problem::DATABASE_UNAVAILABLE,
        ),
    ] {
        let app = FakeApp::with_household();
        app.fail_change_currency(error);
        let api = TestApi::start_with_app(app).await;

        let reply = api.send(post(CHANGE, change())).await;

        reply.assert_problem(status, problem_type);
    }
}

/// A conflict answers with the household as it is now, as for every other fact.
#[tokio::test]
async fn a_change_of_an_older_version_answers_with_the_current_household() {
    let app = FakeApp::with_household();
    let current = household_in(
        Unit::Usd,
        Version {
            number: 2,
            ..household_version()
        },
    );
    app.fail_change_currency(ChangeCurrencyError::VersionNotCurrent {
        current: Box::new(current),
    });
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(post(CHANGE, change())).await;

    reply.assert_problem(StatusCode::CONFLICT, problem::VERSION_NOT_CURRENT);
    let current = &reply.json()["current"];
    assert_eq!(current["currency"], json!({ "code": "USD", "decimals": 2 }));
    assert_eq!(current["version"]["number"], 2);
}

#[tokio::test]
async fn a_malformed_change_is_rejected() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;

    for body in [
        json!({}),
        json!({ "currency": "JPY" }),
        json!({ "version": 1 }),
        json!({ "currency": 392, "version": 1 }),
        json!({ "currency": "JPY", "version": "1" }),
        json!({ "currency": "JPY", "version": -1 }),
    ] {
        let reply = api.send(post(CHANGE, body.clone())).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{body}");
        reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
    }
    assert!(api.app.changed_currencies().is_empty());
}

#[tokio::test]
async fn before_first_setup_there_is_no_currency_to_change() {
    let api = TestApi::start().await;

    let reply = api.send(post(CHANGE, change())).await;

    reply.assert_problem(StatusCode::CONFLICT, problem::FIRST_SETUP_PENDING);
    assert!(api.app.changed_currencies().is_empty());
}

// --- Amounts ---------------------------------------------------------------------------

/// Amounts go in and out in the household's currency, with its decimals: yen have none.
#[tokio::test]
async fn amounts_name_the_households_currency() {
    let app = in_yen();
    let api = TestApi::start_with_app(app).await;

    let tracked = api
        .send(post(
            &format!("/api/accounts/{}/opening-balance", account_id(0)),
            starting_point(yen("30000")),
        ))
        .await;
    let bought = api
        .send(post("/api/transactions", groceries(yen("1200"))))
        .await;

    assert_eq!(tracked.status, StatusCode::CREATED, "{}", tracked.body);
    assert_eq!(tracked.json()["opening_balance"]["balance"], yen("30000"));
    assert_eq!(tracked.json()["units"], json!(["JPY"]));
    assert_eq!(bought.status, StatusCode::CREATED, "{}", bought.body);
    assert_eq!(bought.json()["flows"][0]["amount"], yen("1200"));
    let (_, command) = &api.app.recorded_opening_balances()[0];
    assert_eq!(command.starting_point.unit, Unit::Jpy);
    let (_, command) = &api.app.recorded_transactions()[0];
    assert_eq!(command.flows[0].unit, Unit::Jpy);
}

/// Every account holds the household's currency.
#[tokio::test]
async fn an_accounts_unit_is_the_households_currency() {
    let api = TestApi::start_with_app(in_yen()).await;

    let reply = api.send(get("/api/accounts")).await;

    assert_eq!(reply.json()[0]["units"], json!(["JPY"]));
}

/// Given a household in another currency than an amount names, then it is rejected with a
/// typed error: `currency` is the household's, and for a flow `pointer` leads to the amount.
#[tokio::test]
async fn an_amount_in_another_currency_is_a_problem() {
    let euros = json!({ "amount": "12.00", "unit": "EUR" });
    let currency = Unit::Jpy;
    let app = in_yen();
    let opening = app.add_existing_opening_balance(
        account_id(0).parse().unwrap(),
        date(2026, 9, 30),
        "30000",
    );
    app.fail_register_account(RegisterAccountError::NotTheHouseholdCurrency { currency });
    app.fail_record_opening_balance(RecordOpeningBalanceError::NotTheHouseholdCurrency {
        currency,
    });
    app.fail_correct_opening_balance(CorrectOpeningBalanceError::NotTheHouseholdCurrency {
        currency,
    });
    app.fail_record_transaction(RecordTransactionError::NotTheHouseholdCurrency {
        flow: 1,
        currency,
    });
    app.fail_correct_transaction(CorrectTransactionError::Rejected(
        RecordTransactionError::NotTheHouseholdCurrency { flow: 0, currency },
    ));
    let api = TestApi::start_with_app(app).await;
    let two_flows = json!({
        "date": "2026-10-14",
        "flows": [flow(yen("1200")), flow(euros.clone())],
    });
    let mut corrected = groceries(euros.clone());
    corrected["version"] = json!(1);
    let mut corrected_opening = starting_point(euros.clone());
    corrected_opening["version"] = json!(1);

    for (path, body, pointer) in [
        (
            "/api/accounts".to_string(),
            json!({
                "name": "Joint current account",
                "owners": [
                    { "party": ALEX_ID, "share": { "numerator": 1, "denominator": 1 } },
                ],
                "institution": null,
                "opening_balance": starting_point(euros.clone()),
            }),
            Value::Null,
        ),
        (
            format!("/api/accounts/{}/opening-balance", account_id(0)),
            starting_point(euros.clone()),
            Value::Null,
        ),
        (
            format!("/api/opening-balances/{opening}/correction"),
            corrected_opening,
            Value::Null,
        ),
        (
            "/api/transactions".to_string(),
            two_flows,
            json!("/flows/1/amount"),
        ),
        (
            format!("/api/transactions/{}/correction", transaction_id(0)),
            corrected,
            json!("/flows/0/amount"),
        ),
    ] {
        let reply = api.send(post(&path, body)).await;

        assert_eq!(
            reply.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{path}: {}",
            reply.body
        );
        reply.assert_problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::NOT_THE_HOUSEHOLD_CURRENCY,
        );
        assert_eq!(reply.json()["currency"], "JPY", "{path}");
        assert_eq!(reply.json()["pointer"], pointer, "{path}");
    }
}

/// A unit that is no currency at all is malformed: the frontend never sends one.
#[tokio::test]
async fn an_unknown_unit_is_malformed() {
    let api = TestApi::start_with_app(in_yen()).await;

    for unit in [
        json!("XAU"),
        json!("jpy"),
        json!(""),
        json!(392),
        Value::Null,
    ] {
        let body = groceries(json!({ "amount": "1200", "unit": unit }));

        let reply = api.send(post("/api/transactions", body)).await;

        reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
    }
    assert!(api.app.recorded_transactions().is_empty());
}
