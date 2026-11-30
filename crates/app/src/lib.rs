//! Application layer: commands that span contexts as one unit of work, today and the
//! acting member (ADR-0032). With `server`, the only crate that may read the clock
//! (ADR-0034).

// Computes today from the clock, so it may read it (ADR-0030, ADR-0034, decision 6).
#![allow(clippy::disallowed_methods)]

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use jiff::Timestamp;
use jiff::civil::Date;
use sqlx::PgPool;

use iasion_access::{normalize_email, pg as access};
use iasion_household::pg as household;
use iasion_ledger::{OwnersError, pg as ledger};
use iasion_shared_kernel::{HouseholdId, LoginIdentityId, Name};
use uuid::Uuid;

pub use iasion_access::LoginIdentity;
pub use iasion_household::{CounterpartyKind, Household, Party, PartyKind};
pub use iasion_ledger::{Account, Owner, OwnershipShare, ShareSum};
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
    fn now(&self) -> Timestamp;
}

/// The system's clock.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp::now()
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

/// Registering a counterparty (S-002).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterCounterparty {
    /// As entered; stored trimmed (ADR-0029).
    pub name: String,
    pub kind: CounterpartyKind,
    /// Proceed although a party with the same name exists (ADR-0029, ADR-0048).
    pub despite_same_name: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterCounterpartyError {
    /// The name is empty after trimming (ADR-0029, ADR-0048).
    EmptyName,
    /// Current parties with the same name, members included; a warning, overridden
    /// with `despite_same_name` (ADR-0029, ADR-0048).
    SameName {
        parties: Vec<PartyId>,
    },
    Unavailable,
}

/// A registered counterparty: a party outside the boundary that is not a system party
/// (S-002).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counterparty {
    pub id: PartyId,
    pub name: String,
    pub kind: CounterpartyKind,
}

/// Registering an account (S-003).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterAccount {
    /// As entered; stored trimmed (ADR-0029, ADR-0055).
    pub name: String,
    /// Each with an exact share; the shares sum to exactly 1 (ADR-0019).
    pub owners: Vec<Owner>,
    /// A party of kind institution, or none, as for cash (ADR-0027).
    pub institution: Option<PartyId>,
    /// Proceed although a registered account with the same name exists (ADR-0055).
    pub despite_same_name: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterAccountError {
    /// The name is empty after trimming (ADR-0055).
    EmptyName,
    /// Current registered accounts with the same name; a warning, overridden with
    /// `despite_same_name` (ADR-0029, ADR-0055).
    SameName {
        accounts: Vec<AccountId>,
    },
    /// The shares do not sum to exactly 1; `sum` is their actual sum (ADR-0019).
    SharesDoNotSumToOne {
        sum: ShareSum,
    },
    /// A share or the sum of the shares is too precise to store or state.
    SharesTooPrecise,
    /// Members and parties outside the boundary among the owners (ADR-0023).
    MixedOwners,
    /// The institution is not a party of kind institution (ADR-0027).
    NotAnInstitution {
        party: PartyId,
    },
    /// A system party among the owners (ADR-0055).
    SystemPartyOwner {
        party: PartyId,
    },
    /// An owner or the institution is no current party of the household.
    UnknownParty {
        party: PartyId,
    },
    /// A party is an owner more than once.
    DuplicateOwner {
        party: PartyId,
    },
    Unavailable,
}

