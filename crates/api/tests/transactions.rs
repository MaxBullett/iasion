//! The route of S-005 and S-006: `POST /api/transactions`, tagged with what is recorded
//! (ADR-0061, ADR-0065; ADR-0036, decision 17: routes, status codes and problem types).
//! Money in and money out name an account, a counterparty, a date or an interval, an
//! amount without a sign and an optional note; the answer is the transaction with its
//! flows. The domain rules behind it are covered by `crates/app/tests/s005_record_income.rs`
//! and `s006_record_spending.rs`; here the application layer is a fake.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use axum::body::Body;
use http::{Method, Request, StatusCode, header};
use iasion_api::access::TOKEN_HEADER;
use iasion_api::problem::{self, ProblemType};
use iasion_app::{
    AccountId, CounterpartyKind, MemberId, Money, PartyId, RecordTransactionError, Recording,
    ValidTime,
};
use jiff::civil::date;
use serde_json::{Value, json};
use support::*;

fn record(email: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method(Method::POST)
        .uri("/api/transactions")
        .header(TOKEN_HEADER, token(email))
        .header(header::ORIGIN, PUBLIC_ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

/// EUR `amount`, a decimal string.
fn eur(amount: &str) -> Money {
    Money::eur(amount.parse().unwrap()).unwrap()
}

fn money(amount: &str) -> Value {
    json!({ "amount": amount, "unit": "EUR" })
}

/// The reference household: Alex (the setup email) and Sam, ACME GmbH, Example Bank,
/// and the joint current account at Example Bank, half each.
fn household() -> (FakeApp, AccountId, PartyId) {
    let app = FakeApp::with_household();
    let sam = app.add_existing_member("Sam").party();
    let acme = app.add_existing_counterparty("ACME GmbH", CounterpartyKind::LegalEntity);
    let bank = app.add_existing_counterparty("Example Bank", CounterpartyKind::Institution);
    let joint = app.add_existing_account(
        "Joint current account",
        &[(alex().party(), 1, 2), (sam, 1, 2)],
        Some(bank),
    );
    (app, joint, acme)
}

/// S-005's salary as the form sends it: EUR 3,800.00 from ACME GmbH into the joint
/// current account at 2026-10-28, with its note.
fn salary() -> Value {
    json!({
        "recording": "money_in",
        "account": account_id(0),
        "counterparty": counterparty_id(0),
        "date": "2026-10-28",
        "amount": money("3800.00"),
        "note": "October salary, includes bonus",
    })
}

/// The answer for S-005's salary, the first transaction the fake records, by
/// `recorded_by`.
fn salary_shown(recorded_by: &str, note: Value) -> Value {
    json!({
        "id": transaction_id(0),
        "version": {
            "number": 1,
            "recorded_at": "2026-11-29T03:00:00Z",
            "recorded_by": recorded_by,
        },
        "valid_time": { "date": "2026-10-28" },
        "note": note,
        "flows": [
            {
                "id": flow_id(0, 0),
                "account": {
                    "kind": "registered",
                    "id": account_id(0),
                    "name": "Joint current account",
                },
                "amount": money("3800.00"),
            },
            {
                "id": flow_id(0, 1),
                "account": {
                    "kind": "implicit",
                    "id": implicit_account_id(0),
                    "party": { "id": counterparty_id(0), "name": "ACME GmbH" },
                },
                "amount": money("-3800.00"),
            },
        ],
    })
}

/// Sam's login identity, where a test gives Sam one.
const SAM_EMAIL: &str = "sam@example.com";

// --- POST /api/transactions --------------------------------------------------------

/// S-005: "when I record income of EUR 3,800.00 from ACME GmbH into the account at
/// 2026-10-28, then one transaction is stored with two flows, EUR +3,800.00 on the
/// account and EUR -3,800.00 on ACME GmbH's implicit account". The API passes money in
/// on with its account, counterparty, date, amount and note, and answers 201 with the
/// transaction: its ID, version, valid time, note and signed flows, each with its
/// account (ADR-0061, decisions 2 and 5). ADR-0036, decision 8: the acting member is
/// the signed-in one, never something in the body.
#[tokio::test]
async fn records_money_in_as_the_signed_in_member() {
    let (app, joint, acme) = household();
    let api = TestApi::start_with_app(app).await;
    let mut body = salary();
    body["recorded_by"] = json!(member_id(1));

    let reply = api.send(record(SETUP_EMAIL, body)).await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(
        reply.json(),
        salary_shown(ALEX_ID, json!("October salary, includes bonus"))
    );
    let recorded = api.app.recorded_transactions();
    assert_eq!(recorded.len(), 1);
    let (acting, command) = &recorded[0];
    assert_eq!(acting.to_string(), ALEX_ID);
    assert_eq!(
        command.note.as_deref(),
        Some("October salary, includes bonus")
    );
    let Recording::MoneyIn {
        account,
        counterparty,
        valid_time,
        amount,
    } = &command.recording
    else {
        panic!("not money in: {:?}", command.recording);
    };
    assert_eq!(*account, joint);
    assert_eq!(*counterparty, acme);
    assert_eq!(*valid_time, ValidTime::Date(date(2026, 10, 28)));
    assert_eq!(Money::eur(*amount).unwrap(), eur("3800.00"));
}

/// ADR-0036, decision 8: the acting member comes from the Access identity: Sam's email
/// records as Sam.
#[tokio::test]
async fn the_acting_member_comes_from_the_access_identity() {
    let (app, _, _) = household();
    let sam = MemberId::from_party(party(&member_id(1)));
    app.add_identity(SAM_EMAIL, sam);
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(record(SAM_EMAIL, salary())).await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(
        reply.json()["version"]["recorded_by"],
        json!(sam.to_string())
    );
    assert_eq!(api.app.recorded_transactions()[0].0, sam);
}

/// S-005: "A note is optional." Without one, or with `null`, the app gets none and the
/// answer says `null`. Trimming is the app's (ADR-0061, decision 7): the API passes
/// the note on as sent.
#[tokio::test]
async fn a_note_is_optional_and_passed_on_as_sent() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;
    let mut without = salary();
    without.as_object_mut().unwrap().remove("note");
    let mut null = salary();
    null["note"] = Value::Null;
    let mut spaced = salary();
    spaced["note"] = json!("  October salary  ");

    for body in [without, null] {
        let reply = api.send(record(SETUP_EMAIL, body)).await;
        assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
        assert_eq!(reply.json()["note"], Value::Null);
    }
    api.send(record(SETUP_EMAIL, spaced)).await;

    let notes: Vec<Option<String>> = api
        .app
        .recorded_transactions()
        .into_iter()
        .map(|(_, command)| command.note)
        .collect();
    assert_eq!(
        notes,
        vec![None, None, Some("  October salary  ".to_string())]
    );
}

/// ADR-0019, ADR-0036, decision 12: the amount is passed on as sent, never rounded or
/// turned into a number; amounts in the answer have two decimals.
#[tokio::test]
async fn amounts_are_passed_on_exactly_and_shown_with_two_decimals() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;
    let mut body = salary();
    body["amount"] = money("3800");

    let reply = api.send(record(SETUP_EMAIL, body)).await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(reply.json()["flows"][0]["amount"], money("3800.00"));
    assert_eq!(reply.json()["flows"][1]["amount"], money("-3800.00"));
    let Recording::MoneyIn { amount, .. } = &api.app.recorded_transactions()[0].1.recording else {
        panic!("not money in");
    };
    assert_eq!(amount.to_string(), "3800");
}

