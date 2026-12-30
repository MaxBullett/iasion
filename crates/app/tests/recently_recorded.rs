//! ADR-0074, decision 8: the transactions a member recorded, latest recorded first, in
//! pages behind a cursor, through the application layer (ADR-0034, decision 13), on a
//! fresh database as the application role. The flow form shows them as its recent
//! entries, "Last recorded" (ADR-0074, decision 2).
//!
//! Each test names the decision or rule it verifies. Opening balances are transactions
//! too (ADR-0015), recorded in the accounts section; they are not listed. Every
//! transaction comes as recording answers it (ADR-0061, decision 5).

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use iasion_app::{
    AccountId, AddMember, CounterpartyKind, Endpoint, EnteredFlow, FirstSetup, MemberId, Owner,
    OwnershipShare, PartyId, PgApp, RecordOpeningBalance, RecordTransaction, RecordedCursor,
    RecordedTransaction, RecordedTransactions, RegisterAccount, RegisterCounterparty,
    StartingPoint, TransactionId, Unit, ValidTime,
};
use jiff::civil::date;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use support::*;

/// The reference household (`fixtures/README.md`), as far as these tests need it:
/// members Alex and Sam, Corner Grocer, and the joint current account (Alex 1/2, Sam
/// 1/2), tracked from 2026-10-01 with an opening balance Alex recorded.
struct Household {
    alex: MemberId,
    sam: MemberId,
    grocer: PartyId,
    joint: AccountId,
}

async fn set_up(app: &PgApp) -> Household {
    let alex = app
        .first_setup(
            SETUP_EMAIL.into(),
            FirstSetup {
                member_name: "Alex".into(),
                time_zone: "Asia/Tokyo".into(),
                currency: "EUR".into(),
            },
        )
        .await
        .unwrap();
    let sam = app
        .add_member(
            alex,
            AddMember {
                name: "Sam".into(),
                despite_same_name: false,
            },
        )
        .await
        .unwrap();
    let grocer = app
        .register_counterparty(
            alex,
            RegisterCounterparty {
                name: "Corner Grocer".into(),
                kind: CounterpartyKind::LegalEntity,
                despite_same_name: false,
            },
        )
        .await
        .unwrap();
    let share = || OwnershipShare::new(1, 2).unwrap();
    let joint = app
        .register_account(
            alex,
            RegisterAccount {
                name: "Joint current account".into(),
                owners: vec![
                    Owner {
                        party: alex.party(),
                        share: share(),
                    },
                    Owner {
                        party: sam.party(),
                        share: share(),
                    },
                ],
                institution: None,
                despite_same_name: false,
                starting_point: None,
            },
        )
        .await
        .unwrap();
    app.record_opening_balance(
        alex,
        RecordOpeningBalance {
            account: joint,
            starting_point: StartingPoint {
                first_day: date(2026, 10, 1),
                balance: "2450.00".parse().unwrap(),
                unit: Unit::Eur,
            },
        },
    )
    .await
    .unwrap();
    Household {
        alex,
        sam,
        grocer,
        joint,
    }
}

/// Money out of EUR `amount` from the joint account to Corner Grocer on 2026-10-14,
/// with `note`.
fn spending(household: &Household, amount: &str, note: Option<&str>) -> RecordTransaction {
    RecordTransaction {
        valid_time: ValidTime::Date(date(2026, 10, 14)),
        flows: vec![EnteredFlow {
            from: Endpoint::Account(household.joint),
            to: Endpoint::Counterparty(household.grocer),
            amount: amount.parse().unwrap(),
            unit: Unit::Eur,
        }],
        note: note.map(Into::into),
    }
}

/// Records spending of each amount, in order, as `member`, and answers what recording
/// answered.
async fn record(
    app: &PgApp,
    household: &Household,
    member: MemberId,
    amounts: &[&str],
) -> Vec<RecordedTransaction> {
    let mut recorded = Vec::new();
    for amount in amounts {
        recorded.push(
            app.record_transaction(member, spending(household, amount, None))
                .await
                .unwrap(),
        );
    }
    recorded
}

fn query(recorded_by: MemberId, after: Option<RecordedCursor>, limit: u32) -> RecordedTransactions {
    RecordedTransactions {
        recorded_by,
        after,
        limit,
    }
}

fn ids(transactions: &[RecordedTransaction]) -> Vec<TransactionId> {
    transactions
        .iter()
        .map(|transaction| transaction.id)
        .collect()
}

/// Latest recorded first: the order recorded, reversed.
fn latest_first(recorded: &[RecordedTransaction]) -> Vec<TransactionId> {
    ids(recorded).into_iter().rev().collect()
}

