//! First setup and the members (S-001): `POST /api/household`, `GET` and
//! `POST /api/members`; the household's currency (S-017): `GET /api/currencies` and
//! `POST /api/household/currency`. The rules are the application layer's; this maps its answers
//! to responses and its errors to problem types (ADR-0036, decision 9).

use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use iasion_app::{
    AddMember, AddMemberError, ChangeCurrency, ChangeCurrencyError, FirstSetupError,
    Member as AppMember, MemberId, PartyKind, Session as AppSession, SignedIn, TimeZone, Unit,
    Version,
};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::problem::{self, Current, ProblemType};
use crate::transactions::FactVersion;
use crate::{AppState, Caller, VerifiedEmail};

/// First setup: the first member's name, and the household's time zone (S-001) and currency
/// (S-017).
#[derive(Deserialize, ToSchema)]
pub(crate) struct FirstSetup {
    /// As entered; stored trimmed, and rejected if empty.
    member_name: String,
    /// An IANA time zone name, spelt as the IANA database spells it.
    time_zone: String,
    /// The code of one of `GET /api/currencies`.
    #[schema(example = "EUR")]
    currency: String,
}

/// A currency amounts can be in: a national currency of ISO 4217.
#[derive(Serialize, ToSchema)]
pub(crate) struct Currency {
    #[schema(example = "EUR")]
    code: String,
    /// How many decimals an amount in it has: 2 for the euro, 0 for the yen.
    decimals: u32,
}

impl From<Unit> for Currency {
    fn from(unit: Unit) -> Self {
        Self {
            code: unit.code().to_string(),
            decimals: unit.minor_unit_decimals(),
        }
    }
}

/// The household as the session shows it.
#[derive(Serialize, ToSchema)]
pub(crate) struct Household {
    /// The household's IANA time zone (ADR-0030).
    time_zone: String,
    /// Today in that time zone (ADR-0030), `YYYY-MM-DD` (ADR-0036, decision 13).
    #[schema(format = Date)]
    today: String,
    /// What every amount is recorded and shown in (S-017).
    currency: Currency,
    /// What a change of the currency names.
    version: FactVersion,
}

impl Household {
    pub(crate) fn of(signed_in: &SignedIn) -> Self {
        Self::new(
            &signed_in.time_zone,
            signed_in.today,
            signed_in.currency,
            signed_in.household_version.clone(),
        )
    }

    fn new(time_zone: &TimeZone, today: Date, currency: Unit, version: Version) -> Self {
        Self {
            time_zone: time_zone.name().to_string(),
            today: today.to_string(),
            currency: currency.into(),
            version: version.into(),
        }
    }
}

/// Changing the household's currency (S-017).
#[derive(Deserialize, ToSchema)]
pub(crate) struct CurrencyChange {
    /// The code of one of `GET /api/currencies`.
    #[schema(example = "EUR")]
    currency: String,
    /// The number of the household's version it replaces, which must be the current one.
    version: u32,
}

/// The household was set up.
#[derive(Serialize, ToSchema)]
pub(crate) struct FirstSetupDone {
    /// The first member, mapped to the email that ran first setup.
    member: MemberRef,
}

/// A member, as the session names them.
#[derive(Serialize, ToSchema)]
pub(crate) struct MemberRef {
    id: String,
    name: String,
}

/// A member of the household.
#[derive(Serialize, ToSchema)]
pub(crate) struct Member {
    id: String,
    name: String,
    /// Always `natural_person` for a member (S-001).
    party_kind: PartyKindName,
}

/// What sort of party it is.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PartyKindName {
    NaturalPerson,
    LegalEntity,
    Institution,
    PublicBody,
    Aggregate,
    System,
}

impl From<PartyKind> for PartyKindName {
    fn from(kind: PartyKind) -> Self {
        match kind {
            PartyKind::NaturalPerson => Self::NaturalPerson,
            PartyKind::LegalEntity => Self::LegalEntity,
            PartyKind::Institution => Self::Institution,
            PartyKind::PublicBody => Self::PublicBody,
            PartyKind::Aggregate => Self::Aggregate,
            PartyKind::System => Self::System,
        }
    }
}

/// Adding a member (S-001).
#[derive(Deserialize, ToSchema)]
pub(crate) struct NewMember {
    /// As entered; stored trimmed, and rejected if empty.
    name: String,
    /// Add the member although a party with the same name exists (ADR-0048).
    #[serde(default)]
    despite_same_name: bool,
}

