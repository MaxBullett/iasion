//! The routes of S-008 (ADR-0036, decision 17: routes, status codes and problem types):
//! `POST /api/transactions/{id}/correction` and `/void`, and
//! `POST /api/opening-balances/{id}/correction` and `/void` (ADR-0075, decisions 15 to
//! 17). Each names the version it replaces, and a conflict answers with the current one.
//! The domain rules behind them are covered by
//! `crates/app/tests/s008_correct_or_void_a_flow.rs`; here the application layer is a
//! fake.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use axum::body::Body;
use http::{Method, Request, StatusCode, header};
use iasion_api::access::TOKEN_HEADER;
use iasion_api::problem::{self, ProblemType};
use iasion_app::{
    AccountId, Continues, CorrectOpeningBalanceError, CorrectTransactionError, CorrectedMovement,
    CounterpartyKind, End, Endpoint, FlowId, MemberId, Money, Movement, PartyId, Place,
    RecordTransactionError, TransactionId, ValidTime, Version, VoidOpeningBalance,
    VoidOpeningBalanceError, VoidTransaction, VoidTransactionError,
};
use jiff::civil::date;
use serde_json::{Value, json};
use support::*;

fn post(email: &str, path: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method(Method::POST)
        .uri(path)
        .header(TOKEN_HEADER, token(email))
        .header(header::ORIGIN, PUBLIC_ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn get(email: &str, path: &str) -> Request<Body> {
    Request::get(path)
        .header(TOKEN_HEADER, token(email))
        .body(Body::empty())
        .unwrap()
}

/// The version Sam voided a fact with, and how an answer shows it (ADR-0075, decision 10).
fn voided_by_sam() -> Version {
    Version {
        number: 2,
        recorded_at: "2026-11-29T05:32:00Z".parse().unwrap(),
        recorded_by: member_id(1)
            .parse::<PartyId>()
            .map(MemberId::from_party)
            .unwrap(),
    }
}

fn voided_by_sam_shown() -> Value {
    json!({
        "number": 2,
        "recorded_at": "2026-11-29T05:32:00Z",
        "recorded_by": member_id(1),
    })
}

/// Only a void fact's problem says who voided it.
fn assert_voided_shown(problem: &Value, problem_type: &str) {
    let shown = (problem_type == problem::ALREADY_VOID).then(voided_by_sam_shown);
    assert_eq!(problem.get("voided"), shown.as_ref());
}

/// The path of the first transaction's `command`, `correction` or `void`.
fn transaction_path(command: &str) -> String {
    format!("/api/transactions/{}/{command}", transaction_id(0))
}

/// The path of the first opening balance's `command`, `correction` or `void`.
fn opening_balance_path(command: &str) -> String {
    format!("/api/opening-balances/{}/{command}", opening_balance_id(0))
}

fn money(amount: &str) -> Value {
    json!({ "amount": amount, "unit": "EUR" })
}

fn flow(transaction: usize, flow: usize) -> FlowId {
    flow_id(transaction, flow).parse().unwrap()
}

/// Sam's login identity.
const SAM_EMAIL: &str = "sam@example.com";

fn sam() -> MemberId {
    MemberId::from_party(member_id(1).parse::<PartyId>().unwrap())
}

/// The reference household: Alex (the setup email) and Sam, who both sign in; Example
/// Bank and Corner Grocer; the joint current account, tracked from 2026-10-01 at EUR
/// 2,450.00, and Alex's cash wallet, not tracked.
fn household() -> (FakeApp, AccountId, PartyId) {
    let app = FakeApp::with_household();
    let sam = app.add_existing_member("Sam");
    app.add_identity(SAM_EMAIL, sam);
    let bank = app.add_existing_counterparty("Example Bank", CounterpartyKind::Institution);
    let grocer = app.add_existing_counterparty("Corner Grocer", CounterpartyKind::LegalEntity);
    let joint = app.add_existing_account(
        "Joint current account",
        &[(alex().party(), 1, 2), (sam.party(), 1, 2)],
        Some(bank),
    );
    app.add_existing_account("Alex's cash wallet", &[(alex().party(), 1, 1)], None);
    app.add_existing_opening_balance(joint, date(2026, 9, 30), "2450.00");
    (app, joint, grocer)
}

/// S-006's groceries as recorded: EUR 54.20 from the joint current account to Corner
/// Grocer at 2026-10-14.
fn groceries() -> Value {
    json!({
        "date": "2026-10-14",
        "movements": [{
            "from": { "account": account_id(0) },
            "to": { "counterparty": counterparty_id(1) },
            "amount": money("54.20"),
        }],
    })
}

/// The household with the groceries recorded by Alex, version 1.
async fn with_groceries() -> (TestApi, AccountId, PartyId) {
    let (app, joint, grocer) = household();
    let api = TestApi::start_with_app(app).await;
    let reply = api
        .send(post(SETUP_EMAIL, "/api/transactions", groceries()))
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    (api, joint, grocer)
}

/// The correction of the groceries to EUR 45.20, its movement continuing both flows, as
/// the form sends it (ADR-0075, decision 15).
fn correction() -> Value {
    json!({
        "version": 1,
        "date": "2026-10-14",
        "movements": [{
            "from": { "account": account_id(0) },
            "to": { "counterparty": counterparty_id(1) },
            "amount": money("45.20"),
            "continues": { "from": flow_id(0, 0), "to": flow_id(0, 1) },
        }],
        "note": "Groceries for the weekend",
    })
}

/// The groceries at EUR `amount` as the API shows them, in version `number`.
fn groceries_shown(number: u32, recorded_by: &str, amount: &str, note: Value) -> Value {
    json!({
        "id": transaction_id(0),
        "version": {
            "number": number,
            "recorded_at": "2026-11-29T03:00:00Z",
            "recorded_by": recorded_by,
        },
        "valid_time": { "date": "2026-10-14" },
        "note": note,
        "flows": [
            {
                "id": flow_id(0, 0),
                "account": {
                    "kind": "registered",
                    "id": account_id(0),
                    "name": "Joint current account",
                },
                "amount": money(&format!("-{amount}")),
            },
            {
                "id": flow_id(0, 1),
                "account": {
                    "kind": "implicit",
                    "id": implicit_account_id(1),
                    "party": { "id": counterparty_id(1), "name": "Corner Grocer" },
                },
                "amount": money(amount),
            },
        ],
    })
}

// --- POST /api/transactions/{id}/correction -----------------------------------------

/// S-008: "Given a recorded flow of EUR 54.20, when I correct the amount to EUR 45.20, then
/// views use EUR 45.20". The API passes on the transaction from the path, the version, the
/// content as when recording, and the flows continued; it answers 200 with the new version
/// as recording does (decision 15). The acting member is the signed-in one, never something in the body
/// (ADR-0036, decision 8): here Sam corrects what Alex recorded.
#[tokio::test]
async fn corrects_a_transaction_as_the_signed_in_member() {
    let (api, joint, grocer) = with_groceries().await;
    let mut body = correction();
    body["recorded_by"] = json!(ALEX_ID);

    let reply = api
        .send(post(SAM_EMAIL, &transaction_path("correction"), body))
        .await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    assert_eq!(
        reply.json(),
        groceries_shown(
            2,
            &member_id(1),
            "45.20",
            json!("Groceries for the weekend")
        )
    );
    let corrected = api.app.corrected_transactions();
    assert_eq!(corrected.len(), 1);
    let (acting, command) = &corrected[0];
    assert_eq!(*acting, sam());
    assert_eq!(command.transaction.to_string(), transaction_id(0));
    assert_eq!(command.version, 1);
    assert_eq!(command.valid_time, ValidTime::Date(date(2026, 10, 14)));
    assert_eq!(command.note.as_deref(), Some("Groceries for the weekend"));
    assert_eq!(
        command.movements,
        vec![CorrectedMovement {
            movement: Movement {
                from: Endpoint::Account(joint),
                to: Endpoint::Counterparty(grocer),
                amount: "45.20".parse().unwrap(),
            },
            continues: Some(Continues {
                from: flow(0, 0),
                to: flow(0, 1),
            }),
        }]
    );
}

/// Decision 12: a movement without `continues`, or with `null`, is new, here a fee added
/// by the correction. Decision 15: an interval is taken as when recording, and a note
/// left out is none.
#[tokio::test]
async fn a_movement_without_continues_is_new() {
    for continues in [None, Some(Value::Null)] {
        let (api, _, _) = with_groceries().await;
        let mut body = correction();
        body.as_object_mut().unwrap().remove("note");
        body.as_object_mut().unwrap().remove("date");
        body["interval"] = json!({ "first": "2026-10-01", "last": "2026-10-31" });
        let mut fee = json!({
            "from": { "account": account_id(0) },
            "to": { "counterparty": counterparty_id(0) },
            "amount": money("2.00"),
        });
        if let Some(continues) = continues {
            fee["continues"] = continues;
        }
        body["movements"].as_array_mut().unwrap().push(fee);

        let reply = api
            .send(post(SETUP_EMAIL, &transaction_path("correction"), body))
            .await;

        assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
        let (_, command) = api.app.corrected_transactions().remove(0);
        assert_eq!(command.note, None);
        assert_eq!(
            command.valid_time,
            ValidTime::Interval {
                first: date(2026, 10, 1),
                last: date(2026, 10, 31),
            }
        );
        assert!(command.movements[0].continues.is_some());
        assert_eq!(command.movements[1].continues, None);
    }
}

/// S-008, ADR-0031: a correction of a version that is not the current one is a conflict.
/// It answers with the whole current version, so the dialog can say who corrected it,
/// when, and to what, without another request (decision 9).
#[tokio::test]
async fn a_correction_of_an_old_version_answers_with_the_current_one() {
    let (api, _, _) = with_groceries().await;
    api.send(post(
        SAM_EMAIL,
        &transaction_path("correction"),
        correction(),
    ))
    .await;
    let current = api.app.last_answered_transaction();
    api.app
        .fail_correct_transaction(CorrectTransactionError::VersionNotCurrent {
            current: Box::new(current),
        });

    let reply = api
        .send(post(
            SETUP_EMAIL,
            &transaction_path("correction"),
            correction(),
        ))
        .await;

    reply.assert_problem(StatusCode::CONFLICT, problem::VERSION_NOT_CURRENT);
    assert_eq!(
        reply.json()["title"],
        "Another version was recorded meanwhile"
    );
    assert_eq!(
        reply.json()["current"],
        groceries_shown(
            2,
            &member_id(1),
            "45.20",
            json!("Groceries for the weekend")
        )
    );
}

/// Decision 16: the transaction is void, or there is none with this ID.
#[tokio::test]
async fn a_correction_of_no_current_transaction_is_a_problem() {
    for (error, status, problem_type, title) in [
        (
            CorrectTransactionError::AlreadyVoid {
                voided: voided_by_sam(),
            },
            StatusCode::CONFLICT,
            problem::ALREADY_VOID,
            "The transaction is void",
        ),
        (
            CorrectTransactionError::UnknownTransaction,
            StatusCode::NOT_FOUND,
            problem::UNKNOWN_TRANSACTION,
            "No transaction has this ID",
        ),
        (
            CorrectTransactionError::Unavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            problem::DATABASE_UNAVAILABLE,
            "The database is unavailable",
        ),
    ] {
        let (api, _, _) = with_groceries().await;
        api.app.fail_correct_transaction(error.clone());

        let reply = api
            .send(post(
                SETUP_EMAIL,
                &transaction_path("correction"),
                correction(),
            ))
            .await;

        reply.assert_problem(status, problem_type);
        if problem_type != problem::DATABASE_UNAVAILABLE {
            assert_eq!(reply.json()["title"], title, "{error:?}");
        }
        assert_eq!(reply.json().get("current"), None, "{error:?}");
        assert_voided_shown(&reply.json(), problem_type);
    }
}

/// Decision 12: a flow the replaced version does not have, or one continued twice, is
/// rejected, pointing at where the request names it.
#[tokio::test]
async fn an_unknown_flow_points_at_where_it_is_named() {
    for (movement, end, pointer) in [
        (0, End::From, "/movements/0/continues/from"),
        (1, End::To, "/movements/1/continues/to"),
    ] {
        let (api, _, _) = with_groceries().await;
        api.app
            .fail_correct_transaction(CorrectTransactionError::UnknownFlow {
                at: Place { movement, end },
                flow: flow(7, 0),
            });

        let reply = api
            .send(post(
                SETUP_EMAIL,
                &transaction_path("correction"),
                correction(),
            ))
            .await;

        reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem::UNKNOWN_FLOW);
        assert_eq!(
            reply.json()["title"],
            "The version replaced has no such flow to continue"
        );
        assert_eq!(reply.json()["pointer"], pointer);
    }
}

/// S-008: "Given the joint account's opening balance is on or after the flow's date, then
/// it is rejected with a typed error (ADR-0014, ADR-0017)." The rejections of recording are the same problems here,
/// with what they name (decision 16).
#[tokio::test]
async fn the_rejections_of_recording_are_the_same_problems() {
    let joint: AccountId = account_id(0).parse().unwrap();
    let from = Place {
        movement: 0,
        end: End::From,
    };
    for (rejected, problem_type, named) in [
        (
            RecordTransactionError::BeforeOpeningBalance {
                at: from,
                account: joint,
                opening_balance: date(2026, 10, 14),
            },
            problem::BEFORE_OPENING_BALANCE,
            json!({
                "accounts": [account_id(0)],
                "pointer": "/movements/0/from",
                "opening_balance_date": "2026-10-14",
                "first_day": "2026-10-15",
            }),
        ),
        (
            RecordTransactionError::NotTracked {
                at: from,
                account: joint,
            },
            problem::NOT_TRACKED,
            json!({ "accounts": [account_id(0)], "pointer": "/movements/0/from" }),
        ),
        (
            RecordTransactionError::AfterToday {
                today: date(2026, 11, 29),
            },
            problem::AFTER_TODAY,
            json!({ "today": "2026-11-29" }),
        ),
        (
            RecordTransactionError::ZeroAmount { movement: 0 },
            problem::ZERO_AMOUNT,
            json!({ "pointer": "/movements/0/amount" }),
        ),
    ] {
        let (api, _, _) = with_groceries().await;
        api.app
            .fail_correct_transaction(CorrectTransactionError::Rejected(rejected));

        let reply = api
            .send(post(
                SETUP_EMAIL,
                &transaction_path("correction"),
                correction(),
            ))
            .await;

        reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem_type);
        for (member, value) in named.as_object().unwrap() {
            assert_eq!(reply.json()[member], *value, "{problem_type}: {member}");
        }
    }
}

