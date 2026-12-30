//! S-003: Register an account (`docs/stories/s-003-register-an-account.md`), through
//! the application layer (ADR-0034, decision 13), on a fresh database as the
//! application role.
//!
//! Each test names the acceptance criterion it covers. Criteria that come from an ADR
//! name it as well. Registering a party from a picker is the frontend's: it uses the
//! commands of S-001 and S-002, covered there. So is the owner picker offering members
//! only (ADR-0056); here, an owner that is not a member is rejected.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use iasion_app::{
    AccountId, AccountInstitution, AccountOwner, AddMember, CounterpartyKind, FirstSetup, MemberId,
    Owner, OwnershipShare, PartyId, PgApp, RegisterAccount, RegisterAccountError,
    RegisterCounterparty,
};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use support::*;

/// The reference household (`fixtures/README.md`): members Alex and Sam, and Example
/// Bank, an institution.
struct Household {
    alex: MemberId,
    sam: MemberId,
    bank: PartyId,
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
    let bank = counterparty(app, alex, "Example Bank", CounterpartyKind::Institution).await;
    Household { alex, sam, bank }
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

fn share(numerator: u64, denominator: u64) -> OwnershipShare {
    OwnershipShare::new(numerator, denominator).unwrap()
}

fn owner(party: PartyId, numerator: u64, denominator: u64) -> Owner {
    Owner {
        party,
        share: share(numerator, denominator),
    }
}

fn account(name: &str, owners: Vec<Owner>, institution: Option<PartyId>) -> RegisterAccount {
    RegisterAccount {
        name: name.into(),
        owners,
        institution,
        despite_same_name: false,
        starting_point: None,
    }
}

/// "Joint current account" at Example Bank, Alex and Sam half each.
fn joint(household: &Household) -> RegisterAccount {
    account(
        "Joint current account",
        vec![
            owner(household.alex.party(), 1, 2),
            owner(household.sam.party(), 1, 2),
        ],
        Some(household.bank),
    )
}

fn alex_wallet(household: &Household) -> RegisterAccount {
    account(
        "Alex's cash wallet",
        vec![owner(household.alex.party(), 1, 1)],
        None,
    )
}

fn ids(accounts: &[iasion_app::RegisteredAccount]) -> Vec<AccountId> {
    accounts.iter().map(|account| account.id).collect()
}

// --- Registering ------------------------------------------------------------------

/// Given members Alex and Sam, when I register a joint current account at a bank with
/// ownership shares 50% and 50%, then the account exists with both owners.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_joint_account_at_a_bank_has_both_owners(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let id = app
        .register_account(household.alex, joint(&household))
        .await
        .unwrap();

    let accounts = app.accounts().await.unwrap();
    assert_eq!(accounts.len(), 1);
    let joint = &accounts[0];
    assert_eq!(joint.id, id);
    assert_eq!(joint.name, "Joint current account");
    assert_eq!(
        joint.owners,
        vec![
            AccountOwner {
                party: household.alex.party(),
                name: "Alex".into(),
                share: share(1, 2),
            },
            AccountOwner {
                party: household.sam.party(),
                name: "Sam".into(),
                share: share(1, 2),
            },
        ]
    );
    assert_eq!(
        joint.institution,
        Some(AccountInstitution {
            party: household.bank,
            name: "Example Bank".into(),
        })
    );
}

/// Given ownership shares that do not sum to 100%, when I register the account, then
/// it is rejected with a typed error naming the actual sum: below and above 1.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn shares_that_do_not_sum_to_one_are_rejected_naming_the_sum(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    for (alex, sam, sum) in [((1, 2), (1, 3), (5, 6)), ((2, 3), (2, 3), (4, 3))] {
        let rejected = app
            .register_account(
                household.alex,
                account(
                    "Joint current account",
                    vec![
                        owner(household.alex.party(), alex.0, alex.1),
                        owner(household.sam.party(), sam.0, sam.1),
                    ],
                    Some(household.bank),
                ),
            )
            .await;

        match rejected {
            Err(RegisterAccountError::SharesDoNotSumToOne { sum: actual }) => {
                assert_eq!((actual.numerator(), actual.denominator()), sum);
            }
            other => panic!("expected the shares to be rejected, got {other:?}"),
        }
    }
    assert!(app.accounts().await.unwrap().is_empty());
}

