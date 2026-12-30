//! S-005: Record income (`docs/stories/s-005-record-income.md`), through the
//! application layer (ADR-0034, decision 13), on a fresh database as the application
//! role.
//!
//! Each test names the acceptance criterion it covers, or the ADR or rule it verifies.
//! Money in is a flow from a counterparty to a household account, with an amount without a
//! sign (ADR-0013). The rules every flow follows are tested here too, since S-005 is the
//! first story that records one: a household account on at least one side, amounts withheld
//! recorded in full, and positions that sum to zero over all accounts.
//!
//! Today: the support clock says noon UTC on 2026-11-28 and the household's time zone
//! is Asia/Tokyo, so today is 2026-11-28 (ADR-0030), unless a test sets the clock.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use iasion_app::{
    AccountId, AddMember, CounterpartyKind, Direction, End, Endpoint, EnteredFlow, FirstSetup,
    MemberId, Money, Owner, OwnershipShare, PartyId, PgApp, Place, RecordOpeningBalance,
    RecordTransaction, RecordTransactionError, RegisterAccount, RegisterCounterparty,
    StartingPoint, TransactionAccount, Unit, ValidTime,
};
use jiff::Timestamp;
use jiff::civil::{Date, date};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use support::*;

/// The reference household (`fixtures/README.md`): members Alex and Sam, ACME GmbH,
/// Example Bank, the joint current account (Alex 1/2, Sam 1/2, at Example Bank) with an
/// opening balance of EUR 2,450.00 at the end of 2026-09-30, and Alex's cash wallet
/// without one.
struct Household {
    alex: MemberId,
    sam: MemberId,
    acme: PartyId,
    bank: PartyId,
    joint: AccountId,
    wallet: AccountId,
}

async fn set_up(app: &PgApp) -> Household {
    set_up_in(app, "Asia/Tokyo").await
}