/// Decision 17: the shape of the request comes first. A correction without a version, or
/// with one that is no whole number from 0, or whose `continues` does not name both flows
/// by their IDs, is malformed, as is what recording refuses to read.
#[tokio::test]
async fn a_malformed_correction_is_rejected() {
    let (api, _, _) = with_groceries().await;
    let with = |member: &str, value: Value| {
        let mut body = correction();
        body[member] = value;
        body
    };
    let continuing = |continues: Value| {
        let mut body = correction();
        body["movements"][0]["continues"] = continues;
        body
    };
    let mut without_version = correction();
    without_version.as_object_mut().unwrap().remove("version");
    let mut signed = correction();
    signed["movements"][0]["amount"] = money("-45.20");

    for body in [
        json!({}),
        without_version,
        with("version", Value::Null),
        with("version", json!("1")),
        with("version", json!(-1)),
        with("version", json!(1.5)),
        with("version", json!(4_294_967_296_u64)),
        with("movements", json!([])),
        with("date", json!("14.10.2026")),
        with(
            "interval",
            json!({ "first": "2026-10-01", "last": "2026-10-31" }),
        ),
        continuing(json!({ "from": flow_id(0, 0) })),
        continuing(json!({ "to": flow_id(0, 1) })),
        continuing(json!({ "from": "first", "to": flow_id(0, 1) })),
        signed,
    ] {
        let reply = api
            .send(post(
                SETUP_EMAIL,
                &transaction_path("correction"),
                body.clone(),
            ))
            .await;
        assert_eq!(
            reply.status,
            StatusCode::BAD_REQUEST,
            "{body}: {}",
            reply.body
        );
        reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
    }
    assert!(api.app.corrected_transactions().is_empty());
}

