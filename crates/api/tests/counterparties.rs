//! The routes of S-002: `GET` and `POST /api/counterparties` (ADR-0036, decision 17:
//! routes, status codes and problem types). The domain rules behind them are covered by
//! `crates/app/tests/s002_register_a_counterparty.rs`; here the application layer is a
//! fake.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use axum::body::Body;
use http::{Method, Request, StatusCode, header};
use iasion_api::access::TOKEN_HEADER;
use iasion_api::problem;
use iasion_app::{CounterpartyKind, RegisterCounterpartyError};
use serde_json::{Value, json};
use support::*;

fn register(email: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method(Method::POST)
        .uri("/api/counterparties")
        .header(TOKEN_HEADER, token(email))
        .header(header::ORIGIN, PUBLIC_ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn list(email: &str) -> Request<Body> {
    Request::get("/api/counterparties")
        .header(TOKEN_HEADER, token(email))
        .body(Body::empty())
        .unwrap()
}

fn acme() -> Value {
    json!({ "name": "ACME GmbH", "party_kind": "legal_entity" })
}

// --- GET /api/counterparties ------------------------------------------------------

/// S-002: the registered counterparties, in the order the app gives them, each with
/// its kind.
#[tokio::test]
async fn lists_the_counterparties() {
    let app = FakeApp::with_household();
    app.add_existing_counterparty("ACME GmbH", CounterpartyKind::LegalEntity);
    app.add_existing_counterparty("Grocery merchants", CounterpartyKind::Aggregate);
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(list(SETUP_EMAIL)).await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    assert_eq!(
        reply.json(),
        json!([
            { "id": counterparty_id(0), "name": "ACME GmbH", "party_kind": "legal_entity" },
            { "id": counterparty_id(1), "name": "Grocery merchants", "party_kind": "aggregate" },
        ])
    );
}

/// No counterparty registered yet is an empty list, not a problem.
#[tokio::test]
async fn no_counterparties_is_an_empty_list() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;

    let reply = api.send(list(SETUP_EMAIL)).await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    assert_eq!(reply.json(), json!([]));
}

// --- POST /api/counterparties -----------------------------------------------------

/// S-002: a member registers a counterparty and gets it back. ADR-0036, decision 8:
/// the acting member is the signed-in one, never something in the body.
#[tokio::test]
async fn registers_a_counterparty_as_the_signed_in_member() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;

    let reply = api
        .send(register(
            SETUP_EMAIL,
            json!({ "name": "ACME GmbH", "party_kind": "legal_entity", "recorded_by": "someone-else" }),
        ))
        .await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(
        reply.json(),
        json!({ "id": counterparty_id(0), "name": "ACME GmbH", "party_kind": "legal_entity" })
    );
    let registered = api.app.registered();
    assert_eq!(registered.len(), 1);
    assert_eq!(registered[0].0.to_string(), ALEX_ID);
    assert_eq!(registered[0].1.name, "ACME GmbH");
    assert_eq!(registered[0].1.kind, CounterpartyKind::LegalEntity);
    assert!(!registered[0].1.despite_same_name);
}

/// Each kind but system is passed on as it is named in the API.
#[tokio::test]
async fn passes_on_each_counterparty_kind() {
    for (name, kind) in [
        ("natural_person", CounterpartyKind::NaturalPerson),
        ("legal_entity", CounterpartyKind::LegalEntity),
        ("institution", CounterpartyKind::Institution),
        ("public_body", CounterpartyKind::PublicBody),
        ("aggregate", CounterpartyKind::Aggregate),
    ] {
        let api = TestApi::start_with_app(FakeApp::with_household()).await;

        let reply = api
            .send(register(
                SETUP_EMAIL,
                json!({ "name": "Example", "party_kind": name }),
            ))
            .await;

        assert_eq!(reply.status, StatusCode::CREATED, "{name}: {}", reply.body);
        assert_eq!(reply.json()["party_kind"], name);
        assert_eq!(api.app.registered()[0].1.kind, kind, "{name}");
    }
}

