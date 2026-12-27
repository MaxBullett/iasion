//! The migration that turns signed flows, two per movement, into flows from one account to
//! another (ADR-0013). It runs once, on facts already recorded, so it is tested on rows in
//! the shapes that releases before it wrote:
//!
//! - before the order of flows was stored, both flows of a pair have position 0 and their
//!   IDs, which are ordered by time, keep the order;
//! - since then, flows are numbered from 1, `from` before `to`, and a correction may list
//!   the IDs of a pair in the other order;
//! - an opening balance's flows start with the account's, whatever the sign.
//!
//! The old rows stay where they are: going back means restoring a backup, but nothing is
//! deleted.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used)]

use sqlx::PgPool;

/// The last migration before flows had two sides.
const BEFORE: i64 = 20261223000001;

const ALEXS: u128 = 0xa1;
const WALLET: u128 = 0xa2;
const GROCER: u128 = 0xb1;
const BANK: u128 = 0xb2;
const OPENING: u128 = 0xb3;

/// A UUID of the number `n`, as SQL text.
fn id(n: u128) -> String {
    let hex = format!("{n:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// The database as the release before left it: its migrations, two registered accounts and
/// three implicit ones.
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
    for (account, party) in [
        (ALEXS, None),
        (WALLET, None),
        (GROCER, Some(0xc1)),
        (BANK, Some(0xc2)),
        (OPENING, Some(0xc3)),
    ] {
        sqlx::query("INSERT INTO ledger.accounts (id, implicit_for) VALUES ($1::uuid, $2::uuid)")
            .bind(id(account))
            .bind(party.map(id))
            .execute(pool)
            .await
            .unwrap();
    }
}

/// The rest of the migrations, as `iasion migrate` runs them.
async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    iasion_migrations::release().run(pool).await
}

/// Version `version` of transaction `transaction` as a release before wrote it: each flow's
/// ID, account, signed amount and position.
async fn stored_before(
    pool: &PgPool,
    transaction: u128,
    version: i32,
    flows: &[(u128, u128, &str, i32)],
) {
    if version == 1 {
        sqlx::query("INSERT INTO ledger.transactions (id) VALUES ($1::uuid)")
            .bind(id(transaction))
            .execute(pool)
            .await
            .unwrap();
    }
    sqlx::query(
        "INSERT INTO ledger.transaction_versions
             (transaction_id, version, recorded_by, valid_first, valid_last)
         VALUES ($1::uuid, $2, $3::uuid, '2026-10-14', '2026-10-14')",
    )
    .bind(id(transaction))
    .bind(version)
    .bind(id(0xd1))
    .execute(pool)
    .await
    .unwrap();
    for (flow, account, amount, position) in flows {
        sqlx::query(
            "INSERT INTO ledger.flows
                 (transaction_id, version, flow_id, account_id, amount, unit, position)
             VALUES ($1::uuid, $2, $3::uuid, $4::uuid, $5::numeric, 'EUR', $6)",
        )
        .bind(id(transaction))
        .bind(version)
        .bind(id(*flow))
        .bind(id(*account))
        .bind(*amount)
        .bind(position)
        .execute(pool)
        .await
        .unwrap();
    }
}

/// Makes `transaction` the one of an opening balance of the account `account`.
async fn of_an_opening_balance(pool: &PgPool, transaction: u128, account: u128) {
    let checkpoint = transaction + 0x1000;
    sqlx::query("INSERT INTO ledger.checkpoints (id, account_id) VALUES ($1::uuid, $2::uuid)")
        .bind(id(checkpoint))
        .bind(id(account))
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO ledger.opening_balances (id, account_id, checkpoint_id, transaction_id)
         VALUES ($1::uuid, $2::uuid, $3::uuid, $4::uuid)",
    )
    .bind(id(transaction + 0x2000))
    .bind(id(account))
    .bind(id(checkpoint))
    .bind(id(transaction))
    .execute(pool)
    .await
    .unwrap();
}