// --- Problems -----------------------------------------------------------------------

/// The app's typed errors (ADR-0061, decision 6), each as a problem with its type,
/// status and title, and the facts it names.
#[tokio::test]
async fn the_apps_rejections_are_problems() {
    let joint: AccountId = account_id(0).parse().unwrap();
    let cases: [(RecordTransactionError, StatusCode, &str, &str); 10] = [
        (
            RecordTransactionError::UnknownAccount { account: joint },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::UNKNOWN_ACCOUNT,
            "No account has this ID",
        ),
        (
            RecordTransactionError::ImplicitAccount { account: joint },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::IMPLICIT_ACCOUNT,
            "Flows are recorded on a registered account",
        ),
        (
            RecordTransactionError::UnknownParty,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::UNKNOWN_PARTY,
            "No party of the household has this ID",
        ),
        (
            RecordTransactionError::NotACounterparty,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::NOT_A_COUNTERPARTY,
            "The party is not a counterparty",
        ),
        (
            RecordTransactionError::NotTracked { account: joint },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::NOT_TRACKED,
            "The account has no opening balance",
        ),
        (
            RecordTransactionError::BeforeOpeningBalance {
                account: joint,
                opening_balance: date(2026, 9, 30),
            },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::BEFORE_OPENING_BALANCE,
            "The date is not after the account's opening balance",
        ),
        (
            RecordTransactionError::AfterToday {
                today: date(2026, 11, 29),
            },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::AFTER_TODAY,
            "The date is after today",
        ),
        (
            RecordTransactionError::ZeroAmount,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::ZERO_AMOUNT,
            "The amount is zero",
        ),
        (
            RecordTransactionError::NotWholeMinorUnits,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::NOT_WHOLE_MINOR_UNITS,
            "The amount is not in whole cents",
        ),
        (
            RecordTransactionError::AmountOutOfRange,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::AMOUNT_OUT_OF_RANGE,
            "The amount is too large",
        ),
    ];
    for (error, status, problem_type, title) in cases {
        let (app, _, _) = household();
        app.fail_record_transaction(error.clone());
        let api = TestApi::start_with_app(app).await;

        let reply = api.send(record(SETUP_EMAIL, salary())).await;

        reply.assert_problem(status, problem_type);
        assert_eq!(reply.json()["title"], title, "{error:?}");
    }
}

/// ADR-0014: a date on or before the opening balance names the opening balance's date,
/// and its first day, so the form can say which day is the first it takes without
/// working it out (ADR-0069, decision 5).
#[tokio::test]
async fn a_date_before_the_opening_balance_names_its_date() {
    let (app, _, _) = household();
    app.fail_record_transaction(RecordTransactionError::BeforeOpeningBalance {
        account: account_id(0).parse().unwrap(),
        opening_balance: date(2026, 9, 30),
    });
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(record(SETUP_EMAIL, salary())).await;

    reply.assert_problem(
        StatusCode::UNPROCESSABLE_ENTITY,
        problem::BEFORE_OPENING_BALANCE,
    );
    assert_eq!(reply.json()["opening_balance_date"], "2026-09-30");
    assert_eq!(reply.json()["first_day"], "2026-10-01");
}