/// A system party is Iasion's own and cannot be registered (glossary, ADR-0048): the
/// kind is not one the route takes, so the app never sees the request.
#[tokio::test]
async fn a_system_party_cannot_be_registered() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;

    let reply = api
        .send(register(
            SETUP_EMAIL,
            json!({ "name": "Opening balances", "party_kind": "system" }),
        ))
        .await;

    reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
    assert!(api.app.registered().is_empty());
}

/// A body that is not a counterparty is rejected before the app sees it: the kind is
/// required.
#[tokio::test]
async fn a_malformed_counterparty_is_rejected() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;

    for body in [
        json!({}),
        json!({ "name": "ACME GmbH" }),
        json!({ "party_kind": "legal_entity" }),
        json!({ "name": "ACME GmbH", "party_kind": "company" }),
        json!({ "name": "ACME GmbH", "party_kind": null }),
        json!({ "name": 1, "party_kind": "legal_entity" }),
    ] {
        let reply = api.send(register(SETUP_EMAIL, body.clone())).await;
        reply.assert_problem(StatusCode::BAD_REQUEST, problem::INVALID_BODY);
    }
    assert!(api.app.registered().is_empty());
}

/// ADR-0029, ADR-0048: a name that exists is a warning the member can override; the
/// problem names the parties that have it.
#[tokio::test]
async fn a_same_name_is_a_conflict_that_names_the_parties() {
    let app = FakeApp::with_household();
    let acme = app.add_existing_counterparty("ACME GmbH", CounterpartyKind::LegalEntity);
    app.fail_register_counterparty(RegisterCounterpartyError::SameName {
        parties: vec![acme, alex().party()],
    });
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(register(
            SETUP_EMAIL,
            json!({ "name": " acme gmbh", "party_kind": "legal_entity" }),
        ))
        .await;

    reply.assert_problem(StatusCode::CONFLICT, problem::SAME_NAME);
    assert_eq!(
        reply.json()["parties"],
        json!([counterparty_id(0), ALEX_ID])
    );
}

/// Proceeding despite the warning is part of the command.
#[tokio::test]
async fn registers_despite_a_same_name() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;

    let reply = api
        .send(register(
            SETUP_EMAIL,
            json!({ "name": "ACME GmbH", "party_kind": "legal_entity", "despite_same_name": true }),
        ))
        .await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert!(api.app.registered()[0].1.despite_same_name);
}

/// The other typed errors, each with its problem type (ADR-0036, decision 9).
#[tokio::test]
async fn the_errors_of_registering_are_problems() {
    for (error, status, problem_type) in [
        (
            RegisterCounterpartyError::EmptyName,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::EMPTY_NAME,
        ),
        (
            RegisterCounterpartyError::Unavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            problem::DATABASE_UNAVAILABLE,
        ),
    ] {
        let app = FakeApp::with_household();
        app.fail_register_counterparty(error);
        let api = TestApi::start_with_app(app).await;

        let reply = api.send(register(SETUP_EMAIL, acme())).await;

        reply.assert_problem(status, problem_type);
    }
}

// --- Who may ----------------------------------------------------------------------

/// ADR-0024: while no household exists, only first setup is served.
#[tokio::test]
async fn before_first_setup_the_counterparties_are_not_served() {
    let api = TestApi::start().await;

    let listed = api.send(list(SETUP_EMAIL)).await;
    let registered = api.send(register(SETUP_EMAIL, acme())).await;

    listed.assert_problem(StatusCode::CONFLICT, problem::FIRST_SETUP_PENDING);
    registered.assert_problem(StatusCode::CONFLICT, problem::FIRST_SETUP_PENDING);
    assert!(api.app.registered().is_empty());
}

/// S-014: once a household exists, an email that is no login identity may neither
/// list nor register counterparties.
#[tokio::test]
async fn an_unknown_email_is_denied() {
    let app = FakeApp::with_household();
    app.add_existing_counterparty("ACME GmbH", CounterpartyKind::LegalEntity);
    let api = TestApi::start_with_app(app).await;

    let listed = api.send(list(OTHER_EMAIL)).await;
    let registered = api.send(register(OTHER_EMAIL, acme())).await;

    listed.assert_problem(StatusCode::FORBIDDEN, problem::ACCESS_DENIED);
    registered.assert_problem(StatusCode::FORBIDDEN, problem::ACCESS_DENIED);
    assert!(api.app.registered().is_empty());
}