/// A registered account with the names of its parties, as lists show it (S-003).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredAccount {
    pub id: AccountId,
    pub name: String,
    /// In the order of their parties' IDs, so in the order the parties were created.
    pub owners: Vec<AccountOwner>,
    pub institution: Option<AccountInstitution>,
    pub version: Version,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountOwner {
    pub party: PartyId,
    pub name: String,
    pub share: OwnershipShare,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountInstitution {
    pub party: PartyId,
    pub name: String,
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
    pub today: Date,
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
    fn register_counterparty(
        &self,
        acting: MemberId,
        counterparty: RegisterCounterparty,
    ) -> BoxFuture<'_, Result<PartyId, RegisterCounterpartyError>>;
    fn counterparties(&self) -> BoxFuture<'_, Result<Vec<Counterparty>, Unavailable>>;
    fn register_account(
        &self,
        acting: MemberId,
        account: RegisterAccount,
    ) -> BoxFuture<'_, Result<AccountId, RegisterAccountError>>;
    fn accounts(&self) -> BoxFuture<'_, Result<Vec<RegisteredAccount>, Unavailable>>;
}

/// The application layer on PostgreSQL. Each command is one transaction across the
/// contexts it touches (ADR-0033, decision 4).
#[derive(Clone)]
pub struct PgApp {
    pool: PgPool,
    settings: Arc<Settings>,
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

    /// Who `email` is: before first setup only the setup email is let in, afterwards
    /// only login identities (ADR-0024, ADR-0026).
    pub async fn session(&self, email: String) -> Result<Session, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        let Some(household) = household::household(&mut connection)
            .await
            .map_err(unavailable)?
        else {
            return Ok(if self.is_setup_email(&email) {
                Session::FirstSetupPending
            } else {
                Session::Denied
            });
        };
        let Some(member) = access::member_for(&mut connection, &email)
            .await
            .map_err(unavailable)?
        else {
            return Ok(Session::Denied);
        };
        let Some(party) = household::party(&mut connection, member.party())
            .await
            .map_err(unavailable)?
        else {
            return Ok(Session::Denied);
        };
        Ok(Session::Member(SignedIn {
            member: Member {
                id: member,
                name: party.name.unwrap_or_default(),
                kind: party.kind,
            },
            today: self.today_in(&household.time_zone),
            time_zone: household.time_zone,
        }))
    }

    /// Creates the household with its first member, its opening party and that
    /// party's implicit account, and maps `email` to the first member (S-001).
    pub async fn first_setup(
        &self,
        email: String,
        setup: FirstSetup,
    ) -> Result<MemberId, FirstSetupError> {
        let mut transaction = self.pool.begin().await.map_err(setup_unavailable)?;
        if household::household_exists(&mut transaction)
            .await
            .map_err(setup_unavailable)?
        {
            return Err(FirstSetupError::HouseholdExists);
        }
        if !self.is_setup_email(&email) {
            return Err(FirstSetupError::NotTheSetupEmail);
        }
        let name = Name::new(&setup.member_name).ok_or(FirstSetupError::EmptyName)?;
        let time_zone =
            TimeZone::from_name(&setup.time_zone).ok_or(FirstSetupError::UnknownTimeZone)?;
        let member = MemberId::from_party(PartyId::from_uuid(Uuid::now_v7()));
        let opening_party = PartyId::from_uuid(Uuid::now_v7());
        let created = household::create_household(
            &mut transaction,
            household::NewHousehold {
                id: HouseholdId::from_uuid(Uuid::now_v7()),
                time_zone,
                first_member: member,
                first_member_name: &name,
                opening_party,
            },
        )
        .await;
        match created {
            Ok(()) => {}
            Err(household::CreateError::HouseholdExists) => {
                return Err(FirstSetupError::HouseholdExists);
            }
            Err(household::CreateError::Database(error)) => return Err(setup_unavailable(error)),
        }
        ledger::create_implicit_account(
            &mut transaction,
            AccountId::from_uuid(Uuid::now_v7()),
            opening_party,
            member,
        )
        .await
        .map_err(setup_unavailable)?;
        access::map(
            &mut transaction,
            LoginIdentityId::from_uuid(Uuid::now_v7()),
            &email,
            member,
            member,
        )
        .await
        .map_err(setup_unavailable)?;
        transaction.commit().await.map_err(setup_unavailable)?;
        Ok(member)
    }

    /// Adds a member, recorded by `acting` (S-001, ADR-0028). A name that a current
    /// party has already is a warning unless `despite_same_name` (ADR-0048).
    pub async fn add_member(
        &self,
        acting: MemberId,
        member: AddMember,
    ) -> Result<MemberId, AddMemberError> {
        let name = Name::new(&member.name).ok_or(AddMemberError::EmptyName)?;
        let mut transaction = self.pool.begin().await.map_err(add_unavailable)?;
        household::lock_household(&mut transaction)
            .await
            .map_err(add_unavailable)?;
        let Some(current) = household::household(&mut transaction)
            .await
            .map_err(add_unavailable)?
        else {
            return Err(AddMemberError::Unavailable);
        };
        if !member.despite_same_name {
            let parties = parties_named(&mut transaction, &name)
                .await
                .map_err(add_unavailable)?;
            if !parties.is_empty() {
                return Err(AddMemberError::SameName { parties });
            }
        }
        let id = MemberId::from_party(PartyId::from_uuid(Uuid::now_v7()));
        household::add_member(&mut transaction, current.id, id, &name, acting)
            .await
            .map_err(add_unavailable)?;
        transaction.commit().await.map_err(add_unavailable)?;
        Ok(id)
    }

    /// The members, in the order they were added.
    pub async fn members(&self) -> Result<Vec<Member>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        let parties = household::current_parties(&mut connection)
            .await
            .map_err(unavailable)?;
        Ok(parties
            .into_iter()
            .filter(|party| party.inside_boundary)
            .map(|party| Member {
                id: MemberId::from_party(party.id),
                name: party.name.unwrap_or_default(),
                kind: party.kind,
            })
            .collect())
    }

    /// Registers a counterparty with its implicit account, recorded by `acting` (S-002,
    /// ADR-0013, ADR-0028). A name that a current party has already, a member's
    /// included, is a warning unless `despite_same_name` (ADR-0029, ADR-0048).
    pub async fn register_counterparty(
        &self,
        acting: MemberId,
        counterparty: RegisterCounterparty,
    ) -> Result<PartyId, RegisterCounterpartyError> {
        let name = Name::new(&counterparty.name).ok_or(RegisterCounterpartyError::EmptyName)?;
        let mut transaction = self.pool.begin().await.map_err(register_unavailable)?;
        household::lock_household(&mut transaction)
            .await
            .map_err(register_unavailable)?;
        let Some(current) = household::household(&mut transaction)
            .await
            .map_err(register_unavailable)?
        else {
            return Err(RegisterCounterpartyError::Unavailable);
        };
        if !counterparty.despite_same_name {
            let parties = parties_named(&mut transaction, &name)
                .await
                .map_err(register_unavailable)?;
            if !parties.is_empty() {
                return Err(RegisterCounterpartyError::SameName { parties });
            }
        }
        let id = PartyId::from_uuid(Uuid::now_v7());
        household::register_counterparty(
            &mut transaction,
            current.id,
            id,
            &name,
            counterparty.kind,
            acting,
        )
        .await
        .map_err(register_unavailable)?;
        ledger::create_implicit_account(
            &mut transaction,
            AccountId::from_uuid(Uuid::now_v7()),
            id,
            acting,
        )
        .await
        .map_err(register_unavailable)?;
        transaction.commit().await.map_err(register_unavailable)?;
        Ok(id)
    }

    /// The registered counterparties, in the order they were registered. System
    /// parties are not among them (S-002, ADR-0048).
    pub async fn counterparties(&self) -> Result<Vec<Counterparty>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        let parties = household::current_parties(&mut connection)
            .await
            .map_err(unavailable)?;
        Ok(parties
            .into_iter()
            .filter(|party| !party.inside_boundary)
            .filter_map(|party| {
                Some(Counterparty {
                    id: party.id,
                    kind: CounterpartyKind::from_party_kind(party.kind)?,
                    name: party.name?,
                })
            })
            .collect())
    }

    /// Registers an account, recorded by `acting` (S-003, ADR-0028). Its owners are each
    /// named once with shares summing to exactly 1 (ADR-0019), all members or all
    /// outside the boundary (ADR-0023), and no system party (ADR-0055). Its institution
    /// is of kind institution (ADR-0027). A name that a current registered account has
    /// already is a warning unless `despite_same_name` (ADR-0029, ADR-0055).
    pub async fn register_account(
        &self,
        acting: MemberId,
        account: RegisterAccount,
    ) -> Result<AccountId, RegisterAccountError> {
        let name = Name::new(&account.name).ok_or(RegisterAccountError::EmptyName)?;
        iasion_ledger::check_owners(&account.owners).map_err(|error| match error {
            OwnersError::DuplicateOwner { party } => RegisterAccountError::DuplicateOwner { party },
            OwnersError::SharesTooPrecise => RegisterAccountError::SharesTooPrecise,
            OwnersError::SharesDoNotSumToOne { sum } => {
                RegisterAccountError::SharesDoNotSumToOne { sum }
            }
        })?;
        let mut transaction = self.pool.begin().await.map_err(account_unavailable)?;
        household::lock_household(&mut transaction)
            .await
            .map_err(account_unavailable)?;
        if !household::household_exists(&mut transaction)
            .await
            .map_err(account_unavailable)?
        {
            return Err(RegisterAccountError::Unavailable);
        }
        let parties = household::current_parties(&mut transaction)
            .await
            .map_err(account_unavailable)?;
        let find = |id: PartyId| {
            parties
                .iter()
                .find(|party| party.id == id)
                .ok_or(RegisterAccountError::UnknownParty { party: id })
        };
        let mut owners = Vec::with_capacity(account.owners.len());
        for owner in &account.owners {
            let party = find(owner.party)?;
            if party.kind == PartyKind::System {
                return Err(RegisterAccountError::SystemPartyOwner { party: party.id });
            }
            owners.push(party);
        }
        if owners.iter().any(|party| party.inside_boundary)
            && owners.iter().any(|party| !party.inside_boundary)
        {
            return Err(RegisterAccountError::MixedOwners);
        }
        if let Some(institution) = account.institution
            && find(institution)?.kind != PartyKind::Institution
        {
            return Err(RegisterAccountError::NotAnInstitution { party: institution });
        }
        if !account.despite_same_name {
            let accounts: Vec<AccountId> = ledger::registered_accounts(&mut transaction)
                .await
                .map_err(account_unavailable)?
                .into_iter()
                .filter(|existing| {
                    existing
                        .name
                        .as_deref()
                        .is_some_and(|other| name.is_same_as(other))
                })
                .map(|existing| existing.id)
                .collect();
            if !accounts.is_empty() {
                return Err(RegisterAccountError::SameName { accounts });
            }
        }
        let id = AccountId::from_uuid(Uuid::now_v7());
        ledger::register_account(
            &mut transaction,
            ledger::NewAccount {
                id,
                name: &name,
                owners: &account.owners,
                institution: account.institution,
                recorded_by: acting,
            },
        )
        .await
        .map_err(account_unavailable)?;
        transaction.commit().await.map_err(account_unavailable)?;
        Ok(id)
    }

    /// The registered accounts, in the order they were registered, with the names of
    /// their owners and institution. Implicit accounts are not among them (ADR-0013).
    pub async fn accounts(&self) -> Result<Vec<RegisteredAccount>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        let accounts = ledger::registered_accounts(&mut connection)
            .await
            .map_err(unavailable)?;
        let parties = household::current_parties(&mut connection)
            .await
            .map_err(unavailable)?;
        let name_of = |id: PartyId| {
            parties
                .iter()
                .find(|party| party.id == id)
                .and_then(|party| party.name.clone())
                .unwrap_or_default()
        };
        Ok(accounts
            .into_iter()
            .map(|account| RegisteredAccount {
                id: account.id,
                name: account.name.unwrap_or_default(),
                owners: account
                    .owners
                    .into_iter()
                    .map(|owner| AccountOwner {
                        party: owner.party,
                        name: name_of(owner.party),
                        share: owner.share,
                    })
                    .collect(),
                institution: account.institution.map(|party| AccountInstitution {
                    party,
                    name: name_of(party),
                }),
                version: account.version,
            })
            .collect())
    }

    /// The household, or `None` before first setup.
    pub async fn household(&self) -> Result<Option<Household>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        household::household(&mut connection)
            .await
            .map_err(unavailable)
    }

    pub async fn party(&self, id: PartyId) -> Result<Option<Party>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        household::party(&mut connection, id)
            .await
            .map_err(unavailable)
    }

    /// The implicit accounts of `party`: exactly one for a party outside the boundary,
    /// none for a member (ADR-0013).
    pub async fn implicit_accounts(&self, party: PartyId) -> Result<Vec<Account>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        ledger::implicit_accounts(&mut connection, party)
            .await
            .map_err(unavailable)
    }

    pub async fn login_identities(&self) -> Result<Vec<LoginIdentity>, Unavailable> {
        let mut connection = self.pool.acquire().await.map_err(unavailable)?;
        access::current(&mut connection).await.map_err(unavailable)
    }

    /// Today in the household's time zone, or `None` before first setup (ADR-0030).
    pub async fn today(&self) -> Result<Option<Date>, Unavailable> {
        Ok(self
            .household()
            .await?
            .map(|household| self.today_in(&household.time_zone)))
    }

    fn today_in(&self, time_zone: &TimeZone) -> Date {
        time_zone.date_at(self.clock.now())
    }

    /// The setup email is compared trimmed and lowercased (ADR-0037, decision 8). An
    /// empty setting admits nobody.
    fn is_setup_email(&self, email: &str) -> bool {
        let setup = normalize_email(&self.settings.setup_email);
        !setup.is_empty() && normalize_email(email) == setup
    }
}

