//! The route of S-005 to S-007: `POST /api/transactions` (ADR-0036, decision 17: routes,
//! status codes and problem types). A transaction is recorded as a date or an interval,
//! a list of movements, each from an account or a counterparty to another with an
//! amount without a sign, and an optional note; the answer is the transaction with its
//! flows (ADR-0061, decision 5; ADR-0065; ADR-0072). The domain rules behind it are
//! covered by `crates/app/tests/s005_record_income.rs`, `s006_record_spending.rs` and
//! `s007_record_a_transfer.rs`; here the application layer is a fake.
//!
//! `GET /api/transactions` lists the transactions a member recorded, latest first, in
//! pages behind an opaque cursor (ADR-0074, decision 8); the paging itself is covered
//! by `crates/app/tests/recently_recorded.rs`.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use axum::body::Body;
use http::{Method, Request, StatusCode, header};
use iasion_api::access::TOKEN_HEADER;
use iasion_api::problem::{self, ProblemType};
use iasion_app::{
    AccountId, CounterpartyKind, End, Endpoint, MemberId, Movement, PartyId, Place,
    RecordTransactionError, RecordedCursor, RecordedTransactions, TransactionId, ValidTime,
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

fn money(amount: &str) -> Value {
    json!({ "amount": amount, "unit": "EUR" })
}

/// A movement's side naming a registered account (ADR-0072, decision 2).
fn account(id: String) -> Value {
    json!({ "account": id })
}

/// A movement's side naming a counterparty, standing for its implicit account.
fn counterparty(id: String) -> Value {
    json!({ "counterparty": id })
}

/// A movement of EUR `amount` from `from` to `to`, as the form sends it.
fn movement(from: Value, to: Value, amount: &str) -> Value {
    json!({ "from": from, "to": to, "amount": money(amount) })
}

/// Where in the request something is (ADR-0072, decision 7).
fn at(movement: usize, end: End) -> Place {
    Place { movement, end }
}

fn party(id: &str) -> PartyId {
    PartyId::from_uuid(uuid::Uuid::parse_str(id).unwrap())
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

/// S-005's salary as the form sends it: one movement of EUR 3,800.00 from ACME GmbH into
/// the joint current account at 2026-10-28, with its note.
fn salary() -> Value {
    json!({
        "date": "2026-10-28",
        "movements": [
            movement(counterparty(counterparty_id(0)), account(account_id(0)), "3800.00"),
        ],
        "note": "October salary, includes bonus",
    })
}

/// The answer for S-005's salary, the first transaction the fake records, by
/// `recorded_by`. The movement's `from` comes first (ADR-0072, decision 3).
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
                    "kind": "implicit",
                    "id": implicit_account_id(0),
                    "party": { "id": counterparty_id(0), "name": "ACME GmbH" },
                },
                "amount": money("-3800.00"),
            },
            {
                "id": flow_id(0, 1),
                "account": {
                    "kind": "registered",
                    "id": account_id(0),
                    "name": "Joint current account",
                },
                "amount": money("3800.00"),
            },
        ],
    })
}

/// Sam's login identity, where a test gives Sam one.
const SAM_EMAIL: &str = "sam@example.com";

// --- POST /api/transactions --------------------------------------------------------

/// S-005: "when I record income of EUR 3,800.00 from ACME GmbH into the account at
/// 2026-10-28, then one transaction is stored with two flows, EUR +3,800.00 on the
/// account and EUR -3,800.00 on ACME GmbH's implicit account". The API passes the
/// movements on with the date and the note, and answers 201 with the transaction: its
/// ID, version, valid time, note and signed flows, each with its account (ADR-0061,
/// decision 5; ADR-0072, decision 1). ADR-0036, decision 8: the acting member is the
/// signed-in one, never something in the body.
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
    assert_eq!(command.valid_time, ValidTime::Date(date(2026, 10, 28)));
    assert_eq!(
        command.movements,
        vec![Movement {
            from: Endpoint::Counterparty(acme),
            to: Endpoint::Account(joint),
            amount: "3800.00".parse().unwrap(),
        }]
    );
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
    body["movements"][0]["amount"] = money("3800");

    let reply = api.send(record(SETUP_EMAIL, body)).await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(reply.json()["flows"][0]["amount"], money("-3800.00"));
    assert_eq!(reply.json()["flows"][1]["amount"], money("3800.00"));
    assert_eq!(
        api.app.recorded_transactions()[0].1.movements[0]
            .amount
            .to_string(),
        "3800"
    );
}

