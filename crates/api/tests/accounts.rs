//! The routes of S-003: `GET` and `POST /api/accounts` (ADR-0036, decision 17: routes,
//! status codes and problem types). The domain rules behind them are covered by
//! `crates/app/tests/s003_register_an_account.rs`; here the application layer is a
//! fake.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use axum::body::Body;
use http::{Method, Request, StatusCode, header};
use iasion_api::access::TOKEN_HEADER;
use iasion_api::problem;
use iasion_app::{CounterpartyKind, OwnershipShare, PartyId, RegisterAccountError, ShareSum};
use serde_json::{Value, json};
use support::*;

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

fn share(numerator: u64, denominator: u64) -> Value {
    json!({ "numerator": numerator, "denominator": denominator })
}

/// The reference household: Alex (the setup email) and Sam, and Example Bank.
fn household() -> (FakeApp, PartyId, PartyId) {
    let app = FakeApp::with_household();
    let sam = app.add_existing_member("Sam").party();
    let bank = app.add_existing_counterparty("Example Bank", CounterpartyKind::Institution);
    (app, sam, bank)
}

/// The body of the joint current account at Example Bank, half each.
fn joint() -> Value {
    json!({
        "name": "Joint current account",
        "owners": [
            { "party": ALEX_ID, "share": share(1, 2) },
            { "party": member_id(1), "share": share(1, 2) },
        ],
        "institution": counterparty_id(0),
    })
}

/// The joint account as the API shows it.
fn joint_shown(id: String) -> Value {
    json!({
        "id": id,
        "name": "Joint current account",
        "owners": [
            { "party": ALEX_ID, "name": "Alex", "share": share(1, 2) },
            { "party": member_id(1), "name": "Sam", "share": share(1, 2) },
        ],
        "institution": { "party": counterparty_id(0), "name": "Example Bank" },
        "units": ["EUR"],
        "opening_balance": null,
    })
}

// --- GET /api/accounts ------------------------------------------------------------

/// S-003: the registered accounts, in the order the app gives them, each with its
/// owners and their shares, its institution and its units. Given any account in R1,
/// its units are EUR only (ADR-0055, decision 4). S-004: an account without an opening
/// balance shows `opening_balance` as `null`.
#[tokio::test]
async fn lists_the_accounts_with_owners_institution_and_units() {
    let (app, sam, bank) = household();
    let alex = alex().party();
    app.add_existing_account(
        "Joint current account",
        &[(alex, 1, 2), (sam, 1, 2)],
        Some(bank),
    );
    app.add_existing_account("Alex's cash wallet", &[(alex, 1, 1)], None);
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(list(SETUP_EMAIL)).await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    assert_eq!(
        reply.json(),
        json!([
            joint_shown(account_id(0)),
            {
                "id": account_id(1),
                "name": "Alex's cash wallet",
                "owners": [{ "party": ALEX_ID, "name": "Alex", "share": share(1, 1) }],
                "institution": null,
                "units": ["EUR"],
                "opening_balance": null,
            },
        ])
    );
}

/// No account registered yet is an empty list, not a problem.
#[tokio::test]
async fn no_accounts_is_an_empty_list() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;

    let reply = api.send(list(SETUP_EMAIL)).await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    assert_eq!(reply.json(), json!([]));
}

// --- POST /api/accounts -----------------------------------------------------------

/// S-003: a member registers an account and gets it back. ADR-0036, decision 8: the
/// acting member is the signed-in one, never something in the body.
#[tokio::test]
async fn registers_an_account_as_the_signed_in_member() {
    let (app, sam, bank) = household();
    let api = TestApi::start_with_app(app).await;
    let mut body = joint();
    body["recorded_by"] = json!("someone-else");

    let reply = api.send(register(SETUP_EMAIL, body)).await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(reply.json(), joint_shown(account_id(0)));
    let registered = api.app.registered_accounts();
    assert_eq!(registered.len(), 1);
    let (acting, account) = &registered[0];
    assert_eq!(acting.to_string(), ALEX_ID);
    assert_eq!(account.name, "Joint current account");
    let owners: Vec<(PartyId, OwnershipShare)> = account
        .owners
        .iter()
        .map(|owner| (owner.party, owner.share))
        .collect();
    let half = OwnershipShare::new(1, 2).unwrap();
    assert_eq!(owners, vec![(alex().party(), half), (sam, half)]);
    assert_eq!(account.institution, Some(bank));
    assert!(!account.despite_same_name);
}

