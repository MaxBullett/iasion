//! S-008: Correct or void a flow (`docs/story-map.md`), through the application layer
//! (ADR-0034, decision 13), on a fresh database as the application role.
//!
//! Each test names the acceptance criterion it covers, or the ADR or rule it verifies.
//! A correction restates the whole transaction and names the version it replaces
//! (ADR-0010, ADR-0031); each of its movements names the flows it continues (ADR-0075,
//! decision 12). A command names movements, not flows, so no correction can fail to net
//! to zero; that flows must is covered by the Ledger's own tests (ADR-0061).
//!
//! That a purpose follows its flow comes with S-010; here the flows' IDs are checked. The
//! rules for checkpoints on the account come with S-011, the first story to record one.
//!
//! "The original is still stored" is read as known on the instant the original was
//! recorded, which is the query the story asks for (OQ-031).
//!
//! Today: the support clock says noon UTC on 2026-11-28 and the household's time zone is
//! Asia/Tokyo, so today is 2026-11-28 (ADR-0030).

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use iasion_app::{
    AccountId, AddMember, Continues, CorrectOpeningBalance, CorrectOpeningBalanceError,
    CorrectTransaction, CorrectTransactionError, CorrectedMovement, CounterpartyKind, End,
    Endpoint, FirstSetup, FlowId, MemberId, Money, Movement, OpeningBalance, OpeningBalanceId,
    Owner, OwnershipShare, PartyId, PgApp, Place, Position, RecordOpeningBalance,
    RecordTransaction, RecordTransactionError, RecordedTransaction, RecordedTransactions,
    RegisterAccount, RegisterCounterparty, RegisteredAccount, StartingPoint, TransactionId,
    ValidTime, Version, VoidOpeningBalance, VoidOpeningBalanceError, VoidTransaction,
    VoidTransactionError,
};
use jiff::civil::{Date, date};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use support::*;

/// The reference household (`fixtures/README.md`): members Alex and Sam, Example Bank,
/// Corner Grocer and ACME GmbH, Alex's current account (EUR 1,200.00), Alex's cash wallet
/// (EUR 20.00) and the joint current account (Alex 1/2, Sam 1/2, EUR 2,450.00), each
/// tracked from 2026-10-01, so with an opening balance at 2026-09-30.
struct Household {
    alex: MemberId,
    sam: MemberId,
    bank: PartyId,
    grocer: PartyId,
    acme: PartyId,
    current: AccountId,
    wallet: AccountId,
    joint: AccountId,
}

