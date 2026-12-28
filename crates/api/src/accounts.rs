//! The accounts (S-003): `GET` and `POST /api/accounts`; their opening balances
//! (S-004): with the account in `POST /api/accounts`, or later in
//! `POST /api/accounts/{id}/opening-balance`. Correcting and voiding one is in
//! `opening_balances`. The rules are the application
//! layer's; this maps its answers to responses and its errors to problem types
//! (ADR-0036, decision 9).

use std::str::FromStr;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use iasion_app::{
    AccountId, OpeningBalance, Owner, OwnershipShare, PartyId, RecordOpeningBalance,
    RecordOpeningBalanceError, RegisterAccount, RegisterAccountError, RegisteredAccount,
    StartingPoint, Unit,
};
use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::household::{empty_name, first_setup_pending, invalid_body, member_and_currency};
use crate::problem::{self, ProblemType};
use crate::transactions::FactVersion;
use crate::{AppState, Caller};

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
    /// The units the account holds: the household's currency for every account in R1 (S-017).
    #[schema(example = json!(["EUR"]))]
    units: Vec<String>,
    /// `null` for an account without a starting point: unknown, not zero (S-004).
    #[schema(required = true)]
    opening_balance: Option<AccountOpeningBalance>,
}

/// An account's positions at the end of `date`, taken as given (S-004, ADR-0014): the
/// balance at the start of `first_day`, the day after, from which the account is
/// tracked (ADR-0069).
#[derive(Serialize, ToSchema)]
pub(crate) struct AccountOpeningBalance {
    /// What its correction and void name (S-008), not the account: a new one after a void
    /// starts again at version 1 (ADR-0075, decision 15).
    id: String,
    version: FactVersion,
    #[schema(format = Date)]
    date: String,
    #[schema(format = Date)]
    first_day: String,
    balance: Money,
    /// Whether it can be voided: only while no other fact on the account needs it
    /// (ADR-0015, decision 6).
    can_void: bool,
}

/// An exact amount of a unit (`docs/conventions.md`). The amount is a decimal string,
/// never a JSON number (ADR-0036, decision 12); answers state it with the unit's minor
/// units: `"2450.00"`.
#[derive(Serialize, Deserialize, ToSchema)]
pub(crate) struct Money {
    #[schema(examples("2450.00", "-120.50"))]
    pub(crate) amount: String,
    /// The household's currency, an ISO 4217 code (S-017).
    #[schema(example = "EUR")]
    pub(crate) unit: String,
}

impl From<iasion_app::Money> for Money {
    fn from(money: iasion_app::Money) -> Self {
        Self {
            amount: money.amount().to_string(),
            unit: money.unit().code().to_string(),
        }
    }
}

impl Money {
    /// The unit it names; `Malformed` if there is no such currency.
    pub(crate) fn unit(&self) -> Result<Unit, AmountError> {
        Unit::from_code(&self.unit).ok_or(AmountError::Malformed)
    }
}

/// Recording an opening balance (S-004): "From a day" (ADR-0069), tracked from
/// `first_day` with `balance` at its start, 0.00 for a new account. It is recorded as
/// the balance at the end of the day before. The first day is today at the latest.
#[derive(Deserialize, ToSchema)]
pub(crate) struct NewOpeningBalance {
    #[schema(format = Date)]
    pub(crate) first_day: String,
    pub(crate) balance: Money,
}

/// Why a body is not a command: malformed, or an amount not even a `Decimal` can hold.
pub(crate) enum AmountError {
    Malformed,
    OutOfRange,
}

impl NewOpeningBalance {
    pub(crate) fn starting_point(self) -> Result<StartingPoint, AmountError> {
        Ok(StartingPoint {
            first_day: civil_date(&self.first_day).ok_or(AmountError::Malformed)?,
            balance: amount(&self.balance.amount)?,
            unit: self.balance.unit()?,
        })
    }
}

/// A date written `YYYY-MM-DD` and nothing else (ADR-0036, decision 13).
pub(crate) fn civil_date(text: &str) -> Option<Date> {
    let bytes = text.as_bytes();
    let shaped = bytes.len() == 10
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    if !shaped {
        return None;
    }
    Date::from_str(text).ok()
}

/// A decimal string: an optional minus, digits, and optionally a point and digits. No
/// grouping, no exponent (ADR-0036, decision 12).
pub(crate) fn amount(text: &str) -> Result<Decimal, AmountError> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let shaped = !whole.is_empty()
        && whole.bytes().all(|byte| byte.is_ascii_digit())
        && (!digits.contains('.') || !fraction.is_empty())
        && fraction.bytes().all(|byte| byte.is_ascii_digit());
    if !shaped {
        return Err(AmountError::Malformed);
    }
    Decimal::from_str_exact(text).map_err(|_| AmountError::OutOfRange)
}

