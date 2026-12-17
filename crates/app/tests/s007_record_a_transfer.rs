//! S-007: Record a transfer between own accounts (`docs/story-map.md`), through the
//! application layer (ADR-0034, decision 13), on a fresh database as the application
//! role.
//!
//! Each test names the acceptance criterion it covers, or the ADR or rule it verifies.
//! A transfer names the account it comes from and the account it goes to, a date or an
//! interval, the amount that arrives and an optional fee charged on the account it comes
//! from, naming who charges it (ADR-0071). The rules a transfer shares with money in and
//! out (whole cents, today, an interval's ends) are S-005's and S-006's; here one test
//! checks that a transfer runs them too.
//!
//! In and out and the figures per member are read from the Ledger (`in_and_out_flows`,
//! `member_movements`); no view shows them before S-013 (ADR-0071, Consequences).
//!
//! Today: the support clock says noon UTC on 2026-11-28 and the household's time zone
//! is Asia/Tokyo, so today is 2026-11-28 (ADR-0030).

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use iasion_app::{
    AccountId, AddMember, CounterpartyKind, Fee, FirstSetup, MemberId, MemberMovement, Money,
    Owner, OwnershipShare, PartyId, PgApp, Position, RecordOpeningBalance, RecordTransaction,
    RecordTransactionError, RecordedTransaction, Recording, RegisterAccount, RegisterCounterparty,
    StartingPoint, ValidTime,
};
use jiff::civil::{Date, date};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use support::*;

/// The reference household (`fixtures/README.md`): members Alex and Sam, Example Bank
/// and Corner Grocer, Alex's current account at Example Bank (EUR 1,200.00), Alex's
/// cash wallet (EUR 20.00) and the joint current account at Example Bank (Alex 1/2, Sam
/// 1/2, EUR 2,450.00), each tracked from 2026-10-01.
struct Household {
    alex: MemberId,
    sam: MemberId,
    bank: PartyId,
    grocer: PartyId,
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

/// A transfer of EUR `amount` (a decimal string) from `from` to `to` over `valid_time`,
/// without a fee or a note.
fn transfer(
    from: AccountId,
    to: AccountId,
    valid_time: ValidTime,
    amount: &str,
) -> RecordTransaction {
    RecordTransaction {
        recording: Recording::Transfer {
            from,
            to,
            valid_time,
            amount: amount.parse().unwrap(),
            fee: None,
        },
        note: None,
    }
}

/// `command`, a transfer, with a fee of EUR `amount` charged by `counterparty`.
fn with_fee(
    mut command: RecordTransaction,
    amount: &str,
    counterparty: PartyId,
) -> RecordTransaction {
    let Recording::Transfer { fee, .. } = &mut command.recording else {
        panic!("not a transfer");
    };
    *fee = Some(Fee {
        amount: amount.parse().unwrap(),
        counterparty,
    });
    command
}

fn on(day: Date) -> ValidTime {
    ValidTime::Date(day)
}

fn interval(first: Date, last: Date) -> ValidTime {
    ValidTime::Interval { first, last }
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

fn approximate(amount: &str) -> Option<Position> {
    Some(Position {
        amount: eur(amount),
        approximate: true,
    })
}

/// S-007's cash withdrawal: EUR 200.00 from Alex's current account to Alex's cash
/// wallet at 2026-10-10.
fn withdrawal(household: &Household) -> RecordTransaction {
    transfer(
        household.current,
        household.wallet,
        on(october(10)),
        "200.00",
    )
}

/// The withdrawal with S-007's fee of EUR 2.00, charged by Example Bank.
fn withdrawal_with_fee(household: &Household) -> RecordTransaction {
    with_fee(withdrawal(household), "2.00", household.bank)
}

/// The flows of `transaction` as stored: accounts and amounts, in order.
async fn stored_flows(app: &PgApp, transaction: &RecordedTransaction) -> Vec<(AccountId, Money)> {
    app.transaction(transaction.id)
        .await
        .unwrap()
        .unwrap()
        .flows
        .iter()
        .map(|flow| (flow.account, flow.amount))
        .collect()
}

/// A member's figures for one transaction (ADR-0012, ADR-0018, ADR-0020).
fn movement(
    member: MemberId,
    change: &str,
    in_: &str,
    out: &str,
    between_members: &str,
) -> MemberMovement {
    MemberMovement {
        member: member.party(),
        change: eur(change),
        in_: eur(in_),
        out: eur(out),
        between_members: eur(between_members),
        opening_balances: eur("0.00"),
    }
}

/// The positions of the household's three accounts on `as_of`: nothing written when a
/// transfer is rejected.
async fn positions(app: &PgApp, household: &Household, as_of: Date) -> [Option<Position>; 3] {
    [
        app.position(household.current, as_of).await.unwrap(),
        app.position(household.wallet, as_of).await.unwrap(),
        app.position(household.joint, as_of).await.unwrap(),
    ]
}

fn untouched() -> [Option<Position>; 3] {
    [exact("1200.00"), exact("20.00"), exact("2450.00")]
}

// --- A transfer and its fee -----------------------------------------------------------

/// Given Alex's current account and Alex's cash wallet, when I record a cash withdrawal
/// of EUR 200.00 at 2026-10-10, then it is one transaction with two flows: EUR -200.00
/// on the current account and EUR +200.00 on the wallet.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_withdrawal_is_one_transaction_of_two_flows(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let recorded = app
        .record_transaction(household.alex, withdrawal(&household))
        .await
        .unwrap();

    assert_eq!(recorded.valid_time, on(october(10)));
    assert_eq!(
        stored_flows(&app, &recorded).await,
        vec![
            (household.current, eur("-200.00")),
            (household.wallet, eur("200.00"))
        ]
    );
    assert_eq!(
        app.position(household.current, october(10)).await.unwrap(),
        exact("1000.00")
    );
    assert_eq!(
        app.position(household.wallet, october(10)).await.unwrap(),
        exact("220.00")
    );
    assert_eq!(
        app.position(household.wallet, october(9)).await.unwrap(),
        exact("20.00")
    );
}

/// Given the same withdrawal with a EUR 2.00 fee, when I record it, then it is one
/// transaction with three flows: EUR -202.00 on the current account, EUR +200.00 on the
/// wallet and EUR +2.00 on Example Bank's implicit account (ADR-0071, decision 2).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_withdrawal_with_a_fee_is_one_transaction_of_three_flows(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let banks = implicit_account(&app, household.bank).await;