/// ADR-0030: a date after today names today, as a date.
#[tokio::test]
async fn a_date_after_today_names_today() {
    let (app, _, _) = household();
    app.fail_record_transaction(RecordTransactionError::AfterToday {
        today: date(2026, 11, 29),
    });
    let api = TestApi::start_with_app(app).await;
    let mut body = salary();
    body["date"] = json!("2026-11-30");

    let reply = api.send(record(SETUP_EMAIL, body)).await;

    reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem::AFTER_TODAY);
    assert_eq!(reply.json()["today"], "2026-11-29");
    let Recording::MoneyIn { valid_time, .. } = &api.app.recorded_transactions()[0].1.recording
    else {
        panic!("not money in");
    };
    assert_eq!(*valid_time, ValidTime::Date(date(2026, 11, 30)));
}

/// An unknown account or party names the ID that is unknown, in `accounts` or
/// `parties`, as the problems of registering an account do.
#[tokio::test]
async fn an_unknown_account_or_party_names_it() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;
    let mut unknown_account = salary();
    unknown_account["account"] = json!(account_id(7));
    let mut unknown_party = salary();
    unknown_party["counterparty"] = json!(counterparty_id(7));

    let reply = api.send(record(SETUP_EMAIL, unknown_account)).await;
    reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem::UNKNOWN_ACCOUNT);
    assert_eq!(reply.json()["accounts"], json!([account_id(7)]));

    let reply = api.send(record(SETUP_EMAIL, unknown_party)).await;
    reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem::UNKNOWN_PARTY);
    assert_eq!(reply.json()["parties"], json!([counterparty_id(7)]));
}

/// ADR-0061, decision 3: the amount has no sign. A minus makes the body malformed, and
/// the app is not asked; so does a plus.
#[tokio::test]
async fn a_signed_amount_is_a_malformed_body() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;

    for amount in ["-3800.00", "-0.01", "+3800.00", "-0"] {
        let mut body = salary();
        body["amount"] = money(amount);
        let reply = api.send(record(SETUP_EMAIL, body)).await;
        reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
    }
    assert!(api.app.recorded_transactions().is_empty());
}

/// ADR-0030: a zero amount is the app's to reject; the API passes it on.
#[tokio::test]
async fn a_zero_amount_is_passed_on() {
    let (app, _, _) = household();
    app.fail_record_transaction(RecordTransactionError::ZeroAmount);
    let api = TestApi::start_with_app(app).await;
    let mut body = salary();
    body["amount"] = money("0.00");

    let reply = api.send(record(SETUP_EMAIL, body)).await;

    reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem::ZERO_AMOUNT);
    assert_eq!(api.app.recorded_transactions().len(), 1);
}

/// An amount whose absolute value no `Decimal` can hold is out of range before the app
/// sees it, as for opening balances.
#[tokio::test]
async fn an_amount_too_large_to_read_is_out_of_range() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;
    let mut body = salary();
    body["amount"] = money("100000000000000000000000000000000000000");

    let reply = api.send(record(SETUP_EMAIL, body)).await;

    reply.assert_problem(
        StatusCode::UNPROCESSABLE_ENTITY,
        problem::AMOUNT_OUT_OF_RANGE,
    );
    assert!(api.app.recorded_transactions().is_empty());
}

/// A body that is not money in is rejected before the app sees it: `recording` is
/// `money_in` or `money_out` (`transfer` comes with S-007, ADR-0061, decision 1; money
/// out is tested with S-006 below); IDs are IDs; amounts are decimal strings, never JSON numbers (ADR-0036, decision
/// 12), in EUR only in R1 (ADR-0055); dates are `YYYY-MM-DD` (ADR-0036, decision 13);
/// a note is a string or `null`.
#[tokio::test]
async fn a_malformed_body_is_rejected() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;
    let with = |field: &str, value: Value| {
        let mut body = salary();
        body[field] = value;
        body
    };
    let without = |field: &str| {
        let mut body = salary();
        body.as_object_mut().unwrap().remove(field);
        body
    };

    for body in [
        json!({}),
        without("recording"),
        with("recording", json!("income")),
        with("recording", json!("transfer")),
        with("recording", json!("MoneyIn")),
        with("recording", Value::Null),
        without("account"),
        with("account", json!("joint-current-account")),
        with("account", Value::Null),
        without("counterparty"),
        with("counterparty", json!("ACME GmbH")),
        with("counterparty", Value::Null),
        without("date"),
        with("date", json!("28.10.2026")),
        with("date", json!("2026-10-32")),
        with("date", json!("2026-10-28T00:00:00Z")),
        with("date", json!(20261028)),
        with(
            "date",
            json!({ "start": "2026-10-01", "end": "2026-10-31" }),
        ),
        without("amount"),
        with("amount", json!("3800.00")),
        with("amount", json!({ "amount": 3800 })),
        with("amount", json!({ "amount": "3800.00" })),
        with("amount", money("abc")),
        with("amount", money("")),
        with("amount", money("3,800.00")),
        with("amount", json!({ "amount": "3800.00", "unit": "USD" })),
        with("note", json!(42)),
        with("note", json!(["October salary"])),
    ] {
        let reply = api.send(record(SETUP_EMAIL, body.clone())).await;
        assert_eq!(
            reply.status,
            StatusCode::BAD_REQUEST,
            "{body}: {}",
            reply.body
        );
        reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
    }
    assert!(api.app.recorded_transactions().is_empty());
}