async fn set_up_in(app: &PgApp, time_zone: &str) -> Household {
    let alex = app
        .first_setup(
            SETUP_EMAIL.into(),
            FirstSetup {
                member_name: "Alex".into(),
                time_zone: time_zone.into(),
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
    let acme = counterparty(app, alex, "ACME GmbH", CounterpartyKind::LegalEntity).await;
    let bank = counterparty(app, alex, "Example Bank", CounterpartyKind::Institution).await;
    let joint = register(
        app,
        alex,
        "Joint current account",
        vec![owner(alex.party(), 1, 2), owner(sam.party(), 1, 2)],
        Some(bank),
    )
    .await;
    app.record_opening_balance(
        alex,
        RecordOpeningBalance {
            account: joint,
            // The balance at the end of 2026-09-30: tracked from 2026-10-01 (ADR-0069).
            starting_point: StartingPoint {
                first_day: september_30().tomorrow().unwrap(),
                balance: "2450.00".parse().unwrap(),
                unit: Unit::Eur,
            },
        },
    )
    .await
    .unwrap();
    let wallet = register(
        app,
        alex,
        "Alex's cash wallet",
        vec![owner(alex.party(), 1, 1)],
        None,
    )
    .await;
    Household {
        alex,
        sam,
        acme,
        bank,
        joint,
        wallet,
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

async fn register(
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

/// The implicit account of `party`: exactly one for a party outside the boundary
/// (ADR-0013).
async fn implicit_account(app: &PgApp, party: PartyId) -> AccountId {
    let accounts = app.implicit_accounts(party).await.unwrap();
    assert_eq!(accounts.len(), 1);
    accounts[0].id
}

fn eur(text: &str) -> Money {
    Money::eur(text.parse().unwrap()).unwrap()
}

/// Money in of EUR `amount` (a decimal string) from `counterparty` into `account` at
/// `date`, without a note.
fn money_in(
    account: AccountId,
    counterparty: PartyId,
    date: Date,
    amount: &str,
) -> RecordTransaction {
    RecordTransaction {
        valid_time: ValidTime::Date(date),
        flows: vec![EnteredFlow {
            from: Endpoint::Counterparty(counterparty),
            to: Endpoint::Account(account),
            // A decimal (ADR-0033, decision 11), inferred from the command's field type:
            // iasion-app does not depend on rust_decimal directly.
            amount: amount.parse().unwrap(),
            unit: Unit::Eur,
        }],
        note: None,
    }
}

/// Where money in names its account: its one flow's `to`.
const ACCOUNT: Place = Place {
    flow: 0,
    end: End::To,
};

/// Where money in names its counterparty: its one flow's `from`.
const COUNTERPARTY: Place = Place {
    flow: 0,
    end: End::From,
};

/// S-005's salary: EUR 3,800.00 from ACME GmbH into the joint current account at
/// 2026-10-28.
fn salary(household: &Household) -> RecordTransaction {
    money_in(household.joint, household.acme, october_28(), "3800.00")
}

fn with_note(mut command: RecordTransaction, note: &str) -> RecordTransaction {
    command.note = Some(note.into());
    command
}

/// The opening balance of the criteria: EUR 2,450.00 at the end of 2026-09-30.
fn september_30() -> Date {
    date(2026, 9, 30)
}

/// The date of S-005's salary.
fn october_28() -> Date {
    date(2026, 10, 28)
}

/// Today with the support clock in Asia/Tokyo.
fn today() -> Date {
    date(2026, 11, 28)
}

/// 03:00 UTC on 2026-10-28 is noon in Asia/Tokyo: today is 2026-10-28, as in S-005's
/// criterion on dates after today.
fn morning_of_october_28() -> Timestamp {
    instant("2026-10-28T03:00:00Z")
}

/// The joint current account holds `joint` and ACME GmbH's implicit account `acme` as
/// of today: a rejected recording wrote nothing.
async fn assert_positions(app: &PgApp, household: &Household, joint: &str, acme: &str) {
    assert_eq!(
        app.derived_position(household.joint, today())
            .await
            .unwrap(),
        Some(eur(joint))
    );
    let acmes = implicit_account(app, household.acme).await;
    assert_eq!(
        app.derived_position(acmes, today()).await.unwrap(),
        Some(eur(acme))
    );
}

// --- Recording ----------------------------------------------------------------------

/// Given an account with an opening balance at 2026-09-30 and employer party "ACME
/// GmbH", when I record income of EUR 3,800.00 from ACME GmbH into the account at
/// 2026-10-28, then one transaction is stored with one flow of EUR 3,800.00 from ACME GmbH
/// to the account, and the derived position at 2026-10-28 has increased by EUR 3,800.00.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn money_in_is_one_flow_that_raises_the_position(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let acmes = implicit_account(&app, household.acme).await;

    let recorded = app
        .record_transaction(household.alex, salary(&household))
        .await
        .unwrap();

    let stored = app.transaction(recorded.id).await.unwrap().unwrap();
    assert_eq!(stored.valid_time, ValidTime::Date(october_28()));
    let flows: Vec<(AccountId, AccountId, Money)> = stored
        .flows
        .iter()
        .map(|flow| (flow.from, flow.to, flow.amount))
        .collect();
    assert_eq!(flows, vec![(acmes, household.joint, eur("3800.00"))]);
    assert_eq!(
        app.derived_position(household.joint, date(2026, 10, 27))
            .await
            .unwrap(),
        Some(eur("2450.00"))
    );
    assert_eq!(
        app.derived_position(household.joint, october_28())
            .await
            .unwrap(),
        Some(eur("6250.00"))
    );
    assert_eq!(
        app.derived_position(acmes, october_28()).await.unwrap(),
        Some(eur("-3800.00"))
    );
}

/// The answer names both sides of the flow, the counterparty's account by its party
/// (ADR-0061, decision 5), and the flow counts as in (ADR-0013, decision 7).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn both_sides_are_named_and_the_flow_counts_as_in(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let acmes = implicit_account(&app, household.acme).await;

    let recorded = app
        .record_transaction(household.alex, salary(&household))
        .await
        .unwrap();

    assert_eq!(recorded.flows.len(), 1);
    let flow = &recorded.flows[0];
    assert_eq!(
        flow.from,
        TransactionAccount::Implicit {
            id: acmes,
            party: household.acme,
            name: Some("ACME GmbH".into()),
        }
    );
    assert_eq!(
        flow.to,
        TransactionAccount::Registered {
            id: household.joint,
            name: "Joint current account".into(),
        }
    );
    assert_eq!(flow.amount, eur("3800.00"));
    // The answer is the transaction as stored: the same flow, with the same ID.
    let stored = app.transaction(recorded.id).await.unwrap().unwrap();
    assert_eq!(stored.flows.len(), 1);
    assert_eq!(stored.flows[0].id, flow.id);
    assert_eq!(
        app.in_and_out_flows(recorded.id).await.unwrap(),
        vec![(flow.id, Direction::In)]
    );
}

/// Given any recorded transactions, then what one account gains another loses: the
/// positions of all accounts, implicit ones included, sum to zero (ADR-0013, decision 4).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_positions_of_all_accounts_sum_to_zero(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let opening_party = app.household().await.unwrap().unwrap().opening_party;
    app.record_transaction(household.alex, salary(&household))
        .await
        .unwrap();
    app.record_transaction(
        household.sam,
        RecordTransaction {
            valid_time: ValidTime::Date(october_28()),
            flows: vec![EnteredFlow {
                from: Endpoint::Account(household.joint),
                to: Endpoint::Counterparty(household.bank),
                amount: "4.90".parse().unwrap(),
                unit: Unit::Eur,
            }],
            note: None,
        },
    )
    .await
    .unwrap();

    let mut positions = vec![household.joint];
    for party in [household.acme, household.bank, opening_party] {
        positions.push(implicit_account(&app, party).await);
    }
    let mut held = Vec::new();
    for account in positions {
        held.push(
            app.derived_position(account, today())
                .await
                .unwrap()
                .unwrap(),
        );
    }

    assert_eq!(
        held,
        vec![
            eur("6245.10"),
            eur("-3800.00"),
            eur("4.90"),
            eur("-2450.00")
        ]
    );
    assert_eq!(Money::total(iasion_app::Unit::Eur, &held), eur("0.00"));
}

/// Given a salary of EUR 4,000.00 from ACME GmbH of which EUR 1,000.00 is withheld for
/// "Tax office", when I record both flows in one transaction, then the position increases
/// by EUR 3,000.00, the first flow counts as in and the second as out (ADR-0013,
/// decision 6).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_salary_with_tax_withheld_is_recorded_in_full(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let tax_office = app
        .register_counterparty(
            household.alex,
            RegisterCounterparty {
                name: "Tax office".into(),
                kind: CounterpartyKind::PublicBody,
                despite_same_name: false,
            },
        )
        .await
        .unwrap();
    let mut command = money_in(household.joint, household.acme, october_28(), "4000.00");
    command.flows.push(EnteredFlow {
        from: Endpoint::Account(household.joint),
        to: Endpoint::Counterparty(tax_office),
        amount: "1000.00".parse().unwrap(),
        unit: Unit::Eur,
    });

    let recorded = app
        .record_transaction(household.alex, command)
        .await
        .unwrap();

    assert_eq!(
        app.derived_position(household.joint, october_28())
            .await
            .unwrap(),
        Some(eur("5450.00"))
    );
    assert_eq!(
        app.in_and_out_flows(recorded.id).await.unwrap(),
        vec![
            (recorded.flows[0].id, Direction::In),
            (recorded.flows[1].id, Direction::Out),
        ]
    );
    assert_eq!(recorded.flows[0].amount, eur("4000.00"));
    assert_eq!(recorded.flows[1].amount, eur("1000.00"));
}

/// Given a flow between two counterparties, when I record it, then it is rejected with a
/// typed error naming the flow, and nothing is written, also when another flow of the
/// transaction is on a household account (ADR-0013, decision 6).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_flow_between_two_counterparties_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let outside = || EnteredFlow {
        from: Endpoint::Counterparty(household.acme),
        to: Endpoint::Counterparty(household.bank),
        amount: "1000.00".parse().unwrap(),
        unit: Unit::Eur,
    };
    let alone = RecordTransaction {
        flows: vec![outside()],
        ..salary(&household)
    };
    let mut beside = salary(&household);
    beside.flows.push(outside());

    for (command, flow) in [(alone, 0), (beside, 1)] {
        assert_eq!(
            app.record_transaction(household.alex, command).await,
            Err(RecordTransactionError::NoHouseholdAccount { flow })
        );
    }
    assert_positions(&app, &household, "2450.00", "0.00").await;
}