/// The flows of a version after the migration, in order: ID, from, to and amount.
async fn flows(
    pool: &PgPool,
    transaction: u128,
    version: i32,
) -> Vec<(String, String, String, String)> {
    sqlx::query_as(
        "SELECT flow_id::text, from_account::text, to_account::text, round(amount, 2)::text
         FROM ledger.flows
         WHERE transaction_id = $1::uuid AND version = $2
         ORDER BY position",
    )
    .bind(id(transaction))
    .bind(version)
    .fetch_all(pool)
    .await
    .unwrap()
}

fn flow(flow: u128, from: u128, to: u128, amount: &str) -> (String, String, String, String) {
    (id(flow), id(from), id(to), amount.into())
}

/// A withdrawal with a fee, recorded before the order of flows was stored: the pairs follow
/// the IDs. Each flow keeps the first ID of its pair.
#[sqlx::test(migrations = false)]
async fn a_transaction_without_positions_is_paired_by_its_ids(pool: PgPool) {
    before(&pool).await;
    stored_before(
        &pool,
        0x1,
        1,
        &[
            (0x11, ALEXS, "-200.00", 0),
            (0x12, WALLET, "200.00", 0),
            (0x13, ALEXS, "-2.00", 0),
            (0x14, BANK, "2.00", 0),
        ],
    )
    .await;

    migrate(&pool).await.unwrap();

    assert_eq!(
        flows(&pool, 0x1, 1).await,
        vec![
            flow(0x11, ALEXS, WALLET, "200.00"),
            flow(0x13, ALEXS, BANK, "2.00"),
        ]
    );
}

/// Money in corrected to money out: the pair's IDs are listed the other way round in the
/// second version, and the flow keeps one ID in both (ADR-0016).
#[sqlx::test(migrations = false)]
async fn a_flow_keeps_one_id_across_the_versions(pool: PgPool) {
    before(&pool).await;
    stored_before(
        &pool,
        0x1,
        1,
        &[(0x11, GROCER, "-54.20", 1), (0x12, ALEXS, "54.20", 2)],
    )
    .await;
    stored_before(
        &pool,
        0x1,
        2,
        &[(0x12, ALEXS, "-54.20", 1), (0x11, GROCER, "54.20", 2)],
    )
    .await;

    migrate(&pool).await.unwrap();

    assert_eq!(
        flows(&pool, 0x1, 1).await,
        vec![flow(0x11, GROCER, ALEXS, "54.20")]
    );
    assert_eq!(
        flows(&pool, 0x1, 2).await,
        vec![flow(0x11, ALEXS, GROCER, "54.20")]
    );
}

/// A fee added by a correction has IDs later than the flows before it, and one listed
/// first keeps its place: the positions decide, not the IDs.
#[sqlx::test(migrations = false)]
async fn the_order_of_a_correction_is_kept(pool: PgPool) {
    before(&pool).await;
    stored_before(
        &pool,
        0x1,
        1,
        &[(0x11, ALEXS, "-200.00", 1), (0x12, WALLET, "200.00", 2)],
    )
    .await;
    stored_before(
        &pool,
        0x1,
        2,
        &[
            (0x21, ALEXS, "-2.00", 1),
            (0x22, BANK, "2.00", 2),
            (0x11, ALEXS, "-200.00", 3),
            (0x12, WALLET, "200.00", 4),
        ],
    )
    .await;

    migrate(&pool).await.unwrap();

    assert_eq!(
        flows(&pool, 0x1, 2).await,
        vec![
            flow(0x21, ALEXS, BANK, "2.00"),
            flow(0x11, ALEXS, WALLET, "200.00"),
        ]
    );
}