// --- Problems -----------------------------------------------------------------------

/// The app's typed errors (ADR-0061, decision 6; ADR-0072), each as a problem with its
/// type, status and title.
#[tokio::test]
async fn the_apps_rejections_are_problems() {
    let joint: AccountId = account_id(0).parse().unwrap();
    let acme = party(&counterparty_id(0));
    let cases: [(RecordTransactionError, StatusCode, &str, &str); 12] = [
        (
            RecordTransactionError::UnknownAccount {
                at: at(0, End::To),
                account: joint,
            },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::UNKNOWN_ACCOUNT,
            "No account has this ID",
        ),
        (
            RecordTransactionError::ImplicitAccount {
                at: at(0, End::To),
                account: joint,
            },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::IMPLICIT_ACCOUNT,
            "Flows are recorded on a registered account",
        ),
        (
            RecordTransactionError::UnknownParty {
                at: at(0, End::From),
                party: acme,
            },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::UNKNOWN_PARTY,
            "No party of the household has this ID",
        ),
        (
            RecordTransactionError::NotACounterparty {
                at: at(0, End::From),
                party: acme,
            },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::NOT_A_COUNTERPARTY,
            "The party is not a counterparty",
        ),
        (
            RecordTransactionError::NotTracked {
                at: at(0, End::To),
                account: joint,
            },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::NOT_TRACKED,
            "The account has no opening balance",
        ),
        (
            RecordTransactionError::BeforeOpeningBalance {
                at: at(0, End::To),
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
            RecordTransactionError::ZeroAmount { movement: 0 },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::ZERO_AMOUNT,
            "The amount is zero",
        ),
        (
            RecordTransactionError::NotWholeMinorUnits { movement: 0 },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::NOT_WHOLE_MINOR_UNITS,
            "The amount is not in whole cents",
        ),
        (
            RecordTransactionError::AmountOutOfRange { movement: 0 },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::AMOUNT_OUT_OF_RANGE,
            "The amount is too large",
        ),
        (
            RecordTransactionError::SameAccount { movement: 0 },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::SAME_ACCOUNT,
            "The movement goes to where it comes from",
        ),
        (
            RecordTransactionError::NoHouseholdAccount,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::NO_HOUSEHOLD_ACCOUNT,
            "The transaction has no flow on a household account",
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
        at: at(0, End::To),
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

/// ADR-0030: a date after today names today, as a date. It is about the transaction's
/// valid time, not a movement, so it points at nothing.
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
    assert_eq!(reply.json().get("pointer"), None);
    assert_eq!(
        api.app.recorded_transactions()[0].1.valid_time,
        ValidTime::Date(date(2026, 11, 30))
    );
}

/// An unknown account or party names the ID that is unknown, in `accounts` or
/// `parties`, and points at where the request names it (ADR-0072, decision 7).
#[tokio::test]
async fn an_unknown_account_or_party_names_it_and_points_at_it() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;
    let mut unknown_account = salary();
    unknown_account["movements"][0]["to"] = account(account_id(7));
    let mut unknown_party = salary();
    unknown_party["movements"][0]["from"] = counterparty(counterparty_id(7));

    let reply = api.send(record(SETUP_EMAIL, unknown_account)).await;
    reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem::UNKNOWN_ACCOUNT);
    assert_eq!(reply.json()["accounts"], json!([account_id(7)]));
    assert_eq!(reply.json()["pointer"], "/movements/0/to");

    let reply = api.send(record(SETUP_EMAIL, unknown_party)).await;
    reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem::UNKNOWN_PARTY);
    assert_eq!(reply.json()["parties"], json!([counterparty_id(7)]));
    assert_eq!(reply.json()["pointer"], "/movements/0/from");
}