    let recorded = app
        .record_transaction(household.alex, withdrawal_with_fee(&household))
        .await
        .unwrap();

    assert_eq!(
        stored_flows(&app, &recorded).await,
        vec![
            (household.current, eur("-202.00")),
            (household.wallet, eur("200.00")),
            (banks, eur("2.00")),
        ]
    );
    assert_eq!(
        app.position(household.current, october(10)).await.unwrap(),
        exact("998.00")
    );
    assert_eq!(
        app.position(banks, october(10)).await.unwrap(),
        exact("2.00")
    );
}

/// Given that withdrawal with a fee, when I view household in and out, then only the
/// EUR 2.00 on Example Bank's account appears, as out; the flows on household accounts
/// do not.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn only_the_fee_counts_in_household_in_and_out(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let recorded = app
        .record_transaction(household.alex, withdrawal_with_fee(&household))
        .await
        .unwrap();

    let fee = &recorded.flows[2];
    assert_eq!(fee.amount, eur("2.00"));
    assert_eq!(
        app.in_and_out_flows(recorded.id).await.unwrap(),
        vec![fee.id]
    );
    // Positive on a counterparty's account is out (glossary: In, out), and it is
    // Alex's, whose account paid it (ADR-0018).
    assert_eq!(
        app.member_movements(recorded.id).await.unwrap(),
        vec![movement(household.alex, "-2.00", "0.00", "2.00", "0.00")]
    );
}

/// Without a fee, a transfer counts nowhere in household in and out.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_transfer_without_a_fee_is_neither_in_nor_out(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let recorded = app
        .record_transaction(household.alex, withdrawal(&household))
        .await
        .unwrap();

    assert_eq!(app.in_and_out_flows(recorded.id).await.unwrap(), vec![]);
}

/// Given a transfer of EUR 1,000.00 from Alex's account to the joint 50/50 account, when
/// I view per member, then Alex shows EUR -500.00 and Sam EUR +500.00 under "between
/// members", and neither shows it as in or out (ADR-0012).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_transfer_into_the_joint_account_is_between_members(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let recorded = app
        .record_transaction(
            household.alex,
            transfer(
                household.current,
                household.joint,
                on(october(12)),
                "1000.00",
            ),
        )
        .await
        .unwrap();

    assert_eq!(app.in_and_out_flows(recorded.id).await.unwrap(), vec![]);
    assert_eq!(
        app.member_movements(recorded.id).await.unwrap(),
        vec![
            movement(household.alex, "-500.00", "0.00", "0.00", "-500.00"),
            movement(household.sam, "500.00", "0.00", "0.00", "500.00"),
        ]
    );
}

