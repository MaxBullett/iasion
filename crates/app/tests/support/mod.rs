//! Test support for the acceptance tests: the application layer on the test's fresh
//! database, as the application role, with a clock the test sets.
//!
//! `#[sqlx::test]` connects as the superuser of `DATABASE_URL`. The app's connections
//! switch to the application role, so that a missing grant fails here first, as it
//! would on an instance (ADR-0033, decision 7; ADR-0038, decision 11).

#![allow(dead_code)]

use std::sync::Arc;

use iasion_app::{Clock, PgApp, Settings};
use jiff::Timestamp;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

/// The email named for first setup (`.env.example`).
pub const SETUP_EMAIL: &str = "first.member@example.com";
/// A member of the reference household (`fixtures/README.md`) who is not the setup
/// email.
pub const OTHER_EMAIL: &str = "alex@example.com";

/// A clock that always says the same instant.
pub struct FixedClock(pub Timestamp);

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

pub fn instant(rfc3339: &str) -> Timestamp {
    rfc3339.parse().unwrap()
}

/// Noon UTC, the same day nearly everywhere.
pub fn noon() -> Timestamp {
    instant("2026-11-28T12:00:00Z")
}

/// The app with the setup email of `.env.example`, at noon.
pub async fn test_app(pool: PgPoolOptions, connect: PgConnectOptions) -> PgApp {
    test_app_with(pool, connect, SETUP_EMAIL, noon()).await
}

/// The app with `setup_email`, its clock at `now`.
pub async fn test_app_with(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
    setup_email: &str,
    now: Timestamp,
) -> PgApp {
    let pool = pool
        .after_connect(|connection, _| {
            Box::pin(async move {
                sqlx::query("SET ROLE iasion_app")
                    .execute(&mut *connection)
                    .await?;
                Ok(())
            })
        })
        .connect_with(connect)
        .await
        .unwrap();
    PgApp::new(
        pool,
        Settings {
            setup_email: setup_email.into(),
        },
        Arc::new(FixedClock(now)),
    )
}
