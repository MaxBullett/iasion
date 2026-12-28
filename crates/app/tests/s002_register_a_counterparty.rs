//! S-002: Register a counterparty (`docs/stories/s-002-register-a-counterparty.md`),
//! through the application layer (ADR-0034, decision 13), on a fresh database as the
//! application role.
//!
//! Each test names the acceptance criterion it covers. Criteria that come from an ADR
//! name it as well.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use iasion_app::{
    AddMember, Counterparty, CounterpartyKind, FirstSetup, MemberId, PartyId, PartyKind, PgApp,
    RegisterCounterparty, RegisterCounterpartyError,
};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use support::*;

async fn set_up(app: &PgApp) -> MemberId {
    app.first_setup(
        SETUP_EMAIL.into(),
        FirstSetup {
            member_name: "Alex".into(),
            time_zone: "Asia/Tokyo".into(),
            currency: "EUR".into(),
        },
    )
    .await
    .unwrap()
}

fn register(name: &str, kind: CounterpartyKind) -> RegisterCounterparty {
    RegisterCounterparty {
        name: name.into(),
        kind,
        despite_same_name: false,
    }
}

fn acme() -> RegisterCounterparty {
    register("ACME GmbH", CounterpartyKind::LegalEntity)
}

// --- Registering ------------------------------------------------------------------

/// Given a household, when I register "ACME GmbH" with kind legal entity, then it
/// exists as a party outside the boundary.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_registered_legal_entity_is_a_party_outside_the_boundary(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;

    let acme = app.register_counterparty(alex, acme()).await.unwrap();

    let party = app.party(acme).await.unwrap().expect("ACME GmbH's party");
    assert_eq!(party.name.as_deref(), Some("ACME GmbH"));
    assert_eq!(party.kind, PartyKind::LegalEntity);
    assert!(!party.inside_boundary);
    let household = app.household().await.unwrap().unwrap();
    assert!(!household.boundary.contains(&acme));
    assert_eq!(
        app.counterparties().await.unwrap(),
        vec![Counterparty {
            id: acme,
            name: "ACME GmbH".into(),
            kind: CounterpartyKind::LegalEntity,
        }]
    );
}

/// Given a household, when I register an aggregate party "Grocery merchants", then it
/// can be used as a counterparty like any other party: it is a counterparty with an
/// implicit account, as ACME GmbH is. Flows on it are S-005 and S-006.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_aggregate_party_is_a_counterparty_like_any_other(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;
    let acme = app.register_counterparty(alex, acme()).await.unwrap();

    let grocers = app
        .register_counterparty(
            alex,
            register("Grocery merchants", CounterpartyKind::Aggregate),
        )
        .await
        .unwrap();

    let party = app.party(grocers).await.unwrap().unwrap();
    assert_eq!(party.kind, PartyKind::Aggregate);
    assert!(!party.inside_boundary);
    let counterparties = app.counterparties().await.unwrap();
    assert_eq!(
        counterparties.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![acme, grocers]
    );
    for party in [acme, grocers] {
        assert_eq!(app.implicit_accounts(party).await.unwrap().len(), 1);
    }
}

/// Every party kind but system can be registered (glossary: a counterparty is any
/// party outside the boundary; system parties are Iasion's own, ADR-0048). The names
/// are the reference household's (`fixtures/README.md`). That a system party cannot
/// be registered at all is `CounterpartyKind`'s test in `crates/household`.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn every_counterparty_kind_can_be_registered(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;

    for (name, kind, party_kind) in [
        (
            "Robin",
            CounterpartyKind::NaturalPerson,
            PartyKind::NaturalPerson,
        ),
        (
            "ACME GmbH",
            CounterpartyKind::LegalEntity,
            PartyKind::LegalEntity,
        ),
        (
            "Example Bank",
            CounterpartyKind::Institution,
            PartyKind::Institution,
        ),
        (
            "Tax office",
            CounterpartyKind::PublicBody,
            PartyKind::PublicBody,
        ),
        (
            "Grocery merchants",
            CounterpartyKind::Aggregate,
            PartyKind::Aggregate,
        ),
    ] {
        let id = app
            .register_counterparty(alex, register(name, kind))
            .await
            .unwrap();
        let party = app.party(id).await.unwrap().unwrap();
        assert_eq!(party.kind, party_kind, "{name}");
        assert!(!party.inside_boundary, "{name}");
    }
    assert_eq!(app.counterparties().await.unwrap().len(), 5);
}