/// An account without owners: the shares sum to 0, and that is the sum named.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_account_without_owners_is_rejected_as_a_sum_of_zero(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let rejected = app
        .register_account(household.alex, account("Nobody's account", vec![], None))
        .await;

    match rejected {
        Err(RegisterAccountError::SharesDoNotSumToOne { sum }) => {
            assert_eq!((sum.numerator(), sum.denominator()), (0, 1));
        }
        other => panic!("expected the shares to be rejected, got {other:?}"),
    }
    assert!(app.accounts().await.unwrap().is_empty());
}

/// Shares too precise to store are rejected as too precise, rather than with a sum
/// that is not the actual one: here, denominators that do not fit the signed 64 bits
/// they are stored in (ADR-0033, decision 12). Entered as percentages or as 1/n, as the
/// app offers them, they never are.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn shares_too_precise_to_store_are_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let big = u64::MAX;

    let rejected = app
        .register_account(
            household.alex,
            account(
                "Joint savings",
                vec![
                    owner(household.alex.party(), 1, big),
                    owner(household.sam.party(), 1, big - 1),
                ],
                None,
            ),
        )
        .await;

    assert_eq!(rejected, Err(RegisterAccountError::SharesTooPrecise));
}

/// Given members Alex and Sam, when I register an account with ownership shares 1/3
/// and 2/3, then it is accepted: shares are exact fractions that sum to exactly 1
/// (ADR-0019).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn thirds_are_exact_and_accepted(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    app.register_account(
        household.alex,
        account(
            "Joint savings",
            vec![
                owner(household.alex.party(), 1, 3),
                owner(household.sam.party(), 2, 3),
            ],
            Some(household.bank),
        ),
    )
    .await
    .unwrap();

    let accounts = app.accounts().await.unwrap();
    let shares: Vec<(u64, u64)> = accounts[0]
        .owners
        .iter()
        .map(|owner| (owner.share.numerator(), owner.share.denominator()))
        .collect();
    assert_eq!(shares, vec![(1, 3), (2, 3)]);
}

/// Given member Alex, when I register a cash wallet with no institution and Alex as
/// sole owner, then the account exists.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_cash_wallet_has_no_institution_and_one_owner(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let id = app
        .register_account(household.alex, alex_wallet(&household))
        .await
        .unwrap();

    let accounts = app.accounts().await.unwrap();
    assert_eq!(ids(&accounts), vec![id]);
    assert_eq!(accounts[0].name, "Alex's cash wallet");
    assert_eq!(accounts[0].institution, None);
    assert_eq!(
        accounts[0].owners,
        vec![AccountOwner {
            party: household.alex.party(),
            name: "Alex".into(),
            share: OwnershipShare::WHOLE,
        }]
    );
}

/// Given member Alex and party "ACME GmbH", when I register an account with ACME GmbH
/// among its owners, alone or together with Alex, then it is rejected with a typed
/// error: a registered account is owned by members only (ADR-0023, ADR-0056). Together
/// with Alex.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_member_and_a_party_outside_cannot_own_one_account(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let acme = counterparty(
        &app,
        household.alex,
        "ACME GmbH",
        CounterpartyKind::LegalEntity,
    )
    .await;

    let rejected = app
        .register_account(
            household.alex,
            account(
                "Business account",
                vec![owner(household.alex.party(), 1, 2), owner(acme, 1, 2)],
                Some(household.bank),
            ),
        )
        .await;

    assert_eq!(
        rejected,
        Err(RegisterAccountError::OwnerNotAMember { party: acme })
    );
    assert!(app.accounts().await.unwrap().is_empty());
}

/// Given member Alex and party "ACME GmbH", when I register an account with ACME GmbH
/// among its owners, alone or together with Alex, then it is rejected with a typed
/// error: a registered account is owned by members only (ADR-0023, ADR-0056). Alone,
/// and likewise Example Bank alone: a party outside the boundary has its implicit
/// account and no other (ADR-0056, decision 2).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_party_outside_the_boundary_cannot_own_an_account_alone(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let acme = counterparty(
        &app,
        household.alex,
        "ACME GmbH",
        CounterpartyKind::LegalEntity,
    )
    .await;

    for party in [acme, household.bank] {
        let rejected = app
            .register_account(
                household.alex,
                account("Business account", vec![owner(party, 1, 1)], None),
            )
            .await;

        assert_eq!(
            rejected,
            Err(RegisterAccountError::OwnerNotAMember { party })
        );
    }
    assert!(app.accounts().await.unwrap().is_empty());
}