/// ADR-0061, decision 4: the backend builds the flows. Flows in the body are not part
/// of money in, and like any other field the API does not know, they are ignored: the
/// flows recorded are the ones built from the amount.
#[tokio::test]
async fn flows_in_the_body_are_ignored() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;
    let mut body = salary();
    body["flows"] = json!([
        { "account": account_id(0), "amount": money("9999.00") },
        { "account": implicit_account_id(0), "amount": money("-9999.00") },
    ]);

    let reply = api.send(record(SETUP_EMAIL, body)).await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(reply.json()["flows"][0]["amount"], money("3800.00"));
    assert_eq!(api.app.recorded_transactions().len(), 1);
}

/// No database: unavailable, as everywhere.
#[tokio::test]
async fn unavailable_is_a_problem() {
    let (app, _, _) = household();
    app.fail_record_transaction(RecordTransactionError::Unavailable);
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(record(SETUP_EMAIL, salary())).await;

    reply.assert_problem(
        StatusCode::SERVICE_UNAVAILABLE,
        problem::DATABASE_UNAVAILABLE,
    );
}

/// Before first setup there is nothing to record on.
#[tokio::test]
async fn before_first_setup_no_transaction_is_recorded() {
    let api = TestApi::start().await;

    let reply = api.send(record(SETUP_EMAIL, salary())).await;

    reply.assert_problem(StatusCode::CONFLICT, problem::FIRST_SETUP_PENDING);
    assert!(api.app.recorded_transactions().is_empty());
}

/// S-014: once a household exists, an email that is no login identity may not record a
/// transaction.
#[tokio::test]
async fn an_unknown_email_is_denied() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(record(OTHER_EMAIL, salary())).await;

    reply.assert_problem(StatusCode::FORBIDDEN, problem::ACCESS_DENIED);
    assert!(api.app.recorded_transactions().is_empty());
}

// --- The API description ----------------------------------------------------------

/// ADR-0036, decisions 1 and 9: the route and the new problem types are in the API
/// description, and each type serializes as its constant.
#[tokio::test]
async fn the_route_and_its_problem_types_are_described() {
    let description: Value =
        serde_json::from_str(&iasion_api::openapi().to_json().unwrap()).unwrap();

    assert!(
        description["paths"]["/api/transactions"]["post"].is_object(),
        "no POST /api/transactions"
    );
    let schemas = &description["components"]["schemas"];
    assert!(schemas["NewTransaction"].is_object(), "no NewTransaction");
    assert!(schemas["Transaction"].is_object(), "no Transaction");
    let described = schemas["ProblemType"]["enum"].as_array().unwrap();
    let new = [
        problem::UNKNOWN_ACCOUNT,
        problem::NOT_A_COUNTERPARTY,
        problem::NOT_TRACKED,
        problem::BEFORE_OPENING_BALANCE,
        problem::ZERO_AMOUNT,
    ];
    for uri in new {
        assert!(described.contains(&json!(uri)), "{uri} is not described");
        assert!(
            ProblemType::ALL.iter().any(|known| known.uri() == uri),
            "{uri} is not in ProblemType::ALL"
        );
    }
    assert_eq!(
        new,
        [
            "/problems/unknown-account",
            "/problems/not-a-counterparty",
            "/problems/not-tracked",
            "/problems/before-opening-balance",
            "/problems/zero-amount",
        ]
    );
}

// --- S-006: money out and intervals ------------------------------------------------

/// The household of `household()` with Corner Grocer, the third counterparty.
fn household_with_grocer() -> (FakeApp, AccountId, PartyId) {
    let (app, joint, _) = household();
    let grocer = app.add_existing_counterparty("Corner Grocer", CounterpartyKind::LegalEntity);
    (app, joint, grocer)
}

/// S-006's spending as the form sends it: EUR 54.20 at Corner Grocer from the joint
/// current account at 2026-10-14.
fn groceries() -> Value {
    json!({
        "recording": "money_out",
        "account": account_id(0),
        "counterparty": counterparty_id(2),
        "date": "2026-10-14",
        "amount": money("54.20"),
        "note": null,
    })
}

/// `body` with its date replaced by an interval.
fn over(mut body: Value, first: &str, last: &str) -> Value {
    body.as_object_mut().unwrap().remove("date");
    body["interval"] = json!({ "first": first, "last": last });
    body
}