/// ADR-0072, decision 7: an amount too large to read is out of range, pointing at it, as
/// when recording.
#[tokio::test]
async fn a_corrected_amount_too_large_to_read_is_out_of_range() {
    let (api, _, _) = with_groceries().await;
    let mut body = correction();
    body["movements"][0]["amount"] = money("100000000000000000000000000000000");

    let reply = api
        .send(post(SETUP_EMAIL, &transaction_path("correction"), body))
        .await;

    reply.assert_problem(
        StatusCode::UNPROCESSABLE_ENTITY,
        problem::AMOUNT_OUT_OF_RANGE,
    );
    assert_eq!(reply.json()["pointer"], "/movements/0/amount");
    assert!(api.app.corrected_transactions().is_empty());
}

// --- POST /api/transactions/{id}/void -----------------------------------------------

/// S-008: "Given a recorded flow, when I void it, then it no longer affects any view". The API passes on the transaction and
/// the version it replaces, and answers 204 without a body (decision 15). The list no
/// longer has it.
#[tokio::test]
async fn voids_a_transaction_as_the_signed_in_member() {
    let (api, _, _) = with_groceries().await;

    let reply = api
        .send(post(
            SAM_EMAIL,
            &transaction_path("void"),
            json!({ "version": 1 }),
        ))
        .await;

    assert_eq!(reply.status, StatusCode::NO_CONTENT, "body: {}", reply.body);
    assert_eq!(reply.body, "");
    assert_eq!(
        api.app.voided_transactions(),
        vec![(
            sam(),
            VoidTransaction {
                transaction: transaction_id(0).parse().unwrap(),
                version: 1,
            }
        )]
    );
    let listed = api
        .send(get(
            SETUP_EMAIL,
            &format!("/api/transactions?recorded_by={ALEX_ID}"),
        ))
        .await;
    assert_eq!(listed.json()["transactions"], json!([]));
}