/// The error names the first owner, in the order given, that is not a member
/// (ADR-0056).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_first_owner_that_is_not_a_member_is_named(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let acme = counterparty(
        &app,
        household.alex,
        "ACME GmbH",
        CounterpartyKind::LegalEntity,
    )
    .await;

    let rejected = app
        .register_account(
            household.alex,
            account(
                "Business account",
                vec![
                    owner(household.alex.party(), 1, 3),
                    owner(acme, 1, 3),
                    owner(household.bank, 1, 3),
                ],
                None,
            ),
        )
        .await;

    assert_eq!(
        rejected,
        Err(RegisterAccountError::OwnerNotAMember { party: acme })
    );
    assert!(app.accounts().await.unwrap().is_empty());
}

/// Each owner is checked in the order given: first that it is a party of the
/// household, then that it is a member (ADR-0056). So an unknown owner before one that
/// is not a member is named as unknown, and the other way round.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn owners_are_checked_in_the_order_given(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let acme = counterparty(
        &app,
        household.alex,
        "ACME GmbH",
        CounterpartyKind::LegalEntity,
    )
    .await;
    // A UUIDv7 that no party of the household has.
    let unknown = PartyId::from_uuid(uuid::Uuid::from_u128(
        0x019acb3e_0000_7000_8000_0000000000ff,
    ));

    let unknown_first = app
        .register_account(
            household.alex,
            account(
                "Business account",
                vec![owner(unknown, 1, 2), owner(acme, 1, 2)],
                None,
            ),
        )
        .await;
    let acme_first = app
        .register_account(
            household.alex,
            account(
                "Business account",
                vec![owner(acme, 1, 2), owner(unknown, 1, 2)],
                None,
            ),
        )
        .await;

    assert_eq!(
        unknown_first,
        Err(RegisterAccountError::UnknownParty { party: unknown })
    );
    assert_eq!(
        acme_first,
        Err(RegisterAccountError::OwnerNotAMember { party: acme })
    );
    assert!(app.accounts().await.unwrap().is_empty());
}

/// Given members Alex and Sam, when I register a mortgage held at Example Bank, owned by
/// both, then it is a household account like any other (ADR-0056). Its debt is a
/// negative position, S-004.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_mortgage_at_a_bank_is_owned_by_the_members(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let id = app
        .register_account(
            household.alex,
            account(
                "Mortgage",
                vec![
                    owner(household.alex.party(), 1, 2),
                    owner(household.sam.party(), 1, 2),
                ],
                Some(household.bank),
            ),
        )
        .await
        .unwrap();

    let accounts = app.accounts().await.unwrap();
    assert_eq!(ids(&accounts), vec![id]);
    let mortgage = &accounts[0];
    assert_eq!(mortgage.name, "Mortgage");
    assert_eq!(
        mortgage.owners,
        vec![
            AccountOwner {
                party: household.alex.party(),
                name: "Alex".into(),
                share: share(1, 2),
            },
            AccountOwner {
                party: household.sam.party(),
                name: "Sam".into(),
                share: share(1, 2),
            },
        ]
    );
    assert_eq!(
        mortgage.institution,
        Some(AccountInstitution {
            party: household.bank,
            name: "Example Bank".into(),
        })
    );
}

/// Given party "ACME GmbH" of kind legal entity, when I register an account with ACME
/// GmbH as its institution, then it is rejected with a typed error: an account's
/// institution is a party of kind institution (ADR-0027).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_institution_must_be_of_kind_institution(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let acme = counterparty(
        &app,
        household.alex,
        "ACME GmbH",
        CounterpartyKind::LegalEntity,
    )
    .await;

    let rejected = app
        .register_account(
            household.alex,
            account(
                "Alex's current account",
                vec![owner(household.alex.party(), 1, 1)],
                Some(acme),
            ),
        )
        .await;

    assert_eq!(
        rejected,
        Err(RegisterAccountError::NotAnInstitution { party: acme })
    );
    assert!(app.accounts().await.unwrap().is_empty());
}

/// A member is no institution either: members are natural persons (S-001).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_member_is_not_an_institution(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let rejected = app
        .register_account(
            household.alex,
            account(
                "Alex's current account",
                vec![owner(household.alex.party(), 1, 1)],
                Some(household.sam.party()),
            ),
        )
        .await;

    assert_eq!(
        rejected,
        Err(RegisterAccountError::NotAnInstitution {
            party: household.sam.party()
        })
    );
}