/// S-006: "when I record spending of EUR 54.20 at Corner Grocer at 2026-10-14, then one
/// transaction is stored with two flows, EUR -54.20 on the account and EUR +54.20 on
/// Corner Grocer's implicit account". The API passes money out on with the same fields
/// as money in (ADR-0065, decision 1), and answers 201 with the signed flows.
#[tokio::test]
async fn records_money_out() {
    let (app, joint, grocer) = household_with_grocer();
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(record(SETUP_EMAIL, groceries())).await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(
        reply.json(),
        json!({
            "id": transaction_id(0),
            "version": {
                "number": 1,
                "recorded_at": "2026-11-29T03:00:00Z",
                "recorded_by": ALEX_ID,
            },
            "valid_time": { "date": "2026-10-14" },
            "note": null,
            "flows": [
                {
                    "id": flow_id(0, 0),
                    "account": {
                        "kind": "registered",
                        "id": account_id(0),
                        "name": "Joint current account",
                    },
                    "amount": money("-54.20"),
                },
                {
                    "id": flow_id(0, 1),
                    "account": {
                        "kind": "implicit",
                        "id": implicit_account_id(2),
                        "party": { "id": counterparty_id(2), "name": "Corner Grocer" },
                    },
                    "amount": money("54.20"),
                },
            ],
        })
    );
    let recorded = api.app.recorded_transactions();
    let Recording::MoneyOut {
        account,
        counterparty,
        valid_time,
        amount,
    } = &recorded[0].1.recording
    else {
        panic!("not money out: {:?}", recorded[0].1.recording);
    };
    assert_eq!(*account, joint);
    assert_eq!(*counterparty, grocer);
    assert_eq!(*valid_time, ValidTime::Date(date(2026, 10, 14)));
    assert_eq!(Money::eur(*amount).unwrap(), eur("54.20"));
}

/// S-006: "when I record an aggregate flow of EUR 640.00 for 2026-10-01 to 2026-10-31,
/// then it is stored as one transaction with that valid-time interval". ADR-0065,
/// decisions 2, 3 and 5: the interval is passed on as given, with its first and last
/// day, and the answer's valid time names them.
#[tokio::test]
async fn an_interval_is_passed_on_and_answered() {
    let (app, _, _) = household_with_grocer();
    let api = TestApi::start_with_app(app).await;
    let mut body = over(groceries(), "2026-10-01", "2026-10-31");
    body["amount"] = money("640.00");

    let reply = api.send(record(SETUP_EMAIL, body)).await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(
        reply.json()["valid_time"],
        json!({ "first": "2026-10-01", "last": "2026-10-31" })
    );
    let Recording::MoneyOut { valid_time, .. } = &api.app.recorded_transactions()[0].1.recording
    else {
        panic!("not money out");
    };
    assert_eq!(
        *valid_time,
        ValidTime::Interval {
            first: date(2026, 10, 1),
            last: date(2026, 10, 31),
        }
    );
}

/// S-006: "Given an account and aggregate party "Tips", when I record an aggregate flow
/// of money in of EUR 120.00 for 2026-10-01 to 2026-10-31": money in takes an interval
/// too.
#[tokio::test]
async fn money_in_takes_an_interval() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(record(
            SETUP_EMAIL,
            over(salary(), "2026-10-01", "2026-10-31"),
        ))
        .await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    let Recording::MoneyIn { valid_time, .. } = &api.app.recorded_transactions()[0].1.recording
    else {
        panic!("not money in");
    };
    assert_eq!(
        *valid_time,
        ValidTime::Interval {
            first: date(2026, 10, 1),
            last: date(2026, 10, 31),
        }
    );
}

/// S-006: "Given an interval whose end is before its start, when I record the flow, then
/// it is rejected". The API passes the interval on as given, and the app's rejection is
/// the new problem `ends-before-it-starts` (ADR-0065, decision 6).
#[tokio::test]
async fn an_interval_that_ends_before_it_starts_is_a_problem() {
    let (app, _, _) = household_with_grocer();
    app.fail_record_transaction(RecordTransactionError::EndsBeforeItStarts);
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(record(
            SETUP_EMAIL,
            over(groceries(), "2026-10-31", "2026-10-01"),
        ))
        .await;

    reply.assert_problem(
        StatusCode::UNPROCESSABLE_ENTITY,
        problem::ENDS_BEFORE_IT_STARTS,
    );
    assert_eq!(reply.json()["title"], "The interval ends before it starts");
    let Recording::MoneyOut { valid_time, .. } = &api.app.recorded_transactions()[0].1.recording
    else {
        panic!("not money out");
    };
    assert_eq!(
        *valid_time,
        ValidTime::Interval {
            first: date(2026, 10, 31),
            last: date(2026, 10, 1),
        }
    );
}