/// Given any recorded transaction, then it carries a valid time (the date entered) and
/// a recorded time (when it was saved): the database transaction's timestamp
/// (ADR-0033, decision 10), so between the moments before and after the command, in
/// its first version, with the acting member (ADR-0010, ADR-0028).
#[sqlx::test(migrations = "../migrations/migrations")]
// The recorded time is the database's, not the app clock's: the test reads the real
// clock to bound it.
#[allow(clippy::disallowed_methods)]
async fn a_transaction_carries_its_valid_time_and_recorded_time(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let before = Timestamp::now();
    let recorded = app
        .record_transaction(household.sam, salary(&household))
        .await
        .unwrap();
    let after = Timestamp::now();

    assert_eq!(recorded.valid_time, ValidTime::Date(october_28()));
    assert_eq!(recorded.version.number, 1);
    assert!(
        before <= recorded.version.recorded_at && recorded.version.recorded_at <= after,
        "recorded at {}, not between {before} and {after}",
        recorded.version.recorded_at
    );
    assert_eq!(recorded.version.recorded_by, household.sam);
    let stored = app.transaction(recorded.id).await.unwrap().unwrap();
    assert_eq!(stored.version, recorded.version);
    assert_eq!(stored.valid_time, recorded.valid_time);
}

/// Given a transaction I record, when I add a note such as "October salary, includes
/// bonus", then the note is stored with the transaction.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_note_is_stored_with_the_transaction(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let recorded = app
        .record_transaction(
            household.alex,
            with_note(salary(&household), "October salary, includes bonus"),
        )
        .await
        .unwrap();

    assert_eq!(
        recorded.note.as_deref(),
        Some("October salary, includes bonus")
    );
    let stored = app.transaction(recorded.id).await.unwrap().unwrap();
    assert_eq!(
        stored.note.as_deref(),
        Some("October salary, includes bonus")
    );
}