/// The current parties whose name is the same as `name` (ADR-0029): members and
/// parties outside the boundary alike. System parties have no name and never match
/// (ADR-0048).
async fn parties_named(
    connection: &mut sqlx::PgConnection,
    name: &Name,
) -> sqlx::Result<Vec<PartyId>> {
    Ok(household::current_parties(connection)
        .await?
        .into_iter()
        .filter(|party| {
            party
                .name
                .as_deref()
                .is_some_and(|other| name.is_same_as(other))
        })
        .map(|party| party.id)
        .collect())
}

/// Logs a database error by its kind only: the message can contain values, such as an
/// email in a constraint's detail, and logs carry none (ADR-0037, decision 14).
fn unavailable(error: sqlx::Error) -> Unavailable {
    let code = match &error {
        sqlx::Error::Database(database) => database.code().map(|code| code.into_owned()),
        _ => None,
    };
    tracing::error!(
        kind = error_kind(&error),
        code = code.as_deref().unwrap_or("-"),
        "database error"
    );
    Unavailable
}

fn error_kind(error: &sqlx::Error) -> &'static str {
    match error {
        sqlx::Error::Database(_) => "database",
        sqlx::Error::PoolTimedOut => "pool timed out",
        sqlx::Error::PoolClosed => "pool closed",
        sqlx::Error::Io(_) => "io",
        sqlx::Error::Decode(_) | sqlx::Error::ColumnDecode { .. } => "decode",
        sqlx::Error::RowNotFound => "row not found",
        _ => "other",
    }
}

