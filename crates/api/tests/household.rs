//! The routes of S-001: first setup, the members, and the session once a household
//! exists (ADR-0036, decision 17: routes, status codes and problem types). The domain
//! rules behind them are covered by `crates/app/tests/s001_set_up_the_household.rs`;
//! here the application layer is a fake.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use axum::body::Body;
use http::{Method, Request, StatusCode, header};
use iasion_api::access::TOKEN_HEADER;
use iasion_api::problem;
use iasion_app::{AddMemberError, FirstSetupError};
use serde_json::{Value, json};
use support::*;

fn command(method: Method, path: &str, email: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(path)
        .header(TOKEN_HEADER, token(email))
        .header(header::ORIGIN, PUBLIC_ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn query(path: &str, email: &str) -> Request<Body> {
    Request::get(path)
        .header(TOKEN_HEADER, token(email))
        .body(Body::empty())
        .unwrap()
}

fn setup_body() -> Value {
    json!({ "member_name": "Alex", "time_zone": "Asia/Tokyo", "currency": "JPY" })
}

// --- First setup: POST /api/household --------------------------------------------

/// S-001: the setup email runs first setup and gets the new member back.
#[tokio::test]
async fn first_setup_creates_the_household() {
    let api = TestApi::start().await;

    let reply = api
        .send(command(
            Method::POST,
            "/api/household",
            SETUP_EMAIL,
            setup_body(),
        ))
        .await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(reply.json()["member"]["name"], "Alex");
    assert!(reply.json()["member"]["id"].is_string());
    let setups = api.app.first_setups();
    assert_eq!(setups.len(), 1);
    assert_eq!(setups[0].0, SETUP_EMAIL);
    assert_eq!(setups[0].1.member_name, "Alex");
    assert_eq!(setups[0].1.time_zone, "Asia/Tokyo");
    assert_eq!(setups[0].1.currency, "JPY");
}

/// S-001: before first setup, any other email is denied, and first setup never runs.
#[tokio::test]
async fn first_setup_from_another_email_is_denied() {
    let api = TestApi::start().await;

    let reply = api
        .send(command(
            Method::POST,
            "/api/household",
            OTHER_EMAIL,
            setup_body(),
        ))
        .await;

    reply.assert_problem(StatusCode::FORBIDDEN, problem::ACCESS_DENIED);
    assert!(api.app.first_setups().is_empty());
}

/// S-001, ADR-0024: once a household exists, first setup is rejected.
#[tokio::test]
async fn first_setup_once_a_household_exists_is_a_conflict() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;

    let reply = api
        .send(command(
            Method::POST,
            "/api/household",
            SETUP_EMAIL,
            setup_body(),
        ))
        .await;

    reply.assert_problem(StatusCode::CONFLICT, problem::HOUSEHOLD_EXISTS);
}

/// The typed errors of first setup, each with its problem type (ADR-0036, decision 9).
#[tokio::test]
async fn the_errors_of_first_setup_are_problems() {
    for (error, status, problem_type) in [
        (
            FirstSetupError::EmptyName,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::EMPTY_NAME,
        ),
        (
            FirstSetupError::UnknownTimeZone,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::UNKNOWN_TIME_ZONE,
        ),
        (
            FirstSetupError::UnknownCurrency,
            StatusCode::UNPROCESSABLE_ENTITY,
            problem::UNKNOWN_CURRENCY,
        ),
        (
            FirstSetupError::HouseholdExists,
            StatusCode::CONFLICT,
            problem::HOUSEHOLD_EXISTS,
        ),
        (
            FirstSetupError::NotTheSetupEmail,
            StatusCode::FORBIDDEN,
            problem::ACCESS_DENIED,
        ),
        (
            FirstSetupError::Unavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            problem::DATABASE_UNAVAILABLE,
        ),
    ] {
        let app = FakeApp::new();
        app.fail_first_setup(error.clone());
        let api = TestApi::start_with_app(app).await;

        let reply = api
            .send(command(
                Method::POST,
                "/api/household",
                SETUP_EMAIL,
                setup_body(),
            ))
            .await;

        reply.assert_problem(status, problem_type);
    }
}

/// A body that is not a first setup is rejected before the app sees it.
#[tokio::test]
async fn a_malformed_first_setup_is_rejected() {
    let api = TestApi::start().await;

    for body in [
        json!({}),
        json!({ "member_name": "Alex" }),
        json!({ "member_name": "Alex", "time_zone": "Asia/Tokyo" }),
        json!({ "member_name": 1, "time_zone": "Asia/Tokyo", "currency": "JPY" }),
    ] {
        let reply = api
            .send(command(
                Method::POST,
                "/api/household",
                SETUP_EMAIL,
                body.clone(),
            ))
            .await;
        assert!(reply.status.is_client_error(), "{body}: {}", reply.status);
    }
    assert!(api.app.first_setups().is_empty());
}

// --- The session ------------------------------------------------------------------

/// S-001: before first setup, the session says so and names no member.
#[tokio::test]
async fn the_session_before_first_setup_has_no_member() {
    let api = TestApi::start().await;

    let reply = api.session(&token(SETUP_EMAIL)).await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    let body = reply.json();
    assert_eq!(body["first_setup_pending"], true);
    assert_eq!(body["member"], Value::Null);
    assert_eq!(body["household"], Value::Null);
}

/// S-001, S-014: once a household exists, the session is the member's, with the
/// household's time zone and today in it (ADR-0030).
#[tokio::test]
async fn the_session_after_first_setup_is_the_members() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;

    let reply = api.session(&token(SETUP_EMAIL)).await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    let body = reply.json();
    assert_eq!(body["first_setup_pending"], false);
    assert_eq!(body["member"]["name"], "Alex");
    assert_eq!(body["member"]["id"], ALEX_ID);
    assert_eq!(body["household"]["time_zone"], "Asia/Tokyo");
    assert_eq!(body["household"]["today"], "2026-11-29");
}

