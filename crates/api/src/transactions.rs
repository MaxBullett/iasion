//! Recording a transaction (S-005 to S-007): `POST /api/transactions`, a date or an
//! interval, a list of movements and an optional note (ADR-0061, ADR-0065, ADR-0072).
//! Listing them: `GET /api/transactions`, the ones a member recorded, latest first, in
//! pages (ADR-0074, decision 8). Correcting and voiding one (S-008): `POST
//! /api/transactions/{id}/correction` and `/void`, naming the version replaced
//! (ADR-0075, decisions 15 to 17). The rules are the application layer's; this maps its
//! answers to responses and its errors to problem types (ADR-0036, decision 9).

use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use iasion_app::{
    CorrectTransaction, CorrectTransactionError, CorrectedMovement, End, FlowId, MemberId,
    Movement, PartyId, Place, RecordTransaction, RecordTransactionError, RecordedCursor,
    RecordedTransaction, RecordedTransactions, TransactionAccount, TransactionId, TransactionPage,
    ValidTime, Version, VoidTransaction, VoidTransactionError,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::accounts::{AmountError, Money, UnitCode, amount, civil_date};
use crate::household::{acting_member, first_setup_pending, invalid_body};
use crate::problem::{self, About, Current, ProblemType};
use crate::{AppState, Caller};

/// A transaction as recorded (ADR-0072, decision 1). The client sends no flows: the
/// backend builds them, two per movement (decision 3), and reads from the movements
/// whether it is money in, money out or a transfer (ADR-0060, decision 5).
#[derive(Deserialize, ToSchema)]
pub(crate) struct NewTransaction {
    /// One day. A request has `date` or `interval`, never both and never neither.
    #[schema(format = Date)]
    #[serde(default)]
    date: Option<String>,
    /// For an aggregate transaction: a period whose first and last day both count
    /// (ADR-0009, ADR-0065).
    #[serde(default)]
    interval: Option<NewInterval>,
    /// At least one, in the order their flows are built. A transaction has a flow on a
    /// household account (decision 5).
    #[schema(min_items = 1)]
    movements: Vec<NewMovement>,
    /// Optional; stored trimmed, and one that is empty after trimming is none
    /// (ADR-0061, decision 7).
    #[serde(default)]
    note: Option<String>,
}

/// Units going from one account or counterparty to another (glossary: Movement;
/// ADR-0072, decision 2): its amount off `from` and onto `to`, which differ (decision 4).
#[derive(Deserialize, ToSchema)]
pub(crate) struct NewMovement {
    from: Endpoint,
    to: Endpoint,
    /// No sign, more than zero.
    amount: Money,
}

/// One side of a movement: exactly one of `account`, a registered account, and
/// `counterparty`, a current party outside the boundary that is not a system party,
/// standing for its implicit account (ADR-0072, decision 2).
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Endpoint {
    Account(String),
    Counterparty(String),
}

/// An interval of civil dates, `YYYY-MM-DD`, both ends counting (ADR-0065, decision 3).
#[derive(Deserialize, ToSchema)]
pub(crate) struct NewInterval {
    #[schema(format = Date)]
    first: String,
    #[schema(format = Date)]
    last: String,
}

/// Why a body is not a command.
enum BodyError {
    Malformed,
    /// The amount of the movement at this index is too large to read (ADR-0072,
    /// decision 7).
    OutOfRange(usize),
}

/// A date or an interval, as given: whether it ends before it starts is the app's to
/// say (ADR-0065, decision 2).
fn valid_time(date: Option<String>, interval: Option<NewInterval>) -> Result<ValidTime, BodyError> {
    match (date, interval) {
        (Some(date), None) => Ok(ValidTime::Date(
            civil_date(&date).ok_or(BodyError::Malformed)?,
        )),
        (None, Some(NewInterval { first, last })) => Ok(ValidTime::Interval {
            first: civil_date(&first).ok_or(BodyError::Malformed)?,
            last: civil_date(&last).ok_or(BodyError::Malformed)?,
        }),
        _ => Err(BodyError::Malformed),
    }
}

/// An amount without a sign: the direction comes from `from` and `to` (ADR-0061,
/// decision 3; ADR-0072, decision 2).
fn unsigned(money: &Money, movement: usize) -> Result<Decimal, BodyError> {
    if money.amount.starts_with(['-', '+']) {
        return Err(BodyError::Malformed);
    }
    amount(&money.amount).map_err(|error| match error {
        AmountError::Malformed => BodyError::Malformed,
        AmountError::OutOfRange => BodyError::OutOfRange(movement),
    })
}

fn id<T: std::str::FromStr>(text: &str) -> Result<T, BodyError> {
    text.parse().map_err(|_| BodyError::Malformed)
}

impl Endpoint {
    fn command(&self) -> Result<iasion_app::Endpoint, BodyError> {
        Ok(match self {
            Self::Account(account) => iasion_app::Endpoint::Account(id(account)?),
            Self::Counterparty(party) => iasion_app::Endpoint::Counterparty(id(party)?),
        })
    }
}

/// The movement at index `n` of a request.
fn movement(
    from: &Endpoint,
    to: &Endpoint,
    amount: &Money,
    n: usize,
) -> Result<Movement, BodyError> {
    Ok(Movement {
        from: from.command()?,
        to: to.command()?,
        amount: unsigned(amount, n)?,
    })
}

impl NewTransaction {
    fn command(self) -> Result<RecordTransaction, BodyError> {
        let valid_time = valid_time(self.date, self.interval)?;
        if self.movements.is_empty() {
            return Err(BodyError::Malformed);
        }
        let movements = self
            .movements
            .iter()
            .enumerate()
            .map(|(n, new)| movement(&new.from, &new.to, &new.amount, n))
            .collect::<Result<_, BodyError>>()?;
        Ok(RecordTransaction {
            valid_time,
            movements,
            note: self.note,
        })
    }
}

/// A correction (S-008): the whole transaction as it should be, in the shape of recording
/// it, and the version it replaces (ADR-0075, decision 15).
#[derive(Deserialize, ToSchema)]
pub(crate) struct TransactionCorrection {
    /// The number of the version it replaces, which must be the current one (ADR-0031).
    version: u32,
    /// As in a recording: `date` or `interval`, never both and never neither.
    #[schema(format = Date)]
    #[serde(default)]
    date: Option<String>,
    #[serde(default)]
    interval: Option<NewInterval>,
    /// At least one, in the order their flows are built.
    #[schema(min_items = 1)]
    movements: Vec<CorrectionMovement>,
    /// As in a recording; left out, the new version has none.
    #[serde(default)]
    note: Option<String>,
}

/// A movement of a correction: as in a recording, with the flows it continues.
#[derive(Deserialize, ToSchema)]
pub(crate) struct CorrectionMovement {
    from: Endpoint,
    to: Endpoint,
    /// No sign, more than zero.
    amount: Money,
    /// `null` or missing for a new movement.
    #[serde(default)]
    continues: Option<Continues>,
}

/// The flows of the replaced version that a movement's two flows continue, keeping their
/// IDs (ADR-0016; ADR-0075, decision 12).
#[derive(Deserialize, ToSchema)]
pub(crate) struct Continues {
    /// The flow that was on the movement's `from`.
    from: String,
    /// The flow that was on its `to`.
    to: String,
}

/// The version a void replaces, which must be the current one (ADR-0031).
#[derive(Deserialize, ToSchema)]
pub(crate) struct VoidedVersion {
    pub(crate) version: u32,
}

impl TransactionCorrection {
    fn command(self, transaction: TransactionId) -> Result<CorrectTransaction, BodyError> {
        let valid_time = valid_time(self.date, self.interval)?;
        if self.movements.is_empty() {
            return Err(BodyError::Malformed);
        }
        let movements = self
            .movements
            .iter()
            .enumerate()
            .map(|(n, corrected)| {
                let continues = match &corrected.continues {
                    None => None,
                    Some(flows) => Some(iasion_app::Continues {
                        from: id::<FlowId>(&flows.from)?,
                        to: id::<FlowId>(&flows.to)?,
                    }),
                };
                Ok(CorrectedMovement {
                    movement: movement(&corrected.from, &corrected.to, &corrected.amount, n)?,
                    continues,
                })
            })
            .collect::<Result<_, BodyError>>()?;
        Ok(CorrectTransaction {
            transaction,
            version: self.version,
            valid_time,
            movements,
            note: self.note,
        })
    }
}

/// A recorded transaction (ADR-0061, decision 5): what the status line names and what a
/// correction refers to (ADR-0031).
#[derive(Serialize, ToSchema)]
pub(crate) struct Transaction {
    id: String,
    version: FactVersion,
    valid_time: TransactionValidTime,
    /// `null` without a note.
    #[schema(required = true)]
    note: Option<String>,
    /// In the order of the transaction's flows; they net to zero (ADR-0013).
    flows: Vec<TransactionFlow>,
}

/// One version of a fact (ADR-0010, ADR-0028).
#[derive(Serialize, ToSchema)]
pub(crate) struct FactVersion {
    /// 1 for the first version.
    number: u32,
    /// When it was recorded, an RFC 3339 instant in UTC.
    #[schema(format = DateTime)]
    recorded_at: String,
    /// The member who recorded it.
    recorded_by: String,
}

/// A transaction's valid time (ADR-0065, decision 5): a civil date, `YYYY-MM-DD`
/// (ADR-0014), or for an aggregate flow an interval whose first and last day both count
/// (ADR-0009).
#[derive(Serialize, ToSchema)]
#[serde(untagged)]
pub(crate) enum TransactionValidTime {
    Date {
        #[schema(format = Date)]
        date: String,
    },
    Interval {
        #[schema(format = Date)]
        first: String,
        #[schema(format = Date)]
        last: String,
    },
}

#[derive(Serialize, ToSchema)]
pub(crate) struct TransactionFlow {
    id: String,
    account: FlowAccount,
    /// Signed: positive increases the account's position (ADR-0013).
    amount: Money,
}

/// The account a flow is on: a registered account by its name, an implicit account by
/// its party (ADR-0055: implicit accounts have no name).
#[derive(Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum FlowAccount {
    Registered { id: String, name: String },
    Implicit { id: String, party: FlowParty },
}