async fn set_up(app: &PgApp) -> Household {
    let alex = app
        .first_setup(
            SETUP_EMAIL.into(),
            FirstSetup {
                member_name: "Alex".into(),
                time_zone: "Asia/Tokyo".into(),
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
    let bank = counterparty(app, alex, "Example Bank", CounterpartyKind::Institution).await;
    let grocer = counterparty(app, alex, "Corner Grocer", CounterpartyKind::LegalEntity).await;
    let acme = counterparty(app, alex, "ACME GmbH", CounterpartyKind::LegalEntity).await;
    let alex_alone = || vec![owner(alex.party(), 1, 1)];
    let current = tracked(
        app,
        alex,
        "Alex's current account",
        alex_alone(),
        Some(bank),
        october(1),
        "1200.00",
    )
    .await;
    let wallet = tracked(
        app,
        alex,
        "Alex's cash wallet",
        alex_alone(),
        None,
        october(1),
        "20.00",
    )
    .await;
    let joint = tracked(
        app,
        alex,
        "Joint current account",
        vec![owner(alex.party(), 1, 2), owner(sam.party(), 1, 2)],
        Some(bank),
        october(1),
        "2450.00",
    )
    .await;
    Household {
        alex,
        sam,
        bank,
        grocer,
        acme,
        current,
        wallet,
        joint,
    }
}

async fn counterparty(
    app: &PgApp,
    acting: MemberId,
    name: &str,
    kind: CounterpartyKind,
) -> PartyId {
    app.register_counterparty(
        acting,
        RegisterCounterparty {
            name: name.into(),
            kind,
            despite_same_name: false,
        },
    )
    .await
    .unwrap()
}

fn owner(party: PartyId, numerator: u64, denominator: u64) -> Owner {
    Owner {
        party,
        share: OwnershipShare::new(numerator, denominator).unwrap(),
    }
}

async fn registered(
    app: &PgApp,
    acting: MemberId,
    name: &str,
    owners: Vec<Owner>,
    institution: Option<PartyId>,
) -> AccountId {
    app.register_account(
        acting,
        RegisterAccount {
            name: name.into(),
            owners,
            institution,
            despite_same_name: false,
            starting_point: None,
        },
    )
    .await
    .unwrap()
}

/// An account registered and tracked from `first_day`, starting at EUR `balance`
/// (ADR-0069).
async fn tracked(
    app: &PgApp,
    acting: MemberId,
    name: &str,
    owners: Vec<Owner>,
    institution: Option<PartyId>,
    first_day: Date,
    balance: &str,
) -> AccountId {
    let account = registered(app, acting, name, owners, institution).await;
    app.record_opening_balance(
        acting,
        RecordOpeningBalance {
            account,
            starting_point: StartingPoint {
                first_day,
                balance: balance.parse().unwrap(),
            },
        },
    )
    .await
    .unwrap();
    account
}

async fn implicit_account(app: &PgApp, party: PartyId) -> AccountId {
    let accounts = app.implicit_accounts(party).await.unwrap();
    assert_eq!(accounts.len(), 1);
    accounts[0].id
}

fn eur(text: &str) -> Money {
    Money::eur(text.parse().unwrap()).unwrap()
}

fn at(movement: usize, end: End) -> Place {
    Place { movement, end }
}

fn on(day: Date) -> ValidTime {
    ValidTime::Date(day)
}

fn october(day: i8) -> Date {
    date(2026, 10, day)
}

/// Today with the support clock in Asia/Tokyo.
fn today() -> Date {
    date(2026, 11, 28)
}

fn exact(amount: &str) -> Option<Position> {
    Some(Position {
        amount: eur(amount),
        approximate: false,
    })
}

fn moving(from: Endpoint, to: Endpoint, amount: &str) -> Movement {
    Movement {
        from,
        to,
        amount: amount.parse().unwrap(),
    }
}

/// Money out of EUR `amount` from Alex's current account to Corner Grocer.
fn groceries(household: &Household, amount: &str) -> Movement {
    moving(
        Endpoint::Account(household.current),
        Endpoint::Counterparty(household.grocer),
        amount,
    )
}

/// A cash withdrawal of EUR 200.00, from Alex's current account to the wallet.
fn withdrawal(household: &Household) -> Movement {
    moving(
        Endpoint::Account(household.current),
        Endpoint::Account(household.wallet),
        "200.00",
    )
}

/// A fee of EUR `amount` on Alex's current account, charged by Example Bank.
fn fee(household: &Household, amount: &str) -> Movement {
    moving(
        Endpoint::Account(household.current),
        Endpoint::Counterparty(household.bank),
        amount,
    )
}

/// Records `movements` on `day`, without a note.
async fn record(
    app: &PgApp,
    acting: MemberId,
    day: Date,
    movements: Vec<Movement>,
) -> RecordedTransaction {
    app.record_transaction(
        acting,
        RecordTransaction {
            valid_time: on(day),
            movements,
            note: None,
        },
    )
    .await
    .unwrap()
}

/// The story's flow: EUR 54.20 at Corner Grocer on 2026-10-14, recorded by Alex.
async fn recorded_groceries(app: &PgApp, household: &Household) -> RecordedTransaction {
    record(
        app,
        household.alex,
        october(14),
        vec![groceries(household, "54.20")],
    )
    .await
}

/// `movement`, continuing the two flows that movement `n` of `replaced` made.
fn continuing(replaced: &RecordedTransaction, n: usize, movement: Movement) -> CorrectedMovement {
    CorrectedMovement {
        movement,
        continues: Some(Continues {
            from: replaced.flows[2 * n].id,
            to: replaced.flows[2 * n + 1].id,
        }),
    }
}

/// `movement`, new in this version.
fn new(movement: Movement) -> CorrectedMovement {
    CorrectedMovement {
        movement,
        continues: None,
    }
}

/// A correction of `replaced` to `movements`, its valid time and note unchanged.
fn correction(
    replaced: &RecordedTransaction,
    movements: Vec<CorrectedMovement>,
) -> CorrectTransaction {
    CorrectTransaction {
        transaction: replaced.id,
        version: replaced.version.number,
        valid_time: replaced.valid_time,
        movements,
        note: replaced.note.clone(),
    }
}

/// The story's flow corrected to EUR `amount`.
fn corrected_amount(
    household: &Household,
    replaced: &RecordedTransaction,
    amount: &str,
) -> CorrectTransaction {
    correction(
        replaced,
        vec![continuing(replaced, 0, groceries(household, amount))],
    )
}

fn void(replaced: &RecordedTransaction) -> VoidTransaction {
    VoidTransaction {
        transaction: replaced.id,
        version: replaced.version.number,
    }
}

fn flow_ids(transaction: &RecordedTransaction) -> Vec<FlowId> {
    transaction.flows.iter().map(|flow| flow.id).collect()
}

fn amounts(transaction: &RecordedTransaction) -> Vec<Money> {
    transaction.flows.iter().map(|flow| flow.amount).collect()
}

/// What a transaction currently is, as stored: flow IDs, accounts and amounts, in order.
async fn stored(app: &PgApp, id: TransactionId) -> Vec<(FlowId, AccountId, Money)> {
    app.transaction(id)
        .await
        .unwrap()
        .unwrap()
        .flows
        .iter()
        .map(|flow| (flow.id, flow.account, flow.amount))
        .collect()
}

/// The transactions `member` recorded, as the flow form's recent entries list them.
async fn recent(app: &PgApp, member: MemberId) -> Vec<RecordedTransaction> {
    app.transactions_recorded_by(RecordedTransactions {
        recorded_by: member,
        after: None,
        limit: 10,
    })
    .await
    .unwrap()
    .transactions
}

fn ids(transactions: &[RecordedTransaction]) -> Vec<TransactionId> {
    transactions.iter().map(|one| one.id).collect()
}

// --- Correcting a transaction ---------------------------------------------------------

/// Given a recorded flow of EUR 54.20, when I correct the amount to EUR 45.20, then views
/// use EUR 45.20 and the original fact is still stored with its recorded time.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_corrected_amount_replaces_the_original(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = recorded_groceries(&app, &household).await;
    let original_stored = app.transaction(original.id).await.unwrap().unwrap();

    let corrected = app
        .correct_transaction(
            household.alex,
            corrected_amount(&household, &original, "45.20"),
        )
        .await
        .unwrap();

    assert_eq!(corrected.id, original.id);
    assert_eq!(corrected.version.number, 2);
    assert_eq!(corrected.version.recorded_by, household.alex);
    assert_eq!(amounts(&corrected), vec![eur("-45.20"), eur("45.20")]);
    assert_eq!(flow_ids(&corrected), flow_ids(&original));
    assert_eq!(
        app.position(household.current, october(14)).await.unwrap(),
        exact("1154.80")
    );
    assert_eq!(
        app.transaction_as_known_on(original.id, original.version.recorded_at)
            .await
            .unwrap(),
        Some(original_stored)
    );
}

/// Given a correction, then no reversing flow appears in any view: in and out has the
/// corrected flow alone, on the original's date (ADR-0010).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_correction_makes_no_reversing_flow(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = recorded_groceries(&app, &household).await;

    app.correct_transaction(
        household.alex,
        corrected_amount(&household, &original, "45.20"),
    )
    .await
    .unwrap();

    assert_eq!(
        app.in_and_out_flows(original.id).await.unwrap(),
        vec![original.flows[1].id]
    );
    assert_eq!(stored(&app, original.id).await.len(), 2);
    assert_eq!(ids(&recent(&app, household.alex).await), vec![original.id]);
}