/// S-008: voiding a version that is not the current one is a conflict that shows the
/// current one, so that nobody voids something other than what they read (decision 9).
#[tokio::test]
async fn a_void_of_an_old_version_answers_with_the_current_one() {
    let (api, _, _) = with_groceries().await;
    api.send(post(
        SAM_EMAIL,
        &transaction_path("correction"),
        correction(),
    ))
    .await;
    let current = api.app.last_answered_transaction();
    api.app
        .fail_void_transaction(VoidTransactionError::VersionNotCurrent {
            current: Box::new(current),
        });

    let reply = api
        .send(post(
            SETUP_EMAIL,
            &transaction_path("void"),
            json!({ "version": 1 }),
        ))
        .await;

    reply.assert_problem(StatusCode::CONFLICT, problem::VERSION_NOT_CURRENT);
    assert_eq!(
        reply.json()["current"],
        groceries_shown(
            2,
            &member_id(1),
            "45.20",
            json!("Groceries for the weekend")
        )
    );
}

/// Decision 16, as for a correction.
#[tokio::test]
async fn a_void_of_no_current_transaction_is_a_problem() {
    for (error, status, problem_type) in [
        (
            VoidTransactionError::AlreadyVoid {
                voided: voided_by_sam(),
            },
            StatusCode::CONFLICT,
            problem::ALREADY_VOID,
        ),
        (
            VoidTransactionError::UnknownTransaction,
            StatusCode::NOT_FOUND,
            problem::UNKNOWN_TRANSACTION,
        ),
        (
            VoidTransactionError::Unavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            problem::DATABASE_UNAVAILABLE,
        ),
    ] {
        let (api, _, _) = with_groceries().await;
        api.app.fail_void_transaction(error);

        let reply = api
            .send(post(
                SETUP_EMAIL,
                &transaction_path("void"),
                json!({ "version": 1 }),
            ))
            .await;

        reply.assert_problem(status, problem_type);
        assert_voided_shown(&reply.json(), problem_type);
    }
}