/// The institution is optional: missing and `null` both mean none, as for a cash
/// wallet.
#[tokio::test]
async fn an_account_without_an_institution() {
    for institution in [None, Some(Value::Null)] {
        let (app, _, _) = household();
        let api = TestApi::start_with_app(app).await;
        let mut body = json!({
            "name": "Alex's cash wallet",
            "owners": [{ "party": ALEX_ID, "share": share(1, 1) }],
        });
        if let Some(institution) = institution {
            body["institution"] = institution;
        }

        let reply = api.send(register(SETUP_EMAIL, body)).await;

        assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
        assert_eq!(reply.json()["institution"], Value::Null);
        assert_eq!(api.app.registered_accounts()[0].1.institution, None);
    }
}

/// Shares pass on as the exact fractions they are (ADR-0019): thirds stay thirds.
#[tokio::test]
async fn passes_on_exact_fractions() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(register(
            SETUP_EMAIL,
            json!({
                "name": "Joint savings",
                "owners": [
                    { "party": ALEX_ID, "share": share(1, 3) },
                    { "party": member_id(1), "share": share(2, 3) },
                ],
            }),
        ))
        .await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    let shares: Vec<(u64, u64)> = api.app.registered_accounts()[0]
        .1
        .owners
        .iter()
        .map(|owner| (owner.share.numerator(), owner.share.denominator()))
        .collect();
    assert_eq!(shares, vec![(1, 3), (2, 3)]);
}

/// A body that is not an account is rejected before the app sees it. A share must be a
/// fraction greater than 0 and at most 1 (ADR-0019); owners and the institution are
/// party IDs.
#[tokio::test]
async fn a_malformed_account_is_rejected() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;
    let one_owner = |share: Value| json!([{ "party": ALEX_ID, "share": share }]);

    for body in [
        json!({}),
        json!({ "name": "Alex's cash wallet" }),
        json!({ "owners": one_owner(share(1, 1)) }),
        json!({ "name": "Alex's cash wallet", "owners": one_owner(share(0, 1)) }),
        json!({ "name": "Alex's cash wallet", "owners": one_owner(share(1, 0)) }),
        json!({ "name": "Alex's cash wallet", "owners": one_owner(share(3, 2)) }),
        json!({ "name": "Alex's cash wallet", "owners": one_owner(json!({ "numerator": -1, "denominator": 2 })) }),
        json!({ "name": "Alex's cash wallet", "owners": one_owner(json!("1/1")) }),
        json!({ "name": "Alex's cash wallet", "owners": [{ "party": "alex", "share": share(1, 1) }] }),
        json!({ "name": "Alex's cash wallet", "owners": one_owner(share(1, 1)), "institution": "bank" }),
    ] {
        let reply = api.send(register(SETUP_EMAIL, body.clone())).await;
        assert_eq!(
            reply.status,
            StatusCode::BAD_REQUEST,
            "{body}: {}",
            reply.body
        );
        reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
    }
    assert!(api.app.registered_accounts().is_empty());
}

/// ADR-0029, ADR-0055: a name another account has is a warning the member can
/// override; the problem names the accounts that have it.
#[tokio::test]
async fn a_same_name_is_a_conflict_that_names_the_accounts() {
    let (app, _, bank) = household();
    let first = app.add_existing_account("Current account", &[(alex().party(), 1, 1)], Some(bank));
    app.fail_register_account(RegisterAccountError::SameName {
        accounts: vec![first],
    });
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(register(
            SETUP_EMAIL,
            json!({
                "name": " current account",
                "owners": [{ "party": member_id(1), "share": share(1, 1) }],
            }),
        ))
        .await;

    reply.assert_problem(StatusCode::CONFLICT, problem::SAME_NAME);
    assert_eq!(reply.json()["accounts"], json!([account_id(0)]));
    assert!(reply.json().get("parties").is_none());
}

/// Proceeding despite the warning is part of the command.
#[tokio::test]
async fn registers_despite_a_same_name() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;
    let mut body = joint();
    body["despite_same_name"] = json!(true);

    let reply = api.send(register(SETUP_EMAIL, body)).await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert!(api.app.registered_accounts()[0].1.despite_same_name);
}

/// Given ownership shares that do not sum to 100%, the typed error names the actual
/// sum as an exact fraction (S-003, ADR-0019).
#[tokio::test]
async fn shares_that_do_not_sum_to_one_name_the_sum() {
    let (app, _, _) = household();
    let sum = ShareSum::of([
        OwnershipShare::new(1, 2).unwrap(),
        OwnershipShare::new(1, 3).unwrap(),
    ])
    .unwrap();
    app.fail_register_account(RegisterAccountError::SharesDoNotSumToOne { sum });
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(register(SETUP_EMAIL, joint())).await;

    reply.assert_problem(
        StatusCode::UNPROCESSABLE_ENTITY,
        problem::SHARES_DO_NOT_SUM_TO_ONE,
    );
    assert_eq!(reply.json()["sum"], share(5, 6));
}

