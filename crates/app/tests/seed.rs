//! The seed data of `cargo xtask seed` (`docs/development.md`, Seed data) obeys every rule
//! on whatever day it is loaded.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../examples/seed/household.rs"]
mod household;
mod support;

use iasion_app::{PgApp, RecordedTransactions, Session};
use rust_decimal::Decimal;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use support::*;

async fn seeded(pool: PgPoolOptions, connect: PgConnectOptions, now: &str) -> PgApp {
    let app = test_app_with(pool, connect, SETUP_EMAIL, instant(now)).await;
    household::seed(&app, SETUP_EMAIL).await.unwrap();
    app
}

/// Every account but the mortgage and the one that is not tracked holds money today, and
/// the member who signs in has recorded enough for "Show more".
async fn assert_plausible(app: &PgApp) {
    let today = app.today().await.unwrap().unwrap();
    let accounts = app.accounts().await.unwrap();
    assert_eq!(accounts.len(), 6);
    for account in accounts {
        let position = app.derived_position(account.id, today).await.unwrap();
        match account.name.as_str() {
            "Sam's cash wallet" => assert_eq!(position, None),
            "Mortgage" => assert!(position.unwrap().amount() < Decimal::ZERO),
            name => assert!(position.unwrap().amount() > Decimal::ZERO, "{name}"),
        }
    }
    let Session::Member(signed_in) = app.session(SETUP_EMAIL.into()).await.unwrap() else {
        panic!("the setup email is not a member's");
    };
    let page = app
        .transactions_recorded_by(RecordedTransactions {
            recorded_by: signed_in.member.id,
            after: None,
            limit: 13,
        })
        .await
        .unwrap();
    assert!(page.next.is_some());
}

#[sqlx::test(migrations = "../migrations/migrations")]
async fn seeds_in_the_middle_of_a_month(pool: PgPoolOptions, connect: PgConnectOptions) {
    assert_plausible(&seeded(pool, connect, "2026-11-17T12:00:00Z").await).await;
}

#[sqlx::test(migrations = "../migrations/migrations")]
async fn seeds_on_the_first_day_of_a_year(pool: PgPoolOptions, connect: PgConnectOptions) {
    assert_plausible(&seeded(pool, connect, "2027-01-01T00:00:00Z").await).await;
}

#[sqlx::test(migrations = "../migrations/migrations")]
async fn seeds_on_a_leap_day(pool: PgPoolOptions, connect: PgConnectOptions) {
    assert_plausible(&seeded(pool, connect, "2028-02-29T23:59:59Z").await).await;
}

/// It never touches a database that is in use.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn refuses_a_database_with_a_household(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = seeded(pool, connect, "2026-11-17T12:00:00Z").await;
    let refused = household::seed(&app, SETUP_EMAIL).await.unwrap_err();
    assert!(refused.contains("holds a household already"), "{refused}");
}
