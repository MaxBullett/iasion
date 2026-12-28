//! Correcting and voiding an opening balance (S-008): `POST
//! /api/opening-balances/{id}/correction` and `/void`, naming the version replaced and
//! answering with the account (ADR-0075, decisions 15 to 17). Recording one is in
//! `accounts`. The rules are the application layer's; this maps its answers to responses
//! and its errors to problem types (ADR-0036, decision 9).

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use iasion_app::{
    CorrectOpeningBalance, CorrectOpeningBalanceError, OpeningBalanceId, RegisteredAccount, Unit,
    Version, VoidOpeningBalance, VoidOpeningBalanceError,
};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::accounts::{
    Account, AmountError, Money, NewOpeningBalance, amount_out_of_range, not_whole_minor_units,
};
use crate::household::{first_setup_pending, invalid_body, member_and_currency};
use crate::problem::{self, Current, ProblemType};
use crate::transactions::VoidedVersion;
use crate::{AppState, Caller};

/// A correction (S-008): the starting point as it should be, in the shape of recording it
/// (ADR-0069), and the version it replaces.
#[derive(Deserialize, ToSchema)]
pub(crate) struct OpeningBalanceCorrection {
    /// The number of the version it replaces, which must be the current one (ADR-0031).
    version: u32,
    /// Today at the latest, and no later than the first flow on the account.
    #[schema(format = Date)]
    first_day: String,
    /// The balance at the start of `first_day`.
    balance: Money,
}

/// Corrects an opening balance, recorded by the signed-in member (S-008, ADR-0028), with
/// its checkpoint and its transaction (ADR-0015). One that changes nothing stores nothing
/// (ADR-0075, decision 8).
#[utoipa::path(
    post,
    path = "/api/opening-balances/{id}/correction",
    params(("id" = String, Path, description = "The opening balance")),
    request_body = OpeningBalanceCorrection,
    responses(
        (status = OK, body = Account, description = "The account with its corrected opening balance"),
        (status = BAD_REQUEST, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Not a correction: no version, or what recording an opening balance \
                refuses to read (`invalid-body`)"),
        (status = NOT_FOUND, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No opening balance has this ID (`unknown-opening-balance`)"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Another version is current (`version-not-current`, with the account \
                in `current`); the opening balance is void (`already-void`, with \
                who voided it and when in `voided`); or no household \
                exists yet (`first-setup-pending`)"),
        (status = UNPROCESSABLE_ENTITY, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Transactions on the account are before the first day \
                (`facts-before-first-day`, naming them in `transactions`); a first day after \
                today (`after-today`, naming `today`); an amount in \
                another currency than the household\'s (`not-the-household-currency`, naming it \
                in `currency`), with more decimals than it has (`not-whole-minor-units`) or of 10^18 or more (`amount-out-of-range`)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn correct_opening_balance(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
    Path(id): Path<String>,
    body: Result<Json<OpeningBalanceCorrection>, JsonRejection>,
) -> Response {
    let Some((acting, currency)) = member_and_currency(&caller) else {
        return first_setup_pending();
    };
    let Ok(opening_balance) = id.parse::<OpeningBalanceId>() else {
        return unknown_opening_balance();
    };
    let Ok(Json(body)) = body else {
        return invalid_body();
    };
    let starting_point = NewOpeningBalance {
        first_day: body.first_day,
        balance: body.balance,
    }
    .starting_point();
    let starting_point = match starting_point {
        Ok(starting_point) => starting_point,
        Err(AmountError::OutOfRange) => return amount_out_of_range(),
        Err(AmountError::Malformed) => return invalid_body(),
    };
    let command = CorrectOpeningBalance {
        opening_balance,
        version: body.version,
        starting_point,
    };
    match state.app.correct_opening_balance(acting, command).await {
        Ok(account) => Json(Account::of(account, currency)).into_response(),
        Err(error) => match error {
            CorrectOpeningBalanceError::UnknownOpeningBalance => unknown_opening_balance(),
            CorrectOpeningBalanceError::AlreadyVoid { voided } => opening_balance_void(voided),
            CorrectOpeningBalanceError::VersionNotCurrent { current } => {
                not_current(*current, currency)
            }
            CorrectOpeningBalanceError::FactsBeforeFirstDay { transactions } => {
                problem::about_transactions(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    ProblemType::FactsBeforeFirstDay,
                    "The account has transactions before this day",
                    transactions,
                )
            }
            CorrectOpeningBalanceError::AfterToday { today } => {
                problem::after_today(today.to_string())
            }
            CorrectOpeningBalanceError::NotWholeMinorUnits => not_whole_minor_units(),
            CorrectOpeningBalanceError::AmountOutOfRange => amount_out_of_range(),
            CorrectOpeningBalanceError::NotTheHouseholdCurrency { currency } => {
                problem::not_the_household_currency(currency, None)
            }
            CorrectOpeningBalanceError::Unavailable => crate::database_unavailable(),
        },
    }
}

/// Voids an opening balance, recorded by the signed-in member (S-008, ADR-0028), while no
/// other fact on the account needs it (ADR-0015, decision 6). A new one can be recorded
/// then.
#[utoipa::path(
    post,
    path = "/api/opening-balances/{id}/void",
    params(("id" = String, Path, description = "The opening balance")),
    request_body = VoidedVersion,
    responses(
        (status = OK, body = Account, description = "The account, without an opening balance"),
        (status = BAD_REQUEST, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No version (`invalid-body`)"),
        (status = NOT_FOUND, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No opening balance has this ID (`unknown-opening-balance`)"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Another version is current (`version-not-current`, with the account \
                in `current`); the opening balance is void (`already-void`, with \
                who voided it and when in `voided`); transactions on \
                the account need it (`opening-balance-in-use`, naming them in \
                `transactions`); or no household exists yet (`first-setup-pending`)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn void_opening_balance(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
    Path(id): Path<String>,
    body: Result<Json<VoidedVersion>, JsonRejection>,
) -> Response {
    let Some((acting, currency)) = member_and_currency(&caller) else {
        return first_setup_pending();
    };
    let Ok(opening_balance) = id.parse::<OpeningBalanceId>() else {
        return unknown_opening_balance();
    };
    let Ok(Json(VoidedVersion { version })) = body else {
        return invalid_body();
    };
    let command = VoidOpeningBalance {
        opening_balance,
        version,
    };
    match state.app.void_opening_balance(acting, command).await {
        Ok(account) => Json(Account::of(account, currency)).into_response(),
        Err(VoidOpeningBalanceError::UnknownOpeningBalance) => unknown_opening_balance(),
        Err(VoidOpeningBalanceError::AlreadyVoid { voided }) => opening_balance_void(voided),
        Err(VoidOpeningBalanceError::VersionNotCurrent { current }) => {
            not_current(*current, currency)
        }
        Err(VoidOpeningBalanceError::InUse { transactions }) => problem::about_transactions(
            StatusCode::CONFLICT,
            ProblemType::OpeningBalanceInUse,
            "The account has transactions that need its opening balance",
            transactions,
        ),
        Err(VoidOpeningBalanceError::Unavailable) => crate::database_unavailable(),
    }
}

fn unknown_opening_balance() -> Response {
    problem::response(
        StatusCode::NOT_FOUND,
        ProblemType::UnknownOpeningBalance,
        "No opening balance has this ID",
    )
}

fn opening_balance_void(voided: Version) -> Response {
    problem::already_void("The opening balance is void", voided)
}

fn not_current(current: RegisteredAccount, currency: Unit) -> Response {
    problem::version_not_current(Current::Account(Box::new(Account::of(current, currency))))
}