fn setup_unavailable(error: sqlx::Error) -> FirstSetupError {
    unavailable(error);
    FirstSetupError::Unavailable
}

fn add_unavailable(error: sqlx::Error) -> AddMemberError {
    unavailable(error);
    AddMemberError::Unavailable
}

fn register_unavailable(error: sqlx::Error) -> RegisterCounterpartyError {
    unavailable(error);
    RegisterCounterpartyError::Unavailable
}

fn account_unavailable(error: sqlx::Error) -> RegisterAccountError {
    unavailable(error);
    RegisterAccountError::Unavailable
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

    fn register_counterparty(
        &self,
        acting: MemberId,
        counterparty: RegisterCounterparty,
    ) -> BoxFuture<'_, Result<PartyId, RegisterCounterpartyError>> {
        Box::pin(PgApp::register_counterparty(self, acting, counterparty))
    }

    fn counterparties(&self) -> BoxFuture<'_, Result<Vec<Counterparty>, Unavailable>> {
        Box::pin(PgApp::counterparties(self))
    }

    fn register_account(
        &self,
        acting: MemberId,
        account: RegisterAccount,
    ) -> BoxFuture<'_, Result<AccountId, RegisterAccountError>> {
        Box::pin(PgApp::register_account(self, acting, account))
    }

    fn accounts(&self) -> BoxFuture<'_, Result<Vec<RegisteredAccount>, Unavailable>> {
        Box::pin(PgApp::accounts(self))
    }
}
