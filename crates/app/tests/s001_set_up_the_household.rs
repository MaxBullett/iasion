//! S-001: Set up the household (`docs/stories/s-001-set-up-the-household.md`), through
//! the application layer (ADR-0034, decision 13), on a fresh database as the
//! application role.
//!
//! Each test names the acceptance criterion it covers. Criteria that come from an ADR
//! name it as well.

// clippy.toml allows unwrap in test functions only; the helpers here are test code too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use iasion_app::{
    AddMember, AddMemberError, FirstSetup, FirstSetupError, PartyKind, PgApp, Session,
};
use jiff::civil::Date;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use support::*;

fn alex() -> FirstSetup {
    FirstSetup {
        member_name: "Alex".into(),
        time_zone: "Asia/Tokyo".into(),
        currency: "EUR".into(),
    }
}

fn add(name: &str) -> AddMember {
    AddMember {
        name: name.into(),
        despite_same_name: false,
    }
}

async fn set_up(app: &PgApp) -> iasion_app::MemberId {
    app.first_setup(SETUP_EMAIL.into(), alex()).await.unwrap()
}

// --- First setup ------------------------------------------------------------------

/// Given no household exists and a request from the email named for first setup, when
/// I run first setup with member "Alex", then the household exists, Alex is a member
/// party inside the boundary, and that email is mapped to Alex (ADR-0024).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn first_setup_creates_the_household_with_alex_as_member(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    assert_eq!(app.household().await.unwrap(), None);
    assert_eq!(
        app.session(SETUP_EMAIL.into()).await.unwrap(),
        Session::FirstSetupPending
    );

    let alex = app.first_setup(SETUP_EMAIL.into(), alex()).await.unwrap();

    let household = app.household().await.unwrap().expect("a household");
    assert_eq!(household.boundary, vec![alex.party()]);
    let party = app
        .party(alex.party())
        .await
        .unwrap()
        .expect("Alex's party");
    assert_eq!(party.name.as_deref(), Some("Alex"));
    assert!(party.inside_boundary);
    let Session::Member(signed_in) = app.session(SETUP_EMAIL.into()).await.unwrap() else {
        panic!("the setup email is not served as a member");
    };
    assert_eq!(signed_in.member.id, alex);
    let identities = app.login_identities().await.unwrap();
    assert_eq!(identities.len(), 1);
    assert_eq!(identities[0].email, SETUP_EMAIL);
    assert_eq!(identities[0].member, alex);
}

/// Given no household exists and a request from any other email, then first setup is
/// refused.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn first_setup_from_another_email_is_refused(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;

    let refused = app.first_setup(OTHER_EMAIL.into(), alex()).await;

    assert_eq!(refused, Err(FirstSetupError::NotTheSetupEmail));
    assert_eq!(app.household().await.unwrap(), None);
    assert_eq!(
        app.session(OTHER_EMAIL.into()).await.unwrap(),
        Session::Denied
    );
}

/// ADR-0037, decision 8: the setup email is compared trimmed and lowercased, and the
/// login identity is stored that way.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_setup_email_is_compared_trimmed_and_ignoring_case(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app_with(pool, connect, " First.Member@EXAMPLE.com ", noon()).await;

    let alex = app
        .first_setup("  FIRST.member@Example.COM".into(), alex())
        .await
        .unwrap();

    let identities = app.login_identities().await.unwrap();
    assert_eq!(identities[0].email, SETUP_EMAIL);
    let Session::Member(signed_in) = app.session(SETUP_EMAIL.into()).await.unwrap() else {
        panic!("not served as a member");
    };
    assert_eq!(signed_in.member.id, alex);
}

/// Given a household exists, when first setup is run again, then it is rejected: an
/// instance holds one household (ADR-0024).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn first_setup_again_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    set_up(&app).await;
    let before = app.household().await.unwrap();

    let again = app
        .first_setup(
            SETUP_EMAIL.into(),
            FirstSetup {
                member_name: "Sam".into(),
                time_zone: "America/New_York".into(),
                currency: "EUR".into(),
            },
        )
        .await;

    assert_eq!(again, Err(FirstSetupError::HouseholdExists));
    assert_eq!(app.household().await.unwrap(), before);
}