/// ADR-0071, decision 3: the fee may be charged by any counterparty, such as an ATM
/// operator, not only by the account's institution.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_fee_may_be_charged_by_any_counterparty(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let grocers = implicit_account(&app, household.grocer).await;

    let recorded = app
        .record_transaction(
            household.alex,
            with_fee(withdrawal(&household), "1.50", household.grocer),
        )
        .await
        .unwrap();

    assert_eq!(recorded.flows[2].amount, eur("1.50"));
    assert_eq!(
        stored_flows(&app, &recorded).await[2],
        (grocers, eur("1.50"))
    );
}

/// A transaction may carry a note, a transfer too (S-005; ADR-0061, decision 7).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_transfer_carries_a_note(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let mut command = withdrawal(&household);
    command.note = Some("  Cash for the market ".into());

    let recorded = app
        .record_transaction(household.alex, command)
        .await
        .unwrap();

    assert_eq!(recorded.note.as_deref(), Some("Cash for the market"));
}

// --- Aggregate transfers --------------------------------------------------------------

/// Given Alex's cash withdrawals in October 2026, when I record them as one aggregate
/// transfer of EUR 400.00 from Alex's current account to Alex's cash wallet for
/// 2026-10-01 to 2026-10-31, then it is accepted, and the derived positions of both
/// accounts are approximate as of any date from 2026-10-01 up to, but not including,
/// 2026-10-31 (ADR-0009, ADR-0014).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_aggregate_transfer_makes_both_positions_approximate(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let october = interval(october(1), october(31));

    let recorded = app
        .record_transaction(
            household.alex,
            transfer(household.current, household.wallet, october, "400.00"),
        )
        .await
        .unwrap();

    assert_eq!(recorded.valid_time, october);
    for as_of in [date(2026, 10, 1), date(2026, 10, 15), date(2026, 10, 30)] {
        assert_eq!(
            app.position(household.current, as_of).await.unwrap(),
            approximate("1200.00"),
            "as of {as_of}"
        );
        assert_eq!(
            app.position(household.wallet, as_of).await.unwrap(),
            approximate("20.00"),
            "as of {as_of}"
        );
    }
    assert_eq!(
        app.position(household.current, date(2026, 10, 31))
            .await
            .unwrap(),
        exact("800.00")
    );
    assert_eq!(
        app.position(household.wallet, date(2026, 10, 31))
            .await
            .unwrap(),
        exact("420.00")
    );
}

/// Given that aggregate transfer, when I add a fee of EUR 6.00 charged by Example Bank,
/// then it is one transaction with that interval and three flows: EUR -406.00 on Alex's
/// current account, EUR +400.00 on the wallet and EUR +6.00 on Example Bank's implicit
/// account (ADR-0071).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_aggregate_transfer_may_carry_a_fee(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let banks = implicit_account(&app, household.bank).await;
    let october = interval(october(1), october(31));

    let recorded = app
        .record_transaction(
            household.alex,
            with_fee(
                transfer(household.current, household.wallet, october, "400.00"),
                "6.00",
                household.bank,
            ),
        )
        .await
        .unwrap();

    let stored = app.transaction(recorded.id).await.unwrap().unwrap();
    assert_eq!(stored.valid_time, october);
    assert_eq!(
        stored_flows(&app, &recorded).await,
        vec![
            (household.current, eur("-406.00")),
            (household.wallet, eur("400.00")),
            (banks, eur("6.00")),
        ]
    );
}

// --- Rejected transfers ---------------------------------------------------------------

/// Given a transfer into a household account without an opening balance, when I record
/// it, then it is rejected with a typed error (ADR-0015). The error names the account
/// (ADR-0071, decision 7), and nothing is written.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_transfer_into_an_untracked_account_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let savings = registered(
        &app,
        household.alex,
        "Savings account",
        vec![owner(household.alex.party(), 1, 1)],
        Some(household.bank),
    )
    .await;

    assert_eq!(
        app.record_transaction(
            household.alex,
            transfer(household.current, savings, on(october(10)), "500.00"),
        )
        .await,
        Err(RecordTransactionError::NotTracked { account: savings })
    );
    assert_eq!(
        app.record_transaction(
            household.alex,
            transfer(savings, household.current, on(october(10)), "500.00"),
        )
        .await,
        Err(RecordTransactionError::NotTracked { account: savings })
    );
    assert_eq!(positions(&app, &household, today()).await, untouched());
}

