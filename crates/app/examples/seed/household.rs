//! The reference household (`fixtures/README.md`) with three full months of flows and the
//! month still running, through the application layer, so that every rule holds for it.
//!
//! The dates follow today. Everything else is the same on every run. A story that adds
//! something to record adds it here.

#![allow(
    clippy::inconsistent_digit_grouping,
    reason = "amounts are cents, written as euros and cents: 54_20 is 54.20"
)]

use std::fmt::Debug;

use iasion_app::{
    AccountId, AddMember, CorrectTransaction, CorrectedFlow, CounterpartyKind, Endpoint,
    EnteredFlow, FirstSetup, FirstSetupError, MemberId, Owner, OwnershipShare, PartyId, PgApp,
    RecordTransaction, RecordedTransaction, RegisterAccount, RegisterCounterparty, StartingPoint,
    Unit, ValidTime, VoidTransaction,
};
use jiff::ToSpan;
use jiff::civil::Date;
use rust_decimal::Decimal;

/// How many full months come before the one still running.
const FULL_MONTHS: i32 = 3;

/// UTC, so that today is what the clock says nearly everywhere someone develops.
const TIME_ZONE: &str = "UTC";

struct Household {
    alex: MemberId,
    sam: MemberId,
    acme: PartyId,
    grocer: PartyId,
    grocery_merchants: PartyId,
    bank: PartyId,
    tax_office: PartyId,
    robin: PartyId,
    energy: PartyId,
    noodle_bar: PartyId,
    transit: PartyId,
    joint: AccountId,
    alexs: AccountId,
    sams: AccountId,
    wallet: AccountId,
    mortgage: AccountId,
}

/// A transaction to record, and who records it.
struct Entry {
    by: MemberId,
    transaction: RecordTransaction,
}

/// Seeds an empty database and says what is in it now. The first member signs in with
/// `setup_email`.
pub async fn seed(app: &PgApp, setup_email: &str) -> Result<String, String> {
    let alex = app
        .first_setup(
            setup_email.to_owned(),
            FirstSetup {
                member_name: "Alex".into(),
                time_zone: TIME_ZONE.into(),
                currency: "EUR".into(),
            },
        )
        .await
        .map_err(|error| match error {
            FirstSetupError::HouseholdExists => {
                "the database holds a household already; `./dev seed --wipe` replaces it".into()
            }
            error => failed("first setup")(error),
        })?;
    let today = app
        .today()
        .await
        .map_err(failed("today"))?
        .ok_or("no household after first setup")?;
    let start = today
        .first_of_month()
        .checked_sub(FULL_MONTHS.months())
        .map_err(failed("the first day"))?;

    let household = register(app, alex, start).await?;
    correct_and_void(app, &household, start).await?;

    let mut entries = Vec::new();
    for index in 0..=FULL_MONTHS {
        let first = start
            .checked_add(index.months())
            .map_err(failed("a month"))?;
        entries.extend(month(&household, first, index as usize)?);
    }
    // In the order they happened, as someone keeping up would enter them, so that the
    // latest ones are the last recorded.
    entries.retain(|entry| entry.transaction.valid_time.last() <= today);
    entries.sort_by_key(|entry| entry.transaction.valid_time.last());
    // And the one that was corrected.
    let recorded = entries.len() + 1;
    for entry in entries {
        record(app, entry).await?;
    }
    Ok(format!(
        "Alex and Sam, 6 accounts and {recorded} transactions from {start} to {today}; you are \
         signed in as Alex"
    ))
}