// --- POST /api/opening-balances/{id}/correction -------------------------------------

/// The correction of the joint account's opening balance to EUR 2,540.00 at the start of
/// 2026-09-15.
fn opening_correction() -> Value {
    json!({
        "version": 1,
        "first_day": "2026-09-15",
        "balance": money("2540.00"),
    })
}

/// The joint account as the API shows it, with `opening_balance`.
fn joint_shown(opening_balance: Value) -> Value {
    let half = json!({ "numerator": 1, "denominator": 2 });
    json!({
        "id": account_id(0),
        "name": "Joint current account",
        "owners": [
            { "party": ALEX_ID, "name": "Alex", "share": half },
            { "party": member_id(1), "name": "Sam", "share": half },
        ],
        "institution": { "party": counterparty_id(0), "name": "Example Bank" },
        "units": ["EUR"],
        "opening_balance": opening_balance,
    })
}

/// The corrected opening balance as the API shows it: with its ID, its version with who
/// recorded it, and whether it can be voided (decision 15).
fn corrected_opening_shown(can_void: bool) -> Value {
    json!({
        "id": opening_balance_id(0),
        "version": {
            "number": 2,
            "recorded_at": "2026-11-29T03:00:00Z",
            "recorded_by": member_id(1),
        },
        "date": "2026-09-14",
        "first_day": "2026-09-15",
        "balance": money("2540.00"),
        "can_void": can_void,
    })
}

/// S-008: "Given an opening balance, when I correct its amount, then a new version of the
/// opening balance is stored"; its date may be corrected with it. The path names
/// the opening balance, not the account; the API passes on the version and the starting
/// point (ADR-0069) and answers 200 with the account (decision 15).
#[tokio::test]
async fn corrects_an_opening_balance_as_the_signed_in_member() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(post(
            SAM_EMAIL,
            &opening_balance_path("correction"),
            opening_correction(),
        ))
        .await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    assert_eq!(reply.json(), joint_shown(corrected_opening_shown(true)));
    let corrected = api.app.corrected_opening_balances();
    assert_eq!(corrected.len(), 1);
    let (acting, command) = &corrected[0];
    assert_eq!(*acting, sam());
    assert_eq!(command.opening_balance.to_string(), opening_balance_id(0));
    assert_eq!(command.version, 1);
    assert_eq!(command.starting_point.first_day, date(2026, 9, 15));
    assert_eq!(
        Money::eur(command.starting_point.balance).unwrap(),
        Money::eur("2540.00".parse().unwrap()).unwrap()
    );
}