/// A note is optional: without one, the transaction has none.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_note_is_optional(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let recorded = app
        .record_transaction(household.alex, salary(&household))
        .await
        .unwrap();

    assert_eq!(recorded.note, None);
    let stored = app.transaction(recorded.id).await.unwrap().unwrap();
    assert_eq!(stored.note, None);
}

/// ADR-0061, decision 7: a note is stored trimmed, and otherwise as written, lines
/// and case included; one that is empty after trimming is no note.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_note_is_stored_trimmed_and_an_empty_one_is_none(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let trimmed = app
        .record_transaction(
            household.alex,
            with_note(salary(&household), "  October salary,\nincludes BONUS \t"),
        )
        .await
        .unwrap();
    assert_eq!(
        trimmed.note.as_deref(),
        Some("October salary,\nincludes BONUS")
    );

    for blank in ["", "   ", "\n\t "] {
        let recorded = app
            .record_transaction(household.alex, with_note(salary(&household), blank))
            .await
            .unwrap();
        assert_eq!(recorded.note, None, "note {blank:?}");
        let stored = app.transaction(recorded.id).await.unwrap().unwrap();
        assert_eq!(stored.note, None, "note {blank:?}");
    }
}

/// Recording the same income twice records two transactions: R1 detects no duplicates
/// (S-006), and both count.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn each_recording_is_a_transaction_of_its_own(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let first = app
        .record_transaction(household.alex, salary(&household))
        .await
        .unwrap();
    let second = app
        .record_transaction(household.alex, salary(&household))
        .await
        .unwrap();

    assert_ne!(first.id, second.id);
    assert_positions(&app, &household, "10050.00", "-7600.00").await;
}