/// Given a corrected flow, when figures are queried as known on a time before the
/// correction was recorded, then the original amount is used. The time is a UTC instant.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn figures_as_known_before_the_correction_use_the_original(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = recorded_groceries(&app, &household).await;
    let corrected = app
        .correct_transaction(
            household.alex,
            corrected_amount(&household, &original, "45.20"),
        )
        .await
        .unwrap();

    let known_on = async |instant| {
        app.position_as_known_on(household.current, october(14), instant)
            .await
            .unwrap()
    };

    assert_eq!(
        known_on(original.version.recorded_at).await,
        exact("1145.80")
    );
    assert_eq!(
        known_on(corrected.version.recorded_at).await,
        exact("1154.80")
    );
    // Before anything was recorded, the account was not tracked: unknown, not zero.
    assert_eq!(known_on(instant("2020-01-01T00:00:00Z")).await, None);
}

/// Given a cash withdrawal with a fee, when I correct the fee, then a new version of the
/// whole transaction is stored and it still nets to zero. Its flows keep their IDs.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_corrected_fee_is_a_new_version_of_the_whole_transaction(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = record(
        &app,
        household.alex,
        october(10),
        vec![withdrawal(&household), fee(&household, "2.00")],
    )
    .await;

    let corrected = app
        .correct_transaction(
            household.alex,
            correction(
                &original,
                vec![
                    continuing(&original, 0, withdrawal(&household)),
                    continuing(&original, 1, fee(&household, "3.50")),
                ],
            ),
        )
        .await
        .unwrap();

    assert_eq!(
        amounts(&corrected),
        vec![eur("-200.00"), eur("200.00"), eur("-3.50"), eur("3.50")]
    );
    assert_eq!(flow_ids(&corrected), flow_ids(&original));
    assert_eq!(
        app.position(household.current, october(10)).await.unwrap(),
        exact("996.50")
    );
}

/// When I remove the fee, then its flows are not in the new version; when I add a fee
/// again, then its flows have new IDs (ADR-0016, ADR-0075, decision 11).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_fee_removed_and_added_again_has_new_flows(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = record(
        &app,
        household.alex,
        october(10),
        vec![withdrawal(&household), fee(&household, "2.00")],
    )
    .await;

    let without = app
        .correct_transaction(
            household.alex,
            correction(
                &original,
                vec![continuing(&original, 0, withdrawal(&household))],
            ),
        )
        .await
        .unwrap();
    let again = app
        .correct_transaction(
            household.alex,
            correction(
                &without,
                vec![
                    continuing(&without, 0, withdrawal(&household)),
                    new(fee(&household, "2.00")),
                ],
            ),
        )
        .await
        .unwrap();

    assert_eq!(flow_ids(&without), flow_ids(&original)[..2]);
    assert_eq!(again.version.number, 3);
    assert_eq!(flow_ids(&again)[..2], flow_ids(&original)[..2]);
    for flow in &flow_ids(&again)[2..] {
        assert!(!flow_ids(&original).contains(flow), "an ended flow is back");
    }
}

/// Given a flow recorded on Alex's current account, when I correct its account to the
/// joint current account, then its amount no longer counts in the position of Alex's
/// account and counts in that of the joint account, and the original is still stored.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_corrected_account_moves_the_amount(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = recorded_groceries(&app, &household).await;

    let corrected = app
        .correct_transaction(
            household.alex,
            correction(
                &original,
                vec![continuing(
                    &original,
                    0,
                    moving(
                        Endpoint::Account(household.joint),
                        Endpoint::Counterparty(household.grocer),
                        "54.20",
                    ),
                )],
            ),
        )
        .await
        .unwrap();

    assert_eq!(flow_ids(&corrected), flow_ids(&original));
    assert_eq!(
        app.position(household.current, october(14)).await.unwrap(),
        exact("1200.00")
    );
    assert_eq!(
        app.position(household.joint, october(14)).await.unwrap(),
        exact("2395.80")
    );
    assert_eq!(
        app.position_as_known_on(household.current, october(14), original.version.recorded_at)
            .await
            .unwrap(),
        exact("1145.80")
    );
}