/// ADR-0031: a conflict answers with the account, whose opening balance is the current
/// version (decision 16).
#[tokio::test]
async fn an_opening_balance_conflict_answers_with_the_account() {
    for command in ["correction", "void"] {
        let (app, joint, _) = household();
        app.use_account(joint);
        let api = TestApi::start_with_app(app).await;
        api.send(post(
            SAM_EMAIL,
            &opening_balance_path("correction"),
            opening_correction(),
        ))
        .await;
        let current = Box::new(api.app.account(joint));
        let body = if command == "void" {
            api.app
                .fail_void_opening_balance(VoidOpeningBalanceError::VersionNotCurrent { current });
            json!({ "version": 1 })
        } else {
            api.app
                .fail_correct_opening_balance(CorrectOpeningBalanceError::VersionNotCurrent {
                    current,
                });
            opening_correction()
        };

        let reply = api
            .send(post(SETUP_EMAIL, &opening_balance_path(command), body))
            .await;

        reply.assert_problem(StatusCode::CONFLICT, problem::VERSION_NOT_CURRENT);
        assert_eq!(
            reply.json()["current"],
            joint_shown(corrected_opening_shown(false)),
            "{command}"
        );
    }
}

/// The transactions the tests below put in the way of the opening balance, and how a
/// problem names them: each by its ID and its date or first day, earliest first.
fn two_transactions() -> (Vec<(TransactionId, jiff::civil::Date)>, Value) {
    (
        vec![
            (transaction_id(1).parse().unwrap(), date(2026, 10, 2)),
            (transaction_id(0).parse().unwrap(), date(2026, 10, 14)),
        ],
        json!([
            { "id": transaction_id(1), "date": "2026-10-02" },
            { "id": transaction_id(0), "date": "2026-10-14" },
        ]),
    )
}

/// S-008: "when I correct the opening date to 2026-10-14 or later, then it is rejected with
/// a typed error naming the flow." It
/// names the transactions, so the form can say how many there are and the first one's
/// date (decision 16).
#[tokio::test]
async fn facts_before_the_first_day_are_named() {
    let (app, _, _) = household();
    let (transactions, shown) = two_transactions();
    app.fail_correct_opening_balance(CorrectOpeningBalanceError::FactsBeforeFirstDay {
        transactions,
    });
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(post(
            SETUP_EMAIL,
            &opening_balance_path("correction"),
            opening_correction(),
        ))
        .await;

    reply.assert_problem(
        StatusCode::UNPROCESSABLE_ENTITY,
        problem::FACTS_BEFORE_FIRST_DAY,
    );
    assert_eq!(
        reply.json()["title"],
        "The account has transactions before this day"
    );
    assert_eq!(reply.json()["transactions"], shown);
}

/// Decision 16, and the errors of recording an opening balance, which are the same
/// problems here (ADR-0069).
#[tokio::test]
async fn the_other_rejections_of_an_opening_balances_correction_are_problems() {
    for (error, status, problem_type) in [
        (
            CorrectOpeningBalanceError::UnknownOpeningBalance,
            StatusCode::NOT_FOUND,
            problem::UNKNOWN_OPENING_BALANCE,
        ),
        (
            CorrectOpeningBalanceError::AlreadyVoid {
                voided: voided_by_sam(),
            },
            StatusCode::CONFLICT,
            problem::ALREADY_VOID,
        ),
        (
            CorrectOpeningBalanceError::AfterToday {
                today: date(2026, 11, 29),
            },
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::AFTER_TODAY,
        ),
        (
            CorrectOpeningBalanceError::NotWholeMinorUnits,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::NOT_WHOLE_MINOR_UNITS,
        ),
        (
            CorrectOpeningBalanceError::AmountOutOfRange,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::AMOUNT_OUT_OF_RANGE,
        ),
        (
            CorrectOpeningBalanceError::Unavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            problem::DATABASE_UNAVAILABLE,
        ),
    ] {
        let (app, _, _) = household();
        app.fail_correct_opening_balance(error);
        let api = TestApi::start_with_app(app).await;

        let reply = api
            .send(post(
                SETUP_EMAIL,
                &opening_balance_path("correction"),
                opening_correction(),
            ))
            .await;

        reply.assert_problem(status, problem_type);
        if problem_type == problem::AFTER_TODAY {
            assert_eq!(reply.json()["today"], "2026-11-29");
        }
        assert_voided_shown(&reply.json(), problem_type);
    }
}