/// Given the household's opening party, when I register an account with it among the
/// owners, then it is rejected with a typed error: a system party owns no account but
/// its implicit account (ADR-0055). It is outside the boundary, so the error is the
/// same as for any owner that is not a member (ADR-0056).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_system_party_cannot_own_a_registered_account(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let opening = app.household().await.unwrap().unwrap().opening_party;

    let rejected = app
        .register_account(
            household.alex,
            account("Opening account", vec![owner(opening, 1, 1)], None),
        )
        .await;

    assert_eq!(
        rejected,
        Err(RegisterAccountError::OwnerNotAMember { party: opening })
    );
    assert!(app.accounts().await.unwrap().is_empty());
}

/// An owner or an institution that is no party of the household is rejected, naming
/// it.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_unknown_party_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    // A UUIDv7 that no party of the household has.
    let unknown = PartyId::from_uuid(uuid::Uuid::from_u128(
        0x019acb3e_0000_7000_8000_0000000000ff,
    ));

    let as_owner = app
        .register_account(
            household.alex,
            account("Somebody's account", vec![owner(unknown, 1, 1)], None),
        )
        .await;
    let as_institution = app
        .register_account(
            household.alex,
            account(
                "Alex's current account",
                vec![owner(household.alex.party(), 1, 1)],
                Some(unknown),
            ),
        )
        .await;

    assert_eq!(
        as_owner,
        Err(RegisterAccountError::UnknownParty { party: unknown })
    );
    assert_eq!(
        as_institution,
        Err(RegisterAccountError::UnknownParty { party: unknown })
    );
    assert!(app.accounts().await.unwrap().is_empty());
}

/// A party is an owner once, with one share: naming it twice is rejected, even if the
/// shares would sum to 1.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_owner_is_named_once(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let rejected = app
        .register_account(
            household.alex,
            account(
                "Alex's current account",
                vec![
                    owner(household.alex.party(), 1, 2),
                    owner(household.alex.party(), 1, 2),
                ],
                Some(household.bank),
            ),
        )
        .await;

    assert_eq!(
        rejected,
        Err(RegisterAccountError::DuplicateOwner {
            party: household.alex.party()
        })
    );
    assert!(app.accounts().await.unwrap().is_empty());
}

/// The registered accounts, in the order they were registered. Implicit accounts are
/// not among them: they are created, not registered (ADR-0013).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_accounts_are_the_registered_ones_in_order(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let joint = app
        .register_account(household.alex, joint(&household))
        .await
        .unwrap();
    let wallet = app
        .register_account(household.alex, alex_wallet(&household))
        .await
        .unwrap();

    assert_eq!(ids(&app.accounts().await.unwrap()), vec![joint, wallet]);
    assert_eq!(
        app.implicit_accounts(household.bank).await.unwrap().len(),
        1
    );
}

/// Registering an account changes no party, no member and no implicit account.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn registering_an_account_leaves_existing_facts_unchanged(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let members = app.members().await.unwrap();
    let counterparties = app.counterparties().await.unwrap();
    let bank_accounts = app.implicit_accounts(household.bank).await.unwrap();
    let opening = app.household().await.unwrap().unwrap().opening_party;
    let opening_accounts = app.implicit_accounts(opening).await.unwrap();

    app.register_account(household.alex, joint(&household))
        .await
        .unwrap();

    assert_eq!(app.members().await.unwrap(), members);
    assert_eq!(app.counterparties().await.unwrap(), counterparties);
    assert_eq!(
        app.implicit_accounts(household.bank).await.unwrap(),
        bank_accounts
    );
    assert_eq!(
        app.implicit_accounts(opening).await.unwrap(),
        opening_accounts
    );
}

/// ADR-0028: every version records the member who recorded it.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_registered_account_is_recorded_by_the_acting_member(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    app.register_account(household.sam, joint(&household))
        .await
        .unwrap();

    let accounts = app.accounts().await.unwrap();
    assert_eq!(accounts[0].version.number, 1);
    assert_eq!(accounts[0].version.recorded_by, household.sam);
}

// --- Names ------------------------------------------------------------------------

/// ADR-0029, ADR-0055: the name is stored trimmed.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_name_is_stored_trimmed(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    app.register_account(
        household.alex,
        account(
            "  Alex's cash wallet \t",
            vec![owner(household.alex.party(), 1, 1)],
            None,
        ),
    )
    .await
    .unwrap();

    assert_eq!(app.accounts().await.unwrap()[0].name, "Alex's cash wallet");
}