/// The errors that concern one party name it in `parties`, as `same-name` does for
/// parties (ADR-0027, ADR-0056).
#[tokio::test]
async fn errors_about_a_party_name_it() {
    let acme_id = counterparty_id(1);
    for (error, problem_type) in [
        (
            RegisterAccountError::NotAnInstitution {
                party: party(&acme_id),
            },
            problem::NOT_AN_INSTITUTION,
        ),
        (
            RegisterAccountError::OwnerNotAMember {
                party: party(&acme_id),
            },
            problem::OWNER_NOT_A_MEMBER,
        ),
        (
            RegisterAccountError::UnknownParty {
                party: party(&acme_id),
            },
            problem::UNKNOWN_PARTY,
        ),
        (
            RegisterAccountError::DuplicateOwner {
                party: party(&acme_id),
            },
            problem::DUPLICATE_OWNER,
        ),
    ] {
        let (app, _, _) = household();
        app.fail_register_account(error);
        let api = TestApi::start_with_app(app).await;

        let reply = api.send(register(SETUP_EMAIL, joint())).await;

        reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem_type);
        assert_eq!(reply.json()["parties"], json!([acme_id]), "{problem_type}");
    }
}

/// S-003: given member Alex and party ACME GmbH, an account with ACME GmbH among its
/// owners, together with Alex, is rejected: a registered account is owned by members
/// only (ADR-0023, ADR-0056). The problem says so and names ACME GmbH.
#[tokio::test]
async fn an_owner_that_is_not_a_member_is_a_problem_that_names_it() {
    let (app, _, _) = household();
    let acme = app.add_existing_counterparty("ACME GmbH", CounterpartyKind::LegalEntity);
    app.fail_register_account(RegisterAccountError::OwnerNotAMember { party: acme });
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(register(
            SETUP_EMAIL,
            json!({
                "name": "Business account",
                "owners": [
                    { "party": ALEX_ID, "share": share(1, 2) },
                    { "party": counterparty_id(1), "share": share(1, 2) },
                ],
                "institution": counterparty_id(0),
            }),
        ))
        .await;

    reply.assert_problem(
        StatusCode::UNPROCESSABLE_ENTITY,
        problem::OWNER_NOT_A_MEMBER,
    );
    assert_eq!(reply.json()["title"], "Only members own an account");
    assert_eq!(reply.json()["parties"], json!([counterparty_id(1)]));
}

/// The other typed errors, each with its problem type (ADR-0036, decision 9).
#[tokio::test]
async fn the_other_errors_of_registering_are_problems() {
    for (error, status, problem_type) in [
        (
            RegisterAccountError::EmptyName,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::EMPTY_NAME,
        ),
        (
            RegisterAccountError::SharesTooPrecise,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::SHARES_TOO_PRECISE,
        ),
        (
            RegisterAccountError::Unavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            problem::DATABASE_UNAVAILABLE,
        ),
    ] {
        let (app, _, _) = household();
        app.fail_register_account(error);
        let api = TestApi::start_with_app(app).await;

        let reply = api.send(register(SETUP_EMAIL, joint())).await;

        reply.assert_problem(status, problem_type);
    }
}

fn party(id: &str) -> PartyId {
    PartyId::from_uuid(uuid::Uuid::parse_str(id).unwrap())
}

// --- Who may ----------------------------------------------------------------------

/// ADR-0024: while no household exists, only first setup is served.
#[tokio::test]
async fn before_first_setup_the_accounts_are_not_served() {
    let api = TestApi::start().await;

    let listed = api.send(list(SETUP_EMAIL)).await;
    let registered = api.send(register(SETUP_EMAIL, joint())).await;

    listed.assert_problem(StatusCode::CONFLICT, problem::FIRST_SETUP_PENDING);
    registered.assert_problem(StatusCode::CONFLICT, problem::FIRST_SETUP_PENDING);
    assert!(api.app.registered_accounts().is_empty());
}

/// S-014: once a household exists, an email that is no login identity may neither
/// list nor register accounts.
#[tokio::test]
async fn an_unknown_email_is_denied() {
    let (app, _, _) = household();
    let api = TestApi::start_with_app(app).await;

    let listed = api.send(list(OTHER_EMAIL)).await;
    let registered = api.send(register(OTHER_EMAIL, joint())).await;

    listed.assert_problem(StatusCode::FORBIDDEN, problem::ACCESS_DENIED);
    registered.assert_problem(StatusCode::FORBIDDEN, problem::ACCESS_DENIED);
    assert!(api.app.registered_accounts().is_empty());
}
