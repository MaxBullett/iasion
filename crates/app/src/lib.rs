//! Application layer: commands that span contexts as one unit of work, today and the
//! acting member (ADR-0032). With `server`, the only crate that may read the clock
//! (ADR-0034).

// Computes today from the clock, so it may read it (ADR-0030, ADR-0034, decision 6).
#![allow(clippy::disallowed_methods)]

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgPool;

pub use iasion_access::LoginIdentity;
pub use iasion_household::{Household, Party, PartyKind};
pub use iasion_ledger::{Account, Owner, OwnershipShare};
pub use iasion_shared_kernel::{AccountId, MemberId, PartyId, TimeZone, Version};

/// A boxed future that can be sent between threads, for ports used behind `dyn`.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The state of the installation, for the walking skeleton's round trip from the API
/// to the database. `server` implements it on the database.
pub trait SystemStatus: Send + Sync {
    /// The version of the latest applied migration, or `None` if none is applied.
    fn schema_version(&self) -> BoxFuture<'_, Result<Option<i64>, StatusError>>;
}

/// The status could not be read. Carries no detail that could hold a secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusError;

/// Where the current instant comes from. `server` uses [`SystemClock`]; tests set it.
pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}

/// The system's clock.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// Settings of the application layer, read from the environment by `server`.
#[derive(Debug, Clone)]
pub struct Settings {
    /// The email allowed to run first setup while no household exists
    /// (`IASION_SETUP_EMAIL`, ADR-0024). Compared trimmed and lowercased (ADR-0037,
    /// decision 8). Not read once a household exists (ADR-0026).
    pub setup_email: String,
}

/// First setup: the first member and the household's time zone (S-001, ADR-0030).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstSetup {
    /// As entered; stored trimmed (ADR-0029).
    pub member_name: String,
    /// An IANA time zone name (ADR-0049, decision 4).
    pub time_zone: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FirstSetupError {
    /// The request is not from the email named for first setup (ADR-0024).
    NotTheSetupEmail,
    /// An instance holds one household (ADR-0024).
    HouseholdExists,
    /// Not one of the IANA time zones (ADR-0049, decision 4).
    UnknownTimeZone,
    /// The name is empty after trimming (ADR-0029, ADR-0048).
    EmptyName,
    Unavailable,
}

/// Adding a member (S-001).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddMember {
    /// As entered; stored trimmed (ADR-0029).
    pub name: String,
    /// Proceed although a party with the same name exists (ADR-0048).
    pub despite_same_name: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddMemberError {
    /// The name is empty after trimming (ADR-0029, ADR-0048).
    EmptyName,
    /// Current parties with the same name; a warning, overridden with
    /// `despite_same_name` (ADR-0048).
    SameName {
        parties: Vec<PartyId>,
    },
    Unavailable,
}

/// The database could not be read or written. Carries no detail that could hold a
/// secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unavailable;

/// A member, as lists and the session show them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub id: MemberId,
    pub name: String,
    pub kind: PartyKind,
}

/// Who a verified email is (ADR-0024, ADR-0026, ADR-0037, decision 9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Session {
    /// No household exists and this is the setup email: only first setup is served.
    FirstSetupPending,
    /// The email is a login identity of this member.
    Member(SignedIn),
    /// Neither.
    Denied,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedIn {
    pub member: Member,
    pub time_zone: TimeZone,
    /// Today in the household's time zone (ADR-0030).
    pub today: NaiveDate,
}

/// What the API needs of the application layer. [`PgApp`] implements it; the API's
/// tests use a fake (ADR-0036, decision 17).
pub trait Application: Send + Sync {
    /// `email` is the verified one.
    fn session(&self, email: String) -> BoxFuture<'_, Result<Session, Unavailable>>;
    fn first_setup(
        &self,
        email: String,
        setup: FirstSetup,
    ) -> BoxFuture<'_, Result<MemberId, FirstSetupError>>;
    fn add_member(
        &self,
        acting: MemberId,
        member: AddMember,
    ) -> BoxFuture<'_, Result<MemberId, AddMemberError>>;
    fn members(&self) -> BoxFuture<'_, Result<Vec<Member>, Unavailable>>;
}

/// The application layer on PostgreSQL.
#[derive(Clone)]
pub struct PgApp {
    #[allow(dead_code)]
    pool: PgPool,
    #[allow(dead_code)]
    settings: Arc<Settings>,
    #[allow(dead_code)]
    clock: Arc<dyn Clock>,
}

impl PgApp {
    pub fn new(pool: PgPool, settings: Settings, clock: Arc<dyn Clock>) -> Self {
        Self {
            pool,
            settings: Arc::new(settings),
            clock,
        }
    }

    pub async fn session(&self, _email: String) -> Result<Session, Unavailable> {
        todo!("S-001")
    }

    pub async fn first_setup(
        &self,
        _email: String,
        _setup: FirstSetup,
    ) -> Result<MemberId, FirstSetupError> {
        todo!("S-001")
    }

    pub async fn add_member(
        &self,
        _acting: MemberId,
        _member: AddMember,
    ) -> Result<MemberId, AddMemberError> {
        todo!("S-001")
    }

    pub async fn members(&self) -> Result<Vec<Member>, Unavailable> {
        todo!("S-001")
    }

    /// The household, or `None` before first setup.
    pub async fn household(&self) -> Result<Option<Household>, Unavailable> {
        todo!("S-001")
    }

    pub async fn party(&self, _id: PartyId) -> Result<Option<Party>, Unavailable> {
        todo!("S-001")
    }

    /// The implicit accounts of `party`: exactly one for a party outside the boundary,
    /// none for a member (ADR-0013).
    pub async fn implicit_accounts(&self, _party: PartyId) -> Result<Vec<Account>, Unavailable> {
        todo!("S-001")
    }

    pub async fn login_identities(&self) -> Result<Vec<LoginIdentity>, Unavailable> {
        todo!("S-001")
    }

    /// Today in the household's time zone, or `None` before first setup (ADR-0030).
    pub async fn today(&self) -> Result<Option<NaiveDate>, Unavailable> {
        todo!("S-001")
    }
}

impl Application for PgApp {
    fn session(&self, email: String) -> BoxFuture<'_, Result<Session, Unavailable>> {
        Box::pin(PgApp::session(self, email))
    }

    fn first_setup(
        &self,
        email: String,
        setup: FirstSetup,
    ) -> BoxFuture<'_, Result<MemberId, FirstSetupError>> {
        Box::pin(PgApp::first_setup(self, email, setup))
    }

    fn add_member(
        &self,
        acting: MemberId,
        member: AddMember,
    ) -> BoxFuture<'_, Result<MemberId, AddMemberError>> {
        Box::pin(PgApp::add_member(self, acting, member))
    }

    fn members(&self) -> BoxFuture<'_, Result<Vec<Member>, Unavailable>> {
        Box::pin(PgApp::members(self))
    }
}