async fn register(app: &PgApp, alex: MemberId, start: Date) -> Result<Household, String> {
    let sam = app
        .add_member(
            alex,
            AddMember {
                name: "Sam".into(),
                despite_same_name: false,
            },
        )
        .await
        .map_err(failed("Sam"))?;

    let party = async |name: &str, kind| {
        app.register_counterparty(
            alex,
            RegisterCounterparty {
                name: name.into(),
                kind,
                despite_same_name: false,
            },
        )
        .await
        .map_err(failed(name))
    };
    let acme = party("ACME GmbH", CounterpartyKind::LegalEntity).await?;
    let grocer = party("Corner Grocer", CounterpartyKind::LegalEntity).await?;
    let grocery_merchants = party("Grocery merchants", CounterpartyKind::Aggregate).await?;
    let bank = party("Example Bank", CounterpartyKind::Institution).await?;
    let tax_office = party("Tax office", CounterpartyKind::PublicBody).await?;
    let robin = party("Robin", CounterpartyKind::NaturalPerson).await?;
    let energy = party("Example Energy", CounterpartyKind::LegalEntity).await?;
    let noodle_bar = party("Noodle Bar", CounterpartyKind::LegalEntity).await?;
    let transit = party("Example Transit", CounterpartyKind::LegalEntity).await?;

    let half = OwnershipShare::new(1, 2).ok_or("half a share")?;
    let owners = |members: &[MemberId], share| {
        members
            .iter()
            .map(|member| Owner {
                party: member.party(),
                share,
            })
            .collect::<Vec<_>>()
    };
    let account = async |name: &str, owners, institution, balance: Option<i64>| {
        app.register_account(
            alex,
            RegisterAccount {
                name: name.into(),
                owners,
                institution,
                despite_same_name: false,
                starting_point: balance.map(|cents| StartingPoint {
                    first_day: start,
                    balance: euros(cents),
                    unit: Unit::Eur,
                }),
            },
        )
        .await
        .map_err(failed(name))
    };
    let both = || owners(&[alex, sam], half);
    let only = |member| owners(&[member], OwnershipShare::WHOLE);
    let joint = account("Joint current account", both(), Some(bank), Some(2_450_00)).await?;
    let alexs = account(
        "Alex's current account",
        only(alex),
        Some(bank),
        Some(1_840_00),
    )
    .await?;
    let sams = account(
        "Sam's current account",
        only(sam),
        Some(bank),
        Some(1_320_00),
    )
    .await?;
    let wallet = account("Alex's cash wallet", only(alex), None, Some(60_00)).await?;
    // Not tracked, so that something is unknown.
    account("Sam's cash wallet", only(sam), None, None).await?;
    let mortgage = account("Mortgage", both(), Some(bank), Some(-182_000_00)).await?;

    Ok(Household {
        alex,
        sam,
        acme,
        grocer,
        grocery_merchants,
        bank,
        tax_office,
        robin,
        energy,
        noodle_bar,
        transit,
        joint,
        alexs,
        sams,
        wallet,
        mortgage,
    })
}

/// What happens in the month that starts on `first`, the `index`th from 0. Amounts that
/// differ between months are taken in turn from a list.
fn month(h: &Household, first: Date, index: usize) -> Result<Vec<Entry>, String> {
    use Endpoint::{Account, Counterparty};

    let day = |day: i8| {
        first
            .with()
            .day(day)
            .build()
            .map(ValidTime::Date)
            .map_err(failed("a day"))
    };
    let turn = |cents: [i64; 4]| cents[index % cents.len()];
    let (joint, alexs, sams, wallet) = (
        Account(h.joint),
        Account(h.alexs),
        Account(h.sams),
        Account(h.wallet),
    );
    let (grocer, bank, noodle_bar) = (
        Counterparty(h.grocer),
        Counterparty(h.bank),
        Counterparty(h.noodle_bar),
    );

    let mut entries = vec![
        entry(h.alex, day(1)?, &[(alexs, joint, 1_400_00)], None),
        entry(h.sam, day(1)?, &[(sams, joint, 1_000_00)], None),
        entry(
            h.alex,
            day(2)?,
            &[(joint, Counterparty(h.robin), 980_00)],
            Some("Rent"),
        ),
        entry(
            h.alex,
            day(3)?,
            &[(alexs, Counterparty(h.transit), 49_00)],
            None,
        ),
        entry(
            h.alex,
            day(5)?,
            &[(joint, Counterparty(h.energy), 84_00)],
            None,
        ),
        entry(
            h.alex,
            day(8)?,
            &[(alexs, wallet, 100_00), (alexs, bank, 2_00)],
            Some("Another bank's cash machine"),
        ),
        entry(
            h.alex,
            day(9)?,
            &[(wallet, noodle_bar, turn([18_50, 21_00, 16_80, 24_30]))],
            None,
        ),
        // Principal and interest.
        entry(
            h.alex,
            day(15)?,
            &[
                (
                    joint,
                    Account(h.mortgage),
                    turn([298_00, 299_00, 300_00, 301_00]),
                ),
                (joint, bank, turn([322_00, 321_00, 320_00, 319_00])),
            ],
            None,
        ),
        entry(
            h.sam,
            day(20)?,
            &[(sams, noodle_bar, turn([31_40, 27_90, 35_20, 29_60]))],
            None,
        ),
        // The full salary, then what was withheld from it as tax.
        entry(
            h.alex,
            day(28)?,
            &[
                (Counterparty(h.acme), alexs, 3_200_00),
                (alexs, Counterparty(h.tax_office), 800_00),
            ],
            None,
        ),
        entry(
            h.sam,
            day(28)?,
            &[(Counterparty(h.acme), sams, 1_950_00)],
            None,
        ),
        // What nobody kept receipts for, as one flow over the month.
        entry(
            h.alex,
            ValidTime::Interval {
                first,
                last: first.last_of_month(),
            },
            &[(
                joint,
                Counterparty(h.grocery_merchants),
                turn([212_00, 187_50, 240_00, 205_00]),
            )],
            None,
        ),
    ];
    for (on, cents) in [
        (4, turn([54_20, 61_75, 48_90, 57_30])),
        (11, turn([38_15, 42_60, 71_05, 39_80])),
        (18, turn([66_40, 35_25, 52_10, 44_95])),
        (26, turn([47_85, 58_00, 33_70, 62_20])),
    ] {
        entries.push(entry(h.sam, day(on)?, &[(joint, grocer, cents)], None));
    }
    if index == 1 {
        entries.push(entry(
            h.alex,
            day(13)?,
            &[(grocer, joint, 12_30)],
            Some("Refund for the coffee machine filters that were the wrong size, both packs"),
        ));
    }
    Ok(entries)
}

