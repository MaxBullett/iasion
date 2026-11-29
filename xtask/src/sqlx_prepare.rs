//! The query cache in `.sqlx/` (ADR-0033, decision 14). sqlx's macros write it
//! themselves when `SQLX_OFFLINE_DIR` is set and they check a query against a database,
//! so this does what `cargo sqlx prepare` does without needing sqlx-cli: it migrates a
//! fresh database, rebuilds the crates with queries against it, and compares or
//! replaces the cache.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::database;

/// The crates whose `pg` modules hold queries.
const CRATES_WITH_QUERIES: &[&str] = &["iasion-household", "iasion-access", "iasion-ledger"];

const CACHE: &str = ".sqlx";
const SCRATCH: &str = "target/sqlx-prepare";
const DATABASE: &str = "iasion_sqlx";
/// A target directory of its own, so that cleaning the crates with queries does not
/// make the workspace's own build start over.
const TARGET: &str = "target/sqlx-prepare-build";

/// Writes `.sqlx/`, or with `check` fails if the committed one differs.
pub fn prepare(check: bool) -> Result<(), String> {
    database::fresh(DATABASE)?;
    let scratch = Path::new(SCRATCH);
    let _ = fs::remove_dir_all(scratch);
    fs::create_dir_all(scratch).map_err(|error| format!("{SCRATCH}: {error}"))?;
    let absolute = fs::canonicalize(scratch).map_err(|error| format!("{SCRATCH}: {error}"))?;

    let mut clean = vec!["clean", "--quiet"];
    for name in CRATES_WITH_QUERIES {
        clean.extend(["--package", name]);
    }
    let clean = Command::new(crate::cargo_binary())
        .args(&clean)
        .env("CARGO_TARGET_DIR", TARGET)
        .status()
        .map_err(|error| format!("cargo clean: {error}"))?;
    if !clean.success() {
        return Err("cargo clean failed".into());
    }
    let status = Command::new(crate::cargo_binary())
        .args([
            "check",
            "--quiet",
            "--workspace",
            "--all-targets",
            "--all-features",
        ])
        .env("CARGO_TARGET_DIR", TARGET)
        .env("SQLX_OFFLINE", "false")
        .env("SQLX_OFFLINE_DIR", &absolute)
        .env(
            "DATABASE_URL",
            database::with_database(&database::url("DATABASE_URL")?, DATABASE)?,
        )
        .status()
        .map_err(|error| format!("cargo check: {error}"))?;
    if !status.success() {
        return Err("the queries do not check against the migrated database".into());
    }

    let fresh = files(scratch)?;
    if check {
        let committed = files(Path::new(CACHE)).unwrap_or_default();
        if committed != fresh {
            return Err(format!(
                "{CACHE}/ is out of date with the queries; run `cargo xtask sqlx-prepare` \
                 (ADR-0033, decision 14)"
            ));
        }
        println!(
            "sqlx: {CACHE}/ matches the queries ({} of them)",
            fresh.len()
        );
        return Ok(());
    }
    let _ = fs::remove_dir_all(CACHE);
    fs::create_dir_all(CACHE).map_err(|error| format!("{CACHE}: {error}"))?;
    for (name, content) in &fresh {
        fs::write(Path::new(CACHE).join(name), content)
            .map_err(|error| format!("{CACHE}/{name}: {error}"))?;
    }
    println!("sqlx: wrote {} queries to {CACHE}/", fresh.len());
    Ok(())
}

fn files(dir: &Path) -> Result<BTreeMap<String, String>, String> {
    let mut files = BTreeMap::new();
    let entries = fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("query-") && name.ends_with(".json") {
            let content = fs::read_to_string(entry.path()).map_err(|error| error.to_string())?;
            files.insert(name, content);
        }
    }
    Ok(files)
}