/// ADR-0061, decision 3; ADR-0072, decision 2: a movement's amount has no sign. A minus
/// makes the body malformed, and the app is not asked; so does a plus.
#[tokio::test]
async fn a_signed_amount_is_a_malformed_body() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;

    for amount in ["-3800.00", "-0.01", "+3800.00", "-0"] {
        let mut body = salary();
        body["movements"][0]["amount"] = money(amount);
        let reply = api.send(record(SETUP_EMAIL, body)).await;
        reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
    }
    assert!(api.app.recorded_transactions().is_empty());
}

/// ADR-0030: a zero amount is the app's to reject; the API passes it on.
#[tokio::test]
async fn a_zero_amount_is_passed_on() {
    let (app, _, _) = household();
    app.fail_record_transaction(RecordTransactionError::ZeroAmount { movement: 0 });
    let api = TestApi::start_with_app(app).await;
    let mut body = salary();
    body["movements"][0]["amount"] = money("0.00");

    let reply = api.send(record(SETUP_EMAIL, body)).await;

    reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem::ZERO_AMOUNT);
    assert_eq!(reply.json()["pointer"], "/movements/0/amount");
    assert_eq!(api.app.recorded_transactions().len(), 1);
}

/// An amount whose absolute value no `Decimal` can hold is out of range before the app
/// sees it, as for opening balances, pointing at the amount.
#[tokio::test]
async fn an_amount_too_large_to_read_is_out_of_range() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;
    let mut body = salary();
    body["movements"][0]["amount"] = money("100000000000000000000000000000000000000");

    let reply = api.send(record(SETUP_EMAIL, body)).await;

    reply.assert_problem(
        StatusCode::UNPROCESSABLE_ENTITY,
        problem::AMOUNT_OUT_OF_RANGE,
    );
    assert_eq!(reply.json()["pointer"], "/movements/0/amount");
    assert!(api.app.recorded_transactions().is_empty());
}