/// ADR-0065, decision 2: a request has `date` or `interval`, never both and never
/// neither; an interval has a first and a last day, each `YYYY-MM-DD` (ADR-0036,
/// decision 13). Anything else is a malformed body, rejected before the app sees it.
#[tokio::test]
async fn a_malformed_date_or_interval_is_rejected() {
    let (app, _, _) = household_with_grocer();
    let api = TestApi::start_with_app(app).await;
    let with_interval = |interval: Value| {
        let mut body = groceries();
        body.as_object_mut().unwrap().remove("date");
        body["interval"] = interval;
        body
    };
    let mut both = groceries();
    both["interval"] = json!({ "first": "2026-10-01", "last": "2026-10-31" });
    let mut neither = groceries();
    neither.as_object_mut().unwrap().remove("date");

    for body in [
        both,
        neither,
        with_interval(Value::Null),
        with_interval(json!("2026-10-01/2026-10-31")),
        with_interval(json!({ "first": "2026-10-01" })),
        with_interval(json!({ "last": "2026-10-31" })),
        with_interval(json!({ "start": "2026-10-01", "end": "2026-10-31" })),
        with_interval(json!({ "first": "1.10.2026", "last": "2026-10-31" })),
        with_interval(json!({ "first": "2026-10-01", "last": "2026-10-32" })),
        with_interval(json!({ "first": "2026-10-01", "last": null })),
    ] {
        let reply = api.send(record(SETUP_EMAIL, body.clone())).await;
        reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
    }
    assert!(api.app.recorded_transactions().is_empty());
}

/// ADR-0065, decision 6, ADR-0036, decision 1: the new problem type is described and
/// serializes as its constant.
#[tokio::test]
async fn ends_before_it_starts_is_described() {
    let description: Value =
        serde_json::from_str(&iasion_api::openapi().to_json().unwrap()).unwrap();
    let described = description["components"]["schemas"]["ProblemType"]["enum"]
        .as_array()
        .unwrap();

    assert_eq!(
        problem::ENDS_BEFORE_IT_STARTS,
        "/problems/ends-before-it-starts"
    );
    assert!(described.contains(&json!(problem::ENDS_BEFORE_IT_STARTS)));
    assert!(
        ProblemType::ALL
            .iter()
            .any(|known| known.uri() == problem::ENDS_BEFORE_IT_STARTS)
    );
}

fn party(id: &str) -> PartyId {
    PartyId::from_uuid(uuid::Uuid::parse_str(id).unwrap())
}

// --- S-007: transfers ----------------------------------------------------------------

/// The household of `household()` with Alex's cash wallet, the second account. Returns
/// the joint current account, the wallet and Example Bank.
fn household_with_wallet() -> (FakeApp, AccountId, AccountId, PartyId) {
    let (app, joint, _) = household();
    let wallet = app.add_existing_account("Alex's cash wallet", &[(alex().party(), 1, 1)], None);
    (app, joint, wallet, party(&counterparty_id(1)))
}

/// S-007's cash withdrawal with its fee as the form sends it: EUR 200.00 from the joint
/// current account to Alex's cash wallet at 2026-10-10, with a fee of EUR 2.00 charged
/// by Example Bank (ADR-0071, decision 1).
fn withdrawal() -> Value {
    json!({
        "recording": "transfer",
        "from": account_id(0),
        "to": account_id(1),
        "date": "2026-10-10",
        "amount": money("200.00"),
        "fee": { "amount": money("2.00"), "counterparty": counterparty_id(1) },
        "note": "Cash for the market",
    })
}

/// S-007: "Given the same withdrawal with a EUR 2.00 fee, when I record it, then it is
/// one transaction with three flows: EUR -202.00 on the current account, EUR +200.00 on
/// the wallet and EUR +2.00 on Example Bank's implicit account." The API passes the
/// transfer on as entered, and answers 201 with the signed flows (ADR-0071, decisions 1
/// and 2; ADR-0061, decision 5).
#[tokio::test]
async fn records_a_transfer_with_a_fee() {
    let (app, joint, wallet, bank) = household_with_wallet();
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(record(SETUP_EMAIL, withdrawal())).await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(
        reply.json(),
        json!({
            "id": transaction_id(0),
            "version": {
                "number": 1,
                "recorded_at": "2026-11-29T03:00:00Z",
                "recorded_by": ALEX_ID,
            },
            "valid_time": { "date": "2026-10-10" },
            "note": "Cash for the market",
            "flows": [
                {
                    "id": flow_id(0, 0),
                    "account": {
                        "kind": "registered",
                        "id": account_id(0),
                        "name": "Joint current account",
                    },
                    "amount": money("-202.00"),
                },
                {
                    "id": flow_id(0, 1),
                    "account": {
                        "kind": "registered",
                        "id": account_id(1),
                        "name": "Alex's cash wallet",
                    },
                    "amount": money("200.00"),
                },
                {
                    "id": flow_id(0, 2),
                    "account": {
                        "kind": "implicit",
                        "id": implicit_account_id(1),
                        "party": { "id": counterparty_id(1), "name": "Example Bank" },
                    },
                    "amount": money("2.00"),
                },
            ],
        })
    );
    let recorded = api.app.recorded_transactions();
    let Recording::Transfer {
        from,
        to,
        valid_time,
        amount,
        fee,
    } = &recorded[0].1.recording
    else {
        panic!("not a transfer: {:?}", recorded[0].1.recording);
    };
    assert_eq!((*from, *to), (joint, wallet));
    assert_eq!(*valid_time, ValidTime::Date(date(2026, 10, 10)));
    assert_eq!(Money::eur(*amount).unwrap(), eur("200.00"));
    let fee = fee.as_ref().unwrap();
    assert_eq!(Money::eur(fee.amount).unwrap(), eur("2.00"));
    assert_eq!(fee.counterparty, bank);
    assert_eq!(recorded[0].1.note.as_deref(), Some("Cash for the market"));
}