/// A correction of an opening balance needs its version, first day and balance; what
/// recording one refuses to read is refused here too. An amount too large to read is out
/// of range (ADR-0033, decision 11).
#[tokio::test]
async fn a_malformed_opening_balance_correction_is_rejected() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;
    let without = |member: &str| {
        let mut body = opening_correction();
        body.as_object_mut().unwrap().remove(member);
        body
    };
    let mut dated = opening_correction();
    dated["first_day"] = json!("15.09.2026");
    let mut number = opening_correction();
    number["balance"]["amount"] = json!(2540);
    let mut version = opening_correction();
    version["version"] = json!("1");

    for body in [
        json!({}),
        without("version"),
        without("first_day"),
        without("balance"),
        dated,
        number,
        version,
    ] {
        let reply = api
            .send(post(
                SETUP_EMAIL,
                &opening_balance_path("correction"),
                body.clone(),
            ))
            .await;
        assert_eq!(
            reply.status,
            StatusCode::BAD_REQUEST,
            "{body}: {}",
            reply.body
        );
        reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
    }

    let mut large = opening_correction();
    large["balance"]["amount"] = json!("100000000000000000000000000000000");
    let reply = api
        .send(post(
            SETUP_EMAIL,
            &opening_balance_path("correction"),
            large,
        ))
        .await;
    reply.assert_problem(
        StatusCode::UNPROCESSABLE_ENTITY,
        problem::AMOUNT_OUT_OF_RANGE,
    );
    assert!(api.app.corrected_opening_balances().is_empty());
}

// --- POST /api/opening-balances/{id}/void -------------------------------------------

/// S-008: "Given an opening balance on an account with no other facts, when I void it, then
/// a new opening balance can be recorded for that account." It answers 200 with the account (decision 15).
#[tokio::test]
async fn voids_an_opening_balance_as_the_signed_in_member() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(post(
            SAM_EMAIL,
            &opening_balance_path("void"),
            json!({ "version": 1 }),
        ))
        .await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    assert_eq!(reply.json(), joint_shown(Value::Null));
    assert_eq!(
        api.app.voided_opening_balances(),
        vec![(
            sam(),
            VoidOpeningBalance {
                opening_balance: opening_balance_id(0).parse().unwrap(),
                version: 1,
            }
        )]
    );
}

/// S-008, ADR-0015, decision 6: an opening balance that other facts need is not voided,
/// and the problem names them (decision 16).
#[tokio::test]
async fn an_opening_balance_in_use_names_what_needs_it() {
    let (app, _, _) = household();
    let (transactions, shown) = two_transactions();
    app.fail_void_opening_balance(VoidOpeningBalanceError::InUse { transactions });
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(post(
            SETUP_EMAIL,
            &opening_balance_path("void"),
            json!({ "version": 1 }),
        ))
        .await;

    reply.assert_problem(StatusCode::CONFLICT, problem::OPENING_BALANCE_IN_USE);
    assert_eq!(
        reply.json()["title"],
        "The account has transactions that need its opening balance"
    );
    assert_eq!(reply.json()["transactions"], shown);
}

/// Decision 16, as for a correction.
#[tokio::test]
async fn a_void_of_no_current_opening_balance_is_a_problem() {
    for (error, status, problem_type) in [
        (
            VoidOpeningBalanceError::UnknownOpeningBalance,
            StatusCode::NOT_FOUND,
            problem::UNKNOWN_OPENING_BALANCE,
        ),
        (
            VoidOpeningBalanceError::AlreadyVoid {
                voided: voided_by_sam(),
            },
            StatusCode::CONFLICT,
            problem::ALREADY_VOID,
        ),
        (
            VoidOpeningBalanceError::Unavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            problem::DATABASE_UNAVAILABLE,
        ),
    ] {
        let (app, _, _) = household();
        app.fail_void_opening_balance(error);
        let api = TestApi::start_with_app(app).await;

        let reply = api
            .send(post(
                SETUP_EMAIL,
                &opening_balance_path("void"),
                json!({ "version": 1 }),
            ))
            .await;

        reply.assert_problem(status, problem_type);
        assert_voided_shown(&reply.json(), problem_type);
    }
}

// --- What the four routes share -----------------------------------------------------

/// Each route with a body it takes.
fn routes() -> [(String, Value); 4] {
    [
        (transaction_path("correction"), correction()),
        (transaction_path("void"), json!({ "version": 1 })),
        (opening_balance_path("correction"), opening_correction()),
        (opening_balance_path("void"), json!({ "version": 1 })),
    ]
}

/// Nothing reached the app through any of the four routes.
fn assert_nothing_passed_on(api: &TestApi) {
    assert!(api.app.corrected_transactions().is_empty());
    assert!(api.app.voided_transactions().is_empty());
    assert!(api.app.corrected_opening_balances().is_empty());
    assert!(api.app.voided_opening_balances().is_empty());
}