/// Money in from each kind of counterparty is accepted: an institution (interest), a
/// public body (a refund), a natural person outside the boundary, and an aggregate
/// party (ADR-0013: every party outside the boundary but a system party).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn money_in_is_accepted_from_any_counterparty(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let tax_office = counterparty(
        &app,
        household.alex,
        "Tax office",
        CounterpartyKind::PublicBody,
    )
    .await;
    let robin = counterparty(
        &app,
        household.alex,
        "Robin",
        CounterpartyKind::NaturalPerson,
    )
    .await;
    let merchants = counterparty(
        &app,
        household.alex,
        "Grocery merchants",
        CounterpartyKind::Aggregate,
    )
    .await;

    for (party, amount) in [
        (household.bank, "1.20"),
        (tax_office, "310.00"),
        (robin, "50.00"),
        (merchants, "4.99"),
    ] {
        let recorded = app
            .record_transaction(
                household.alex,
                money_in(household.joint, party, october_28(), amount),
            )
            .await
            .unwrap();
        assert_eq!(recorded.flows[0].amount, eur(amount));
        let account = implicit_account(&app, party).await;
        assert_eq!(
            app.derived_position(account, today()).await.unwrap(),
            Some(eur(amount).negated())
        );
    }
    assert_eq!(
        app.derived_position(household.joint, today())
            .await
            .unwrap(),
        Some(eur("2816.19"))
    );
}

// --- Dates ----------------------------------------------------------------------------

/// Given an account with an opening balance at 2026-09-30, when I record a flow on it
/// dated 2026-09-30 or earlier, then it is rejected with a typed error naming the
/// opening balance's date (ADR-0014). Nothing is written.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_flow_on_or_before_the_opening_balance_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    for day in [september_30(), date(2026, 9, 29), date(2025, 12, 31)] {
        let rejected = app
            .record_transaction(
                household.alex,
                money_in(household.joint, household.acme, day, "3800.00"),
            )
            .await;
        assert_eq!(
            rejected,
            Err(RecordTransactionError::BeforeOpeningBalance {
                at: ACCOUNT,
                account: household.joint,
                opening_balance: september_30()
            }),
            "dated {day}"
        );
    }
    assert_positions(&app, &household, "2450.00", "0.00").await;
}

/// The day after the opening balance is the first a flow may have (ADR-0014).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_day_after_the_opening_balance_is_accepted(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    app.record_transaction(
        household.alex,
        money_in(
            household.joint,
            household.acme,
            date(2026, 10, 1),
            "3800.00",
        ),
    )
    .await
    .unwrap();

    assert_eq!(
        app.derived_position(household.joint, date(2026, 10, 1))
            .await
            .unwrap(),
        Some(eur("6250.00"))
    );
}

/// Given an account without an opening balance, when I record a flow on it, then it is
/// rejected with a typed error (ADR-0015). Nothing is written.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_flow_on_an_account_without_an_opening_balance_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let rejected = app
        .record_transaction(
            household.alex,
            money_in(household.wallet, household.acme, october_28(), "50.00"),
        )
        .await;

    assert_eq!(
        rejected,
        Err(RecordTransactionError::NotTracked {
            at: ACCOUNT,
            account: household.wallet
        })
    );
    assert_eq!(
        app.derived_position(household.wallet, today())
            .await
            .unwrap(),
        None
    );
    assert_positions(&app, &household, "2450.00", "0.00").await;
}

/// Given today is 2026-10-28 in the household's time zone, when I record a flow dated
/// 2026-10-29, then it is rejected with a typed error naming today: no fact is dated
/// after today (ADR-0030). Today itself is accepted.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_flow_dated_after_today_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app_with(pool, connect, SETUP_EMAIL, morning_of_october_28()).await;
    let household = set_up(&app).await;

    let rejected = app
        .record_transaction(
            household.alex,
            money_in(
                household.joint,
                household.acme,
                date(2026, 10, 29),
                "3800.00",
            ),
        )
        .await;
    assert_eq!(
        rejected,
        Err(RecordTransactionError::AfterToday {
            today: october_28()
        })
    );

    app.record_transaction(household.alex, salary(&household))
        .await
        .unwrap();
}

/// ADR-0030, decision 1: at 20:00 UTC on 2026-10-28 it is already 2026-10-29 in
/// Asia/Tokyo, so 2026-10-29 is today there.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn today_is_in_the_households_time_zone_ahead_of_utc(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app_with(pool, connect, SETUP_EMAIL, instant("2026-10-28T20:00:00Z")).await;
    let household = set_up_in(&app, "Asia/Tokyo").await;

    let recorded = app
        .record_transaction(
            household.alex,
            money_in(
                household.joint,
                household.acme,
                date(2026, 10, 29),
                "3800.00",
            ),
        )
        .await;

    assert!(recorded.is_ok(), "got {recorded:?}");
}