impl AccountOpeningBalance {
    fn new(opening: OpeningBalance, can_void: bool) -> Self {
        Self {
            id: opening.id.to_string(),
            date: opening.date.to_string(),
            first_day: opening.first_day().to_string(),
            balance: opening.balance.into(),
            can_void,
            version: opening.version.into(),
        }
    }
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
    /// Members only, each once; the shares sum to exactly 1 (ADR-0056).
    owners: Vec<NewOwner>,
    /// A party of kind institution, or `null` (or missing) for none.
    #[serde(default)]
    #[schema(format = Uuid)]
    institution: Option<String>,
    /// Register it although an account with the same name exists (ADR-0055).
    #[serde(default)]
    despite_same_name: bool,
    /// When to start tracking it (S-004): its opening balance, recorded with it or not
    /// at all. `null` (or missing) to record it later.
    #[serde(default)]
    opening_balance: Option<NewOpeningBalance>,
}

#[derive(Deserialize, ToSchema)]
pub(crate) struct NewOwner {
    #[schema(format = Uuid)]
    party: String,
    share: Share,
}

impl Account {
    /// The account of a household that counts in `currency`.
    pub(crate) fn of(account: RegisteredAccount, currency: Unit) -> Self {
        let can_void = account.can_void_opening_balance;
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
            units: vec![currency.code().to_string()],
            opening_balance: account
                .opening_balance
                .map(|opening| AccountOpeningBalance::new(opening, can_void)),
        }
    }
}