impl MemberRef {
    pub(crate) fn of(member: &AppMember) -> Self {
        Self {
            id: member.id.to_string(),
            name: member.name.clone(),
        }
    }
}

impl From<AppMember> for Member {
    fn from(member: AppMember) -> Self {
        Self {
            id: member.id.to_string(),
            name: member.name,
            party_kind: member.kind.into(),
        }
    }
}

/// Runs first setup (S-001): only while no household exists, only for the setup email
/// (ADR-0024).
#[utoipa::path(
    post,
    path = "/api/household",
    request_body = FirstSetup,
    responses(
        (status = CREATED, body = FirstSetupDone, description = "The household exists now"),
        (status = BAD_REQUEST, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Not a first setup (`invalid-body`)"),
        (status = FORBIDDEN, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Not the email named for first setup"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "A household exists already (`household-exists`)"),
        (status = UNPROCESSABLE_ENTITY, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "An empty name (`empty-name`), an unknown time zone (`unknown-time-zone`) \
                or currency (`unknown-currency`)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn first_setup(
    State(state): State<AppState>,
    Extension(VerifiedEmail(email)): Extension<VerifiedEmail>,
    body: Result<Json<FirstSetup>, JsonRejection>,
) -> Response {
    let Json(body) = match body {
        Ok(body) => body,
        Err(_) => return invalid_body(),
    };
    let setup = iasion_app::FirstSetup {
        member_name: body.member_name,
        time_zone: body.time_zone,
        currency: body.currency,
    };
    let member = match state.app.first_setup(email, setup).await {
        Ok(member) => member,
        Err(error) => return first_setup_problem(error),
    };
    match find_member(&state, member).await {
        Some(member) => (
            StatusCode::CREATED,
            Json(FirstSetupDone {
                member: MemberRef::of(&member),
            }),
        )
            .into_response(),
        None => crate::database_unavailable(),
    }
}

fn first_setup_problem(error: FirstSetupError) -> Response {
    match error {
        FirstSetupError::NotTheSetupEmail => crate::denied("not the setup email"),
        FirstSetupError::HouseholdExists => problem::response(
            StatusCode::CONFLICT,
            ProblemType::HouseholdExists,
            "A household exists already",
        ),
        FirstSetupError::EmptyName => empty_name(),
        FirstSetupError::UnknownTimeZone => problem::response(
            StatusCode::UNPROCESSABLE_ENTITY,
            ProblemType::UnknownTimeZone,
            "This is not a known IANA time zone",
        ),
        FirstSetupError::UnknownCurrency => unknown_currency(),
        FirstSetupError::Unavailable => crate::database_unavailable(),
    }
}

fn unknown_currency() -> Response {
    problem::response(
        StatusCode::UNPROCESSABLE_ENTITY,
        ProblemType::UnknownCurrency,
        "This is not a national currency of ISO 4217",
    )
}

/// The currencies a household can count in, by code (S-017). Served while first setup is
/// pending too, which asks for one.
#[utoipa::path(
    get,
    path = "/api/currencies",
    responses((status = OK, body = Vec<Currency>, description = "The currencies")),
)]
pub(crate) async fn list_currencies() -> Response {
    let currencies: Vec<Currency> = Unit::ALL.iter().copied().map(Currency::from).collect();
    Json(currencies).into_response()
}

/// Changes the household's currency, recorded by the signed-in member (S-017), while no
/// amount counts. To the one it has stores nothing. Answers with the household as the session
/// shows it.
#[utoipa::path(
    post,
    path = "/api/household/currency",
    request_body = CurrencyChange,
    responses(
        (status = OK, body = Household, description = "The household in its new currency"),
        (status = BAD_REQUEST, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Not a change of the currency (`invalid-body`)"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Another version is current (`version-not-current`, with the household \
                in `current`); an opening balance or a transaction that is not void is in the \
                current currency (`currency-in-use`); or no household exists yet \
                (`first-setup-pending`)"),
        (status = UNPROCESSABLE_ENTITY, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "An unknown currency (`unknown-currency`)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn change_currency(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
    body: Result<Json<CurrencyChange>, JsonRejection>,
) -> Response {
    let AppSession::Member(signed_in) = &caller else {
        return first_setup_pending();
    };
    let Ok(Json(body)) = body else {
        return invalid_body();
    };
    let change = ChangeCurrency {
        version: body.version,
        currency: body.currency,
    };
    let shown = |household: iasion_app::Household| {
        Household::new(
            &household.time_zone,
            signed_in.today,
            household.currency,
            household.version,
        )
    };
    match state.app.change_currency(signed_in.member.id, change).await {
        Ok(household) => Json(shown(household)).into_response(),
        Err(ChangeCurrencyError::UnknownCurrency) => unknown_currency(),
        Err(ChangeCurrencyError::VersionNotCurrent { current }) => {
            problem::version_not_current(Current::Household(Box::new(shown(*current))))
        }
        Err(ChangeCurrencyError::AmountsRecorded) => problem::response(
            StatusCode::CONFLICT,
            ProblemType::CurrencyInUse,
            "Amounts are recorded in the current currency",
        ),
        Err(ChangeCurrencyError::Unavailable) => crate::database_unavailable(),
    }
}

/// The members, in the order they were added.
#[utoipa::path(
    get,
    path = "/api/members",
    responses(
        (status = OK, body = Vec<Member>, description = "The members"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No household exists yet (`first-setup-pending`)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn list_members(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
) -> Response {
    if acting_member(&caller).is_none() {
        return first_setup_pending();
    }
    match state.app.members().await {
        Ok(members) => {
            Json(members.into_iter().map(Member::from).collect::<Vec<_>>()).into_response()
        }
        Err(_) => crate::database_unavailable(),
    }
}

/// Adds a member, recorded by the signed-in member (S-001, ADR-0028). A name that a
/// party has already is a conflict unless `despite_same_name` (ADR-0048).
#[utoipa::path(
    post,
    path = "/api/members",
    request_body = NewMember,
    responses(
        (status = CREATED, body = Member, description = "The new member"),
        (status = BAD_REQUEST, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Not a new member (`invalid-body`)"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "A party has this name (`same-name`, naming them in `parties`), \
                or no household exists yet (`first-setup-pending`)"),
        (status = UNPROCESSABLE_ENTITY, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "An empty name (`empty-name`)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn add_member(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
    body: Result<Json<NewMember>, JsonRejection>,
) -> Response {
    let Some(acting) = acting_member(&caller) else {
        return first_setup_pending();
    };
    let Json(body) = match body {
        Ok(body) => body,
        Err(_) => return invalid_body(),
    };
    let add = AddMember {
        name: body.name,
        despite_same_name: body.despite_same_name,
    };
    let member = match state.app.add_member(acting, add).await {
        Ok(member) => member,
        Err(AddMemberError::EmptyName) => return empty_name(),
        Err(AddMemberError::SameName { parties }) => {
            return problem::same_name(parties.iter().map(ToString::to_string).collect());
        }
        Err(AddMemberError::Unavailable) => return crate::database_unavailable(),
    };
    match find_member(&state, member).await {
        Some(member) => (StatusCode::CREATED, Json(Member::from(member))).into_response(),
        None => crate::database_unavailable(),
    }
}

/// The member a request is served for with the household's currency, or `None` while first
/// setup is pending.
pub(crate) fn member_and_currency(caller: &AppSession) -> Option<(MemberId, Unit)> {
    match caller {
        AppSession::Member(signed_in) => Some((signed_in.member.id, signed_in.currency)),
        AppSession::FirstSetupPending | AppSession::Denied => None,
    }
}

/// The member a request is served for, or `None` while first setup is pending.
pub(crate) fn acting_member(caller: &AppSession) -> Option<MemberId> {
    match caller {
        AppSession::Member(signed_in) => Some(signed_in.member.id),
        AppSession::FirstSetupPending | AppSession::Denied => None,
    }
}

/// The member just written, as the members list shows them; `None` if it cannot be
/// read back.
async fn find_member(state: &AppState, id: MemberId) -> Option<AppMember> {
    state
        .app
        .members()
        .await
        .ok()?
        .into_iter()
        .find(|member| member.id == id)
}

pub(crate) fn first_setup_pending() -> Response {
    problem::response(
        StatusCode::CONFLICT,
        ProblemType::FirstSetupPending,
        "No household exists yet; only first setup is served",
    )
}

pub(crate) fn empty_name() -> Response {
    problem::response(
        StatusCode::UNPROCESSABLE_ENTITY,
        ProblemType::EmptyName,
        "A name must not be empty",
    )
}

pub(crate) fn invalid_body() -> Response {
    problem::response(
        StatusCode::BAD_REQUEST,
        ProblemType::InvalidBody,
        "The request body does not have the expected fields",
    )
}