/// ADR-0024: an instance holds one household, also when two first setups race
/// (ADR-0033, decisions 8 and 9).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn of_two_concurrent_first_setups_one_wins(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let sam = FirstSetup {
        member_name: "Sam".into(),
        time_zone: "Asia/Tokyo".into(),
        currency: "EUR".into(),
    };

    let (first, second) = tokio::join!(
        app.first_setup(SETUP_EMAIL.into(), alex()),
        app.first_setup(SETUP_EMAIL.into(), sam),
    );

    let outcomes = [first, second];
    assert_eq!(outcomes.iter().filter(|outcome| outcome.is_ok()).count(), 1);
    assert!(outcomes.contains(&Err(FirstSetupError::HouseholdExists)));
    assert_eq!(app.household().await.unwrap().unwrap().boundary.len(), 1);
}

/// Given a household exists, then the email named for first setup has no role: a
/// request for it is served only if that email is a login identity of a member
/// (S-014, ADR-0026). Here the setup variable names another email after setup.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn after_setup_the_setup_email_has_no_role(pool: PgPoolOptions, connect: PgConnectOptions) {
    let before = test_app(pool.clone(), connect.clone()).await;
    set_up(&before).await;

    let after = test_app_with(pool, connect, OTHER_EMAIL, noon()).await;

    assert_eq!(
        after.session(OTHER_EMAIL.into()).await.unwrap(),
        Session::Denied
    );
    assert_eq!(
        after.first_setup(OTHER_EMAIL.into(), alex()).await,
        Err(FirstSetupError::HouseholdExists)
    );
    assert!(matches!(
        after.session(SETUP_EMAIL.into()).await.unwrap(),
        Session::Member(_)
    ));
}

/// The event storming's policy (S-004, ADR-0011, ADR-0013): whenever a household is
/// created, its opening party is created, a system party outside the boundary, and
/// with it its implicit account, owned by it alone. It has no name (ADR-0048).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn first_setup_creates_the_opening_party_and_its_implicit_account(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    set_up(&app).await;

    let household = app.household().await.unwrap().unwrap();
    let opening = app.party(household.opening_party).await.unwrap().unwrap();
    assert_eq!(opening.kind, PartyKind::System);
    assert!(!opening.inside_boundary);
    assert_eq!(opening.name, None);
    let accounts = app
        .implicit_accounts(household.opening_party)
        .await
        .unwrap();
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0].owners.len(), 1);
    assert_eq!(accounts[0].owners[0].party, household.opening_party);
    assert_eq!(
        (
            accounts[0].owners[0].share.numerator(),
            accounts[0].owners[0].share.denominator()
        ),
        (1, 1)
    );
}

/// ADR-0013: a member gets no implicit account.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_member_has_no_implicit_account(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;
    let sam = app.add_member(alex, add("Sam")).await.unwrap();

    for member in [alex, sam] {
        assert_eq!(app.implicit_accounts(member.party()).await.unwrap(), vec![]);
    }
}

/// ADR-0028: the versions created by first setup are recorded by the first member,
/// what the command creates on the side included.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn first_setup_is_recorded_by_the_first_member(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;

    let household = app.household().await.unwrap().unwrap();
    let member = app.party(alex.party()).await.unwrap().unwrap();
    let opening = app.party(household.opening_party).await.unwrap().unwrap();
    let account = &app
        .implicit_accounts(household.opening_party)
        .await
        .unwrap()[0];
    let identity = &app.login_identities().await.unwrap()[0];
    for version in [
        &household.version,
        &member.version,
        &opening.version,
        &account.version,
        &identity.version,
    ] {
        assert_eq!(version.number, 1);
        assert_eq!(version.recorded_by, alex);
    }
    // One command, one transaction, one recorded time (ADR-0033, decision 10).
    assert_eq!(member.version.recorded_at, household.version.recorded_at);
    assert_eq!(identity.version.recorded_at, household.version.recorded_at);
}

// --- Names ------------------------------------------------------------------------

