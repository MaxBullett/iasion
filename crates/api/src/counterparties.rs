//! The counterparties (S-002): `GET` and `POST /api/counterparties`. The rules are the
//! application layer's; this maps its answers to responses and its errors to problem
//! types (ADR-0036, decision 9).

use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use iasion_app::{
    Counterparty as AppCounterparty, CounterpartyKind, PartyId, RegisterCounterparty,
    RegisterCounterpartyError,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::household::{
    PartyKindName, acting_member, empty_name, first_setup_pending, invalid_body,
};
use crate::problem;
use crate::{AppState, Caller};

/// A party outside the household that is not a system party (S-002).
#[derive(Serialize, ToSchema)]
pub(crate) struct Counterparty {
    id: String,
    name: String,
    /// Never `system`: system parties are not counterparties a member registers.
    party_kind: PartyKindName,
}

/// What sort of party a registered counterparty is: any kind but system (ADR-0048).
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CounterpartyKindName {
    NaturalPerson,
    LegalEntity,
    Institution,
    PublicBody,
    Aggregate,
}

impl From<CounterpartyKindName> for CounterpartyKind {
    fn from(kind: CounterpartyKindName) -> Self {
        match kind {
            CounterpartyKindName::NaturalPerson => Self::NaturalPerson,
            CounterpartyKindName::LegalEntity => Self::LegalEntity,
            CounterpartyKindName::Institution => Self::Institution,
            CounterpartyKindName::PublicBody => Self::PublicBody,
            CounterpartyKindName::Aggregate => Self::Aggregate,
        }
    }
}

/// Registering a counterparty (S-002).
#[derive(Deserialize, ToSchema)]
pub(crate) struct NewCounterparty {
    /// As entered; stored trimmed, and rejected if empty.
    name: String,
    party_kind: CounterpartyKindName,
    /// Register it although a party with the same name exists (ADR-0029, ADR-0048).
    #[serde(default)]
    despite_same_name: bool,
}

impl From<AppCounterparty> for Counterparty {
    fn from(counterparty: AppCounterparty) -> Self {
        Self {
            id: counterparty.id.to_string(),
            name: counterparty.name,
            party_kind: counterparty.kind.party_kind().into(),
        }
    }
}

/// The counterparties, in the order they were registered.
#[utoipa::path(
    get,
    path = "/api/counterparties",
    responses(
        (status = OK, body = Vec<Counterparty>, description = "The counterparties"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No household exists yet (`first-setup-pending`)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn list_counterparties(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
) -> Response {
    if acting_member(&caller).is_none() {
        return first_setup_pending();
    }
    match state.app.counterparties().await {
        Ok(counterparties) => Json(
            counterparties
                .into_iter()
                .map(Counterparty::from)
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(_) => crate::database_unavailable(),
    }
}

/// Registers a counterparty with its implicit account, recorded by the signed-in
/// member (S-002, ADR-0013, ADR-0028). A name that a party has already is a conflict
/// unless `despite_same_name` (ADR-0029, ADR-0048).
#[utoipa::path(
    post,
    path = "/api/counterparties",
    request_body = NewCounterparty,
    responses(
        (status = CREATED, body = Counterparty, description = "The new counterparty"),
        (status = BAD_REQUEST, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Not a new counterparty, e.g. of kind `system` (`invalid-body`)"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "A party has this name (`same-name`, naming them in `parties`), \
                or no household exists yet (`first-setup-pending`)"),
        (status = UNPROCESSABLE_ENTITY, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "An empty name (`empty-name`)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn register_counterparty(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
    body: Result<Json<NewCounterparty>, JsonRejection>,
) -> Response {
    let Some(acting) = acting_member(&caller) else {
        return first_setup_pending();
    };
    let Json(body) = match body {
        Ok(body) => body,
        Err(_) => return invalid_body(),
    };
    let register = RegisterCounterparty {
        name: body.name,
        kind: body.party_kind.into(),
        despite_same_name: body.despite_same_name,
    };
    let id = match state.app.register_counterparty(acting, register).await {
        Ok(id) => id,
        Err(RegisterCounterpartyError::EmptyName) => return empty_name(),
        Err(RegisterCounterpartyError::SameName { parties }) => {
            return problem::same_name(parties.iter().map(ToString::to_string).collect());
        }
        Err(RegisterCounterpartyError::Unavailable) => return crate::database_unavailable(),
    };
    match find_counterparty(&state, id).await {
        Some(counterparty) => {
            (StatusCode::CREATED, Json(Counterparty::from(counterparty))).into_response()
        }
        None => crate::database_unavailable(),
    }
}

/// The counterparty just written, as the list shows it; `None` if it cannot be read
/// back.
async fn find_counterparty(state: &AppState, id: PartyId) -> Option<AppCounterparty> {
    state
        .app
        .counterparties()
        .await
        .ok()?
        .into_iter()
        .find(|counterparty| counterparty.id == id)
}
