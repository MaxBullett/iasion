//! Recording what the flow form records (S-005 to S-007): `POST /api/transactions`,
//! tagged with what is recorded (ADR-0060, ADR-0061, ADR-0065, ADR-0071). The rules are
//! the application layer's; this maps its answers to responses and its errors to problem
//! types (ADR-0036, decision 9).

use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use iasion_app::{
    Fee, PartyId, RecordTransaction, RecordTransactionError, RecordedTransaction, Recording,
    TransactionAccount, ValidTime,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::accounts::{AmountError, Money, UnitCode, amount, civil_date};
use crate::household::{acting_member, first_setup_pending, invalid_body};
use crate::problem::{self, ProblemType};
use crate::{AppState, Caller};

/// What the flow form records (ADR-0061, decision 1). The client sends no flows: the
/// backend builds them (decision 4).
#[derive(Deserialize, ToSchema)]
#[serde(tag = "recording", rename_all = "snake_case")]
pub(crate) enum NewTransaction {
    /// Money in from `counterparty`, a party outside the boundary that is not a system
    /// party, into the registered `account` (decision 2). The amount has no sign and is
    /// more than zero (decision 3).
    MoneyIn(NewFlow),
    /// Money out of the registered `account` to `counterparty`: the fields of money in,
    /// its flows the other way round (ADR-0065, decision 1).
    MoneyOut(NewFlow),
    /// A transfer from the registered account `from` to the registered account `to`, of
    /// the amount that arrives, with an optional fee charged on `from` (ADR-0071,
    /// decisions 1 and 2).
    Transfer(NewTransfer),
}

/// The fields of a transfer (ADR-0071, decision 1).
#[derive(Deserialize, ToSchema)]
pub(crate) struct NewTransfer {
    from: String,
    to: String,
    /// One day. A request has `date` or `interval`, never both and never neither.
    #[schema(format = Date)]
    #[serde(default)]
    date: Option<String>,
    /// For an aggregate transfer: a period whose first and last day both count
    /// (ADR-0009).
    #[serde(default)]
    interval: Option<NewInterval>,
    /// What arrives at `to`; no sign, more than zero.
    amount: Money,
    /// Optional: left out or `null` for none.
    #[serde(default)]
    fee: Option<NewFee>,
    /// Optional; stored trimmed, and one that is empty after trimming is none
    /// (ADR-0061, decision 7).
    #[serde(default)]
    note: Option<String>,
}

/// A transfer's fee: its amount, without a sign and more than zero, and the
/// counterparty that charges it (ADR-0071, decision 3).
#[derive(Deserialize, ToSchema)]
pub(crate) struct NewFee {
    amount: Money,
    counterparty: String,
}

/// The fields of money in and money out (ADR-0061, decision 2; ADR-0065, decision 2).
#[derive(Deserialize, ToSchema)]
pub(crate) struct NewFlow {
    account: String,
    counterparty: String,
    /// One day. A request has `date` or `interval`, never both and never neither.
    #[schema(format = Date)]
    #[serde(default)]
    date: Option<String>,
    /// For an aggregate flow: a period whose first and last day both count (ADR-0009).
    #[serde(default)]
    interval: Option<NewInterval>,
    amount: Money,
    /// Optional; stored trimmed, and one that is empty after trimming is none
    /// (decision 7).
    #[serde(default)]
    note: Option<String>,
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
    /// The amount at the pointer is too large to read (ADR-0071, decision 7).
    OutOfRange(&'static str),
}

/// The pointers into a request of its amounts (ADR-0071, decision 7).
const AMOUNT: &str = "/amount";
const FEE_AMOUNT: &str = "/fee/amount";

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

/// An amount without a sign: the direction comes from what is recorded (ADR-0061,
/// decision 3).
fn unsigned(money: &Money, pointer: &'static str) -> Result<Decimal, BodyError> {
    if money.amount.starts_with(['-', '+']) {
        return Err(BodyError::Malformed);
    }
    amount(&money.amount).map_err(|error| match error {
        AmountError::Malformed => BodyError::Malformed,
        AmountError::OutOfRange => BodyError::OutOfRange(pointer),
    })
}

fn id<T: std::str::FromStr>(text: &str) -> Result<T, BodyError> {
    text.parse().map_err(|_| BodyError::Malformed)
}

impl NewTransaction {
    fn command(self) -> Result<RecordTransaction, BodyError> {
        let (into, flow) = match self {
            Self::MoneyIn(flow) => (true, flow),
            Self::MoneyOut(flow) => (false, flow),
            Self::Transfer(transfer) => return transfer.command(),
        };
        let NewFlow {
            account,
            counterparty,
            date,
            interval,
            amount: money,
            note,
        } = flow;
        let valid_time = valid_time(date, interval)?;
        let amount = unsigned(&money, AMOUNT)?;
        let account = id(&account)?;
        let counterparty = id(&counterparty)?;
        let recording = if into {
            Recording::MoneyIn {
                account,
                counterparty,
                valid_time,
                amount,
            }
        } else {
            Recording::MoneyOut {
                account,
                counterparty,
                valid_time,
                amount,
            }
        };
        Ok(RecordTransaction { recording, note })
    }
}

impl NewTransfer {
    fn command(self) -> Result<RecordTransaction, BodyError> {
        let valid_time = valid_time(self.date, self.interval)?;
        let amount = unsigned(&self.amount, AMOUNT)?;
        let fee = match self.fee {
            Some(NewFee {
                amount,
                counterparty,
            }) => Some(Fee {
                amount: unsigned(&amount, FEE_AMOUNT)?,
                counterparty: id(&counterparty)?,
            }),
            None => None,
        };
        Ok(RecordTransaction {
            recording: Recording::Transfer {
                from: id(&self.from)?,
                to: id(&self.to)?,
                valid_time,
                amount,
                fee,
            },
            note: self.note,
        })
    }
}

/// A recorded transaction (ADR-0061, decision 5): what the status line names and what a
/// correction refers to (ADR-0031).
#[derive(Serialize, ToSchema)]
pub(crate) struct Transaction {
    id: String,
    version: TransactionVersion,
    valid_time: TransactionValidTime,
    /// `null` without a note.
    #[schema(required = true)]
    note: Option<String>,
    /// In the order of the transaction's flows; they net to zero (ADR-0013).
    flows: Vec<TransactionFlow>,
}

/// One version of a fact (ADR-0010, ADR-0028).
#[derive(Serialize, ToSchema)]
pub(crate) struct TransactionVersion {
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
            version: TransactionVersion {
                number: recorded.version.number,
                recorded_at: recorded.version.recorded_at.to_string(),
                recorded_by: recorded.version.recorded_by.to_string(),
            },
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
        (status = CREATED, body = Transaction, description = "The transaction recorded, with its flows"),
        (status = BAD_REQUEST, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "Not something the form records, e.g. an amount with a sign, a date \
                that is not `YYYY-MM-DD`, both a date and an interval or neither, or an ID \
                that is not one (`invalid-body`)"),
        (status = CONFLICT, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "No household exists yet (`first-setup-pending`)"),
        (status = UNPROCESSABLE_ENTITY, body = problem::Problem, content_type = problem::CONTENT_TYPE,
            description = "An unknown account (`unknown-account`) or party (`unknown-party`, \
                naming it in `parties`); an implicit account as an account \
                (`implicit-account`); a member or system party as the counterparty or as \
                who charges a fee (`not-a-counterparty`, in `parties`); a transfer to the \
                account it comes from (`same-account`); an account without an opening \
                balance (`not-tracked`); an interval that ends before it starts \
                (`ends-before-it-starts`); a date or an interval's first day on or before \
                an account's opening balance (`before-opening-balance`, naming \
                `opening_balance_date` and `first_day`); a date or an interval's last day \
                after today (`after-today`, naming `today`); an amount or a fee of zero \
                (`zero-amount`), not in whole cents (`not-whole-minor-units`) or of 10^18 or \
                more (`amount-out-of-range`). A problem about an account names it in \
                `accounts`; one about an amount points at it in `pointer`, `/amount` or \
                `/fee/amount` (ADR-0071, decision 7)"),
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
        Ok(Err(BodyError::OutOfRange(pointer))) => {
            return amount_problem(ProblemType::AmountOutOfRange, pointer);
        }
        Ok(Err(BodyError::Malformed)) | Err(_) => return invalid_body(),
    };
    // The party a problem about the counterparty names: a transfer's fee's.
    let counterparty = match &command.recording {
        Recording::MoneyIn { counterparty, .. } | Recording::MoneyOut { counterparty, .. } => {
            Some(*counterparty)
        }
        Recording::Transfer { fee, .. } => fee.as_ref().map(|fee| fee.counterparty),
    };
    match state.app.record_transaction(acting, command).await {
        Ok(recorded) => (StatusCode::CREATED, Json(Transaction::from(recorded))).into_response(),
        Err(error) => transaction_problem(error, counterparty),
    }
}

/// A problem about an amount, pointing at it (ADR-0071, decision 7).
fn amount_problem(problem_type: ProblemType, pointer: &'static str) -> Response {
    let title = match problem_type {
        ProblemType::NotWholeMinorUnits => "The amount is not in whole cents",
        ProblemType::AmountOutOfRange => "The amount is too large",
        _ => "The amount is zero",
    };
    problem::about_amount(problem_type, title, pointer)
}

fn transaction_problem(error: RecordTransactionError, counterparty: Option<PartyId>) -> Response {
    let unprocessable = |problem_type, title| {
        problem::response(StatusCode::UNPROCESSABLE_ENTITY, problem_type, title)
    };
    let about_party = |problem_type, title| match counterparty {
        Some(party) => problem::about_party(problem_type, title, party.to_string()),
        None => unprocessable(problem_type, title),
    };
    match error {
        RecordTransactionError::NotWholeMinorUnits => {
            amount_problem(ProblemType::NotWholeMinorUnits, AMOUNT)
        }
        RecordTransactionError::AmountOutOfRange => {
            amount_problem(ProblemType::AmountOutOfRange, AMOUNT)
        }
        RecordTransactionError::ZeroAmount => amount_problem(ProblemType::ZeroAmount, AMOUNT),
        RecordTransactionError::FeeNotWholeMinorUnits => {
            amount_problem(ProblemType::NotWholeMinorUnits, FEE_AMOUNT)
        }
        RecordTransactionError::FeeOutOfRange => {
            amount_problem(ProblemType::AmountOutOfRange, FEE_AMOUNT)
        }
        RecordTransactionError::ZeroFee => amount_problem(ProblemType::ZeroAmount, FEE_AMOUNT),
        // The body parser rejects a sign first; the command still does.
        RecordTransactionError::NegativeAmount | RecordTransactionError::NegativeFee => {
            invalid_body()
        }
        RecordTransactionError::UnknownAccount { account } => {
            problem::unknown_account(account.to_string())
        }
        RecordTransactionError::ImplicitAccount { account } => problem::about_account(
            ProblemType::ImplicitAccount,
            "Flows are recorded on a registered account",
            account.to_string(),
        ),
        RecordTransactionError::SameAccount => unprocessable(
            ProblemType::SameAccount,
            "The transfer goes to the account it comes from",
        ),
        RecordTransactionError::UnknownParty => about_party(
            ProblemType::UnknownParty,
            "No party of the household has this ID",
        ),
        RecordTransactionError::NotACounterparty => about_party(
            ProblemType::NotACounterparty,
            "The party is not a counterparty",
        ),
        RecordTransactionError::NotTracked { account } => problem::about_account(
            ProblemType::NotTracked,
            "The account has no opening balance",
            account.to_string(),
        ),
        RecordTransactionError::BeforeOpeningBalance {
            account,
            opening_balance,
        } => {
            // The day after the opening balance's date; no opening balance is dated on
            // the last civil date, as none is after today.
            let first_day = opening_balance.tomorrow().unwrap_or(opening_balance);
            problem::before_opening_balance(
                account.to_string(),
                opening_balance.to_string(),
                first_day.to_string(),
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