/// ADR-0029: names are stored trimmed.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_member_name_is_stored_trimmed(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;

    let alex = app
        .first_setup(
            SETUP_EMAIL.into(),
            FirstSetup {
                member_name: "  Alex \t".into(),
                time_zone: "Asia/Tokyo".into(),
                currency: "EUR".into(),
            },
        )
        .await
        .unwrap();

    let party = app.party(alex.party()).await.unwrap().unwrap();
    assert_eq!(party.name.as_deref(), Some("Alex"));
}

/// Given first setup or adding a member, when the name is empty after trimming, then it
/// is rejected (ADR-0029, ADR-0048).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_empty_name_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;

    for name in ["", "   ", "\t\n"] {
        let setup = FirstSetup {
            member_name: name.into(),
            time_zone: "Asia/Tokyo".into(),
            currency: "EUR".into(),
        };
        assert_eq!(
            app.first_setup(SETUP_EMAIL.into(), setup).await,
            Err(FirstSetupError::EmptyName),
            "{name:?}"
        );
    }
    assert_eq!(app.household().await.unwrap(), None);

    let alex = set_up(&app).await;
    for name in ["", "   "] {
        assert_eq!(
            app.add_member(alex, add(name)).await,
            Err(AddMemberError::EmptyName),
            "{name:?}"
        );
    }
    assert_eq!(app.members().await.unwrap().len(), 1);
}

// --- Time zone --------------------------------------------------------------------

/// Given first setup, then it asks for the household's time zone, and "today" is
/// evaluated in that time zone from then on (ADR-0030). At 23:30 UTC it is already the
/// next day in Tokyo, and still the same day in New York.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn today_is_evaluated_in_the_households_time_zone(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let late = instant("2026-11-28T23:30:00Z");
    let app = test_app_with(pool, connect, SETUP_EMAIL, late).await;
    assert_eq!(app.today().await.unwrap(), None);

    set_up(&app).await;

    assert_eq!(app.today().await.unwrap(), Some(date(2026, 11, 29)));
    let household = app.household().await.unwrap().unwrap();
    assert_eq!(household.time_zone.name(), "Asia/Tokyo");
    let Session::Member(signed_in) = app.session(SETUP_EMAIL.into()).await.unwrap() else {
        panic!("not served as a member");
    };
    assert_eq!(signed_in.time_zone.name(), "Asia/Tokyo");
    assert_eq!(signed_in.today, date(2026, 11, 29));
}

/// The same instant in another household's time zone is another day (ADR-0030).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn today_follows_the_time_zone_set_at_first_setup(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let late = instant("2026-11-28T23:30:00Z");
    let app = test_app_with(pool, connect, SETUP_EMAIL, late).await;

    app.first_setup(
        SETUP_EMAIL.into(),
        FirstSetup {
            member_name: "Alex".into(),
            time_zone: "America/New_York".into(),
            currency: "EUR".into(),
        },
    )
    .await
    .unwrap();

    assert_eq!(app.today().await.unwrap(), Some(date(2026, 11, 28)));
}

/// Given first setup, when the time zone is not one of the IANA time zones, then it is
/// rejected (ADR-0049).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_unknown_time_zone_is_rejected(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;

    for time_zone in ["", "Mars/Olympus_Mons", "Asia/Tokyo ", "+01:00", "CET-1"] {
        let setup = FirstSetup {
            member_name: "Alex".into(),
            time_zone: time_zone.into(),
            currency: "EUR".into(),
        };
        assert_eq!(
            app.first_setup(SETUP_EMAIL.into(), setup).await,
            Err(FirstSetupError::UnknownTimeZone),
            "{time_zone:?}"
        );
    }
    assert_eq!(app.household().await.unwrap(), None);
}

// --- Adding a member --------------------------------------------------------------