/// Given Alex's current account, when I record a transfer from it to itself, then it is
/// rejected with a typed error (ADR-0071, decision 6).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_transfer_to_the_same_account_is_rejected(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    for command in [
        transfer(
            household.current,
            household.current,
            on(october(10)),
            "200.00",
        ),
        with_fee(
            transfer(
                household.current,
                household.current,
                on(october(10)),
                "200.00",
            ),
            "2.00",
            household.bank,
        ),
    ] {
        assert_eq!(
            app.record_transaction(household.alex, command).await,
            Err(RecordTransactionError::SameAccount)
        );
    }
    assert_eq!(positions(&app, &household, today()).await, untouched());
}

/// ADR-0071, decision 5: the valid time is after both opening balances. A date on or
/// before the opening balance of the account it goes to is rejected, naming that
/// account and its opening balance; the account it comes from is checked first.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_date_before_either_opening_balance_is_rejected_naming_the_account(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    // Sam's cash wallet, tracked from 2026-10-15: its opening balance is at the end of
    // 2026-10-14.
    let sams_wallet = tracked(
        &app,
        household.alex,
        "Sam's cash wallet",
        vec![owner(household.sam.party(), 1, 1)],
        None,
        october(15),
        "0.00",
    )
    .await;

    assert_eq!(
        app.record_transaction(
            household.alex,
            transfer(household.joint, sams_wallet, on(october(14)), "100.00"),
        )
        .await,
        Err(RecordTransactionError::BeforeOpeningBalance {
            account: sams_wallet,
            opening_balance: october(14),
        })
    );
    assert_eq!(
        app.record_transaction(
            household.alex,
            transfer(sams_wallet, household.joint, on(october(10)), "100.00"),
        )
        .await,
        Err(RecordTransactionError::BeforeOpeningBalance {
            account: sams_wallet,
            opening_balance: october(14),
        })
    );
    // An interval starting before it is rejected the same way (ADR-0065, decision 6).
    assert_eq!(
        app.record_transaction(
            household.alex,
            transfer(
                household.joint,
                sams_wallet,
                interval(october(1), october(31)),
                "100.00"
            ),
        )
        .await,
        Err(RecordTransactionError::BeforeOpeningBalance {
            account: sams_wallet,
            opening_balance: october(14),
        })
    );
    // Both accounts' first days passed, it is accepted.
    app.record_transaction(
        household.alex,
        transfer(household.joint, sams_wallet, on(october(15)), "100.00"),
    )
    .await
    .unwrap();
    // The account it comes from first: both before their opening balances.
    assert_eq!(
        app.record_transaction(
            household.alex,
            transfer(
                household.joint,
                sams_wallet,
                on(date(2026, 9, 30)),
                "100.00"
            ),
        )
        .await,
        Err(RecordTransactionError::BeforeOpeningBalance {
            account: household.joint,
            opening_balance: date(2026, 9, 30),
        })
    );
}

/// ADR-0071, decision 1 and 7: both accounts are registered accounts that exist; the
/// error names the one it is about.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn both_accounts_are_registered_accounts(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let banks = implicit_account(&app, household.bank).await;
    let unknown = AccountId::from_uuid(uuid::Uuid::from_u128(
        0x0199_0000_0000_7000_8000_0000_0000_00ff,
    ));

    for (command, error) in [
        (
            transfer(household.current, unknown, on(october(10)), "200.00"),
            RecordTransactionError::UnknownAccount { account: unknown },
        ),
        (
            transfer(unknown, household.wallet, on(october(10)), "200.00"),
            RecordTransactionError::UnknownAccount { account: unknown },
        ),
        (
            transfer(household.current, banks, on(october(10)), "200.00"),
            RecordTransactionError::ImplicitAccount { account: banks },
        ),
        (
            transfer(banks, household.wallet, on(october(10)), "200.00"),
            RecordTransactionError::ImplicitAccount { account: banks },
        ),
    ] {
        assert_eq!(
            app.record_transaction(household.alex, command).await,
            Err(error.clone()),
            "{error:?}"
        );
    }
    assert_eq!(positions(&app, &household, today()).await, untouched());
}