/// Given the new account's opening balance is on or after the flow's date, then the
/// correction is rejected with a typed error (ADR-0014, ADR-0017), and nothing changes.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_account_tracked_too_late_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let late = tracked(
        &app,
        household.sam,
        "Sam's cash wallet",
        vec![owner(household.sam.party(), 1, 1)],
        None,
        october(15),
        "80.00",
    )
    .await;
    let original = recorded_groceries(&app, &household).await;

    let rejected = app
        .correct_transaction(
            household.alex,
            correction(
                &original,
                vec![continuing(
                    &original,
                    0,
                    moving(
                        Endpoint::Account(late),
                        Endpoint::Counterparty(household.grocer),
                        "54.20",
                    ),
                )],
            ),
        )
        .await;

    assert_eq!(
        rejected,
        Err(CorrectTransactionError::Rejected(
            RecordTransactionError::BeforeOpeningBalance {
                at: at(0, End::From),
                account: late,
                opening_balance: october(14),
            }
        ))
    );
    assert_eq!(recent(&app, household.alex).await, vec![original]);
}

/// Given money in recorded by mistake for money out, when I correct it to money out, then
/// each flow keeps its ID and has the opposite sign, and `from` is listed before `to`
/// (ADR-0075, decisions 11 and 13), however it is read.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn money_in_corrected_to_money_out_keeps_its_flows(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = record(
        &app,
        household.alex,
        october(14),
        vec![moving(
            Endpoint::Counterparty(household.grocer),
            Endpoint::Account(household.current),
            "54.20",
        )],
    )
    .await;
    let [grocers, accounts] = [original.flows[0].id, original.flows[1].id];

    let corrected = app
        .correct_transaction(
            household.alex,
            correction(
                &original,
                vec![CorrectedMovement {
                    movement: groceries(&household, "54.20"),
                    continues: Some(Continues {
                        from: accounts,
                        to: grocers,
                    }),
                }],
            ),
        )
        .await
        .unwrap();

    assert_eq!(flow_ids(&corrected), vec![accounts, grocers]);
    assert_eq!(amounts(&corrected), vec![eur("-54.20"), eur("54.20")]);
    assert_eq!(
        stored(&app, original.id).await,
        vec![
            (accounts, household.current, eur("-54.20")),
            (
                grocers,
                implicit_account(&app, household.grocer).await,
                eur("54.20")
            ),
        ]
    );
    assert_eq!(recent(&app, household.alex).await, vec![corrected]);
}

/// A counterparty corrected to another, or to an account of the household, keeps the flow;
/// on the household's account it no longer counts in in and out (ADR-0017, decision 1;
/// ADR-0075, decision 11).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_corrected_counterparty_keeps_its_flow(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = recorded_groceries(&app, &household).await;
    let to = |replaced: &RecordedTransaction, to| {
        correction(
            replaced,
            vec![continuing(
                replaced,
                0,
                moving(Endpoint::Account(household.current), to, "54.20"),
            )],
        )
    };

    let acme = app
        .correct_transaction(
            household.alex,
            to(&original, Endpoint::Counterparty(household.acme)),
        )
        .await
        .unwrap();
    assert_eq!(flow_ids(&acme), flow_ids(&original));
    assert_eq!(
        app.in_and_out_flows(original.id).await.unwrap(),
        vec![original.flows[1].id]
    );

    let wallet = app
        .correct_transaction(
            household.alex,
            to(&acme, Endpoint::Account(household.wallet)),
        )
        .await
        .unwrap();
    assert_eq!(flow_ids(&wallet), flow_ids(&original));
    assert!(app.in_and_out_flows(original.id).await.unwrap().is_empty());
    assert_eq!(
        app.position(household.wallet, october(14)).await.unwrap(),
        exact("74.20")
    );
}

/// Given a transaction with a note, when I change only the note, then a new version is
/// stored and its flows are unchanged.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_corrected_note_leaves_the_flows(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = recorded_groceries(&app, &household).await;

    let corrected = app
        .correct_transaction(
            household.alex,
            CorrectTransaction {
                note: Some("  For the weekend ".into()),
                ..corrected_amount(&household, &original, "54.20")
            },
        )
        .await
        .unwrap();

    assert_eq!(corrected.version.number, 2);
    assert_eq!(corrected.note.as_deref(), Some("For the weekend"));
    assert_eq!(corrected.flows, original.flows);
}

/// A date can become an interval (ADR-0065): the valid time is corrected like the rest.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_date_can_be_corrected_to_an_interval(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = recorded_groceries(&app, &household).await;
    let month = ValidTime::Interval {
        first: october(1),
        last: october(31),
    };

    let corrected = app
        .correct_transaction(
            household.alex,
            CorrectTransaction {
                valid_time: month,
                ..corrected_amount(&household, &original, "54.20")
            },
        )
        .await
        .unwrap();

    assert_eq!(corrected.valid_time, month);
    assert_eq!(
        app.position(household.current, october(14)).await.unwrap(),
        Some(Position {
            amount: eur("1200.00"),
            approximate: true,
        })
    );
}

/// Given a recorded flow, when I save a correction that changes nothing, then no new
/// version is stored (ADR-0075, decision 8). A note that differs only in the spaces
/// around it is the same note (ADR-0061, decision 7).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_correction_that_changes_nothing_stores_nothing(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = recorded_groceries(&app, &household).await;

    let answered = app
        .correct_transaction(
            household.sam,
            CorrectTransaction {
                note: Some("  ".into()),
                ..corrected_amount(&household, &original, "54.20")
            },
        )
        .await
        .unwrap();

    assert_eq!(answered, original);
    assert_eq!(recent(&app, household.alex).await, vec![original]);
}

