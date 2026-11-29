//! Fresh databases on the development or CI PostgreSQL server, for the query cache
//! (ADR-0033, decision 14) and the end-to-end template (ADR-0047). They get the owner
//! and the grants that `deploy/postgres/init-roles.sh` gives the instance's database,
//! and are migrated by `iasion migrate` as the owner role, as an instance is.
//!
//! The roles are the server's, created by the init script. The connection URLs come
//! from the environment (`.env.example`): `DATABASE_URL` (superuser),
//! `IASION_MIGRATE_DATABASE_URL` (owner) and `IASION_DATABASE_URL` (application role).
//! Only the database name in them is replaced.

use std::env;
use std::io::Write;
use std::process::{Command, Stdio};

/// `url` with its database name replaced by `name`.
pub fn with_database(url: &str, name: &str) -> Result<String, String> {
    let (base, query) = match url.split_once('?') {
        Some((base, query)) => (base, Some(query)),
        None => (url, None),
    };
    let authority_end = base
        .find("://")
        .map(|scheme| scheme + 3)
        .ok_or_else(|| "a database URL has no scheme".to_string())?;
    let path_start = base[authority_end..]
        .find('/')
        .map(|slash| authority_end + slash)
        .unwrap_or(base.len());
    let mut replaced = format!("{}/{name}", &base[..path_start]);
    if let Some(query) = query {
        replaced.push('?');
        replaced.push_str(query);
    }
    Ok(replaced)
}

pub fn url(variable: &str) -> Result<String, String> {
    env::var(variable)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| format!("{variable} is not set (see .env.example)"))
}

/// Runs `sql` as the superuser on the maintenance database. No value in it comes from
/// outside: names are checked by [`check_name`].
pub fn admin(sql: &str) -> Result<(), String> {
    let admin = with_database(&url("DATABASE_URL")?, "postgres")?;
    psql(&admin, sql)
}

/// Runs `sql`, which may hold psql's meta-commands such as `\gexec`, on `url`.
fn psql(url: &str, sql: &str) -> Result<(), String> {
    let mut child = Command::new("psql")
        .args([
            "--quiet",
            "--no-psqlrc",
            "-v",
            "ON_ERROR_STOP=1",
            "--dbname",
            url,
        ])
        .args(["--file", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("psql: {error}"))?;
    child
        .stdin
        .take()
        .ok_or("psql: no stdin")?
        .write_all(sql.as_bytes())
        .map_err(|error| format!("psql: {error}"))?;
    let output = child
        .wait_with_output()
        .map_err(|error| format!("psql: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        // psql's message names the statement, never the URL's password.
        Err(format!(
            "psql failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Database names made here are lowercase ASCII letters, digits and underscores, so
/// they need no quoting.
pub fn check_name(name: &str) -> Result<(), String> {
    let valid = !name.is_empty()
        && name.len() <= 63
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if valid {
        Ok(())
    } else {
        Err(format!("not a database name made here: {name:?}"))
    }
}

/// Drops every database whose name starts with `prefix`.
pub fn drop_all(prefix: &str) -> Result<(), String> {
    check_name(prefix)?;
    admin(&format!(
        "SELECT format('DROP DATABASE %I WITH (FORCE)', datname) FROM pg_database \
         WHERE datname LIKE '{prefix}%' \\gexec\n"
    ))
}

/// Drops `name` if it exists, creates it as init-roles.sh creates the instance's
/// database, and migrates it.
pub fn fresh(name: &str) -> Result<(), String> {
    check_name(name)?;
    admin(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"))?;
    admin(&format!("CREATE DATABASE {name} OWNER iasion_owner"))?;
    admin(&format!(
        "REVOKE ALL ON DATABASE {name} FROM PUBLIC; GRANT CONNECT ON DATABASE {name} TO iasion_app"
    ))?;
    psql(
        &with_database(&url("DATABASE_URL")?, name)?,
        "ALTER DEFAULT PRIVILEGES FOR ROLE iasion_owner IN SCHEMA public GRANT SELECT ON TABLES TO iasion_app",
    )?;
    let owner = with_database(&url("IASION_MIGRATE_DATABASE_URL")?, name)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("migrating {name}: {error}"))?;
    runtime.block_on(async {
        let pool = sqlx::PgPool::connect(&owner)
            .await
            .map_err(|error| format!("migrating {name}: cannot connect as the owner: {error}"))?;
        iasion_migrations::release()
            .run(&pool)
            .await
            .map_err(|error| format!("migrating {name}: {error}"))?;
        pool.close().await;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_only_the_database_name() {
        // Built from parts, so that no connection string with a password is in the source
        // for the secret scanner to flag.
        let authority = ["user", "pw"].join(":") + "@db:5432";
        assert_eq!(
            with_database(&format!("postgres://{authority}/iasion"), "iasion_e2e_x").unwrap(),
            format!("postgres://{authority}/iasion_e2e_x")
        );
        assert_eq!(
            with_database("postgres://user@localhost/iasion?sslmode=disable", "other").unwrap(),
            "postgres://user@localhost/other?sslmode=disable"
        );
        assert_eq!(
            with_database("postgres://user@localhost:5432", "other").unwrap(),
            "postgres://user@localhost:5432/other"
        );
    }

    #[test]
    fn accepts_only_plain_names() {
        assert!(check_name("iasion_e2e_template").is_ok());
        for name in ["", "Iasion", "a-b", "a;b", "a b", &"x".repeat(64)] {
            assert!(check_name(name).is_err(), "{name:?}");
        }
    }
}