/// ADR-0071, decision 3: the fee's counterparty is checked as money out's is: a member
/// or a system party is not one, and an unknown party is rejected.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_fee_names_a_counterparty(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let opening_party = app.household().await.unwrap().unwrap().opening_party;
    let unknown = PartyId::from_uuid(uuid::Uuid::from_u128(
        0x0199_0000_0000_7000_8000_0000_0000_00ee,
    ));

    for (charged_by, error) in [
        (
            household.sam.party(),
            RecordTransactionError::NotACounterparty,
        ),
        (opening_party, RecordTransactionError::NotACounterparty),
        (unknown, RecordTransactionError::UnknownParty),
    ] {
        assert_eq!(
            app.record_transaction(
                household.alex,
                with_fee(withdrawal(&household), "2.00", charged_by)
            )
            .await,
            Err(error.clone()),
            "{error:?}"
        );
    }
    assert_eq!(positions(&app, &household, today()).await, untouched());
}

/// ADR-0071, decision 3: the fee's amount follows the amount's rules, and says it is
/// the fee's (decision 7).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_fees_amount_follows_the_amounts_rules(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    for (fee, error) in [
        ("0.00", RecordTransactionError::ZeroFee),
        ("-2.00", RecordTransactionError::NegativeFee),
        ("2.005", RecordTransactionError::FeeNotWholeMinorUnits),
        ("1000000000000000000", RecordTransactionError::FeeOutOfRange),
    ] {
        assert_eq!(
            app.record_transaction(
                household.alex,
                with_fee(withdrawal(&household), fee, household.bank)
            )
            .await,
            Err(error.clone()),
            "fee {fee}"
        );
    }
    assert_eq!(positions(&app, &household, today()).await, untouched());
}

/// A transfer runs the checks of money in and out (S-005, S-006): the amount, today and
/// the interval's ends.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_transfer_runs_the_checks_of_money_in_and_out(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let (current, wallet) = (household.current, household.wallet);

    for (command, error) in [
        (
            transfer(current, wallet, on(october(10)), "0.00"),
            RecordTransactionError::ZeroAmount,
        ),
        (
            transfer(current, wallet, on(october(10)), "-200.00"),
            RecordTransactionError::NegativeAmount,
        ),
        (
            transfer(current, wallet, on(october(10)), "200.001"),
            RecordTransactionError::NotWholeMinorUnits,
        ),
        (
            transfer(current, wallet, on(date(2026, 11, 29)), "200.00"),
            RecordTransactionError::AfterToday { today: today() },
        ),
        (
            transfer(current, wallet, interval(october(31), october(1)), "200.00"),
            RecordTransactionError::EndsBeforeItStarts,
        ),
    ] {
        assert_eq!(
            app.record_transaction(household.alex, command).await,
            Err(error.clone()),
            "{error:?}"
        );
    }
    assert_eq!(positions(&app, &household, today()).await, untouched());
}

/// The order of the checks (crates/ledger/SPEC.md): the amount, the fee's amount, the
/// two accounts, that they differ, the fee's counterparty, then the dates.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_checks_run_in_order(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let unknown = AccountId::from_uuid(uuid::Uuid::from_u128(
        0x0199_0000_0000_7000_8000_0000_0000_00ff,
    ));
    let after_today = on(date(2026, 12, 1));
    let sam = household.sam.party();

    for (command, error) in [
        (
            with_fee(transfer(unknown, unknown, after_today, "0.00"), "0.00", sam),
            RecordTransactionError::ZeroAmount,
        ),
        (
            with_fee(
                transfer(unknown, unknown, after_today, "200.00"),
                "0.00",
                sam,
            ),
            RecordTransactionError::ZeroFee,
        ),
        (
            with_fee(
                transfer(unknown, unknown, after_today, "200.00"),
                "2.00",
                sam,
            ),
            RecordTransactionError::UnknownAccount { account: unknown },
        ),
        (
            with_fee(
                transfer(household.current, household.current, after_today, "200.00"),
                "2.00",
                sam,
            ),
            RecordTransactionError::SameAccount,
        ),
        (
            with_fee(
                transfer(household.current, household.wallet, after_today, "200.00"),
                "2.00",
                sam,
            ),
            RecordTransactionError::NotACounterparty,
        ),
        (
            with_fee(
                transfer(household.current, household.wallet, after_today, "200.00"),
                "2.00",
                household.bank,
            ),
            RecordTransactionError::AfterToday { today: today() },
        ),
    ] {
        assert_eq!(
            app.record_transaction(household.alex, command).await,
            Err(error.clone()),
            "{error:?}"
        );
    }
}
