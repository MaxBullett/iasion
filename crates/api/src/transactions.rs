//! Recording what the flow form records (S-005, S-006): `POST /api/transactions`, tagged
//! with what is recorded (ADR-0060, ADR-0061, ADR-0065). The rules are the application layer's; this
//! maps its answers to responses and its errors to problem types (ADR-0036, decision 9).

use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use iasion_app::{
    AccountId, PartyId, RecordTransaction, RecordTransactionError, RecordedTransaction, Recording,
    TransactionAccount, ValidTime,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::accounts::{
    AmountError, Money, UnitCode, amount, amount_out_of_range, civil_date, not_whole_minor_units,
};
use crate::household::{acting_member, first_setup_pending, invalid_body};
use crate::problem::{self, ProblemType};
use crate::{AppState, Caller};

/// What the flow form records (ADR-0061, decision 1). `transfer` comes with S-007. The
/// client sends no flows: the backend builds them (decision 4).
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
    OutOfRange,
}

impl NewTransaction {
    fn command(self) -> Result<RecordTransaction, BodyError> {
        let (into, flow) = match self {
            Self::MoneyIn(flow) => (true, flow),
            Self::MoneyOut(flow) => (false, flow),
        };
        let NewFlow {
            account,
            counterparty,
            date,
            interval,
            amount: money,
            note,
        } = flow;
        let valid_time = match (date, interval) {
            (Some(date), None) => ValidTime::Date(civil_date(&date).ok_or(BodyError::Malformed)?),
            // Passed on as given: whether it ends before it starts is the app's to say.
            (None, Some(NewInterval { first, last })) => ValidTime::Interval {
                first: civil_date(&first).ok_or(BodyError::Malformed)?,
                last: civil_date(&last).ok_or(BodyError::Malformed)?,
            },
            _ => return Err(BodyError::Malformed),
        };
        // No sign: the direction comes from what is recorded (decision 3).
        if money.amount.starts_with(['-', '+']) {
            return Err(BodyError::Malformed);
        }
        let amount = amount(&money.amount).map_err(|error| match error {
            AmountError::Malformed => BodyError::Malformed,
            AmountError::OutOfRange => BodyError::OutOfRange,
        })?;
        let account = account.parse().map_err(|_| BodyError::Malformed)?;
        let counterparty = counterparty.parse().map_err(|_| BodyError::Malformed)?;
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
            description = "An unknown account (`unknown-account`, naming it in `accounts`) or \
                party (`unknown-party`, in `parties`); an implicit account as the account \
                (`implicit-account`); a member or system party as the counterparty \
                (`not-a-counterparty`, in `parties`); an account without an opening balance \
                (`not-tracked`); an interval that ends before it starts \
                (`ends-before-it-starts`); a date or an interval's first day on or before \
                it (`before-opening-balance`, naming `opening_balance_date` and `first_day`); a date or an \
                interval's last day after today (`after-today`, naming `today`); an \
                amount of zero (`zero-amount`), not in whole cents (`not-whole-minor-units`) \
                or of 10^18 or more (`amount-out-of-range`)"),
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
        Ok(Err(BodyError::OutOfRange)) => return amount_out_of_range(),
        Ok(Err(BodyError::Malformed)) | Err(_) => return invalid_body(),
    };
    let (Recording::MoneyIn {
        account,
        counterparty,
        ..
    }
    | Recording::MoneyOut {
        account,
        counterparty,
        ..
    }) = command.recording;
    match state.app.record_transaction(acting, command).await {
        Ok(recorded) => (StatusCode::CREATED, Json(Transaction::from(recorded))).into_response(),
        Err(error) => transaction_problem(error, account, counterparty),
    }
}

fn transaction_problem(
    error: RecordTransactionError,
    account: AccountId,
    counterparty: PartyId,
) -> Response {
    let unprocessable = |problem_type, title| {
        problem::response(StatusCode::UNPROCESSABLE_ENTITY, problem_type, title)
    };
    match error {
        RecordTransactionError::NotWholeMinorUnits => not_whole_minor_units(),
        RecordTransactionError::AmountOutOfRange => amount_out_of_range(),
        RecordTransactionError::ZeroAmount => {
            unprocessable(ProblemType::ZeroAmount, "The amount is zero")
        }
        // The body parser rejects a sign first; the command still does.
        RecordTransactionError::NegativeAmount => invalid_body(),
        RecordTransactionError::UnknownAccount => problem::unknown_account(account.to_string()),
        RecordTransactionError::ImplicitAccount => unprocessable(
            ProblemType::ImplicitAccount,
            "Flows are recorded on a registered account",
        ),
        RecordTransactionError::UnknownParty => problem::about_party(
            ProblemType::UnknownParty,
            "No party of the household has this ID",
            counterparty.to_string(),
        ),
        RecordTransactionError::NotACounterparty => problem::about_party(
            ProblemType::NotACounterparty,
            "The party is not a counterparty",
            counterparty.to_string(),
        ),
        RecordTransactionError::NotTracked => unprocessable(
            ProblemType::NotTracked,
            "The account has no opening balance",
        ),
        RecordTransactionError::BeforeOpeningBalance { opening_balance } => {
            // The day after the opening balance's date; no opening balance is dated on
            // the last civil date, as none is after today.
            let first_day = opening_balance.tomorrow().unwrap_or(opening_balance);
            problem::before_opening_balance(opening_balance.to_string(), first_day.to_string())
        }
        RecordTransactionError::AfterToday { today } => problem::after_today(today.to_string()),
        RecordTransactionError::EndsBeforeItStarts => unprocessable(
            ProblemType::EndsBeforeItStarts,
            "The interval ends before it starts",
        ),
        RecordTransactionError::Unavailable => crate::database_unavailable(),
    }
}