/// A transaction that was corrected, and one that was void again, on the first days.
async fn correct_and_void(app: &PgApp, h: &Household, start: Date) -> Result<(), String> {
    let grocer = Endpoint::Counterparty(h.grocer);
    let joint = Endpoint::Account(h.joint);
    let on = ValidTime::Date(start);

    let wrong = record(app, entry(h.alex, on, &[(joint, grocer, 23_10)], None)).await?;
    let flow = wrong.flows.first().ok_or("a transaction without a flow")?;
    app.correct_transaction(
        h.alex,
        CorrectTransaction {
            transaction: wrong.id,
            version: wrong.version.number,
            valid_time: on,
            flows: vec![CorrectedFlow {
                flow: EnteredFlow {
                    from: joint,
                    to: grocer,
                    amount: euros(32_10),
                    unit: Unit::Eur,
                },
                continues: Some(flow.id),
            }],
            note: Some("Two digits swapped at first".into()),
        },
    )
    .await
    .map_err(failed("the correction"))?;

    let twice = record(app, entry(h.alex, on, &[(joint, grocer, 32_10)], None)).await?;
    app.void_transaction(
        h.alex,
        VoidTransaction {
            transaction: twice.id,
            version: twice.version.number,
        },
    )
    .await
    .map_err(failed("the void"))
}

fn entry(
    by: MemberId,
    valid_time: ValidTime,
    flows: &[(Endpoint, Endpoint, i64)],
    note: Option<&str>,
) -> Entry {
    Entry {
        by,
        transaction: RecordTransaction {
            valid_time,
            flows: flows
                .iter()
                .map(|&(from, to, cents)| EnteredFlow {
                    from,
                    to,
                    amount: euros(cents),
                    unit: Unit::Eur,
                })
                .collect(),
            note: note.map(Into::into),
        },
    }
}

async fn record(app: &PgApp, entry: Entry) -> Result<RecordedTransaction, String> {
    let on = entry.transaction.valid_time.last();
    app.record_transaction(entry.by, entry.transaction)
        .await
        .map_err(failed(&format!("a transaction on {on}")))
}

fn euros(cents: i64) -> Decimal {
    Decimal::new(cents, 2)
}

/// Says what failed. An error here means that the seed breaks a rule, or that the database
/// is gone.
fn failed<E: Debug>(what: &str) -> impl Fn(E) -> String {
    let what = what.to_owned();
    move |error| format!("{what}: {error:?}")
}