/// A natural person registered as a counterparty is not a member: the boundary is the
/// set of members, and only adding a member puts a party inside it (S-001, ADR-0023).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_natural_person_counterparty_is_not_a_member(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;

    let robin = app
        .register_counterparty(alex, register("Robin", CounterpartyKind::NaturalPerson))
        .await
        .unwrap();

    let members = app.members().await.unwrap();
    assert_eq!(members.len(), 1);
    assert!(members.iter().all(|member| member.id.party() != robin));
    assert_eq!(app.household().await.unwrap().unwrap().boundary.len(), 1);
}

/// The counterparties are the parties outside the boundary that are not system
/// parties: neither the members nor the opening party (ADR-0048) are among them.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_counterparties_leave_out_members_and_system_parties(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;
    app.add_member(
        alex,
        AddMember {
            name: "Sam".into(),
            despite_same_name: false,
        },
    )
    .await
    .unwrap();
    assert_eq!(app.counterparties().await.unwrap(), vec![]);

    let acme = app.register_counterparty(alex, acme()).await.unwrap();

    let opening = app.household().await.unwrap().unwrap().opening_party;
    let counterparties = app.counterparties().await.unwrap();
    assert_eq!(
        counterparties.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![acme]
    );
    assert!(counterparties.iter().all(|c| c.id != opening));
}

/// Registering a counterparty changes nothing that exists: the household, its members,
/// its opening party with its account, and the login identities.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn registering_a_counterparty_leaves_existing_facts_unchanged(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;
    let snapshot = || async {
        let household = app.household().await.unwrap().unwrap();
        (
            app.implicit_accounts(household.opening_party)
                .await
                .unwrap(),
            app.party(household.opening_party).await.unwrap(),
            household,
            app.members().await.unwrap(),
            app.login_identities().await.unwrap(),
        )
    };
    let before = snapshot().await;

    app.register_counterparty(alex, acme()).await.unwrap();

    assert_eq!(snapshot().await, before);
}

// --- The implicit account ---------------------------------------------------------

/// Given a registered party, then it has exactly one implicit account, owned by it
/// (ADR-0013): by it alone, with a share of 1.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_registered_party_has_exactly_one_implicit_account_owned_by_it(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;

    let acme = app.register_counterparty(alex, acme()).await.unwrap();

    let accounts = app.implicit_accounts(acme).await.unwrap();
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0].owners.len(), 1);
    assert_eq!(accounts[0].owners[0].party, acme);
    assert_eq!(
        (
            accounts[0].owners[0].share.numerator(),
            accounts[0].owners[0].share.denominator()
        ),
        (1, 1)
    );
}

/// Two parties get an implicit account each, never a shared one (ADR-0013).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn each_registered_party_gets_an_implicit_account_of_its_own(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;
    let acme = app.register_counterparty(alex, acme()).await.unwrap();
    let grocer = app
        .register_counterparty(
            alex,
            register("Corner Grocer", CounterpartyKind::LegalEntity),
        )
        .await
        .unwrap();

    let acme_account = &app.implicit_accounts(acme).await.unwrap()[0];
    let grocer_account = &app.implicit_accounts(grocer).await.unwrap()[0];

    assert_ne!(acme_account.id, grocer_account.id);
}

/// ADR-0028: the party and its implicit account are recorded by the member who
/// registered it, in one transaction (ADR-0033, decision 10: one recorded time).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_registered_party_is_recorded_by_the_acting_member(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;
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

    let acme = app.register_counterparty(sam, acme()).await.unwrap();

    let party = app.party(acme).await.unwrap().unwrap();
    let account = &app.implicit_accounts(acme).await.unwrap()[0];
    for version in [&party.version, &account.version] {
        assert_eq!(version.number, 1);
        assert_eq!(version.recorded_by, sam);
    }
    assert_eq!(account.version.recorded_at, party.version.recorded_at);
}

// --- Names ------------------------------------------------------------------------

/// ADR-0029: names are stored trimmed.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_name_is_stored_trimmed(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;

    let acme = app
        .register_counterparty(
            alex,
            register(" \tACME GmbH  ", CounterpartyKind::LegalEntity),
        )
        .await
        .unwrap();

    let party = app.party(acme).await.unwrap().unwrap();
    assert_eq!(party.name.as_deref(), Some("ACME GmbH"));
}

/// ADR-0048, decision 3: every party but a system party has a name, rejected if it is
/// empty after trimming (ADR-0029).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_empty_name_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;

    for name in ["", "   ", "\t\n"] {
        assert_eq!(
            app.register_counterparty(alex, register(name, CounterpartyKind::Aggregate))
                .await,
            Err(RegisterCounterpartyError::EmptyName),
            "{name:?}"
        );
    }
    assert_eq!(app.counterparties().await.unwrap(), vec![]);
}

