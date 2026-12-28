//! The migrations that give the household a currency (S-017). They run on a database that a
//! release before them filled, when every amount was in EUR.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used)]

use sqlx::PgPool;

/// The last migration before the household had a currency.
const BEFORE: i64 = 20261227000001;

const HOUSEHOLD: &str = "00000000-0000-0000-0000-0000000000a1";
const ALEX: &str = "00000000-0000-0000-0000-0000000000a2";
const JOINT: &str = "00000000-0000-0000-0000-0000000000b1";
const OPENING: &str = "00000000-0000-0000-0000-0000000000b2";
const TRANSACTION: &str = "00000000-0000-0000-0000-0000000000c1";
const CHECKPOINT: &str = "00000000-0000-0000-0000-0000000000c2";
const FLOW: &str = "00000000-0000-0000-0000-0000000000c3";

async fn run(pool: &PgPool, sql: &str) -> sqlx::Result<()> {
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_string()))
        .execute(pool)
        .await
        .map(|_| ())
}

/// The version `version` of the household as a release before wrote it.
fn household_version(version: i32) -> String {
    format!(
        "INSERT INTO household.household_versions (household_id, version, recorded_by, time_zone)
         VALUES ('{HOUSEHOLD}', {version}, '{ALEX}', 'Asia/Tokyo')"
    )
}

/// The database as the release before left it: a household and two accounts.
async fn before(pool: &PgPool) {
    let migrations = iasion_migrations::MIGRATOR
        .iter()
        .filter(|migration| migration.version <= BEFORE)
        .cloned()
        .collect::<Vec<_>>();
    sqlx::migrate::Migrator::with_migrations(migrations)
        .run(pool)
        .await
        .unwrap();
    run(
        pool,
        &format!(
            "INSERT INTO household.households (id) VALUES ('{HOUSEHOLD}');
             INSERT INTO household.parties (id, household_id, member)
             VALUES ('{ALEX}', '{HOUSEHOLD}', true);
             {};
             INSERT INTO ledger.accounts (id, implicit_for)
             VALUES ('{JOINT}', NULL), ('{OPENING}', '{ALEX}');",
            household_version(1)
        ),
    )
    .await
    .unwrap();
}

async fn migrate(pool: &PgPool) {
    iasion_migrations::release().run(pool).await.unwrap();
}

async fn currencies(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT currency FROM household.household_versions ORDER BY version")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// Given a household set up before this story, then its currency is EUR.
#[sqlx::test(migrations = false)]
async fn a_household_from_before_counts_in_eur(pool: PgPool) {
    before(&pool).await;

    migrate(&pool).await;

    assert_eq!(currencies(&pool).await, ["EUR"]);
}

/// After a rollback the previous release writes no currency, and means EUR (ADR-0040,
/// decision 10).
#[sqlx::test(migrations = false)]
async fn the_previous_release_can_still_write_the_household(pool: PgPool) {
    before(&pool).await;
    migrate(&pool).await;

    run(&pool, &household_version(2)).await.unwrap();

    assert_eq!(currencies(&pool).await, ["EUR", "EUR"]);
}

/// Flows and checkpoints take any currency code, and nothing that is none. Which codes there
/// are is the kernel's to know.
#[sqlx::test(migrations = false)]
async fn amounts_can_be_in_another_currency(pool: PgPool) {
    before(&pool).await;
    migrate(&pool).await;
    run(
        &pool,
        &format!(
            "INSERT INTO ledger.transactions (id) VALUES ('{TRANSACTION}');
             INSERT INTO ledger.transaction_versions
                 (transaction_id, version, recorded_by, valid_first, valid_last)
             VALUES ('{TRANSACTION}', 1, '{ALEX}', '2026-10-14', '2026-10-14');"
        ),
    )
    .await
    .unwrap();
    let flow = |unit: &str| {
        format!(
            "INSERT INTO ledger.flows
                 (transaction_id, version, flow_id, from_account, to_account, amount, unit, position)
             VALUES ('{TRANSACTION}', 1, '{FLOW}', '{JOINT}', '{OPENING}', 1200, '{unit}', 1)"
        )
    };

    let checkpoint = |unit: &str| {
        format!(
            "INSERT INTO ledger.checkpoints (id, account_id)
             VALUES ('{CHECKPOINT}', '{JOINT}');
             INSERT INTO ledger.checkpoint_versions
                 (checkpoint_id, version, recorded_by, date, balance, unit)
             VALUES ('{CHECKPOINT}', 1, '{ALEX}', '2026-10-14', 1200, '{unit}')"
        )
    };

    for none in ["", "jpy", "JPYEN", "¥"] {
        assert!(run(&pool, &flow(none)).await.is_err(), "{none:?}");
        assert!(run(&pool, &checkpoint(none)).await.is_err(), "{none:?}");
    }
    run(&pool, &flow("JPY")).await.unwrap();
    run(&pool, &checkpoint("JPY")).await.unwrap();
}