/// An opening balance lists the account's flow first. A positive one, and one of zero, come
/// from the opening party; a negative one goes to it (ADR-0013).
#[sqlx::test(migrations = false)]
async fn opening_balances_go_the_way_of_their_sign(pool: PgPool) {
    before(&pool).await;
    for (transaction, account, balance, opposite) in [
        (0x1, ALEXS, "1200.00", "-1200.00"),
        (0x2, WALLET, "0.00", "0.00"),
        (0x3, WALLET, "-120.50", "120.50"),
    ] {
        let first = transaction * 0x10;
        stored_before(
            &pool,
            transaction,
            1,
            &[
                (first + 1, account, balance, 1),
                (first + 2, OPENING, opposite, 2),
            ],
        )
        .await;
        of_an_opening_balance(&pool, transaction, account).await;
    }

    migrate(&pool).await.unwrap();

    assert_eq!(
        flows(&pool, 0x1, 1).await,
        vec![flow(0x11, OPENING, ALEXS, "1200.00")]
    );
    assert_eq!(
        flows(&pool, 0x2, 1).await,
        vec![flow(0x21, OPENING, WALLET, "0.00")]
    );
    assert_eq!(
        flows(&pool, 0x3, 1).await,
        vec![flow(0x31, WALLET, OPENING, "120.50")]
    );
}

/// No position changes: on every account, what arrived minus what left is what its signed
/// flows summed to. The old rows are still there to compare with.
#[sqlx::test(migrations = false)]
async fn no_position_changes_and_the_old_rows_stay(pool: PgPool) {
    before(&pool).await;
    stored_before(
        &pool,
        0x1,
        1,
        &[(0x11, ALEXS, "1200.00", 1), (0x12, OPENING, "-1200.00", 2)],
    )
    .await;
    of_an_opening_balance(&pool, 0x1, ALEXS).await;
    stored_before(
        &pool,
        0x2,
        1,
        &[
            (0x21, ALEXS, "-200.00", 0),
            (0x22, WALLET, "200.00", 0),
            (0x23, ALEXS, "-2.00", 0),
            (0x24, BANK, "2.00", 0),
        ],
    )
    .await;

    migrate(&pool).await.unwrap();

    let old: Vec<(String, String)> = sqlx::query_as(
        "SELECT account_id::text, round(sum(amount), 2)::text
         FROM ledger.flows_by_account GROUP BY account_id ORDER BY account_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let new: Vec<(String, String)> = sqlx::query_as(
        "SELECT account::text, round(sum(change), 2)::text
         FROM (
             SELECT to_account AS account, amount AS change FROM ledger.flows
             UNION ALL
             SELECT from_account, -amount FROM ledger.flows
         ) AS changes
         GROUP BY account ORDER BY account",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        old,
        vec![
            (id(ALEXS), "998.00".into()),
            (id(WALLET), "200.00".into()),
            (id(BANK), "2.00".into()),
            (id(OPENING), "-1200.00".into()),
        ]
    );
    assert_eq!(new, old);
}

/// A flow between two outsiders could be recorded through the API, beside another. None can
/// be now (ADR-0013, decision 6), but this one is a stored fact: it is kept as it is.
#[sqlx::test(migrations = false)]
async fn a_flow_between_two_outsiders_is_kept(pool: PgPool) {
    before(&pool).await;
    stored_before(
        &pool,
        0x1,
        1,
        &[
            (0x11, ALEXS, "-50.00", 1),
            (0x12, GROCER, "50.00", 2),
            (0x13, GROCER, "-1.00", 3),
            (0x14, BANK, "1.00", 4),
        ],
    )
    .await;

    migrate(&pool).await.unwrap();

    assert_eq!(
        flows(&pool, 0x1, 1).await,
        vec![
            flow(0x11, ALEXS, GROCER, "50.00"),
            flow(0x13, GROCER, BANK, "1.00"),
        ]
    );
}

/// The application may add flows to the new table, and nothing more (ADR-0033, decision 7).
#[sqlx::test(migrations = false)]
async fn the_application_may_only_read_and_add_flows(pool: PgPool) {
    migrate(&pool).await.unwrap();
    for (privilege, expected) in [
        ("SELECT", true),
        ("INSERT", true),
        ("UPDATE", false),
        ("DELETE", false),
    ] {
        let granted: bool =
            sqlx::query_scalar("SELECT has_table_privilege('iasion_app', 'ledger.flows', $1)")
                .bind(privilege)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(granted, expected, "iasion_app {privilege}");
    }
}