/// A correction runs the checks of recording, and a rejected one writes nothing.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_correction_runs_the_checks_of_recording(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = recorded_groceries(&app, &household).await;
    let tomorrow = today().tomorrow().unwrap();
    let cases = [
        (
            corrected_amount(&household, &original, "0.00"),
            RecordTransactionError::ZeroAmount { movement: 0 },
        ),
        (
            corrected_amount(&household, &original, "45.201"),
            RecordTransactionError::NotWholeMinorUnits { movement: 0 },
        ),
        (
            correction(&original, vec![]),
            RecordTransactionError::NoMovements,
        ),
        (
            CorrectTransaction {
                valid_time: on(tomorrow),
                ..corrected_amount(&household, &original, "45.20")
            },
            RecordTransactionError::AfterToday { today: today() },
        ),
    ];

    for (command, expected) in cases {
        assert_eq!(
            app.correct_transaction(household.alex, command).await,
            Err(CorrectTransactionError::Rejected(expected))
        );
    }
    assert_eq!(recent(&app, household.alex).await, vec![original]);
}

/// A flow the replaced version does not have, or one continued twice, is rejected
/// (ADR-0075, decision 12).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn only_flows_of_the_replaced_version_can_be_continued(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = recorded_groceries(&app, &household).await;
    let other = recorded_groceries(&app, &household).await;

    let foreign = correction(
        &original,
        vec![continuing(&other, 0, groceries(&household, "45.20"))],
    );
    assert_eq!(
        app.correct_transaction(household.alex, foreign).await,
        Err(CorrectTransactionError::UnknownFlow {
            at: at(0, End::From),
            flow: other.flows[0].id,
        })
    );

    let twice = correction(
        &original,
        vec![
            continuing(&original, 0, groceries(&household, "45.20")),
            continuing(&original, 0, fee(&household, "1.00")),
        ],
    );
    assert_eq!(
        app.correct_transaction(household.alex, twice).await,
        Err(CorrectTransactionError::UnknownFlow {
            at: at(1, End::From),
            flow: original.flows[0].id,
        })
    );
    assert_eq!(
        recent(&app, household.alex).await,
        vec![other, original.clone()]
    );
}

// --- Voiding a transaction ------------------------------------------------------------

/// Given a recorded flow, when I void it, then it no longer affects any view, and the
/// original fact is still stored.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_void_transaction_affects_no_view(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = recorded_groceries(&app, &household).await;
    let original_stored = app.transaction(original.id).await.unwrap();

    app.void_transaction(household.alex, void(&original))
        .await
        .unwrap();

    assert_eq!(app.transaction(original.id).await.unwrap(), None);
    assert_eq!(
        app.position(household.current, october(14)).await.unwrap(),
        exact("1200.00")
    );
    assert!(app.in_and_out_flows(original.id).await.unwrap().is_empty());
    assert!(recent(&app, household.alex).await.is_empty());
    assert_eq!(
        app.transaction_as_known_on(original.id, original.version.recorded_at)
            .await
            .unwrap(),
        original_stored
    );
    assert_eq!(
        app.position_as_known_on(household.current, october(14), original.version.recorded_at)
            .await
            .unwrap(),
        exact("1145.80")
    );
}

/// `voided` is the version after `original`, recorded by `member` no earlier.
fn assert_voided_by(voided: &Version, member: MemberId, original: &Version) {
    assert_eq!(voided.number, original.number + 1);
    assert_eq!(voided.recorded_by, member);
    assert!(voided.recorded_at >= original.recorded_at);
}

/// Given a void transaction, when I correct or void it, then it is rejected (ADR-0010),
/// also when the command names the version before the void. The error says who voided it
/// and when (ADR-0075, decision 10).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn nothing_follows_a_void(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = recorded_groceries(&app, &household).await;
    app.void_transaction(household.sam, void(&original))
        .await
        .unwrap();

    for version in [1, 2] {
        let corrected = app
            .correct_transaction(
                household.alex,
                CorrectTransaction {
                    version,
                    ..corrected_amount(&household, &original, "45.20")
                },
            )
            .await;
        let Err(CorrectTransactionError::AlreadyVoid { voided }) = corrected else {
            panic!("{corrected:?}");
        };
        assert_voided_by(&voided, household.sam, &original.version);
        let again = app
            .void_transaction(
                household.alex,
                VoidTransaction {
                    transaction: original.id,
                    version,
                },
            )
            .await;
        assert_eq!(again, Err(VoidTransactionError::AlreadyVoid { voided }));
    }
}

/// An ID that is no transaction's is unknown, and so is an opening balance's transaction:
/// it is corrected with its opening balance (ADR-0015, decision 3; ADR-0075, 15).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_opening_balances_transaction_is_unknown(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = recorded_groceries(&app, &household).await;
    let opening = opening(&app, household.current).await;
    let nothing = TransactionId::from_uuid(uuid::Uuid::from_u128(1));

    for transaction in [opening.transaction, nothing] {
        assert_eq!(
            app.correct_transaction(
                household.alex,
                CorrectTransaction {
                    transaction,
                    ..corrected_amount(&household, &original, "45.20")
                }
            )
            .await,
            Err(CorrectTransactionError::UnknownTransaction)
        );
        assert_eq!(
            app.void_transaction(
                household.alex,
                VoidTransaction {
                    transaction,
                    version: 1,
                }
            )
            .await,
            Err(VoidTransactionError::UnknownTransaction)
        );
    }
}