/// Given a household exists, when I add a member, then the new member is inside the
/// boundary and existing facts are unchanged.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_added_member_is_inside_the_boundary_and_nothing_else_changes(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;
    let household = app.household().await.unwrap().unwrap();
    let before = (
        household.version.clone(),
        app.party(alex.party()).await.unwrap(),
        app.party(household.opening_party).await.unwrap(),
        app.implicit_accounts(household.opening_party)
            .await
            .unwrap(),
        app.login_identities().await.unwrap(),
    );

    let sam = app.add_member(alex, add("Sam")).await.unwrap();

    let household = app.household().await.unwrap().unwrap();
    assert_eq!(household.boundary.len(), 2);
    assert!(household.boundary.contains(&alex.party()));
    assert!(household.boundary.contains(&sam.party()));
    assert!(
        app.party(sam.party())
            .await
            .unwrap()
            .unwrap()
            .inside_boundary
    );
    let after = (
        household.version.clone(),
        app.party(alex.party()).await.unwrap(),
        app.party(household.opening_party).await.unwrap(),
        app.implicit_accounts(household.opening_party)
            .await
            .unwrap(),
        app.login_identities().await.unwrap(),
    );
    assert_eq!(after, before);
}

/// ADR-0028: the new member's version is recorded by the member who added them.
/// Adding a member maps no login identity to them (ADR-0024: a member may have none).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn an_added_member_is_recorded_by_the_acting_member(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;

    let sam = app.add_member(alex, add("Sam")).await.unwrap();

    let party = app.party(sam.party()).await.unwrap().unwrap();
    assert_eq!(party.version.number, 1);
    assert_eq!(party.version.recorded_by, alex);
    let identities = app.login_identities().await.unwrap();
    assert!(identities.iter().all(|identity| identity.member != sam));
}

/// Given a member, when I look at their party kind, then it is natural person.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_member_is_a_natural_person(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;
    let sam = app.add_member(alex, add("Sam")).await.unwrap();

    for member in [alex, sam] {
        let party = app.party(member.party()).await.unwrap().unwrap();
        assert_eq!(party.kind, PartyKind::NaturalPerson);
    }
    let members = app.members().await.unwrap();
    assert_eq!(members.len(), 2);
    assert!(
        members
            .iter()
            .all(|member| member.kind == PartyKind::NaturalPerson)
    );
}

/// Given member Alex, when I add member " alex", then I am warned that a party with
/// that name exists, and can still proceed (ADR-0029, ADR-0048).
#[sqlx::test(migrations = "../migrations/migrations")]
async fn adding_a_member_under_an_existing_name_warns_and_may_proceed(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;

    let warned = app.add_member(alex, add(" alex")).await;

    assert_eq!(
        warned,
        Err(AddMemberError::SameName {
            parties: vec![alex.party()]
        })
    );
    assert_eq!(app.members().await.unwrap().len(), 1);

    let second = app
        .add_member(
            alex,
            AddMember {
                name: " alex".into(),
                despite_same_name: true,
            },
        )
        .await
        .unwrap();

    let party = app.party(second.party()).await.unwrap().unwrap();
    assert_eq!(party.name.as_deref(), Some("alex"));
    assert_eq!(app.members().await.unwrap().len(), 2);
}

/// ADR-0029, decision 5: ignoring case is Unicode default case folding, not ASCII
/// only: "STRASSE" and "straße" are the same name.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn the_name_comparison_folds_case_beyond_ascii(
    pool: PgPoolOptions,
    connect: PgConnectOptions,
) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;
    let first = app.add_member(alex, add("Straße")).await.unwrap();

    let warned = app.add_member(alex, add("STRASSE")).await;

    assert_eq!(
        warned,
        Err(AddMemberError::SameName {
            parties: vec![first.party()]
        })
    );
}

/// ADR-0048, decision 2: the opening party has no name, so it never takes part in
/// the comparison, and a different name does not warn.
#[sqlx::test(migrations = "../migrations/migrations")]
async fn a_different_name_does_not_warn(pool: PgPoolOptions, connect: PgConnectOptions) {
    let app = test_app(pool, connect).await;
    let alex = set_up(&app).await;

    for name in ["Sam", "Alexandra", "Opening balances", "Opening party"] {
        assert!(app.add_member(alex, add(name)).await.is_ok(), "{name}");
    }
}

// --- Helpers ----------------------------------------------------------------------

fn date(year: i16, month: i8, day: i8) -> Date {
    jiff::civil::date(year, month, day)
}