/// A malformed body is rejected before the app sees it (ADR-0072, decisions 1 and 2):
/// there is at least one movement; each side is an object with exactly one of `account`
/// and `counterparty`, holding an ID; amounts are decimal strings, never JSON numbers
/// (ADR-0036, decision 12), in EUR only in R1 (ADR-0055); dates are `YYYY-MM-DD`
/// (ADR-0036, decision 13); a note is a string or `null`. The shape ADR-0061 had, a
/// `recording` tag with an `account` and a `counterparty`, is no longer taken.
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
    let with_movement = |field: &str, value: Value| {
        let mut body = salary();
        body["movements"][0][field] = value;
        body
    };
    let without_in_movement = |field: &str| {
        let mut body = salary();
        body["movements"][0].as_object_mut().unwrap().remove(field);
        body
    };
    let old_shape = json!({
        "recording": "money_in",
        "account": account_id(0),
        "counterparty": counterparty_id(0),
        "date": "2026-10-28",
        "amount": money("3800.00"),
    });

    for body in [
        json!({}),
        old_shape,
        without("movements"),
        with("movements", Value::Null),
        with("movements", json!([])),
        with("movements", json!({})),
        without_in_movement("from"),
        without_in_movement("to"),
        without_in_movement("amount"),
        with_movement("from", Value::Null),
        with_movement("from", json!(counterparty_id(0))),
        with_movement("from", json!({})),
        with_movement(
            "from",
            json!({ "account": account_id(0), "counterparty": counterparty_id(0) }),
        ),
        with_movement("from", json!({ "party": counterparty_id(0) })),
        with_movement("to", json!({ "account": "joint-current-account" })),
        with_movement("to", json!({ "account": null })),
        with_movement("from", json!({ "counterparty": "ACME GmbH" })),
        without("date"),
        with("date", json!("28.10.2026")),
        with("date", json!("2026-10-32")),
        with("date", json!("2026-10-28T00:00:00Z")),
        with("date", json!(20261028)),
        with(
            "date",
            json!({ "start": "2026-10-01", "end": "2026-10-31" }),
        ),
        with_movement("amount", json!("3800.00")),
        with_movement("amount", json!({ "amount": 3800 })),
        with_movement("amount", json!({ "amount": "3800.00" })),
        with_movement("amount", money("abc")),
        with_movement("amount", money("")),
        with_movement("amount", money("3,800.00")),
        with_movement("amount", json!({ "amount": "3800.00", "unit": "USD" })),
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

/// ADR-0072, decision 3: the backend builds the flows. Flows in the body are not part
/// of a recording, and like any other field the API does not know, they are ignored:
/// the flows recorded are the ones built from the movements.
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
    assert_eq!(reply.json()["flows"][1]["amount"], money("3800.00"));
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

/// ADR-0036, decisions 1 and 9: the route, its body with its movements, and the problem
/// types are in the API description, and each type serializes as its constant.
#[tokio::test]
async fn the_route_and_its_problem_types_are_described() {
    let description: Value =
        serde_json::from_str(&iasion_api::openapi().to_json().unwrap()).unwrap();

    assert!(
        description["paths"]["/api/transactions"]["post"].is_object(),
        "no POST /api/transactions"
    );
    let schemas = &description["components"]["schemas"];
    for schema in ["NewTransaction", "NewMovement", "Endpoint", "Transaction"] {
        assert!(schemas[schema].is_object(), "no {schema}");
    }
    let described = schemas["ProblemType"]["enum"].as_array().unwrap();
    let new = [
        problem::UNKNOWN_ACCOUNT,
        problem::NOT_A_COUNTERPARTY,
        problem::NOT_TRACKED,
        problem::BEFORE_OPENING_BALANCE,
        problem::ZERO_AMOUNT,
        problem::SAME_ACCOUNT,
        problem::NO_HOUSEHOLD_ACCOUNT,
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
            "/problems/same-account",
            "/problems/no-household-account",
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

/// S-006's spending as the form sends it: one movement of EUR 54.20 from the joint
/// current account to Corner Grocer at 2026-10-14.
fn groceries() -> Value {
    json!({
        "date": "2026-10-14",
        "movements": [
            movement(account(account_id(0)), counterparty(counterparty_id(2)), "54.20"),
        ],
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
/// Corner Grocer's implicit account". Money out is a movement from the account to the
/// counterparty (ADR-0072), and the answer is 201 with the signed flows.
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
    assert_eq!(
        recorded[0].1.valid_time,
        ValidTime::Date(date(2026, 10, 14))
    );
    assert_eq!(
        recorded[0].1.movements,
        vec![Movement {
            from: Endpoint::Account(joint),
            to: Endpoint::Counterparty(grocer),
            amount: "54.20".parse().unwrap(),
        }]
    );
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
    body["movements"][0]["amount"] = money("640.00");

    let reply = api.send(record(SETUP_EMAIL, body)).await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(
        reply.json()["valid_time"],
        json!({ "first": "2026-10-01", "last": "2026-10-31" })
    );
    assert_eq!(
        api.app.recorded_transactions()[0].1.valid_time,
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
    assert_eq!(
        api.app.recorded_transactions()[0].1.valid_time,
        ValidTime::Interval {
            first: date(2026, 10, 1),
            last: date(2026, 10, 31),
        }
    );
}

/// S-006: "Given an interval whose end is before its start, when I record the flow, then
/// it is rejected". The API passes the interval on as given, and the app's rejection is
/// `ends-before-it-starts` (ADR-0065, decision 6).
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
    assert_eq!(
        api.app.recorded_transactions()[0].1.valid_time,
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

/// ADR-0065, decision 6, ADR-0036, decision 1: the problem type is described and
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

// --- S-007: transfers and fees -------------------------------------------------------

/// The household of `household()` with Alex's cash wallet, the second account. Returns
/// the joint current account, the wallet and Example Bank.
fn household_with_wallet() -> (FakeApp, AccountId, AccountId, PartyId) {
    let (app, joint, _) = household();
    let wallet = app.add_existing_account("Alex's cash wallet", &[(alex().party(), 1, 1)], None);
    (app, joint, wallet, party(&counterparty_id(1)))
}

/// S-007's cash withdrawal with its fee as the form sends it: EUR 200.00 from the joint
/// current account to Alex's cash wallet at 2026-10-10, and a fee of EUR 2.00 from the
/// same account to Example Bank (ADR-0072, decisions 1 and 9).
fn withdrawal() -> Value {
    json!({
        "date": "2026-10-10",
        "movements": [
            movement(account(account_id(0)), account(account_id(1)), "200.00"),
            movement(account(account_id(0)), counterparty(counterparty_id(1)), "2.00"),
        ],
        "note": "Cash for the market",
    })
}

/// S-007: "Given the same withdrawal with a EUR 2.00 fee, when I record it, then it is
/// one transaction with four flows: EUR -200.00 and EUR -2.00 on the current account,
/// EUR +200.00 on the wallet and EUR +2.00 on Example Bank's implicit account." The API
/// passes the movements on in order, and answers 201 with their flows, two each, in that
/// order (ADR-0072, decision 3).
#[tokio::test]
async fn records_a_transfer_with_a_fee() {
    let (app, joint, wallet, bank) = household_with_wallet();
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(record(SETUP_EMAIL, withdrawal())).await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    let joint_shown = json!({
        "kind": "registered",
        "id": account_id(0),
        "name": "Joint current account",
    });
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
                { "id": flow_id(0, 0), "account": joint_shown, "amount": money("-200.00") },
                {
                    "id": flow_id(0, 1),
                    "account": {
                        "kind": "registered",
                        "id": account_id(1),
                        "name": "Alex's cash wallet",
                    },
                    "amount": money("200.00"),
                },
                { "id": flow_id(0, 2), "account": joint_shown, "amount": money("-2.00") },
                {
                    "id": flow_id(0, 3),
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
    assert_eq!(
        recorded[0].1.valid_time,
        ValidTime::Date(date(2026, 10, 10))
    );
    assert_eq!(
        recorded[0].1.movements,
        vec![
            Movement {
                from: Endpoint::Account(joint),
                to: Endpoint::Account(wallet),
                amount: "200.00".parse().unwrap(),
            },
            Movement {
                from: Endpoint::Account(joint),
                to: Endpoint::Counterparty(bank),
                amount: "2.00".parse().unwrap(),
            },
        ]
    );
    assert_eq!(recorded[0].1.note.as_deref(), Some("Cash for the market"));
}

/// S-007: a transfer without a fee is one movement and two flows. An interval is taken
/// as for money in and out (ADR-0065), the fee's movement sharing it (ADR-0072,
/// decision 1).
#[tokio::test]
async fn a_transfer_without_a_fee_and_over_an_interval() {
    let (app, _, _, _) = household_with_wallet();
    let api = TestApi::start_with_app(app).await;
    let mut without_fee = withdrawal();
    without_fee["movements"].as_array_mut().unwrap().pop();

    let reply = api.send(record(SETUP_EMAIL, without_fee)).await;
    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(reply.json()["flows"].as_array().unwrap().len(), 2);
    assert_eq!(reply.json()["flows"][0]["amount"], money("-200.00"));
    assert_eq!(reply.json()["flows"][1]["amount"], money("200.00"));

    let mut aggregate = over(withdrawal(), "2026-10-01", "2026-10-31");
    aggregate["movements"][0]["amount"] = money("400.00");
    aggregate["movements"][1]["amount"] = money("6.00");
    let reply = api.send(record(SETUP_EMAIL, aggregate)).await;
    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(
        reply.json()["valid_time"],
        json!({ "first": "2026-10-01", "last": "2026-10-31" })
    );
    let amounts: Vec<Value> = reply.json()["flows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|flow| flow["amount"].clone())
        .collect();
    assert_eq!(
        amounts,
        [
            money("-400.00"),
            money("400.00"),
            money("-6.00"),
            money("6.00")
        ]
    );
}

/// ADR-0072, decision 7: a problem about an account names it in `accounts` and points at
/// where the request names it, here the second movement's `from`.
#[tokio::test]
async fn a_problem_about_an_account_names_it_and_points_at_it() {
    let wallet: AccountId = account_id(1).parse().unwrap();
    let place = at(1, End::From);
    for (error, problem_type) in [
        (
            RecordTransactionError::UnknownAccount {
                at: place,
                account: wallet,
            },
            problem::UNKNOWN_ACCOUNT,
        ),
        (
            RecordTransactionError::ImplicitAccount {
                at: place,
                account: wallet,
            },
            problem::IMPLICIT_ACCOUNT,
        ),
        (
            RecordTransactionError::NotTracked {
                at: place,
                account: wallet,
            },
            problem::NOT_TRACKED,
        ),
        (
            RecordTransactionError::BeforeOpeningBalance {
                at: place,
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
        assert_eq!(reply.json()["pointer"], "/movements/1/from", "{error:?}");
    }
}

/// ADR-0072, decision 6: before the opening balance of the account named, with its
/// dates as for money in and out (ADR-0069, decision 5).
#[tokio::test]
async fn a_date_before_an_opening_balance_names_the_account_and_its_dates() {
    let (app, _, _, _) = household_with_wallet();
    app.fail_record_transaction(RecordTransactionError::BeforeOpeningBalance {
        at: at(0, End::To),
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
    assert_eq!(reply.json()["pointer"], "/movements/0/to");
    assert_eq!(reply.json()["opening_balance_date"], "2026-10-14");
    assert_eq!(reply.json()["first_day"], "2026-10-15");
}

/// ADR-0072, decision 4: a movement to where it comes from is `same-account`, pointing
/// at the movement's `to`.
#[tokio::test]
async fn a_movement_to_the_same_account_points_at_its_to() {
    let (app, _, _, _) = household_with_wallet();
    app.fail_record_transaction(RecordTransactionError::SameAccount { movement: 0 });
    let api = TestApi::start_with_app(app).await;
    let mut body = withdrawal();
    body["movements"][0]["to"] = account(account_id(0));

    let reply = api.send(record(SETUP_EMAIL, body)).await;

    reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem::SAME_ACCOUNT);
    assert_eq!(reply.json()["pointer"], "/movements/0/to");
}

/// ADR-0072, decision 5: a transaction without a flow on a household account is
/// `no-household-account`. It is about the whole request, so it points at nothing.
#[tokio::test]
async fn no_household_account_points_at_nothing() {
    let (app, _, _, _) = household_with_wallet();
    app.fail_record_transaction(RecordTransactionError::NoHouseholdAccount);
    let api = TestApi::start_with_app(app).await;
    let body = json!({
        "date": "2026-10-10",
        "movements": [
            movement(counterparty(counterparty_id(0)), counterparty(counterparty_id(1)), "5.00"),
        ],
    });

    let reply = api.send(record(SETUP_EMAIL, body)).await;

    reply.assert_problem(
        StatusCode::UNPROCESSABLE_ENTITY,
        problem::NO_HOUSEHOLD_ACCOUNT,
    );
    assert_eq!(reply.json().get("pointer"), None);
    assert_eq!(
        api.app.recorded_transactions()[0].1.movements,
        vec![Movement {
            from: Endpoint::Counterparty(party(&counterparty_id(0))),
            to: Endpoint::Counterparty(party(&counterparty_id(1))),
            amount: "5.00".parse().unwrap(),
        }]
    );
}

/// ADR-0072, decision 7: a problem about an amount carries `pointer`, a JSON Pointer
/// (RFC 6901) to it in the request: the movement's amount it is about.
#[tokio::test]
async fn a_problem_about_an_amount_points_at_it() {
    for (error, problem_type, pointer) in [
        (
            RecordTransactionError::ZeroAmount { movement: 1 },
            problem::ZERO_AMOUNT,
            "/movements/1/amount",
        ),
        (
            RecordTransactionError::NotWholeMinorUnits { movement: 1 },
            problem::NOT_WHOLE_MINOR_UNITS,
            "/movements/1/amount",
        ),
        (
            RecordTransactionError::AmountOutOfRange { movement: 1 },
            problem::AMOUNT_OUT_OF_RANGE,
            "/movements/1/amount",
        ),
        (
            RecordTransactionError::ZeroAmount { movement: 0 },
            problem::ZERO_AMOUNT,
            "/movements/0/amount",
        ),
    ] {
        let (app, _, _, _) = household_with_wallet();
        app.fail_record_transaction(error.clone());
        let api = TestApi::start_with_app(app).await;

        let reply = api.send(record(SETUP_EMAIL, withdrawal())).await;

        reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem_type);
        assert_eq!(reply.json()["pointer"], pointer, "{error:?}");
    }
}

/// An amount too large to read is out of range before the app sees it, pointing at the
/// movement's amount it is in.
#[tokio::test]
async fn an_amount_too_large_to_read_points_at_it() {
    let (app, _, _, _) = household_with_wallet();
    let api = TestApi::start_with_app(app).await;
    let too_large = "100000000000000000000000000000000000000";
    let mut fee = withdrawal();
    fee["movements"][1]["amount"] = money(too_large);
    let mut amount = withdrawal();
    amount["movements"][0]["amount"] = money(too_large);

    for (body, pointer) in [
        (fee, "/movements/1/amount"),
        (amount, "/movements/0/amount"),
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

/// ADR-0072, decision 7: a problem about a counterparty names it in `parties` and points
/// at where the request names it, here the fee's.
#[tokio::test]
async fn a_problem_about_a_counterparty_names_it_and_points_at_it() {
    let bank = party(&counterparty_id(1));
    for (error, problem_type) in [
        (
            RecordTransactionError::UnknownParty {
                at: at(1, End::To),
                party: bank,
            },
            problem::UNKNOWN_PARTY,
        ),
        (
            RecordTransactionError::NotACounterparty {
                at: at(1, End::To),
                party: bank,
            },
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
        assert_eq!(reply.json()["pointer"], "/movements/1/to", "{error:?}");
    }
}

// --- GET /api/transactions (ADR-0074, decision 8) ----------------------------------

fn list(email: &str, query: &str) -> Request<Body> {
    Request::builder()
        .method(Method::GET)
        .uri(format!("/api/transactions{query}"))
        .header(TOKEN_HEADER, token(email))
        .body(Body::empty())
        .unwrap()
}

/// A cursor as the app answers one: where a page ended.
fn cursor() -> RecordedCursor {
    RecordedCursor {
        recorded_at: "2026-11-29T03:00:00Z".parse().unwrap(),
        transaction: TransactionId::from_uuid(uuid::Uuid::parse_str(&transaction_id(0)).unwrap()),
    }
}

/// Decision 8: a member's transactions, each as recording answered it, latest first,
/// with `next` `null` when there are no more. The member and the limit are passed on.
#[tokio::test]
async fn lists_the_transactions_a_member_recorded() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;
    api.send(record(SETUP_EMAIL, salary())).await;

    let reply = api
        .send(list(
            SETUP_EMAIL,
            &format!("?recorded_by={ALEX_ID}&limit=3"),
        ))
        .await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    assert_eq!(
        reply.json(),
        json!({
            "transactions": [salary_shown(ALEX_ID, json!("October salary, includes bonus"))],
            "next": null,
        })
    );
    assert_eq!(
        api.app.recorded_queries(),
        vec![RecordedTransactions {
            recorded_by: alex(),
            after: None,
            limit: 3,
        }]
    );
}

/// Decision 8: `limit` defaults to 10.
#[tokio::test]
async fn asks_for_ten_without_a_limit() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(list(SETUP_EMAIL, &format!("?recorded_by={ALEX_ID}")))
        .await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    assert_eq!(api.app.recorded_queries()[0].limit, 10);
}

/// Decision 8: `next` is opaque; passed back as `after`, it asks for what follows the
/// page it came with.
#[tokio::test]
async fn passes_the_cursor_back_as_after() {
    let (app, _, _) = household();
    app.answer_next_cursor(cursor());
    let api = TestApi::start_with_app(app).await;

    let first = api
        .send(list(
            SETUP_EMAIL,
            &format!("?recorded_by={ALEX_ID}&limit=1"),
        ))
        .await;
    let next = first.json()["next"].as_str().unwrap().to_owned();
    let second = api
        .send(list(
            SETUP_EMAIL,
            &format!("?recorded_by={ALEX_ID}&limit=1&after={next}"),
        ))
        .await;

    assert_eq!(second.status, StatusCode::OK, "body: {}", second.body);
    assert_eq!(api.app.recorded_queries()[1].after, Some(cursor()));
}

/// Decision 8: limits from 1 to 50 are taken.
#[tokio::test]
async fn takes_limits_from_one_to_fifty() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;

    for limit in [1, 50] {
        let reply = api
            .send(list(
                SETUP_EMAIL,
                &format!("?recorded_by={ALEX_ID}&limit={limit}"),
            ))
            .await;
        assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    }
}

/// Decision 8: without `recorded_by`, with a `limit` out of range or not a number, with
/// an `after` that is no cursor, or a `recorded_by` that is no ID, the request is
/// refused as `invalid-query`, and the app is not asked.
#[tokio::test]
async fn refuses_a_query_it_cannot_read() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;

    for query in [
        String::new(),
        "?limit=3".to_owned(),
        format!("?recorded_by={ALEX_ID}&limit=0"),
        format!("?recorded_by={ALEX_ID}&limit=51"),
        format!("?recorded_by={ALEX_ID}&limit=three"),
        format!("?recorded_by={ALEX_ID}&after=not-a-cursor"),
        "?recorded_by=alex".to_owned(),
    ] {
        let reply = api.send(list(SETUP_EMAIL, &query)).await;
        reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_QUERY);
    }
    assert!(api.app.recorded_queries().is_empty());
}

/// The list is for members: an email that is no member's is denied (ADR-0036).
#[tokio::test]
async fn denies_the_list_to_someone_who_is_no_member() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(list(SAM_EMAIL, &format!("?recorded_by={ALEX_ID}")))
        .await;

    reply.assert_problem(StatusCode::FORBIDDEN, problem::ACCESS_DENIED);
    assert!(api.app.recorded_queries().is_empty());
}

/// When the database cannot be reached, the list says so as a problem.
#[tokio::test]
async fn says_when_the_list_cannot_be_read() {
    let (app, _, _) = household();
    app.fail_transactions_recorded_by();
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(list(SETUP_EMAIL, &format!("?recorded_by={ALEX_ID}")))
        .await;

    reply.assert_problem(
        StatusCode::SERVICE_UNAVAILABLE,
        problem::DATABASE_UNAVAILABLE,
    );
}