impl NewAccount {
    /// The command; `Malformed` if a party ID, a share, a date or an amount is not one.
    fn command(self) -> Result<RegisterAccount, AmountError> {
        let owners = self
            .owners
            .into_iter()
            .map(|owner| {
                Some(Owner {
                    party: owner.party.parse().ok()?,
                    share: OwnershipShare::new(owner.share.numerator, owner.share.denominator)?,
                })
            })
            .collect::<Option<Vec<_>>>()
            .ok_or(AmountError::Malformed)?;
        let institution = match self.institution {
            Some(id) => Some(id.parse::<PartyId>().map_err(|_| AmountError::Malformed)?),
            None => None,
        };
        let starting_point = self
            .opening_balance
            .map(NewOpeningBalance::starting_point)
            .transpose()?;
        Ok(RegisterAccount {
            name: self.name,
            owners,
            institution,
            despite_same_name: self.despite_same_name,
            starting_point,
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
    let Some((_, currency)) = member_and_currency(&caller) else {
        return first_setup_pending();
    };
    match state.app.accounts().await {
        Ok(accounts) => Json(
            accounts
                .into_iter()
                .map(|account| Account::of(account, currency))
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(_) => crate::database_unavailable(),
    }
}

/// Registers an account, recorded by the signed-in member (S-003, ADR-0028). A name
/// that a registered account has already is a conflict unless `despite_same_name`
/// (ADR-0055). With `opening_balance`, its starting point is recorded with it, under the
/// rules of `POST /api/accounts/{id}/opening-balance`; if that is rejected, nothing is
/// registered (S-004).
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
                (`shares-too-precise`); and, naming the party in `parties`, an \
                institution not of kind institution (`not-an-institution`), an owner \
                that is not a member (`owner-not-a-member`), no such party \
                (`unknown-party`) or an owner named twice (`duplicate-owner`); for the \
                opening balance, a date after today (`after-today`, naming `today`), an amount in \
                another currency than the household\'s (`not-the-household-currency`, naming it \
                in `currency`), with more decimals than it has (`not-whole-minor-units`) or of 10^18 or more \
                (`amount-out-of-range`)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn register_account(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
    body: Result<Json<NewAccount>, JsonRejection>,
) -> Response {
    let Some((acting, currency)) = member_and_currency(&caller) else {
        return first_setup_pending();
    };
    let register = match body.map(|Json(body)| body.command()) {
        Ok(Ok(register)) => register,
        Ok(Err(AmountError::OutOfRange)) => return amount_out_of_range(),
        Ok(Err(AmountError::Malformed)) | Err(_) => return invalid_body(),
    };
    let id = match state.app.register_account(acting, register).await {
        Ok(id) => id,
        Err(error) => return register_problem(error),
    };
    match find_account(&state, id).await {
        Some(account) => {
            (StatusCode::CREATED, Json(Account::of(account, currency))).into_response()
        }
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
        RegisterAccountError::NotAnInstitution { party } => problem::about_party(
            ProblemType::NotAnInstitution,
            "The institution is not a party of kind institution",
            party.to_string(),
        ),
        RegisterAccountError::OwnerNotAMember { party } => problem::about_party(
            ProblemType::OwnerNotAMember,
            "Only members own an account",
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
        RegisterAccountError::AfterToday { today } => problem::after_today(today.to_string()),
        RegisterAccountError::NotWholeMinorUnits => not_whole_minor_units(),
        RegisterAccountError::AmountOutOfRange => amount_out_of_range(),
        RegisterAccountError::NotTheHouseholdCurrency { currency } => {
            problem::not_the_household_currency(currency, None)
        }
        RegisterAccountError::Unavailable => crate::database_unavailable(),
    }
}

/// Records the account's opening balance, recorded by the signed-in member (S-004,
/// ADR-0028): its balance at the end of a date, or 0.00 at the end of the day before a
/// new account opened (ADR-0015). Answers with the account.
#[utoipa::path(
    post,
    path = "/api/accounts/{id}/opening-balance",
    params(("id" = String, Path, description = "The account")),
    request_body = NewOpeningBalance,
    responses(
        (status = CREATED, body = Account, description = "The account with its opening balance"),
        (status = BAD_REQUEST, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Not an opening balance, e.g. a first day that is not `YYYY-MM-DD` \
                or an amount that is not a decimal string (`invalid-body`)"),
        (status = NOT_FOUND, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No account has this ID (`not-found`)"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "The account has an opening balance (`opening-balance-exists`, \
                naming it in `opening_balance`), or no household exists yet \
                (`first-setup-pending`)"),
        (status = UNPROCESSABLE_ENTITY, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "An implicit account (`implicit-account`); a first day after today \
                (`after-today`, naming `today`); an amount in \
                another currency than the household\'s (`not-the-household-currency`, naming it \
                in `currency`), with more decimals than it has (`not-whole-minor-units`) or of 10^18 or more (`amount-out-of-range`)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn record_opening_balance(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
    Path(id): Path<String>,
    body: Result<Json<NewOpeningBalance>, JsonRejection>,
) -> Response {
    let Some((acting, currency)) = member_and_currency(&caller) else {
        return first_setup_pending();
    };
    let Ok(account) = id.parse::<AccountId>() else {
        return no_such_account();
    };
    let starting_point = match body.map(|Json(body)| body.starting_point()) {
        Ok(Ok(starting_point)) => starting_point,
        Ok(Err(AmountError::OutOfRange)) => return amount_out_of_range(),
        Ok(Err(AmountError::Malformed)) | Err(_) => return invalid_body(),
    };
    let command = RecordOpeningBalance {
        account,
        starting_point,
    };
    if let Err(error) = state.app.record_opening_balance(acting, command).await {
        return opening_balance_problem(error);
    }
    match find_account(&state, account).await {
        Some(account) => {
            (StatusCode::CREATED, Json(Account::of(account, currency))).into_response()
        }
        None => crate::database_unavailable(),
    }
}

fn opening_balance_problem(error: RecordOpeningBalanceError) -> Response {
    match error {
        RecordOpeningBalanceError::UnknownAccount => no_such_account(),
        RecordOpeningBalanceError::ImplicitAccount => problem::response(
            StatusCode::UNPROCESSABLE_ENTITY,
            ProblemType::ImplicitAccount,
            "An implicit account takes no opening balance",
        ),
        RecordOpeningBalanceError::OpeningBalanceExists { opening_balance } => {
            problem::opening_balance_exists(opening_balance.to_string())
        }
        RecordOpeningBalanceError::AfterToday { today } => problem::after_today(today.to_string()),
        RecordOpeningBalanceError::NotWholeMinorUnits => not_whole_minor_units(),
        RecordOpeningBalanceError::AmountOutOfRange => amount_out_of_range(),
        RecordOpeningBalanceError::NotTheHouseholdCurrency { currency } => {
            problem::not_the_household_currency(currency, None)
        }
        RecordOpeningBalanceError::Unavailable => crate::database_unavailable(),
    }
}

pub(crate) fn not_whole_minor_units() -> Response {
    problem::response(
        StatusCode::UNPROCESSABLE_ENTITY,
        ProblemType::NotWholeMinorUnits,
        "The amount has more decimals than its currency",
    )
}

pub(crate) fn amount_out_of_range() -> Response {
    problem::response(
        StatusCode::UNPROCESSABLE_ENTITY,
        ProblemType::AmountOutOfRange,
        "The amount is too large",
    )
}

fn no_such_account() -> Response {
    problem::response(
        StatusCode::NOT_FOUND,
        ProblemType::NotFound,
        "No account has this ID",
    )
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