// --- Conflicts ------------------------------------------------------------------------

/// Given Alex and Sam both open the same transaction, when Sam saves a correction after
/// Alex has saved one, then Sam's correction is rejected with a typed error naming the
/// current version, and Alex's stays current (ADR-0031). So is Sam's void.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_correction_or_void_of_a_replaced_version_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let opened = recorded_groceries(&app, &household).await;
    let alexs = app
        .correct_transaction(
            household.alex,
            corrected_amount(&household, &opened, "45.20"),
        )
        .await
        .unwrap();

    assert_eq!(
        app.correct_transaction(
            household.sam,
            corrected_amount(&household, &opened, "50.00")
        )
        .await,
        Err(CorrectTransactionError::VersionNotCurrent {
            current: Box::new(alexs.clone())
        })
    );
    assert_eq!(
        app.void_transaction(household.sam, void(&opened)).await,
        Err(VoidTransactionError::VersionNotCurrent {
            current: Box::new(alexs.clone())
        })
    );
    assert_eq!(recent(&app, household.alex).await, vec![alexs]);
}

/// Of two corrections of one version at the same time, one is stored and the other is
/// rejected with it: checked and written in one step (ADR-0031, ADR-0051).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn of_two_corrections_at_once_one_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let opened = recorded_groceries(&app, &household).await;

    let (alexs, sams) = tokio::join!(
        app.correct_transaction(
            household.alex,
            corrected_amount(&household, &opened, "45.20")
        ),
        app.correct_transaction(
            household.sam,
            corrected_amount(&household, &opened, "50.00")
        ),
    );

    let (stored, rejected) = match (alexs, sams) {
        (Ok(stored), Err(rejected)) | (Err(rejected), Ok(stored)) => (stored, rejected),
        other => panic!("not one of each: {other:?}"),
    };
    assert_eq!(
        rejected,
        CorrectTransactionError::VersionNotCurrent {
            current: Box::new(stored)
        }
    );
}

// --- The recent entries ---------------------------------------------------------------

/// Given I recorded three flows, when I correct the oldest, then it keeps its place in my
/// last recorded flows and shows the new values; when I void it, it is no longer listed.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_corrected_transaction_keeps_its_place_in_the_list(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let first = recorded_groceries(&app, &household).await;
    let second = recorded_groceries(&app, &household).await;
    let third = recorded_groceries(&app, &household).await;

    let corrected = app
        .correct_transaction(
            household.alex,
            corrected_amount(&household, &first, "45.20"),
        )
        .await
        .unwrap();
    assert_eq!(
        recent(&app, household.alex).await,
        vec![third.clone(), second.clone(), corrected.clone()]
    );

    app.void_transaction(household.alex, void(&corrected))
        .await
        .unwrap();
    assert_eq!(recent(&app, household.alex).await, vec![third, second]);
}

/// Any member can correct what another recorded (ADR-0075, decision 2). It stays in the
/// list of the member who first recorded it (decision 14).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn another_members_correction_leaves_the_transaction_in_its_list(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = recorded_groceries(&app, &household).await;

    let corrected = app
        .correct_transaction(
            household.sam,
            corrected_amount(&household, &original, "45.20"),
        )
        .await
        .unwrap();

    assert_eq!(corrected.version.recorded_by, household.sam);
    assert_eq!(recent(&app, household.alex).await, vec![corrected]);
    assert!(recent(&app, household.sam).await.is_empty());
}

/// A page's cursor stays right when its last row is corrected before the next page is
/// read: nothing is repeated or skipped (ADR-0074, decision 8; ADR-0075, decision 14).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_correction_between_two_pages_moves_no_row(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let first = recorded_groceries(&app, &household).await;
    let second = recorded_groceries(&app, &household).await;
    let page = async |after| {
        app.transactions_recorded_by(RecordedTransactions {
            recorded_by: household.alex,
            after,
            limit: 1,
        })
        .await
        .unwrap()
    };

    let one = page(None).await;
    let corrected = app
        .correct_transaction(
            household.alex,
            corrected_amount(&household, &second, "45.20"),
        )
        .await
        .unwrap();
    let two = page(one.next).await;

    assert_eq!(one.transactions, vec![second]);
    assert_eq!(two.transactions, vec![first]);
    assert_eq!(two.next, None);
    // The cursor of a page whose last row was corrected before is right as well.
    let again = page(None).await;
    assert_eq!(again.transactions, vec![corrected]);
    assert_eq!(page(again.next).await, two);
}

// --- Correcting an opening balance ----------------------------------------------------

async fn opening(app: &PgApp, account: AccountId) -> OpeningBalance {
    app.opening_balance(account).await.unwrap().unwrap()
}

/// `account` as the accounts section lists it.
async fn listed(app: &PgApp, account: AccountId) -> RegisteredAccount {
    app.accounts()
        .await
        .unwrap()
        .into_iter()
        .find(|one| one.id == account)
        .unwrap()
}

fn starting(first_day: Date, balance: &str) -> StartingPoint {
    StartingPoint {
        first_day,
        balance: balance.parse().unwrap(),
    }
}

fn corrected_start(
    replaced: &OpeningBalance,
    first_day: Date,
    balance: &str,
) -> CorrectOpeningBalance {
    CorrectOpeningBalance {
        opening_balance: replaced.id,
        version: replaced.version.number,
        starting_point: starting(first_day, balance),
    }
}