/// Given a party name that already exists, when I register it again, then I am warned
/// and can still proceed (two different parties may share a name).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn registering_an_existing_name_warns_and_may_proceed(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;
    let first = app.register_counterparty(alex, acme()).await.unwrap();

    let warned = app.register_counterparty(alex, acme()).await;

    assert_eq!(
        warned,
        Err(RegisterCounterpartyError::SameName {
            parties: vec![first]
        })
    );
    assert_eq!(app.counterparties().await.unwrap().len(), 1);

    let second = app
        .register_counterparty(
            alex,
            RegisterCounterparty {
                despite_same_name: true,
                ..acme()
            },
        )
        .await
        .unwrap();

    assert_ne!(second, first);
    let counterparties = app.counterparties().await.unwrap();
    assert_eq!(
        counterparties.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![first, second]
    );
    assert_eq!(app.implicit_accounts(second).await.unwrap().len(), 1);
}

/// Given party "ACME GmbH", when I register " acme gmbh", then I get the same warning:
/// names are stored trimmed and compared ignoring case (ADR-0029).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_warning_compares_trimmed_and_ignoring_case(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;
    let first = app.register_counterparty(alex, acme()).await.unwrap();

    let warned = app
        .register_counterparty(alex, register(" acme gmbh", CounterpartyKind::LegalEntity))
        .await;

    assert_eq!(
        warned,
        Err(RegisterCounterpartyError::SameName {
            parties: vec![first]
        })
    );

    let second = app
        .register_counterparty(
            alex,
            RegisterCounterparty {
                name: " acme gmbh".into(),
                kind: CounterpartyKind::LegalEntity,
                despite_same_name: true,
            },
        )
        .await
        .unwrap();
    let party = app.party(second).await.unwrap().unwrap();
    assert_eq!(party.name.as_deref(), Some("acme gmbh"));
}

/// ADR-0029, decision 5: ignoring case is Unicode default case folding, not ASCII
/// only.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_warning_folds_case_beyond_ascii(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;
    let first = app
        .register_counterparty(
            alex,
            register("Straße Grocers", CounterpartyKind::LegalEntity),
        )
        .await
        .unwrap();

    let warned = app
        .register_counterparty(
            alex,
            register("STRASSE GROCERS", CounterpartyKind::LegalEntity),
        )
        .await;

    assert_eq!(
        warned,
        Err(RegisterCounterpartyError::SameName {
            parties: vec![first]
        })
    );
}

/// ADR-0048, decision 1: the comparison spans members and parties outside the
/// boundary alike, and does not depend on the kind.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_members_name_warns_too(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;

    let warned = app
        .register_counterparty(alex, register("alex", CounterpartyKind::NaturalPerson))
        .await;

    assert_eq!(
        warned,
        Err(RegisterCounterpartyError::SameName {
            parties: vec![alex.party()]
        })
    );
    assert_eq!(app.counterparties().await.unwrap(), vec![]);
}

/// The warning names every current party with the name, and a kind of its own does
/// not make a name different.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_warning_names_every_party_with_the_name(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;
    let first = app.register_counterparty(alex, acme()).await.unwrap();
    let second = app
        .register_counterparty(
            alex,
            RegisterCounterparty {
                kind: CounterpartyKind::Institution,
                despite_same_name: true,
                ..acme()
            },
        )
        .await
        .unwrap();

    let warned = app
        .register_counterparty(alex, register("ACME GMBH", CounterpartyKind::Aggregate))
        .await;

    assert_eq!(
        warned,
        Err(RegisterCounterpartyError::SameName {
            parties: vec![first, second]
        })
    );
}

/// ADR-0048, decision 2: the opening party has no name, so it never takes part in the
/// comparison, and a different name does not warn.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_different_name_does_not_warn(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;
    app.register_counterparty(alex, acme()).await.unwrap();

    for name in [
        "ACME",
        "ACME GmbH & Co",
        "Opening balances",
        "Opening party",
    ] {
        assert!(
            app.register_counterparty(alex, register(name, CounterpartyKind::LegalEntity))
                .await
                .is_ok(),
            "{name}"
        );
    }
}

/// ADR-0051: the name check runs under the household's lock, so of two registrations
/// of the same name at the same time, without overriding the warning, one is warned.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn of_two_concurrent_registrations_of_one_name_one_is_warned(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;

    let (first, second) = tokio::join!(
        app.register_counterparty(alex, acme()),
        app.register_counterparty(alex, acme()),
    );

    let outcomes = [first, second];
    let registered: Vec<PartyId> = outcomes
        .iter()
        .filter_map(|outcome| outcome.clone().ok())
        .collect();
    assert_eq!(registered.len(), 1);
    assert!(outcomes.contains(&Err(RegisterCounterpartyError::SameName {
        parties: registered.clone()
    })));
    assert_eq!(app.counterparties().await.unwrap().len(), 1);
}
