//! `cargo xtask e2e`: the end-to-end tests, each on an instance of its own (ADR-0047).
//! This builds the app and the frontend and migrates the template; the Playwright
//! fixture in `web/e2e/instance.ts` copies the template and starts a server per test.

use crate::database;

/// The migrated database every test's database is copied from.
pub const TEMPLATE: &str = "iasion_e2e_template";
/// Every e2e database's name starts with this; a run drops them all first.
pub const PREFIX: &str = "iasion_e2e";

pub fn run(args: &[String]) -> Result<(), String> {
    crate::run("pnpm", &["--dir", "web", "install", "--frozen-lockfile"])?;
    crate::run(
        "pnpm",
        &[
            "--dir",
            "web",
            "exec",
            "playwright",
            "install",
            "chromium",
            "firefox",
        ],
    )?;
    crate::run("pnpm", &["--dir", "web", "run", "build"])?;
    crate::cargo(&["build", "--quiet", "--package", "iasion-server"])?;
    database::drop_all(PREFIX)?;
    database::fresh(TEMPLATE)?;

    let server = std::fs::canonicalize("target/debug/iasion")
        .map_err(|error| format!("target/debug/iasion: {error}"))?;
    let mut playwright = vec!["--dir", "web", "exec", "playwright", "test"];
    playwright.extend(args.iter().map(String::as_str));
    let status = std::process::Command::new("pnpm")
        .args(&playwright)
        .env("IASION_E2E_TEMPLATE", TEMPLATE)
        .env("IASION_E2E_SERVER", server)
        .status()
        .map_err(|error| format!("pnpm exec playwright test: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("the end-to-end tests failed".into())
    }
}