fn void_opening(replaced: &OpeningBalance) -> VoidOpeningBalance {
    VoidOpeningBalance {
        opening_balance: replaced.id,
        version: replaced.version.number,
    }
}

/// Given an opening balance, when I correct its amount, then a new version of the opening
/// balance is stored, with its checkpoint and its transaction written together (ADR-0015),
/// also while the account has flows.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_corrected_opening_amount_is_one_new_version(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    recorded_groceries(&app, &household).await;
    let original = opening(&app, household.current).await;

    let account = app
        .correct_opening_balance(
            household.sam,
            corrected_start(&original, october(1), "1300.00"),
        )
        .await
        .unwrap();

    let corrected = opening(&app, household.current).await;
    assert_eq!(account, listed(&app, household.current).await);
    assert_eq!(account.opening_balance.as_ref(), Some(&corrected));
    assert_eq!(corrected.id, original.id);
    assert_eq!(corrected.version.number, 2);
    assert_eq!(corrected.version.recorded_by, household.sam);
    assert_eq!(corrected.balance, eur("1300.00"));
    let checkpoint = app.checkpoint(original.checkpoint).await.unwrap().unwrap();
    assert_eq!(checkpoint.balance, eur("1300.00"));
    assert_eq!(checkpoint.version, corrected.version);
    let transaction = app
        .transaction(original.transaction)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(transaction.version, corrected.version);
    assert_eq!(
        app.position(household.current, october(14)).await.unwrap(),
        exact("1245.80")
    );
    assert_eq!(
        app.position_as_known_on(household.current, october(1), original.version.recorded_at)
            .await
            .unwrap(),
        exact("1200.00")
    );
}

/// Given an opening balance at 2026-09-30, when I correct its date to an earlier date,
/// then it is accepted, and the account is tracked from then.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_opening_balance_can_move_earlier(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    recorded_groceries(&app, &household).await;
    let original = opening(&app, household.current).await;
    let september_14 = date(2026, 9, 14);
    assert_eq!(
        app.position(household.current, september_14).await.unwrap(),
        None
    );

    app.correct_opening_balance(
        household.alex,
        corrected_start(&original, september_14, "1200.00"),
    )
    .await
    .unwrap();

    assert_eq!(
        opening(&app, household.current).await.first_day(),
        september_14
    );
    assert_eq!(
        app.position(household.current, september_14).await.unwrap(),
        exact("1200.00")
    );
}

/// Given an opening balance at 2026-09-30 and a flow on the account at 2026-10-14, when I
/// correct the opening date to 2026-10-14 or later, then it is rejected with a typed error
/// naming the flow. The day before is accepted: the first day tracked is then the flow's.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_opening_balance_never_moves_onto_or_past_a_flow(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let flow = recorded_groceries(&app, &household).await;
    let original = opening(&app, household.current).await;

    // An opening balance at 2026-10-14 is a first day of 2026-10-15 (ADR-0069).
    for first_day in [october(15), october(20)] {
        assert_eq!(
            app.correct_opening_balance(
                household.alex,
                corrected_start(&original, first_day, "1200.00"),
            )
            .await,
            Err(CorrectOpeningBalanceError::FactsBeforeFirstDay {
                transactions: vec![(flow.id, october(14))],
            })
        );
    }
    assert_eq!(opening(&app, household.current).await, original);

    app.correct_opening_balance(
        household.alex,
        corrected_start(&original, october(14), "1200.00"),
    )
    .await
    .unwrap();
}

/// An aggregate flow blocks from its interval's first day (ADR-0014), every flow in the
/// way is named, earliest first, and a void one is not in the way (ADR-0015).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn every_current_flow_in_the_way_is_named(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = opening(&app, household.current).await;
    let single = recorded_groceries(&app, &household).await;
    let aggregate = app
        .record_transaction(
            household.alex,
            RecordTransaction {
                valid_time: ValidTime::Interval {
                    first: october(5),
                    last: october(31),
                },
                movements: vec![groceries(&household, "640.00")],
                note: None,
            },
        )
        .await
        .unwrap();
    let voided = recorded_groceries(&app, &household).await;
    app.void_transaction(household.alex, void(&voided))
        .await
        .unwrap();
    // On another account only, so not in the way either.
    record(
        &app,
        household.alex,
        october(2),
        vec![moving(
            Endpoint::Account(household.joint),
            Endpoint::Counterparty(household.grocer),
            "10.00",
        )],
    )
    .await;

    assert_eq!(
        app.correct_opening_balance(
            household.alex,
            corrected_start(&original, october(20), "1200.00"),
        )
        .await,
        Err(CorrectOpeningBalanceError::FactsBeforeFirstDay {
            transactions: vec![(aggregate.id, october(5)), (single.id, october(14))],
        })
    );
}

/// A correction of an opening balance runs the checks of recording one (S-004), and one
/// that changes nothing stores nothing (ADR-0075, decision 8).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_corrected_opening_balance_is_checked_like_a_new_one(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = opening(&app, household.current).await;
    let correct = async |first_day, balance| {
        app.correct_opening_balance(
            household.sam,
            corrected_start(&original, first_day, balance),
        )
        .await
    };

    assert_eq!(
        correct(today().tomorrow().unwrap(), "1200.00").await,
        Err(CorrectOpeningBalanceError::AfterToday { today: today() })
    );
    assert_eq!(
        correct(october(1), "1200.001").await,
        Err(CorrectOpeningBalanceError::NotWholeMinorUnits)
    );
    assert_eq!(
        correct(october(1), "1000000000000000000").await,
        Err(CorrectOpeningBalanceError::AmountOutOfRange)
    );
    correct(october(1), "1200.00").await.unwrap();
    assert_eq!(opening(&app, household.current).await, original);
}