/// A path whose ID is not one names no fact.
#[tokio::test]
async fn a_path_id_that_is_not_an_id_is_unknown() {
    let (api, _, _) = with_groceries().await;

    for (path, body) in routes() {
        let (id, problem_type) = if path.starts_with("/api/transactions") {
            (transaction_id(0), problem::UNKNOWN_TRANSACTION)
        } else {
            (opening_balance_id(0), problem::UNKNOWN_OPENING_BALANCE)
        };
        let reply = api
            .send(post(SETUP_EMAIL, &path.replace(&id, "1"), body))
            .await;
        reply.assert_problem(StatusCode::NOT_FOUND, problem_type);
    }
    assert_nothing_passed_on(&api);
}

/// A void names the version it replaces (ADR-0031): without one it is malformed.
#[tokio::test]
async fn a_void_without_a_version_is_malformed() {
    let (api, _, _) = with_groceries().await;

    for path in [transaction_path("void"), opening_balance_path("void")] {
        for body in [
            json!({}),
            json!(1),
            json!({ "version": null }),
            json!({ "version": "1" }),
            json!({ "version": -1 }),
        ] {
            let reply = api.send(post(SETUP_EMAIL, &path, body)).await;
            reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
        }
    }
    assert_nothing_passed_on(&api);
}

/// ADR-0024: while no household exists, only first setup is served. S-014: afterwards,
/// an email that is no login identity is denied.
#[tokio::test]
async fn only_a_member_corrects_or_voids() {
    let pending = TestApi::start().await;
    let (api, _, _) = with_groceries().await;

    for (path, body) in routes() {
        let reply = pending.send(post(SETUP_EMAIL, &path, body.clone())).await;
        reply.assert_problem(StatusCode::CONFLICT, problem::FIRST_SETUP_PENDING);
        let reply = api.send(post(OTHER_EMAIL, &path, body)).await;
        reply.assert_problem(StatusCode::FORBIDDEN, problem::ACCESS_DENIED);
    }
    assert_nothing_passed_on(&pending);
    assert_nothing_passed_on(&api);
}

/// The accounts list says of each opening balance what a correction and a void need: its
/// ID, its version, and whether it can be voided, which ends with the first flow
/// (decisions 3 and 15).
#[tokio::test]
async fn the_accounts_list_says_whether_an_opening_balance_can_be_voided() {
    let (app, joint, _) = household();
    let api = TestApi::start_with_app(app).await;

    for can_void in [true, false] {
        let reply = api.send(get(SETUP_EMAIL, "/api/accounts")).await;

        assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
        assert_eq!(
            reply.json()[0]["opening_balance"],
            json!({
                "id": opening_balance_id(0),
                "version": {
                    "number": 1,
                    "recorded_at": "2026-11-29T03:00:00Z",
                    "recorded_by": ALEX_ID,
                },
                "date": "2026-09-30",
                "first_day": "2026-10-01",
                "balance": money("2450.00"),
                "can_void": can_void,
            })
        );
        api.app.use_account(joint);
    }
}

/// ADR-0036, decision 1: the routes and their problem types are described, and each type
/// serializes as its constant.
#[tokio::test]
async fn the_routes_and_their_problem_types_are_described() {
    let description: Value =
        serde_json::from_str(&iasion_api::openapi().to_json().unwrap()).unwrap();
    for path in [
        "/api/transactions/{id}/correction",
        "/api/transactions/{id}/void",
        "/api/opening-balances/{id}/correction",
        "/api/opening-balances/{id}/void",
    ] {
        assert!(
            description["paths"][path]["post"].is_object(),
            "{path} is not described"
        );
    }
    let described = description["components"]["schemas"]["ProblemType"]["enum"]
        .as_array()
        .unwrap();
    for (constant, uri) in [
        (
            problem::VERSION_NOT_CURRENT,
            "/problems/version-not-current",
        ),
        (problem::ALREADY_VOID, "/problems/already-void"),
        (
            problem::UNKNOWN_TRANSACTION,
            "/problems/unknown-transaction",
        ),
        (
            problem::UNKNOWN_OPENING_BALANCE,
            "/problems/unknown-opening-balance",
        ),
        (problem::UNKNOWN_FLOW, "/problems/unknown-flow"),
        (
            problem::FACTS_BEFORE_FIRST_DAY,
            "/problems/facts-before-first-day",
        ),
        (
            problem::OPENING_BALANCE_IN_USE,
            "/problems/opening-balance-in-use",
        ),
    ] {
        assert_eq!(constant, uri);
        assert!(described.contains(&json!(uri)), "{uri} is not described");
        assert!(
            ProblemType::ALL.iter().any(|known| known.uri() == uri),
            "{uri} is not in ProblemType::ALL"
        );
    }
}