/// Given a name that is empty after trimming, then registering the account is rejected
/// (ADR-0055).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_empty_name_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let rejected = app
        .register_account(
            household.alex,
            account(" \t ", vec![owner(household.alex.party(), 1, 1)], None),
        )
        .await;

    assert_eq!(rejected, Err(RegisterAccountError::EmptyName));
    assert!(app.accounts().await.unwrap().is_empty());
}

/// Given an account "Current account", when I register another account " current
/// account", then I am warned and can still proceed: names are stored trimmed and
/// compared ignoring case (ADR-0029, ADR-0055).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_name_that_exists_warns_and_may_proceed(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let first = app
        .register_account(
            household.alex,
            account(
                "Current account",
                vec![owner(household.alex.party(), 1, 1)],
                Some(household.bank),
            ),
        )
        .await
        .unwrap();
    let sams = account(
        " current account",
        vec![owner(household.sam.party(), 1, 1)],
        Some(household.bank),
    );

    let warned = app.register_account(household.sam, sams.clone()).await;

    assert_eq!(
        warned,
        Err(RegisterAccountError::SameName {
            accounts: vec![first]
        })
    );
    assert_eq!(ids(&app.accounts().await.unwrap()), vec![first]);

    let second = app
        .register_account(
            household.sam,
            RegisterAccount {
                despite_same_name: true,
                ..sams
            },
        )
        .await
        .unwrap();

    let accounts = app.accounts().await.unwrap();
    assert_eq!(ids(&accounts), vec![first, second]);
    assert_eq!(accounts[1].name, "current account");
}

/// ADR-0029, decision 5: the comparison folds case beyond ASCII.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_warning_folds_case_beyond_ascii(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let first = app
        .register_account(
            household.alex,
            account(
                "Straße fund",
                vec![owner(household.alex.party(), 1, 1)],
                None,
            ),
        )
        .await
        .unwrap();

    let warned = app
        .register_account(
            household.alex,
            account(
                "STRASSE FUND",
                vec![owner(household.alex.party(), 1, 1)],
                None,
            ),
        )
        .await;

    assert_eq!(
        warned,
        Err(RegisterAccountError::SameName {
            accounts: vec![first]
        })
    );
}

/// ADR-0055, decision 2: only registered accounts' names count. A party's name, and
/// with it its implicit account, does not warn.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_partys_name_does_not_warn(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let registered = app
        .register_account(
            household.alex,
            account(
                "Example Bank",
                vec![owner(household.alex.party(), 1, 1)],
                Some(household.bank),
            ),
        )
        .await;

    assert!(registered.is_ok(), "got {registered:?}");
}

/// The warning names every account with the name.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_warning_names_every_account_with_the_name(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;
    let current = |member: MemberId| RegisterAccount {
        despite_same_name: true,
        ..account(
            "Current account",
            vec![owner(member.party(), 1, 1)],
            Some(household.bank),
        )
    };
    let alexs = app
        .register_account(household.alex, current(household.alex))
        .await
        .unwrap();
    let sams = app
        .register_account(household.sam, current(household.sam))
        .await
        .unwrap();

    let warned = app
        .register_account(
            household.alex,
            RegisterAccount {
                despite_same_name: false,
                ..current(household.alex)
            },
        )
        .await;

    assert_eq!(
        warned,
        Err(RegisterAccountError::SameName {
            accounts: vec![alexs, sams]
        })
    );
}

/// ADR-0051: the name check and the registration are one step. Of two concurrent
/// registrations under one name, one is registered and the other warned.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn of_two_concurrent_registrations_of_one_name_one_is_warned(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let household = set_up(&app).await;

    let (first, second) = tokio::join!(
        app.register_account(household.alex, alex_wallet(&household)),
        app.register_account(household.alex, alex_wallet(&household)),
    );

    let outcomes = [first, second];
    let registered: Vec<AccountId> = outcomes
        .iter()
        .filter_map(|outcome| outcome.clone().ok())
        .collect();
    assert_eq!(registered.len(), 1);
    assert!(outcomes.contains(&Err(RegisterAccountError::SameName {
        accounts: registered.clone()
    })));
    assert_eq!(app.accounts().await.unwrap().len(), 1);
}