#[derive(Serialize, ToSchema)]
pub(crate) struct FlowParty {
    id: String,
    /// `null` for a system party (ADR-0048).
    #[schema(required = true)]
    name: Option<String>,
}

impl From<Version> for FactVersion {
    fn from(version: Version) -> Self {
        Self {
            number: version.number,
            recorded_at: version.recorded_at.to_string(),
            recorded_by: version.recorded_by.to_string(),
        }
    }
}

impl From<RecordedTransaction> for Transaction {
    fn from(recorded: RecordedTransaction) -> Self {
        let valid_time = match recorded.valid_time {
            ValidTime::Date(date) => TransactionValidTime::Date {
                date: date.to_string(),
            },
            ValidTime::Interval { first, last } => TransactionValidTime::Interval {
                first: first.to_string(),
                last: last.to_string(),
            },
        };
        Self {
            id: recorded.id.to_string(),
            version: recorded.version.into(),
            valid_time,
            note: recorded.note,
            flows: recorded
                .flows
                .into_iter()
                .map(|flow| TransactionFlow {
                    id: flow.id.to_string(),
                    account: match flow.account {
                        TransactionAccount::Registered { id, name } => FlowAccount::Registered {
                            id: id.to_string(),
                            name,
                        },
                        TransactionAccount::Implicit { id, party, name } => FlowAccount::Implicit {
                            id: id.to_string(),
                            party: FlowParty {
                                id: party.to_string(),
                                name,
                            },
                        },
                    },
                    amount: Money {
                        amount: flow.amount.amount().to_string(),
                        unit: UnitCode::Eur,
                    },
                })
                .collect(),
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/transactions",
    request_body = NewTransaction,
    responses(
        (status = CREATED, body = Transaction, description = "The transaction recorded, with its flows, two per movement in the order of the movements"),
        (status = BAD_REQUEST, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Not a recording, e.g. no movements, a side that names both an \
                account and a counterparty or neither, an amount with a sign, a date that \
                is not `YYYY-MM-DD`, both a date and an interval or neither, or an ID that \
                is not one (`invalid-body`)"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No household exists yet (`first-setup-pending`)"),
        (status = UNPROCESSABLE_ENTITY, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No flow on a household account (`no-household-account`); a \
                movement to where it comes from (`same-account`); an unknown account \
                (`unknown-account`) or party (`unknown-party`); an implicit account named \
                as an account (`implicit-account`); a member or system party named as a \
                counterparty (`not-a-counterparty`); an account without an opening balance \
                (`not-tracked`); an interval that ends before it starts \
                (`ends-before-it-starts`); a date or an interval's first day on or before \
                an account's opening balance (`before-opening-balance`, naming \
                `opening_balance_date` and `first_day`); a date or an interval's last day \
                after today (`after-today`, naming `today`); an amount of zero \
                (`zero-amount`), not in whole cents (`not-whole-minor-units`) or of 10^18 or \
                more (`amount-out-of-range`). A problem about an account names it in \
                `accounts`, one about a party in `parties`, and one about a movement points \
                at what it is about in `pointer`, such as `/movements/1/amount` or \
                `/movements/0/to` (ADR-0072, decision 7)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn record_transaction(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
    body: Result<Json<NewTransaction>, JsonRejection>,
) -> Response {
    let Some(acting) = acting_member(&caller) else {
        return first_setup_pending();
    };
    let command = match body.map(|Json(body)| body.command()) {
        Ok(Ok(command)) => command,
        Ok(Err(BodyError::OutOfRange(movement))) => {
            return amount_problem(ProblemType::AmountOutOfRange, movement);
        }
        Ok(Err(BodyError::Malformed)) | Err(_) => return invalid_body(),
    };
    match state.app.record_transaction(acting, command).await {
        Ok(recorded) => (StatusCode::CREATED, Json(Transaction::from(recorded))).into_response(),
        Err(error) => transaction_problem(error),
    }
}

/// Corrects a transaction, recorded by the signed-in member (S-008, ADR-0028): a new
/// version of the whole of it (ADR-0010). One that changes nothing stores nothing and
/// answers with the current version (ADR-0075, decision 8).
#[utoipa::path(
    post,
    path = "/api/transactions/{id}/correction",
    params(("id" = String, Path, description = "The transaction")),
    request_body = TransactionCorrection,
    responses(
        (status = OK, body = Transaction, description = "The transaction in its new version, as recording answers it"),
        (status = BAD_REQUEST, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Not a correction: no version, a `continues` without both flows, or \
                what recording refuses to read (`invalid-body`)"),
        (status = NOT_FOUND, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No transaction has this ID, or it is an opening balance's \
                (`unknown-transaction`)"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Another version is current (`version-not-current`, with the \
                transaction in `current`); the transaction is void (`already-void`, with \
                who voided it and when in `voided`); or no \
                household exists yet (`first-setup-pending`)"),
        (status = UNPROCESSABLE_ENTITY, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "A flow continued that the version replaced does not have, or that is \
                continued twice (`unknown-flow`, with a `pointer` such as \
                `/movements/0/continues/from`), or a rejection of recording"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn correct_transaction(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
    Path(id): Path<String>,
    body: Result<Json<TransactionCorrection>, JsonRejection>,
) -> Response {
    let Some(acting) = acting_member(&caller) else {
        return first_setup_pending();
    };
    let Ok(transaction) = id.parse::<TransactionId>() else {
        return unknown_transaction();
    };
    let command = match body.map(|Json(body)| body.command(transaction)) {
        Ok(Ok(command)) => command,
        Ok(Err(BodyError::OutOfRange(movement))) => {
            return amount_problem(ProblemType::AmountOutOfRange, movement);
        }
        Ok(Err(BodyError::Malformed)) | Err(_) => return invalid_body(),
    };
    match state.app.correct_transaction(acting, command).await {
        Ok(corrected) => Json(Transaction::from(corrected)).into_response(),
        Err(error) => match error {
            CorrectTransactionError::UnknownTransaction => unknown_transaction(),
            CorrectTransactionError::AlreadyVoid { voided } => transaction_void(voided),
            CorrectTransactionError::VersionNotCurrent { current } => {
                transaction_not_current(*current)
            }
            CorrectTransactionError::UnknownFlow { at, .. } => problem::about(
                ProblemType::UnknownFlow,
                "The version replaced has no such flow to continue",
                About {
                    pointer: Some(format!(
                        "/movements/{}/continues/{}",
                        at.movement,
                        end(at.end)
                    )),
                    ..About::default()
                },
            ),
            CorrectTransactionError::Rejected(rejected) => transaction_problem(rejected),
            CorrectTransactionError::Unavailable => crate::database_unavailable(),
        },
    }
}

/// Voids a transaction, recorded by the signed-in member (S-008, ADR-0028): no figure uses
/// it any more, its versions stay stored, and none can follow (ADR-0010).
#[utoipa::path(
    post,
    path = "/api/transactions/{id}/void",
    params(("id" = String, Path, description = "The transaction")),
    request_body = VoidedVersion,
    responses(
        (status = NO_CONTENT, description = "The transaction is void"),
        (status = BAD_REQUEST, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No version (`invalid-body`)"),
        (status = NOT_FOUND, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No transaction has this ID, or it is an opening balance's \
                (`unknown-transaction`)"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Another version is current (`version-not-current`, with the \
                transaction in `current`); the transaction is void (`already-void`, with \
                who voided it and when in `voided`); or no \
                household exists yet (`first-setup-pending`)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn void_transaction(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
    Path(id): Path<String>,
    body: Result<Json<VoidedVersion>, JsonRejection>,
) -> Response {
    let Some(acting) = acting_member(&caller) else {
        return first_setup_pending();
    };
    let Ok(transaction) = id.parse::<TransactionId>() else {
        return unknown_transaction();
    };
    let Ok(Json(VoidedVersion { version })) = body else {
        return invalid_body();
    };
    let command = VoidTransaction {
        transaction,
        version,
    };
    match state.app.void_transaction(acting, command).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(VoidTransactionError::UnknownTransaction) => unknown_transaction(),
        Err(VoidTransactionError::AlreadyVoid { voided }) => transaction_void(voided),
        Err(VoidTransactionError::VersionNotCurrent { current }) => {
            transaction_not_current(*current)
        }
        Err(VoidTransactionError::Unavailable) => crate::database_unavailable(),
    }
}

fn unknown_transaction() -> Response {
    problem::response(
        StatusCode::NOT_FOUND,
        ProblemType::UnknownTransaction,
        "No transaction has this ID",
    )
}

fn transaction_void(voided: Version) -> Response {
    problem::already_void("The transaction is void", voided)
}

fn transaction_not_current(current: RecordedTransaction) -> Response {
    problem::version_not_current(Current::Transaction(Box::new(current.into())))
}

/// How many a page of recorded transactions holds when the request does not say, and
/// at most (ADR-0074, decision 8).
const DEFAULT_LIMIT: u32 = 10;
const MAX_LIMIT: u32 = 50;

/// Which recorded transactions to list (ADR-0074, decision 8).
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ListQuery {
    /// The member who recorded them.
    recorded_by: String,
    /// How many at most, from 1 to 50; 10 without.
    #[param(value_type = Option<u32>, minimum = 1, maximum = 50)]
    #[serde(default)]
    limit: Option<String>,
    /// The `next` of the page before, to answer the ones that follow it.
    #[serde(default)]
    after: Option<String>,
}

impl ListQuery {
    fn query(self) -> Option<RecordedTransactions> {
        let recorded_by = self.recorded_by.parse::<PartyId>().ok()?;
        let limit = match self.limit {
            None => DEFAULT_LIMIT,
            Some(text) => text
                .parse::<u32>()
                .ok()
                .filter(|limit| (1..=MAX_LIMIT).contains(limit))?,
        };
        let after = match self.after {
            None => None,
            Some(text) => Some(decode_cursor(&text)?),
        };
        Some(RecordedTransactions {
            recorded_by: MemberId::from_party(recorded_by),
            after,
            limit,
        })
    }
}

/// A cursor as the API hands it out: opaque to the frontend, the microseconds since the
/// epoch of when the page's last transaction was recorded and its ID.
fn encode_cursor(cursor: RecordedCursor) -> String {
    format!(
        "{}_{}",
        cursor.recorded_at.as_microsecond(),
        cursor.transaction
    )
}

fn decode_cursor(text: &str) -> Option<RecordedCursor> {
    let (micros, id) = text.split_once('_')?;
    Some(RecordedCursor {
        recorded_at: jiff::Timestamp::from_microsecond(micros.parse().ok()?).ok()?,
        transaction: id.parse::<TransactionId>().ok()?,
    })
}

/// A page of the transactions a member recorded (ADR-0074, decision 8).
#[derive(Serialize, ToSchema)]
pub(crate) struct RecordedPage {
    /// Latest recorded first, each as recording answers it.
    transactions: Vec<Transaction>,
    /// Passed back as `after`, it answers the ones that follow; `null` when there are no
    /// more.
    #[schema(required = true)]
    next: Option<String>,
}

impl From<TransactionPage> for RecordedPage {
    fn from(page: TransactionPage) -> Self {
        Self {
            transactions: page
                .transactions
                .into_iter()
                .map(Transaction::from)
                .collect(),
            next: page.next.map(encode_cursor),
        }
    }
}

/// The transactions a member recorded, latest first, a page at a time: the flow form's
/// recent entries (ADR-0074, decisions 2 and 8). Opening balances are not among them.
#[utoipa::path(
    get,
    path = "/api/transactions",
    params(ListQuery),
    responses(
        (status = OK, body = RecordedPage, description = "A page of the member's transactions; a `recorded_by` that is no member's has none"),
        (status = BAD_REQUEST, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No `recorded_by`, or one that is no ID; a `limit` that is not \
                from 1 to 50; an `after` that is no cursor (`invalid-query`)"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No household exists yet (`first-setup-pending`)"),
        (status = SERVICE_UNAVAILABLE, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No database"),
    ),
)]
pub(crate) async fn list_transactions(
    State(state): State<AppState>,
    Extension(Caller(caller)): Extension<Caller>,
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Response {
    if acting_member(&caller).is_none() {
        return first_setup_pending();
    }
    let Some(query) = query.ok().and_then(|Query(query)| query.query()) else {
        return problem::response(
            StatusCode::BAD_REQUEST,
            ProblemType::InvalidQuery,
            "The query does not have the expected parameters",
        );
    };
    match state.app.transactions_recorded_by(query).await {
        Ok(page) => Json(RecordedPage::from(page)).into_response(),
        Err(_) => crate::database_unavailable(),
    }
}

/// A JSON Pointer (RFC 6901) to a side of a movement in the request.
fn side(at: Place) -> String {
    format!("/movements/{}/{}", at.movement, end(at.end))
}

fn end(end: End) -> &'static str {
    match end {
        End::From => "from",
        End::To => "to",
    }
}

/// A problem about the amount of the movement at `movement`, pointing at it (ADR-0072,
/// decision 7).
fn amount_problem(problem_type: ProblemType, movement: usize) -> Response {
    let title = match problem_type {
        ProblemType::NotWholeMinorUnits => "The amount is not in whole cents",
        ProblemType::AmountOutOfRange => "The amount is too large",
        _ => "The amount is zero",
    };
    problem::about(
        problem_type,
        title,
        About {
            pointer: Some(format!("/movements/{movement}/amount")),
            ..About::default()
        },
    )
}

fn account_problem(
    problem_type: ProblemType,
    title: &'static str,
    at: Place,
    account: impl ToString,
) -> Response {
    problem::about(
        problem_type,
        title,
        About {
            account: Some(account.to_string()),
            pointer: Some(side(at)),
            ..About::default()
        },
    )
}

fn party_problem(
    problem_type: ProblemType,
    title: &'static str,
    at: Place,
    party: impl ToString,
) -> Response {
    problem::about(
        problem_type,
        title,
        About {
            party: Some(party.to_string()),
            pointer: Some(side(at)),
            ..About::default()
        },
    )
}

fn transaction_problem(error: RecordTransactionError) -> Response {
    let unprocessable = |problem_type, title| {
        problem::response(StatusCode::UNPROCESSABLE_ENTITY, problem_type, title)
    };
    match error {
        RecordTransactionError::NotWholeMinorUnits { movement } => {
            amount_problem(ProblemType::NotWholeMinorUnits, movement)
        }
        RecordTransactionError::AmountOutOfRange { movement } => {
            amount_problem(ProblemType::AmountOutOfRange, movement)
        }
        RecordTransactionError::ZeroAmount { movement } => {
            amount_problem(ProblemType::ZeroAmount, movement)
        }
        // The body parser rejects a sign and an empty list first; the command still does.
        RecordTransactionError::NegativeAmount { .. } | RecordTransactionError::NoMovements => {
            invalid_body()
        }
        RecordTransactionError::NoHouseholdAccount => unprocessable(
            ProblemType::NoHouseholdAccount,
            "The transaction has no flow on a household account",
        ),
        RecordTransactionError::SameAccount { movement } => problem::about(
            ProblemType::SameAccount,
            "The movement goes to where it comes from",
            About {
                pointer: Some(side(Place {
                    movement,
                    end: End::To,
                })),
                ..About::default()
            },
        ),
        RecordTransactionError::UnknownAccount { at, account } => account_problem(
            ProblemType::UnknownAccount,
            "No account has this ID",
            at,
            account,
        ),
        RecordTransactionError::ImplicitAccount { at, account } => account_problem(
            ProblemType::ImplicitAccount,
            "Flows are recorded on a registered account",
            at,
            account,
        ),
        RecordTransactionError::UnknownParty { at, party } => party_problem(
            ProblemType::UnknownParty,
            "No party of the household has this ID",
            at,
            party,
        ),
        RecordTransactionError::NotACounterparty { at, party } => party_problem(
            ProblemType::NotACounterparty,
            "The party is not a counterparty",
            at,
            party,
        ),
        RecordTransactionError::NotTracked { at, account } => account_problem(
            ProblemType::NotTracked,
            "The account has no opening balance",
            at,
            account,
        ),
        RecordTransactionError::BeforeOpeningBalance {
            at,
            account,
            opening_balance,
        } => {
            // The day after the opening balance's date; no opening balance is dated on
            // the last civil date, as none is after today.
            let first_day = opening_balance.tomorrow().unwrap_or(opening_balance);
            problem::before_opening_balance(
                opening_balance.to_string(),
                first_day.to_string(),
                About {
                    account: Some(account.to_string()),
                    pointer: Some(side(at)),
                    ..About::default()
                },
            )
        }
        RecordTransactionError::AfterToday { today } => problem::after_today(today.to_string()),
        RecordTransactionError::EndsBeforeItStarts => unprocessable(
            ProblemType::EndsBeforeItStarts,
            "The interval ends before it starts",
        ),
        RecordTransactionError::Unavailable => crate::database_unavailable(),
    }
}