/// Decision 8: a member's transactions, latest recorded first, each as recording
/// answered it; the last page has no cursor.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn lists_a_members_transactions_latest_first(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let recorded = record(
        &app,
        &household,
        household.alex,
        &["54.20", "12.00", "3.10"],
    )
    .await;

    let page = app
        .transactions_recorded_by(query(household.alex, None, 10))
        .await
        .unwrap();

    assert_eq!(ids(&page.transactions), latest_first(&recorded));
    assert_eq!(page.transactions[0], recorded[2]);
    assert_eq!(page.next, None);
}

/// Decision 2: opening balances are recorded in the accounts section and are not
/// listed, though they are transactions too (ADR-0015).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn leaves_out_opening_balances(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let page = app
        .transactions_recorded_by(query(household.alex, None, 10))
        .await
        .unwrap();

    assert!(page.transactions.is_empty());
    assert_eq!(page.next, None);
}

/// Decision 2: what the signed-in member recorded, not what others did.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn lists_only_what_the_member_recorded(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let by_alex = record(&app, &household, household.alex, &["54.20"]).await;
    let by_sam = record(&app, &household, household.sam, &["12.00", "3.10"]).await;

    let alex = app
        .transactions_recorded_by(query(household.alex, None, 10))
        .await
        .unwrap();
    let sam = app
        .transactions_recorded_by(query(household.sam, None, 10))
        .await
        .unwrap();

    assert_eq!(ids(&alex.transactions), ids(&by_alex));
    assert_eq!(ids(&sam.transactions), latest_first(&by_sam));
}

/// Decision 8: a page holds at most `limit`; its cursor answers the ones that follow,
/// until the last page, which has none.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn pages_through_them_with_a_cursor(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let recorded = record(
        &app,
        &household,
        household.alex,
        &["1.01", "1.02", "1.03", "1.04", "1.05"],
    )
    .await;

    let first = app
        .transactions_recorded_by(query(household.alex, None, 2))
        .await
        .unwrap();
    let second = app
        .transactions_recorded_by(query(household.alex, first.next, 2))
        .await
        .unwrap();
    let third = app
        .transactions_recorded_by(query(household.alex, second.next, 2))
        .await
        .unwrap();

    let mut paged = ids(&first.transactions);
    paged.extend(ids(&second.transactions));
    paged.extend(ids(&third.transactions));
    assert_eq!(paged, latest_first(&recorded));
    assert_eq!(first.transactions.len(), 2);
    assert_eq!(second.transactions.len(), 2);
    assert!(first.next.is_some());
    assert!(second.next.is_some());
    assert_eq!(third.next, None);
}

/// A page that ends exactly at the last transaction has no cursor: no empty page after
/// it.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn ends_without_a_cursor_on_a_full_last_page(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    record(&app, &household, household.alex, &["1.01", "1.02"]).await;

    let page = app
        .transactions_recorded_by(query(household.alex, None, 2))
        .await
        .unwrap();

    assert_eq!(page.transactions.len(), 2);
    assert_eq!(page.next, None);
}

/// Decision 8: the cursor marks where the last page ended, so a transaction recorded
/// between two pages neither repeats a row nor skips one.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn keeps_its_place_while_more_are_recorded(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let recorded = record(&app, &household, household.alex, &["1.01", "1.02", "1.03"]).await;
    let first = app
        .transactions_recorded_by(query(household.alex, None, 2))
        .await
        .unwrap();

    record(&app, &household, household.alex, &["9.99"]).await;
    let second = app
        .transactions_recorded_by(query(household.alex, first.next, 2))
        .await
        .unwrap();

    assert_eq!(ids(&first.transactions), latest_first(&recorded)[..2]);
    assert_eq!(ids(&second.transactions), vec![recorded[0].id]);
    assert_eq!(second.next, None);
}

/// A member who recorded nothing, or an ID that is no member, has an empty list.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn answers_an_empty_list_for_nothing_recorded(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    record(&app, &household, household.alex, &["54.20"]).await;
    let nobody = MemberId::from_party(PartyId::from_uuid(uuid::Uuid::from_u128(1)));

    for member in [household.sam, nobody] {
        let page = app
            .transactions_recorded_by(query(member, None, 10))
            .await
            .unwrap();
        assert!(page.transactions.is_empty());
        assert_eq!(page.next, None);
    }
}

/// Decision 2: a row shows the note, so the list carries it as recording answered it.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn carries_the_note(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    app.record_transaction(
        household.alex,
        spending(&household, "54.20", Some("Groceries for the week")),
    )
    .await
    .unwrap();

    let page = app
        .transactions_recorded_by(query(household.alex, None, 10))
        .await
        .unwrap();

    assert_eq!(
        page.transactions[0].note.as_deref(),
        Some("Groceries for the week")
    );
}