/// S-007: a transfer without a fee is two flows. The fee is optional: left out or
/// `null` (ADR-0071, decision 1). An interval is taken as for money in and out
/// (ADR-0065; ADR-0071, decision 4).
#[tokio::test]
async fn a_transfer_without_a_fee_and_over_an_interval() {
    let (app, _, _, _) = household_with_wallet();
    let api = TestApi::start_with_app(app).await;
    let mut without_fee = withdrawal();
    without_fee.as_object_mut().unwrap().remove("fee");
    let mut null_fee = withdrawal();
    null_fee["fee"] = Value::Null;

    for body in [without_fee, null_fee] {
        let reply = api.send(record(SETUP_EMAIL, body)).await;
        assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
        assert_eq!(reply.json()["flows"].as_array().unwrap().len(), 2);
        assert_eq!(reply.json()["flows"][0]["amount"], money("-200.00"));
        assert_eq!(reply.json()["flows"][1]["amount"], money("200.00"));
    }

    let mut aggregate = over(withdrawal(), "2026-10-01", "2026-10-31");
    aggregate["amount"] = money("400.00");
    aggregate["fee"]["amount"] = money("6.00");
    let reply = api.send(record(SETUP_EMAIL, aggregate)).await;
    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(
        reply.json()["valid_time"],
        json!({ "first": "2026-10-01", "last": "2026-10-31" })
    );
    let recorded = api.app.recorded_transactions();
    let Recording::Transfer { fee, .. } = &recorded[2].1.recording else {
        panic!("not a transfer");
    };
    assert!(
        recorded[0..2]
            .iter()
            .all(|(_, command)| matches!(command.recording, Recording::Transfer { fee: None, .. }))
    );
    assert_eq!(
        Money::eur(fee.as_ref().unwrap().amount).unwrap(),
        eur("6.00")
    );
}

/// ADR-0071, decision 1: a transfer names `from` and `to`, not `account` and
/// `counterparty`; a fee has an amount without a sign and a counterparty. Anything else
/// is malformed, and the app is not asked.
#[tokio::test]
async fn a_malformed_transfer_is_rejected() {
    let (app, _, _, _) = household_with_wallet();
    let api = TestApi::start_with_app(app).await;
    let with = |field: &str, value: Value| {
        let mut body = withdrawal();
        body[field] = value;
        body
    };
    let without = |field: &str| {
        let mut body = withdrawal();
        body.as_object_mut().unwrap().remove(field);
        body
    };
    let with_fee = |fee: Value| with("fee", fee);

    for body in [
        without("from"),
        without("to"),
        with("from", Value::Null),
        with("to", json!("Alex's cash wallet")),
        without("amount"),
        with("amount", money("-200.00")),
        without("date"),
        with_fee(json!({ "amount": money("2.00") })),
        with_fee(json!({ "counterparty": counterparty_id(1) })),
        with_fee(json!({ "amount": money("-2.00"), "counterparty": counterparty_id(1) })),
        with_fee(json!({ "amount": money("+2.00"), "counterparty": counterparty_id(1) })),
        with_fee(json!({ "amount": "2.00", "counterparty": counterparty_id(1) })),
        with_fee(json!({ "amount": money("2.00"), "counterparty": "Example Bank" })),
        with_fee(json!("2.00")),
    ] {
        let reply = api.send(record(SETUP_EMAIL, body.clone())).await;
        reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
    }
    assert!(api.app.recorded_transactions().is_empty());
}

/// ADR-0071, decision 7: a problem about one of the two accounts names it in
/// `accounts`.
#[tokio::test]
async fn a_problem_about_an_account_names_it() {
    let wallet: AccountId = account_id(1).parse().unwrap();
    for (error, problem_type) in [
        (
            RecordTransactionError::UnknownAccount { account: wallet },
            problem::UNKNOWN_ACCOUNT,
        ),
        (
            RecordTransactionError::ImplicitAccount { account: wallet },
            problem::IMPLICIT_ACCOUNT,
        ),
        (
            RecordTransactionError::NotTracked { account: wallet },
            problem::NOT_TRACKED,
        ),
        (
            RecordTransactionError::BeforeOpeningBalance {
                account: wallet,
                opening_balance: date(2026, 10, 14),
            },
            problem::BEFORE_OPENING_BALANCE,
        ),
    ] {
        let (app, _, _, _) = household_with_wallet();
        app.fail_record_transaction(error.clone());
        let api = TestApi::start_with_app(app).await;

        let reply = api.send(record(SETUP_EMAIL, withdrawal())).await;

        reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem_type);
        assert_eq!(
            reply.json()["accounts"],
            json!([account_id(1)]),
            "{error:?}"
        );
    }
}

/// ADR-0071, decision 7: before the opening balance of the account named, with its
/// dates as for money in and out (ADR-0069, decision 5).
#[tokio::test]
async fn a_date_before_an_opening_balance_names_the_account_and_its_dates() {
    let (app, _, _, _) = household_with_wallet();
    app.fail_record_transaction(RecordTransactionError::BeforeOpeningBalance {
        account: account_id(1).parse().unwrap(),
        opening_balance: date(2026, 10, 14),
    });
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(record(SETUP_EMAIL, withdrawal())).await;

    reply.assert_problem(
        StatusCode::UNPROCESSABLE_ENTITY,
        problem::BEFORE_OPENING_BALANCE,
    );
    assert_eq!(reply.json()["accounts"], json!([account_id(1)]));
    assert_eq!(reply.json()["opening_balance_date"], "2026-10-14");
    assert_eq!(reply.json()["first_day"], "2026-10-15");
}

