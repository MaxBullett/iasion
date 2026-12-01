//! The accounts (S-003): `GET` and `POST /api/accounts`. The rules are the application
//! layer's; this maps its answers to responses and its errors to problem types
//! (ADR-0036, decision 9).

use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use iasion_app::{
    AccountId, Owner, OwnershipShare, PartyId, RegisterAccount, RegisterAccountError,
    RegisteredAccount,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::household::{acting_member, empty_name, first_setup_pending, invalid_body};
use crate::problem::{self, ProblemType};
use crate::{AppState, Caller};

/// What every account holds in R1: EUR only (ADR-0055, decision 4). Not stored; until
/// OQ-047 is decided, a constant of the release.
const R1_UNITS: [&str; 1] = ["EUR"];

/// A registered account (S-003).
#[derive(Serialize, ToSchema)]
pub(crate) struct Account {
    id: String,
    name: String,
    /// In the order the parties were created. Their shares sum to exactly 1.
    owners: Vec<AccountOwner>,
    /// `null` for an account at no institution, such as cash.
    #[schema(required = true)]
    institution: Option<AccountInstitution>,
    /// The units the account holds: `["EUR"]` for every account in R1 (ADR-0055).
    units: Vec<String>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct AccountOwner {
    party: String,
    name: String,
    share: Share,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct AccountInstitution {
    party: String,
    name: String,
}

/// An ownership share: an exact fraction greater than 0 and at most 1, reduced in
/// answers (ADR-0019).
#[derive(Serialize, Deserialize, ToSchema)]
pub(crate) struct Share {
    #[schema(minimum = 1)]
    numerator: u64,
    #[schema(minimum = 1)]
    denominator: u64,
}

/// Registering an account (S-003).
#[derive(Deserialize, ToSchema)]
pub(crate) struct NewAccount {
    /// As entered; stored trimmed, and rejected if empty.
    name: String,
    /// Each party once; the shares sum to exactly 1.
    owners: Vec<NewOwner>,
    /// A party of kind institution, or `null` (or missing) for none.
    #[serde(default)]
    #[schema(format = Uuid)]
    institution: Option<String>,
    /// Register it although an account with the same name exists (ADR-0055).
    #[serde(default)]
    despite_same_name: bool,
}

#[derive(Deserialize, ToSchema)]
pub(crate) struct NewOwner {
    #[schema(format = Uuid)]
    party: String,
    share: Share,
}

impl From<RegisteredAccount> for Account {
    fn from(account: RegisteredAccount) -> Self {
        Self {
            id: account.id.to_string(),
            name: account.name,
            owners: account
                .owners
                .into_iter()
                .map(|owner| AccountOwner {
                    party: owner.party.to_string(),
                    name: owner.name,
                    share: Share {
                        numerator: owner.share.numerator(),
                        denominator: owner.share.denominator(),
                    },
                })
                .collect(),
            institution: account.institution.map(|institution| AccountInstitution {
                party: institution.party.to_string(),
                name: institution.name,
            }),
            units: R1_UNITS.iter().map(ToString::to_string).collect(),
        }
    }
}

impl NewAccount {
    /// The command, or `None` if a party ID or a share is not one.
    fn command(self) -> Option<RegisterAccount> {
        let owners = self
            .owners
            .into_iter()
            .map(|owner| {
                Some(Owner {
                    party: owner.party.parse().ok()?,
                    share: OwnershipShare::new(owner.share.numerator, owner.share.denominator)?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let institution = match self.institution {
            Some(id) => Some(id.parse::<PartyId>().ok()?),
            None => None,
        };
        Some(RegisterAccount {
            name: self.name,
            owners,
            institution,
            despite_same_name: self.despite_same_name,
        })
    }
}

/// The registered accounts, in the order they were registered. Implicit accounts are
/// not among them (ADR-0013).
#[utoipa::path(
    get,
    path = "/api/accounts",
    responses(
        (status = OK, body = Vec<Account>, description = "The registered accounts"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No household exists yet (`first-setup-pending`)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn list_accounts(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
) -> Response {
    if acting_member(&caller).is_none() {
        return first_setup_pending();
    }
    match state.app.accounts().await {
        Ok(accounts) => {
            Json(accounts.into_iter().map(Account::from).collect::<Vec<_>>()).into_response()
        }
        Err(_) => crate::database_unavailable(),
    }
}

/// Registers an account, recorded by the signed-in member (S-003, ADR-0028). A name
/// that a registered account has already is a conflict unless `despite_same_name`
/// (ADR-0055).
#[utoipa::path(
    post,
    path = "/api/accounts",
    request_body = NewAccount,
    responses(
        (status = CREATED, body = Account, description = "The new account"),
        (status = BAD_REQUEST, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Not a new account, e.g. a share that is 0 or more than 1 \
                (`invalid-body`)"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "An account has this name (`same-name`, naming them in \
                `accounts`), or no household exists yet (`first-setup-pending`)"),
        (status = UNPROCESSABLE_ENTITY, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "An empty name (`empty-name`); shares that do not sum to 1 \
                (`shares-do-not-sum-to-one`, naming the `sum`) or are too precise \
                (`shares-too-precise`); members and others among the owners \
                (`mixed-owners`); and, naming the party in `parties`, an institution not \
                of kind institution (`not-an-institution`), a system party among the \
                owners (`system-party-owner`), no such party (`unknown-party`) or an \
                owner named twice (`duplicate-owner`)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn register_account(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
    body: Result<Json<NewAccount>, JsonRejection>,
) -> Response {
    let Some(acting) = acting_member(&caller) else {
        return first_setup_pending();
    };
    let Some(register) = body.ok().and_then(|Json(body)| body.command()) else {
        return invalid_body();
    };
    let id = match state.app.register_account(acting, register).await {
        Ok(id) => id,
        Err(error) => return register_problem(error),
    };
    match find_account(&state, id).await {
        Some(account) => (StatusCode::CREATED, Json(Account::from(account))).into_response(),
        None => crate::database_unavailable(),
    }
}

fn register_problem(error: RegisterAccountError) -> Response {
    let unprocessable = |problem_type, title| {
        problem::response(StatusCode::UNPROCESSABLE_ENTITY, problem_type, title)
    };
    match error {
        RegisterAccountError::EmptyName => empty_name(),
        RegisterAccountError::SameName { accounts } => {
            problem::same_account_name(accounts.iter().map(ToString::to_string).collect())
        }
        RegisterAccountError::SharesDoNotSumToOne { sum } => {
            problem::shares_do_not_sum_to_one(sum.numerator(), sum.denominator())
        }
        RegisterAccountError::SharesTooPrecise => unprocessable(
            ProblemType::SharesTooPrecise,
            "The ownership shares are too precise to store",
        ),
        RegisterAccountError::MixedOwners => unprocessable(
            ProblemType::MixedOwners,
            "The owners of an account are all members or all outside the household",
        ),
        RegisterAccountError::NotAnInstitution { party } => problem::about_party(
            ProblemType::NotAnInstitution,
            "The institution is not a party of kind institution",
            party.to_string(),
        ),
        RegisterAccountError::SystemPartyOwner { party } => problem::about_party(
            ProblemType::SystemPartyOwner,
            "A system party owns no account but its implicit account",
            party.to_string(),
        ),
        RegisterAccountError::UnknownParty { party } => problem::about_party(
            ProblemType::UnknownParty,
            "No party of the household has this ID",
            party.to_string(),
        ),
        RegisterAccountError::DuplicateOwner { party } => problem::about_party(
            ProblemType::DuplicateOwner,
            "A party is an owner more than once",
            party.to_string(),
        ),
        RegisterAccountError::Unavailable => crate::database_unavailable(),
    }
}

/// The account just written, as the list shows it; `None` if it cannot be read back.
async fn find_account(state: &AppState, id: AccountId) -> Option<RegisteredAccount> {
    state
        .app
        .accounts()
        .await
        .ok()?
        .into_iter()
        .find(|account| account.id == id)
}