/// S-014: once a household exists, an email that is no login identity is denied.
#[tokio::test]
async fn after_first_setup_an_unknown_email_is_denied() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;

    let reply = api.session(&token(OTHER_EMAIL)).await;

    reply.assert_problem(StatusCode::FORBIDDEN, problem::ACCESS_DENIED);
}

// --- The members: GET and POST /api/members ---------------------------------------

/// S-001: the members, each a natural person.
#[tokio::test]
async fn lists_the_members() {
    let app = FakeApp::with_household();
    app.add_existing_member("Sam");
    let api = TestApi::start_with_app(app).await;

    let reply = api.send(query("/api/members", SETUP_EMAIL)).await;

    assert_eq!(reply.status, StatusCode::OK, "body: {}", reply.body);
    let members = reply.json();
    let names: Vec<_> = members
        .as_array()
        .unwrap()
        .iter()
        .map(|member| member["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(names, ["Alex", "Sam"]);
    for member in members.as_array().unwrap() {
        assert_eq!(member["party_kind"], "natural_person");
    }
}

/// S-001: a member adds a member. ADR-0036, decision 8: the acting member is the
/// signed-in one, never something in the body.
#[tokio::test]
async fn adds_a_member_as_the_signed_in_member() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;

    let reply = api
        .send(command(
            Method::POST,
            "/api/members",
            SETUP_EMAIL,
            json!({ "name": "Sam", "recorded_by": "someone-else" }),
        ))
        .await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert_eq!(reply.json()["name"], "Sam");
    assert_eq!(reply.json()["party_kind"], "natural_person");
    let added = api.app.added_members();
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].0.to_string(), ALEX_ID);
    assert_eq!(added[0].1.name, "Sam");
    assert!(!added[0].1.despite_same_name);
}

/// ADR-0048: a name that exists is a warning the member can override.
#[tokio::test]
async fn a_same_name_is_a_conflict_that_names_the_parties() {
    let app = FakeApp::with_household();
    app.fail_add_member(AddMemberError::SameName {
        parties: vec![alex().party()],
    });
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(command(
            Method::POST,
            "/api/members",
            SETUP_EMAIL,
            json!({ "name": " alex" }),
        ))
        .await;

    reply.assert_problem(StatusCode::CONFLICT, problem::SAME_NAME);
    assert_eq!(reply.json()["parties"], json!([ALEX_ID]));
}

/// ADR-0048: proceeding despite the warning is part of the command.
#[tokio::test]
async fn adds_a_member_despite_a_same_name() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;

    let reply = api
        .send(command(
            Method::POST,
            "/api/members",
            SETUP_EMAIL,
            json!({ "name": " alex", "despite_same_name": true }),
        ))
        .await;

    assert_eq!(reply.status, StatusCode::CREATED, "body: {}", reply.body);
    assert!(api.app.added_members()[0].1.despite_same_name);
}

#[tokio::test]
async fn an_empty_member_name_is_a_problem() {
    let app = FakeApp::with_household();
    app.fail_add_member(AddMemberError::EmptyName);
    let api = TestApi::start_with_app(app).await;

    let reply = api
        .send(command(
            Method::POST,
            "/api/members",
            SETUP_EMAIL,
            json!({ "name": "  " }),
        ))
        .await;

    reply.assert_problem(StatusCode::UNPROCESSABLE_ENTITY, problem::EMPTY_NAME);
}

/// ADR-0024: while no household exists, only first setup is served.
#[tokio::test]
async fn before_first_setup_the_members_are_not_served() {
    let api = TestApi::start().await;

    let list = api.send(query("/api/members", SETUP_EMAIL)).await;
    let add = api
        .send(command(
            Method::POST,
            "/api/members",
            SETUP_EMAIL,
            json!({ "name": "Sam" }),
        ))
        .await;

    list.assert_problem(StatusCode::CONFLICT, problem::FIRST_SETUP_PENDING);
    add.assert_problem(StatusCode::CONFLICT, problem::FIRST_SETUP_PENDING);
    assert!(api.app.added_members().is_empty());
}

/// S-014: once a household exists, an unknown email may not add a member.
#[tokio::test]
async fn an_unknown_email_may_not_add_a_member() {
    let api = TestApi::start_with_app(FakeApp::with_household()).await;

    let reply = api
        .send(command(
            Method::POST,
            "/api/members",
            OTHER_EMAIL,
            json!({ "name": "Sam" }),
        ))
        .await;

    reply.assert_problem(StatusCode::FORBIDDEN, problem::ACCESS_DENIED);
    assert!(api.app.added_members().is_empty());
}