/// ADR-0030, decision 1: at 03:00 UTC on 2026-10-28 it is still 2026-10-27 in
/// America/New_York, so 2026-10-28 is after today.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn today_is_in_the_households_time_zone_behind_utc(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app_with(pool, connect, SETUP_EMAIL, morning_of_october_28()).await;
    let household = set_up_in(&app, "America/New_York").await;

    let rejected = app
        .record_transaction(household.alex, salary(&household))
        .await;

    assert_eq!(
        rejected,
        Err(RecordTransactionError::AfterToday {
            today: date(2026, 10, 27)
        })
    );
}

// --- Amounts --------------------------------------------------------------------------

/// Given an account, when I record a flow of EUR 0.00, then it is rejected with a typed
/// error (ADR-0030). EUR 0 is the same amount.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_zero_amount_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    for amount in ["0.00", "0", "0.0000"] {
        let rejected = app
            .record_transaction(
                household.alex,
                money_in(household.joint, household.acme, october_28(), amount),
            )
            .await;
        assert_eq!(
            rejected,
            Err(RecordTransactionError::ZeroAmount { flow: 0 }),
            "{amount}"
        );
    }
    assert_positions(&app, &household, "2450.00", "0.00").await;
}

/// ADR-0060, decision 3, ADR-0061, decision 3: the amount has no sign; the direction
/// comes from what is recorded. The API never passes a negative amount on; the command
/// still rejects one.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_negative_amount_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let rejected = app
        .record_transaction(
            household.alex,
            money_in(household.joint, household.acme, october_28(), "-3800.00"),
        )
        .await;

    assert_eq!(
        rejected,
        Err(RecordTransactionError::NegativeAmount { flow: 0 })
    );
    assert_positions(&app, &household, "2450.00", "0.00").await;
}

/// ADR-0019, ADR-0033, decision 11: EUR amounts are in whole cents. A fraction of a
/// cent is rejected; trailing zeros are whole cents, stored with two decimals.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_amount_in_fractions_of_a_cent_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let rejected = app
        .record_transaction(
            household.alex,
            money_in(household.joint, household.acme, october_28(), "3800.001"),
        )
        .await;
    assert_eq!(
        rejected,
        Err(RecordTransactionError::NotWholeMinorUnits { flow: 0 })
    );

    let recorded = app
        .record_transaction(
            household.alex,
            money_in(household.joint, household.acme, october_28(), "3800.000"),
        )
        .await
        .unwrap();
    assert_eq!(recorded.flows[0].amount.amount().to_string(), "3800.00");
}

/// `docs/conventions.md`: a recorded amount is below 10^18 in magnitude.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_amount_of_ten_to_the_eighteen_or_more_is_out_of_range(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let rejected = app
        .record_transaction(
            household.alex,
            money_in(
                household.joint,
                household.acme,
                october_28(),
                "1000000000000000000",
            ),
        )
        .await;
    assert_eq!(
        rejected,
        Err(RecordTransactionError::AmountOutOfRange { flow: 0 })
    );

    app.record_transaction(
        household.alex,
        money_in(
            household.joint,
            household.acme,
            october_28(),
            "999999999999999999.99",
        ),
    )
    .await
    .unwrap();
}

// --- Accounts and parties -------------------------------------------------------------

/// The account named is a registered account: no account has an unknown ID.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_unknown_account_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let unknown = AccountId::from_uuid(uuid::Uuid::from_u128(
        0x019acb3e_0000_7000_8000_0000000000ff,
    ));

    let rejected = app
        .record_transaction(
            household.alex,
            money_in(unknown, household.acme, october_28(), "3800.00"),
        )
        .await;

    assert_eq!(
        rejected,
        Err(RecordTransactionError::UnknownAccount {
            at: ACCOUNT,
            account: unknown
        })
    );
}

