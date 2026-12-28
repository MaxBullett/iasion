//! Fills an empty dev database with the reference household (`docs/development.md`, Seed
//! data). `cargo xtask seed` runs it, `./dev seed` from the host.

mod household;

use std::env;
use std::process::ExitCode;
use std::sync::Arc;

use iasion_app::{PgApp, Settings, SystemClock};
use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(summary) => {
            println!("seed: {summary}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("seed: {message}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<String, String> {
    let setup_email = setting("IASION_SETUP_EMAIL")?;
    // The application role, so that seeding needs no more rights than the app has.
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(&setting("IASION_DATABASE_URL")?)
        .await
        .map_err(|error| format!("cannot connect to the database: {error}"))?;
    let settings = Settings {
        setup_email: setup_email.clone(),
    };
    let app = PgApp::new(pool, settings, Arc::new(SystemClock));
    household::seed(&app, &setup_email).await
}

fn setting(name: &str) -> Result<String, String> {
    env::var(name).map_err(|_| format!("{name} is not set (see .env.example)"))
}