// --- Voiding an opening balance -------------------------------------------------------

/// Given an opening balance on an account with other flows, when I void it, then it is
/// rejected with a typed error naming them. The accounts list says whether it can be
/// voided (ADR-0075, decision 4), and voiding the flows makes it possible.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_opening_balance_in_use_cannot_be_voided(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = opening(&app, household.current).await;
    assert!(
        listed(&app, household.current)
            .await
            .can_void_opening_balance
    );

    let flow = recorded_groceries(&app, &household).await;
    assert!(
        !listed(&app, household.current)
            .await
            .can_void_opening_balance
    );
    assert_eq!(
        app.void_opening_balance(household.alex, void_opening(&original))
            .await,
        Err(VoidOpeningBalanceError::InUse {
            transactions: vec![(flow.id, october(14))],
        })
    );
    assert_eq!(opening(&app, household.current).await, original);

    app.void_transaction(household.alex, void(&flow))
        .await
        .unwrap();
    assert!(
        listed(&app, household.current)
            .await
            .can_void_opening_balance
    );
    app.void_opening_balance(household.alex, void_opening(&original))
        .await
        .unwrap();
}

/// Given an opening balance on an account with no other facts, when I void it, then a new
/// opening balance can be recorded for that account. The void one stays void, though both
/// have a version 1 (ADR-0075, decision 15).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_void_opening_balance_makes_room_for_a_new_one(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = opening(&app, household.wallet).await;

    let account = app
        .void_opening_balance(household.alex, void_opening(&original))
        .await
        .unwrap();

    assert_eq!(account.opening_balance, None);
    assert!(!account.can_void_opening_balance);
    assert_eq!(app.checkpoint(original.checkpoint).await.unwrap(), None);
    assert_eq!(app.transaction(original.transaction).await.unwrap(), None);
    assert_eq!(
        app.position(household.wallet, october(1)).await.unwrap(),
        None
    );

    let id = app
        .record_opening_balance(
            household.alex,
            RecordOpeningBalance {
                account: household.wallet,
                starting_point: starting(october(5), "35.00"),
            },
        )
        .await
        .unwrap();
    assert_ne!(id, original.id);
    let again = app
        .void_opening_balance(household.sam, void_opening(&original))
        .await;
    let Err(VoidOpeningBalanceError::AlreadyVoid { voided }) = again else {
        panic!("{again:?}");
    };
    assert_voided_by(&voided, household.alex, &original.version);
    assert_eq!(
        app.correct_opening_balance(
            household.sam,
            corrected_start(&original, october(1), "40.00")
        )
        .await,
        Err(CorrectOpeningBalanceError::AlreadyVoid { voided })
    );
    assert_eq!(
        app.position(household.wallet, october(5)).await.unwrap(),
        exact("35.00")
    );
}

/// A correction or void of an opening balance names the version it replaces, and is
/// rejected with the account as it is now if that is no longer current (ADR-0031).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_replaced_opening_balance_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let opened = opening(&app, household.wallet).await;
    let current = app
        .correct_opening_balance(
            household.alex,
            corrected_start(&opened, october(1), "25.00"),
        )
        .await
        .unwrap();

    assert_eq!(
        app.correct_opening_balance(household.sam, corrected_start(&opened, october(1), "30.00"))
            .await,
        Err(CorrectOpeningBalanceError::VersionNotCurrent {
            current: Box::new(current.clone())
        })
    );
    assert_eq!(
        app.void_opening_balance(household.sam, void_opening(&opened))
            .await,
        Err(VoidOpeningBalanceError::VersionNotCurrent {
            current: Box::new(current.clone())
        })
    );
    assert_eq!(listed(&app, household.wallet).await, current);

    let nothing = VoidOpeningBalance {
        opening_balance: OpeningBalanceId::from_uuid(uuid::Uuid::from_u128(1)),
        version: 1,
    };
    assert_eq!(
        app.void_opening_balance(household.alex, nothing).await,
        Err(VoidOpeningBalanceError::UnknownOpeningBalance)
    );
}

/// A flow recorded while its account's opening balance is being voided: one of the two is
/// rejected, so no flow is left on an account that is not tracked (ADR-0015, ADR-0051).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_flow_and_a_void_of_the_opening_balance_exclude_each_other(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let original = opening(&app, household.current).await;

    let (flow, void) = tokio::join!(
        app.record_transaction(
            household.alex,
            RecordTransaction {
                valid_time: on(october(14)),
                movements: vec![groceries(&household, "54.20")],
                note: None,
            },
        ),
        app.void_opening_balance(household.sam, void_opening(&original)),
    );

    match (flow, void) {
        (Ok(flow), Err(rejected)) => assert_eq!(
            rejected,
            VoidOpeningBalanceError::InUse {
                transactions: vec![(flow.id, october(14))],
            }
        ),
        (Err(rejected), Ok(_)) => assert_eq!(
            rejected,
            RecordTransactionError::NotTracked {
                at: at(0, End::From),
                account: household.current,
            }
        ),
        other => panic!("not one of each: {other:?}"),
    }
}