/// ADR-0061, decision 2: the account is a registered account. A counterparty's
/// implicit account given as the account is rejected; the counterparty is named, and
/// its implicit account found, the other way round.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_implicit_account_as_the_account_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let banks = implicit_account(&app, household.bank).await;
    let opening =
        implicit_account(&app, app.household().await.unwrap().unwrap().opening_party).await;

    for account in [banks, opening] {
        let rejected = app
            .record_transaction(
                household.alex,
                money_in(account, household.acme, october_28(), "3800.00"),
            )
            .await;
        assert_eq!(
            rejected,
            Err(RecordTransactionError::ImplicitAccount {
                at: ACCOUNT,
                account
            })
        );
    }
    assert_positions(&app, &household, "2450.00", "0.00").await;
}

/// The counterparty named is a party: no party has an unknown ID.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_unknown_counterparty_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let unknown = PartyId::from_uuid(uuid::Uuid::from_u128(
        0x019acb3e_0000_7000_8000_0000000000fe,
    ));

    let rejected = app
        .record_transaction(
            household.alex,
            money_in(household.joint, unknown, october_28(), "3800.00"),
        )
        .await;

    assert_eq!(
        rejected,
        Err(RecordTransactionError::UnknownParty {
            at: COUNTERPARTY,
            party: unknown,
        })
    );
}

/// ADR-0061, decision 2: the counterparty is a party outside the boundary that is not a
/// system party. A member is never a counterparty (ADR-0013); the opening party is a
/// system party, never used for real counterparties (glossary: System party).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_member_or_a_system_party_is_not_a_counterparty(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let opening_party = app.household().await.unwrap().unwrap().opening_party;

    for party in [household.sam.party(), household.alex.party(), opening_party] {
        let rejected = app
            .record_transaction(
                household.alex,
                money_in(household.joint, party, october_28(), "3800.00"),
            )
            .await;
        assert_eq!(
            rejected,
            Err(RecordTransactionError::NotACounterparty {
                at: COUNTERPARTY,
                party,
            })
        );
    }
    assert_positions(&app, &household, "2450.00", "0.00").await;
}

/// Before first setup there is no household, no account and no today.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn before_first_setup_the_command_is_unavailable(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let nobody = MemberId::from_party(PartyId::from_uuid(uuid::Uuid::from_u128(
        0x019acb3e_0000_7000_8000_0000000000fe,
    )));
    let account = AccountId::from_uuid(uuid::Uuid::from_u128(
        0x019acb3e_0000_7000_8000_0000000000ff,
    ));
    let party = PartyId::from_uuid(uuid::Uuid::from_u128(
        0x019acb3e_0000_7000_8000_0000000000fd,
    ));

    let rejected = app
        .record_transaction(nobody, money_in(account, party, october_28(), "3800.00"))
        .await;

    assert_eq!(rejected, Err(RecordTransactionError::Unavailable));
}

/// The checks run in order (`crates/ledger/SPEC.md`): the amount (whole
/// cents, the range, zero, the sign), then what the flow names, `from` before `to`
/// (for money in, the counterparty before the account), then the dates (tracked, after
/// the opening balance, not after today), so that a member fixes what they typed before
/// what they chose. Each case but the last breaks two rules and expects the earlier one.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_checks_run_in_order(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let banks = implicit_account(&app, household.bank).await;
    let unknown_account = AccountId::from_uuid(uuid::Uuid::from_u128(
        0x019acb3e_0000_7000_8000_0000000000ff,
    ));
    let unknown_party = PartyId::from_uuid(uuid::Uuid::from_u128(
        0x019acb3e_0000_7000_8000_0000000000fe,
    ));
    let sam = household.sam.party();
    let tomorrow = date(2026, 11, 29);
    let (joint, wallet, acme) = (household.joint, household.wallet, household.acme);

    let cases = [
        (
            money_in(unknown_account, unknown_party, tomorrow, "0.001"),
            RecordTransactionError::NotWholeMinorUnits { flow: 0 },
        ),
        (
            money_in(
                unknown_account,
                unknown_party,
                tomorrow,
                "1000000000000000000",
            ),
            RecordTransactionError::AmountOutOfRange { flow: 0 },
        ),
        (
            money_in(unknown_account, unknown_party, tomorrow, "0.00"),
            RecordTransactionError::ZeroAmount { flow: 0 },
        ),
        (
            money_in(unknown_account, unknown_party, tomorrow, "-1.00"),
            RecordTransactionError::NegativeAmount { flow: 0 },
        ),
        (
            money_in(unknown_account, unknown_party, tomorrow, "3800.00"),
            RecordTransactionError::UnknownParty {
                at: COUNTERPARTY,
                party: unknown_party,
            },
        ),
        (
            money_in(unknown_account, sam, tomorrow, "3800.00"),
            RecordTransactionError::NotACounterparty {
                at: COUNTERPARTY,
                party: sam,
            },
        ),
        (
            money_in(unknown_account, acme, tomorrow, "3800.00"),
            RecordTransactionError::UnknownAccount {
                at: ACCOUNT,
                account: unknown_account,
            },
        ),
        (
            money_in(banks, acme, tomorrow, "3800.00"),
            RecordTransactionError::ImplicitAccount {
                at: ACCOUNT,
                account: banks,
            },
        ),
        (
            money_in(wallet, acme, tomorrow, "3800.00"),
            RecordTransactionError::NotTracked {
                at: ACCOUNT,
                account: wallet,
            },
        ),
        (
            money_in(joint, acme, september_30(), "3800.00"),
            RecordTransactionError::BeforeOpeningBalance {
                at: ACCOUNT,
                account: joint,
                opening_balance: september_30(),
            },
        ),
        (
            money_in(joint, acme, tomorrow, "3800.00"),
            RecordTransactionError::AfterToday { today: today() },
        ),
    ];
    for (command, expected) in cases {
        let rejected = app.record_transaction(household.alex, command).await;
        assert_eq!(rejected, Err(expected));
    }
}