/// ADR-0071, decision 6: a transfer to the same account is `same-account`, a problem
/// type of its own, described in the API description.
#[tokio::test]
async fn a_transfer_to_the_same_account_is_a_problem_of_its_own() {
    let (app, _, _, _) = household_with_wallet();
    app.fail_record_transaction(RecordTransactionError::SameAccount);
    let api = TestApi::start_with_app(app).await;
    let mut body = withdrawal();
    body["to"] = json!(account_id(0));

    let reply = api.send(record(SETUP_EMAIL, body)).await;

    reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem::SAME_ACCOUNT);
    assert_eq!(
        reply.json()["title"],
        "The transfer goes to the account it comes from"
    );
    assert_eq!(problem::SAME_ACCOUNT, "/problems/same-account");
    let description: Value =
        serde_json::from_str(&iasion_api::openapi().to_json().unwrap()).unwrap();
    assert!(
        description["components"]["schemas"]["ProblemType"]["enum"]
            .as_array()
            .unwrap()
            .contains(&json!(problem::SAME_ACCOUNT))
    );
    assert!(
        ProblemType::ALL
            .iter()
            .any(|known| known.uri() == problem::SAME_ACCOUNT)
    );
}

/// ADR-0071, decision 7: a problem about an amount carries `pointer`, a JSON Pointer
/// (RFC 6901) to it in the request: the fee's amount for the fee's problems, the amount
/// for the amount's, for every kind of recording.
#[tokio::test]
async fn a_problem_about_an_amount_points_at_it() {
    for (error, problem_type, pointer) in [
        (
            RecordTransactionError::ZeroFee,
            problem::ZERO_AMOUNT,
            "/fee/amount",
        ),
        (
            RecordTransactionError::FeeNotWholeMinorUnits,
            problem::NOT_WHOLE_MINOR_UNITS,
            "/fee/amount",
        ),
        (
            RecordTransactionError::FeeOutOfRange,
            problem::AMOUNT_OUT_OF_RANGE,
            "/fee/amount",
        ),
        (
            RecordTransactionError::ZeroAmount,
            problem::ZERO_AMOUNT,
            "/amount",
        ),
        (
            RecordTransactionError::NotWholeMinorUnits,
            problem::NOT_WHOLE_MINOR_UNITS,
            "/amount",
        ),
        (
            RecordTransactionError::AmountOutOfRange,
            problem::AMOUNT_OUT_OF_RANGE,
            "/amount",
        ),
    ] {
        for body in [withdrawal(), salary(), groceries()] {
            let (app, _, _, _) = household_with_wallet();
            app.fail_record_transaction(error.clone());
            let api = TestApi::start_with_app(app).await;

            let reply = api.send(record(SETUP_EMAIL, body.clone())).await;

            reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem_type);
            assert_eq!(
                reply.json()["pointer"],
                pointer,
                "{error:?} for {}",
                body["recording"]
            );
        }
    }
}

/// A fee too large to read is out of range before the app sees it, pointing at the
/// fee's amount; an amount too large to read points at the amount (ADR-0071,
/// decision 7).
#[tokio::test]
async fn an_amount_too_large_to_read_points_at_it() {
    let (app, _, _, _) = household_with_wallet();
    let api = TestApi::start_with_app(app).await;
    let too_large = "100000000000000000000000000000000000000";
    let mut fee = withdrawal();
    fee["fee"]["amount"] = money(too_large);
    let mut amount = withdrawal();
    amount["amount"] = money(too_large);
    let mut salary = salary();
    salary["amount"] = money(too_large);

    for (body, pointer) in [
        (fee, "/fee/amount"),
        (amount, "/amount"),
        (salary, "/amount"),
    ] {
        let reply = api.send(record(SETUP_EMAIL, body)).await;
        reply.assert_problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::AMOUNT_OUT_OF_RANGE,
        );
        assert_eq!(reply.json()["pointer"], pointer);
    }
    assert!(api.app.recorded_transactions().is_empty());
}

/// ADR-0071, decision 7: a problem about the fee's counterparty names it in `parties`,
/// as for money in and out.
#[tokio::test]
async fn a_problem_about_the_fees_counterparty_names_it() {
    for (error, problem_type) in [
        (RecordTransactionError::UnknownParty, problem::UNKNOWN_PARTY),
        (
            RecordTransactionError::NotACounterparty,
            problem::NOT_A_COUNTERPARTY,
        ),
    ] {
        let (app, _, _, _) = household_with_wallet();
        app.fail_record_transaction(error.clone());
        let api = TestApi::start_with_app(app).await;

        let reply = api.send(record(SETUP_EMAIL, withdrawal())).await;

        reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem_type);
        assert_eq!(
            reply.json()["parties"],
            json!([counterparty_id(1)]),
            "{error:?}"
        );
    }
}
