//! `cargo xtask e2e`: the end-to-end tests, each on an instance of its own (ADR-0047).
//! This builds the app and the frontend and migrates the template; the Playwright
//! fixture in `web/e2e/instance.ts` copies the template and starts a server per test.
//! It runs the Chromium projects unless told `--all` or `--project` (ADR-0070).

use crate::database;

/// The migrated database every test's database is copied from.
pub const TEMPLATE: &str = "iasion_e2e_template";
/// Every e2e database's name starts with this; a run drops them all first.
pub const PREFIX: &str = "iasion_e2e";
/// The projects a run uses unless told otherwise: Chromium at both widths (ADR-0070).
const DEFAULT_PROJECTS: [&str; 2] = ["chromium", "chromium-phone"];

/// Playwright's arguments for `args`: without `--all` or a `--project`, the default
/// projects; `--all` is this command's, and means Playwright's own default, every
/// project.
fn playwright_args(args: &[String]) -> Vec<String> {
    let all = args.iter().any(|arg| arg == "--all");
    let chosen = args
        .iter()
        .any(|arg| arg == "--project" || arg.starts_with("--project="));
    let mut playwright: Vec<String> = args.iter().filter(|arg| *arg != "--all").cloned().collect();
    if !all && !chosen {
        for project in DEFAULT_PROJECTS {
            playwright.push(format!("--project={project}"));
        }
    }
    playwright
}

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
    let chosen = playwright_args(args);
    let mut playwright = vec!["--dir", "web", "exec", "playwright", "test"];
    playwright.extend(chosen.iter().map(String::as_str));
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

#[cfg(test)]
mod tests {
    use super::playwright_args;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_string()).collect()
    }

    #[test]
    fn runs_the_chromium_projects_by_default() {
        assert_eq!(
            playwright_args(&args(&["flows.spec.ts"])),
            args(&[
                "flows.spec.ts",
                "--project=chromium",
                "--project=chromium-phone"
            ])
        );
    }

    #[test]
    fn runs_every_project_with_all() {
        assert_eq!(
            playwright_args(&args(&["--all", "flows.spec.ts"])),
            args(&["flows.spec.ts"])
        );
    }

    #[test]
    fn keeps_the_projects_chosen() {
        assert_eq!(
            playwright_args(&args(&["--project", "firefox"])),
            args(&["--project", "firefox"])
        );
        assert_eq!(
            playwright_args(&args(&["--project=firefox-phone"])),
            args(&["--project=firefox-phone"])
        );
    }
}