// --- Other facts ----------------------------------------------------------------------

/// A rejected recording writes nothing: no flow on either account, no transaction.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_rejected_recording_writes_nothing(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let accounts = app.accounts().await.unwrap();

    for command in [
        money_in(household.joint, household.acme, october_28(), "0.001"),
        money_in(household.joint, household.acme, october_28(), "0.00"),
        money_in(household.joint, household.acme, september_30(), "3800.00"),
        money_in(
            household.joint,
            household.acme,
            date(2026, 11, 29),
            "3800.00",
        ),
        money_in(
            household.joint,
            household.sam.party(),
            october_28(),
            "3800.00",
        ),
        money_in(household.wallet, household.acme, october_28(), "3800.00"),
    ] {
        assert!(
            app.record_transaction(household.alex, command)
                .await
                .is_err()
        );
    }

    assert_eq!(app.accounts().await.unwrap(), accounts);
    assert_positions(&app, &household, "2450.00", "0.00").await;
}

/// Recording money in changes no party, no account's registration and no opening
/// balance: the accounts list is as before, the opening balance included. Only that the
/// joint account's opening balance can be voided ends with its first flow (ADR-0015,
/// decision 6; S-008).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn recording_money_in_leaves_other_facts_unchanged(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let mut accounts = app.accounts().await.unwrap();
    let counterparties = app.counterparties().await.unwrap();
    let members = app.members().await.unwrap();
    let opening_balance = app.opening_balance(household.joint).await.unwrap();

    app.record_transaction(household.alex, salary(&household))
        .await
        .unwrap();

    let joint = accounts
        .iter_mut()
        .find(|account| account.id == household.joint)
        .unwrap();
    assert!(joint.can_void_opening_balance);
    joint.can_void_opening_balance = false;
    assert_eq!(app.accounts().await.unwrap(), accounts);
    assert_eq!(app.counterparties().await.unwrap(), counterparties);
    assert_eq!(app.members().await.unwrap(), members);
    assert_eq!(
        app.opening_balance(household.joint).await.unwrap(),
        opening_balance
    );
}

/// ADR-0051: recordings on one account run one after the other under its lock; two at
/// once both count, and neither is lost.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn two_concurrent_recordings_on_one_account_both_count(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let (first, second) = tokio::join!(
        app.record_transaction(household.alex, salary(&household)),
        app.record_transaction(
            household.sam,
            money_in(household.joint, household.bank, date(2026, 10, 31), "1.20"),
        ),
    );

    let (first, second) = (first.unwrap(), second.unwrap());
    assert_ne!(first.id, second.id);
    assert_eq!(
        app.derived_position(household.joint, today())
            .await
            .unwrap(),
        Some(eur("6251.20"))
    );
}
