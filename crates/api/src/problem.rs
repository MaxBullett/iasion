//! Typed errors as RFC 9457 problem details (ADR-0036, decision 9). Each `type` is a
//! stable relative URI under `/problems/`.

/// Media type of a problem response.
pub const CONTENT_TYPE: &str = "application/problem+json";

/// 401: the request has no valid Access token. The response never says why; the log
/// does (ADR-0037, decision 14).
pub const UNAUTHENTICATED: &str = "/problems/unauthenticated";

/// 403: the token is valid, but its email may not use the app (ADR-0024, ADR-0037,
/// decisions 7 and 9).
pub const ACCESS_DENIED: &str = "/problems/access-denied";

/// 403: a request other than GET without the app's own `Origin` (ADR-0037,
/// decision 11).
pub const CROSS_ORIGIN: &str = "/problems/cross-origin";

/// 415: a request other than GET whose body is not JSON (ADR-0037, decision 10).
pub const UNSUPPORTED_MEDIA_TYPE: &str = "/problems/unsupported-media-type";

/// 503: no valid Access key is available, so nothing can be verified and nothing is
/// served (ADR-0037, decision 6).
pub const ACCESS_KEYS_UNAVAILABLE: &str = "/problems/access-keys-unavailable";

/// 404: no API route has this path.
pub const NOT_FOUND: &str = "/problems/not-found";

/// 503: the installation's status could not be read from the database.
pub const DATABASE_UNAVAILABLE: &str = "/problems/database-unavailable";

/// 409: no household exists yet; only first setup is served (ADR-0024).
pub const FIRST_SETUP_PENDING: &str = "/problems/first-setup-pending";

/// 409: first setup once a household exists: an instance holds one (ADR-0024).
pub const HOUSEHOLD_EXISTS: &str = "/problems/household-exists";

/// 409: a party with the same name exists, or for an account an account with the same
/// name; the member may proceed anyway (ADR-0029, ADR-0048, ADR-0055). Names the
/// parties in `parties`, or the accounts in `accounts`.
pub const SAME_NAME: &str = "/problems/same-name";

/// 422: a name that is empty after trimming (ADR-0029, ADR-0048).
pub const EMPTY_NAME: &str = "/problems/empty-name";

/// 422: not one of the IANA time zones (ADR-0049, decision 4).
pub const UNKNOWN_TIME_ZONE: &str = "/problems/unknown-time-zone";

/// 422: not one of the national currencies of ISO 4217 (S-017).
pub const UNKNOWN_CURRENCY: &str = "/problems/unknown-currency";

/// 422: an amount in another currency than the household's, which `currency` names
/// (S-017). For a flow, `pointer` leads to the amount.
pub const NOT_THE_HOUSEHOLD_CURRENCY: &str = "/problems/not-the-household-currency";

/// 409: the currency cannot change while an amount in it counts (S-017).
pub const CURRENCY_IN_USE: &str = "/problems/currency-in-use";

/// 400: a body that is not what the route takes.
pub const INVALID_BODY: &str = "/problems/invalid-body";

/// 400: query parameters that are not what the route takes: one missing, out of range,
/// or not of its kind (ADR-0074, decision 8).
pub const INVALID_QUERY: &str = "/problems/invalid-query";

/// 422: an account's ownership shares do not sum to exactly 1 (ADR-0019). Names the
/// actual sum in `sum`.
pub const SHARES_DO_NOT_SUM_TO_ONE: &str = "/problems/shares-do-not-sum-to-one";

/// 422: an ownership share, or the exact sum of the shares, is too large to store or
/// state.
pub const SHARES_TOO_PRECISE: &str = "/problems/shares-too-precise";

/// 422: an account's institution is not of kind institution (ADR-0027). Names it in
/// `parties`.
pub const NOT_AN_INSTITUTION: &str = "/problems/not-an-institution";

/// 422: an implicit account takes no opening balance (ADR-0056, decision 3).
pub const IMPLICIT_ACCOUNT: &str = "/problems/implicit-account";

/// 409: the account has an opening balance already (ADR-0015, decision 4). Names it in
/// `opening_balance`.
pub const OPENING_BALANCE_EXISTS: &str = "/problems/opening-balance-exists";

/// 422: a fact dated after today in the household's time zone (ADR-0030, decision 2).
/// Names today in `today`.
pub const AFTER_TODAY: &str = "/problems/after-today";

/// 422: an amount that is not in whole minor units, e.g. EUR 0.001 (ADR-0019, ADR-0033,
/// decision 11).
pub const NOT_WHOLE_MINOR_UNITS: &str = "/problems/not-whole-minor-units";

/// 422: an amount of 10^18 or more in magnitude (`docs/conventions.md`).
pub const AMOUNT_OUT_OF_RANGE: &str = "/problems/amount-out-of-range";

/// 422: a party that is not a member among an account's owners (ADR-0056). Names the
/// first one, in the order given, in `parties`; an unknown party before it is
/// `unknown-party` instead.
pub const OWNER_NOT_A_MEMBER: &str = "/problems/owner-not-a-member";

/// 422: no current party of the household has this ID. Names it in `parties`.
pub const UNKNOWN_PARTY: &str = "/problems/unknown-party";

/// 422: a party is an account's owner more than once. Names it in `parties`.
pub const DUPLICATE_OWNER: &str = "/problems/duplicate-owner";

/// 422: no current account has the ID a body names (ADR-0061). Names it in `accounts`.
pub const UNKNOWN_ACCOUNT: &str = "/problems/unknown-account";

/// 422: the party named as the counterparty is a member or a system party (ADR-0061,
/// decision 2). Names it in `parties`.
pub const NOT_A_COUNTERPARTY: &str = "/problems/not-a-counterparty";

/// 422: the account has no opening balance, so it takes no flow (ADR-0015).
pub const NOT_TRACKED: &str = "/problems/not-tracked";

/// 422: a flow dated on or before the account's opening balance (ADR-0014). Names that
/// date in `opening_balance_date`, and the first day tracked in `first_day` (ADR-0069).
pub const BEFORE_OPENING_BALANCE: &str = "/problems/before-opening-balance";

/// 422: an amount of zero (ADR-0030).
pub const ZERO_AMOUNT: &str = "/problems/zero-amount";

/// 422: an interval whose last day is before its first (ADR-0065, decision 6).
pub const ENDS_BEFORE_IT_STARTS: &str = "/problems/ends-before-it-starts";

/// 422: a flow to where it comes from, the same account or counterparty on both sides
/// (ADR-0013, decision 1). Points at its `to`.
pub const SAME_ACCOUNT: &str = "/problems/same-account";

/// 422: a flow with a household account on neither side (ADR-0013, decision 6). Points at
/// it.
pub const NO_HOUSEHOLD_ACCOUNT: &str = "/problems/no-household-account";

/// 409: a correction or void of a version that is not the current one (ADR-0031;
/// ADR-0075, decision 9). Shows the current one in `current`.
pub const VERSION_NOT_CURRENT: &str = "/problems/version-not-current";

/// 409: a correction or void of a fact that is void (ADR-0010). Says who voided it and
/// when in `voided`.
pub const ALREADY_VOID: &str = "/problems/already-void";

/// 404: no transaction has the ID in the path, or it is an opening balance's (ADR-0015,
/// decision 3).
pub const UNKNOWN_TRANSACTION: &str = "/problems/unknown-transaction";

/// 404: no opening balance has the ID in the path.
pub const UNKNOWN_OPENING_BALANCE: &str = "/problems/unknown-opening-balance";

/// 422: a correction continues a flow that the version it replaces does not have, or one
/// twice (ADR-0075, decision 12).
pub const UNKNOWN_FLOW: &str = "/problems/unknown-flow";

/// 422: facts on the account are before the first day given to its opening balance
/// (ADR-0015, decision 5). Names them in `transactions`.
pub const FACTS_BEFORE_FIRST_DAY: &str = "/problems/facts-before-first-day";

/// 409: an opening balance that other facts on the account need is not voided (ADR-0015,
/// decision 6). Names them in `transactions`.
pub const OPENING_BALANCE_IN_USE: &str = "/problems/opening-balance-in-use";

/// A problem response's body (RFC 9457). Nothing in it comes from the request.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub(crate) struct Problem {
    #[serde(rename = "type")]
    #[schema(rename = "type")]
    problem_type: ProblemType,
    /// A short summary, the same for every occurrence of the type.
    title: String,
    /// The HTTP status code.
    status: u16,
    /// `same-name` for a party: the parties that have the name (ADR-0048). The
    /// problems about one party of an account: that party.
    #[serde(skip_serializing_if = "Option::is_none")]
    parties: Option<Vec<String>>,
    /// `same-name` for an account: the accounts that have the name (ADR-0055). The
    /// problems about one account of a recording: that account (ADR-0072, decision 7).
    #[serde(skip_serializing_if = "Option::is_none")]
    accounts: Option<Vec<String>>,
    /// The problems about a flow of a recording: a JSON Pointer (RFC 6901) to what
    /// in the request it is about, such as `/flows/1/amount` or `/flows/0/to`
    /// (ADR-0072, decision 7).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = "/flows/1/amount")]
    pointer: Option<String>,
    /// `shares-do-not-sum-to-one` only: the actual sum, an exact fraction, reduced.
    #[serde(skip_serializing_if = "Option::is_none")]
    sum: Option<Sum>,
    /// `opening-balance-exists` only: the opening balance the account has.
    #[serde(skip_serializing_if = "Option::is_none")]
    opening_balance: Option<String>,
    /// `after-today` only: today in the household's time zone, `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(format = Date)]
    today: Option<String>,
    /// `before-opening-balance` only: the date of the account's opening balance,
    /// `YYYY-MM-DD`; the first date a flow may have is the day after (ADR-0014).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(format = Date)]
    opening_balance_date: Option<String>,
    /// For `before-opening-balance`: the first day the account is tracked, the day after
    /// `opening_balance_date`, `YYYY-MM-DD` (ADR-0069, decision 5).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(format = Date)]
    first_day: Option<String>,
    /// `not-the-household-currency` only: the household's currency, an ISO 4217 code.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = "EUR")]
    currency: Option<String>,
    /// `version-not-current` only: the fact in its current version, a transaction, for an
    /// opening balance its account (ADR-0075, decision 9), or the household.
    #[serde(skip_serializing_if = "Option::is_none")]
    current: Option<Current>,
    /// `already-void` only: the version that voided the fact, with who recorded it and
    /// when (ADR-0075, decision 10).
    #[serde(skip_serializing_if = "Option::is_none")]
    voided: Option<crate::transactions::FactVersion>,
    /// `facts-before-first-day` and `opening-balance-in-use`: the transactions in the way,
    /// earliest first (ADR-0075, decision 16).
    #[serde(skip_serializing_if = "Option::is_none")]
    transactions: Option<Vec<DatedTransaction>>,
}

/// A fact as its own routes answer it, in its current version.
#[derive(serde::Serialize, utoipa::ToSchema)]
#[serde(untagged)]
pub(crate) enum Current {
    Transaction(Box<crate::transactions::Transaction>),
    Account(Box<crate::accounts::Account>),
    Household(Box<crate::household::Household>),
}

/// A transaction in the way of an opening balance's correction or void.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub(crate) struct DatedTransaction {
    id: String,
    /// Its date, or its interval's first day, `YYYY-MM-DD`.
    #[schema(format = Date)]
    date: String,
}

/// The exact sum of ownership shares, reduced (ADR-0019). Either part may exceed 2^53.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub(crate) struct Sum {
    #[schema(minimum = 0)]
    numerator: u128,
    #[schema(minimum = 1)]
    denominator: u128,
}

/// The typed errors, each a relative URI under `/problems/` (ADR-0036, decision 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub enum ProblemType {
    #[serde(rename = "/problems/unauthenticated")]
    Unauthenticated,
    #[serde(rename = "/problems/access-denied")]
    AccessDenied,
    #[serde(rename = "/problems/cross-origin")]
    CrossOrigin,
    #[serde(rename = "/problems/unsupported-media-type")]
    UnsupportedMediaType,
    #[serde(rename = "/problems/access-keys-unavailable")]
    AccessKeysUnavailable,
    #[serde(rename = "/problems/database-unavailable")]
    DatabaseUnavailable,
    #[serde(rename = "/problems/not-found")]
    NotFound,
    #[serde(rename = "/problems/invalid-body")]
    InvalidBody,
    #[serde(rename = "/problems/invalid-query")]
    InvalidQuery,
    #[serde(rename = "/problems/first-setup-pending")]
    FirstSetupPending,
    #[serde(rename = "/problems/household-exists")]
    HouseholdExists,
    #[serde(rename = "/problems/same-name")]
    SameName,
    #[serde(rename = "/problems/empty-name")]
    EmptyName,
    #[serde(rename = "/problems/unknown-time-zone")]
    UnknownTimeZone,
    #[serde(rename = "/problems/unknown-currency")]
    UnknownCurrency,
    #[serde(rename = "/problems/not-the-household-currency")]
    NotTheHouseholdCurrency,
    #[serde(rename = "/problems/currency-in-use")]
    CurrencyInUse,
    #[serde(rename = "/problems/shares-do-not-sum-to-one")]
    SharesDoNotSumToOne,
    #[serde(rename = "/problems/shares-too-precise")]
    SharesTooPrecise,
    #[serde(rename = "/problems/not-an-institution")]
    NotAnInstitution,
    #[serde(rename = "/problems/owner-not-a-member")]
    OwnerNotAMember,
    #[serde(rename = "/problems/implicit-account")]
    ImplicitAccount,
    #[serde(rename = "/problems/opening-balance-exists")]
    OpeningBalanceExists,
    #[serde(rename = "/problems/after-today")]
    AfterToday,
    #[serde(rename = "/problems/not-whole-minor-units")]
    NotWholeMinorUnits,
    #[serde(rename = "/problems/amount-out-of-range")]
    AmountOutOfRange,
    #[serde(rename = "/problems/unknown-party")]
    UnknownParty,
    #[serde(rename = "/problems/duplicate-owner")]
    DuplicateOwner,
    #[serde(rename = "/problems/unknown-account")]
    UnknownAccount,
    #[serde(rename = "/problems/not-a-counterparty")]
    NotACounterparty,
    #[serde(rename = "/problems/not-tracked")]
    NotTracked,
    #[serde(rename = "/problems/before-opening-balance")]
    BeforeOpeningBalance,
    #[serde(rename = "/problems/zero-amount")]
    ZeroAmount,
    #[serde(rename = "/problems/ends-before-it-starts")]
    EndsBeforeItStarts,
    #[serde(rename = "/problems/same-account")]
    SameAccount,
    #[serde(rename = "/problems/no-household-account")]
    NoHouseholdAccount,
    #[serde(rename = "/problems/version-not-current")]
    VersionNotCurrent,
    #[serde(rename = "/problems/already-void")]
    AlreadyVoid,
    #[serde(rename = "/problems/unknown-transaction")]
    UnknownTransaction,
    #[serde(rename = "/problems/unknown-opening-balance")]
    UnknownOpeningBalance,
    #[serde(rename = "/problems/unknown-flow")]
    UnknownFlow,
    #[serde(rename = "/problems/facts-before-first-day")]
    FactsBeforeFirstDay,
    #[serde(rename = "/problems/opening-balance-in-use")]
    OpeningBalanceInUse,
}

impl ProblemType {
    /// Every type, for the check that each matches its constant.
    pub const ALL: [ProblemType; 43] = [
        Self::Unauthenticated,
        Self::AccessDenied,
        Self::CrossOrigin,
        Self::UnsupportedMediaType,
        Self::AccessKeysUnavailable,
        Self::DatabaseUnavailable,
        Self::NotFound,
        Self::InvalidBody,
        Self::InvalidQuery,
        Self::FirstSetupPending,
        Self::HouseholdExists,
        Self::SameName,
        Self::EmptyName,
        Self::UnknownTimeZone,
        Self::UnknownCurrency,
        Self::NotTheHouseholdCurrency,
        Self::CurrencyInUse,
        Self::SharesDoNotSumToOne,
        Self::SharesTooPrecise,
        Self::NotAnInstitution,
        Self::OwnerNotAMember,
        Self::ImplicitAccount,
        Self::OpeningBalanceExists,
        Self::AfterToday,
        Self::NotWholeMinorUnits,
        Self::AmountOutOfRange,
        Self::UnknownParty,
        Self::DuplicateOwner,
        Self::UnknownAccount,
        Self::NotACounterparty,
        Self::NotTracked,
        Self::BeforeOpeningBalance,
        Self::ZeroAmount,
        Self::EndsBeforeItStarts,
        Self::SameAccount,
        Self::NoHouseholdAccount,
        Self::VersionNotCurrent,
        Self::AlreadyVoid,
        Self::UnknownTransaction,
        Self::UnknownOpeningBalance,
        Self::UnknownFlow,
        Self::FactsBeforeFirstDay,
        Self::OpeningBalanceInUse,
    ];

    /// The type's URI, as its constant above.
    pub fn uri(self) -> &'static str {
        match self {
            Self::Unauthenticated => UNAUTHENTICATED,
            Self::AccessDenied => ACCESS_DENIED,
            Self::CrossOrigin => CROSS_ORIGIN,
            Self::UnsupportedMediaType => UNSUPPORTED_MEDIA_TYPE,
            Self::AccessKeysUnavailable => ACCESS_KEYS_UNAVAILABLE,
            Self::DatabaseUnavailable => DATABASE_UNAVAILABLE,
            Self::NotFound => NOT_FOUND,
            Self::InvalidBody => INVALID_BODY,
            Self::InvalidQuery => INVALID_QUERY,
            Self::FirstSetupPending => FIRST_SETUP_PENDING,
            Self::HouseholdExists => HOUSEHOLD_EXISTS,
            Self::SameName => SAME_NAME,
            Self::EmptyName => EMPTY_NAME,
            Self::UnknownTimeZone => UNKNOWN_TIME_ZONE,
            Self::UnknownCurrency => UNKNOWN_CURRENCY,
            Self::NotTheHouseholdCurrency => NOT_THE_HOUSEHOLD_CURRENCY,
            Self::CurrencyInUse => CURRENCY_IN_USE,
            Self::SharesDoNotSumToOne => SHARES_DO_NOT_SUM_TO_ONE,
            Self::SharesTooPrecise => SHARES_TOO_PRECISE,
            Self::NotAnInstitution => NOT_AN_INSTITUTION,
            Self::OwnerNotAMember => OWNER_NOT_A_MEMBER,
            Self::ImplicitAccount => IMPLICIT_ACCOUNT,
            Self::OpeningBalanceExists => OPENING_BALANCE_EXISTS,
            Self::AfterToday => AFTER_TODAY,
            Self::NotWholeMinorUnits => NOT_WHOLE_MINOR_UNITS,
            Self::AmountOutOfRange => AMOUNT_OUT_OF_RANGE,
            Self::UnknownParty => UNKNOWN_PARTY,
            Self::DuplicateOwner => DUPLICATE_OWNER,
            Self::UnknownAccount => UNKNOWN_ACCOUNT,
            Self::NotACounterparty => NOT_A_COUNTERPARTY,
            Self::NotTracked => NOT_TRACKED,
            Self::BeforeOpeningBalance => BEFORE_OPENING_BALANCE,
            Self::ZeroAmount => ZERO_AMOUNT,
            Self::EndsBeforeItStarts => ENDS_BEFORE_IT_STARTS,
            Self::SameAccount => SAME_ACCOUNT,
            Self::NoHouseholdAccount => NO_HOUSEHOLD_ACCOUNT,
            Self::VersionNotCurrent => VERSION_NOT_CURRENT,
            Self::AlreadyVoid => ALREADY_VOID,
            Self::UnknownTransaction => UNKNOWN_TRANSACTION,
            Self::UnknownOpeningBalance => UNKNOWN_OPENING_BALANCE,
            Self::UnknownFlow => UNKNOWN_FLOW,
            Self::FactsBeforeFirstDay => FACTS_BEFORE_FIRST_DAY,
            Self::OpeningBalanceInUse => OPENING_BALANCE_IN_USE,
        }
    }
}

/// A problem response with its `type`, `title` and `status`, and nothing that comes
/// from the request.
pub(crate) fn response(
    status: axum::http::StatusCode,
    problem_type: ProblemType,
    title: &'static str,
) -> axum::response::Response {
    send(problem(status, problem_type, title))
}

/// 409 `same-name`, naming the parties that have the name (ADR-0048). Their IDs are
/// the household's own data, not the request's.
pub(crate) fn same_name(parties: Vec<String>) -> axum::response::Response {
    send(Problem {
        parties: Some(parties),
        ..problem(
            axum::http::StatusCode::CONFLICT,
            ProblemType::SameName,
            "A party with this name exists",
        )
    })
}

/// 409 `same-name` for an account, naming the accounts that have the name (ADR-0055).
pub(crate) fn same_account_name(accounts: Vec<String>) -> axum::response::Response {
    send(Problem {
        accounts: Some(accounts),
        ..problem(
            axum::http::StatusCode::CONFLICT,
            ProblemType::SameName,
            "An account with this name exists",
        )
    })
}

/// 422 naming the one party it is about. The ID is one the request named; an ID says
/// nothing about anyone, so it may be repeated.
pub(crate) fn about_party(
    problem_type: ProblemType,
    title: &'static str,
    party: String,
) -> axum::response::Response {
    send(Problem {
        parties: Some(vec![party]),
        ..problem(
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            problem_type,
            title,
        )
    })
}

/// 422 `shares-do-not-sum-to-one`, naming the actual sum (ADR-0019).
pub(crate) fn shares_do_not_sum_to_one(
    numerator: u128,
    denominator: u128,
) -> axum::response::Response {
    send(Problem {
        sum: Some(Sum {
            numerator,
            denominator,
        }),
        ..problem(
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            ProblemType::SharesDoNotSumToOne,
            "The ownership shares do not sum to 1",
        )
    })
}

/// 409 `opening-balance-exists`, naming the account's opening balance (ADR-0015).
pub(crate) fn opening_balance_exists(opening_balance: String) -> axum::response::Response {
    send(Problem {
        opening_balance: Some(opening_balance),
        ..problem(
            axum::http::StatusCode::CONFLICT,
            ProblemType::OpeningBalanceExists,
            "The account has an opening balance",
        )
    })
}

/// 422 `after-today`, naming today in the household's time zone (ADR-0030).
pub(crate) fn after_today(today: String) -> axum::response::Response {
    send(Problem {
        today: Some(today),
        ..problem(
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            ProblemType::AfterToday,
            "The date is after today",
        )
    })
}

/// 422 `not-the-household-currency`, naming the household's (S-017) and for a flow where the
/// request names the other one.
pub(crate) fn not_the_household_currency(
    currency: iasion_app::Unit,
    pointer: Option<String>,
) -> axum::response::Response {
    send(Problem {
        currency: Some(currency.code().to_string()),
        pointer,
        ..problem(
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            ProblemType::NotTheHouseholdCurrency,
            "The amount is not in the household's currency",
        )
    })
}

/// 409 `version-not-current`, showing the current version (ADR-0031; ADR-0075,
/// decision 9).
pub(crate) fn version_not_current(current: Current) -> axum::response::Response {
    send(Problem {
        current: Some(current),
        ..problem(
            axum::http::StatusCode::CONFLICT,
            ProblemType::VersionNotCurrent,
            "Another version was recorded meanwhile",
        )
    })
}

/// 409 `already-void`, saying who voided the fact and when (ADR-0010; ADR-0075, decision
/// 10).
pub(crate) fn already_void(
    title: &'static str,
    voided: iasion_app::Version,
) -> axum::response::Response {
    send(Problem {
        voided: Some(voided.into()),
        ..problem(
            axum::http::StatusCode::CONFLICT,
            ProblemType::AlreadyVoid,
            title,
        )
    })
}

/// A problem about the transactions in the way of an opening balance's correction or void,
/// naming each with its date (ADR-0075, decision 16).
pub(crate) fn about_transactions(
    status: axum::http::StatusCode,
    problem_type: ProblemType,
    title: &'static str,
    transactions: Vec<(iasion_app::TransactionId, jiff::civil::Date)>,
) -> axum::response::Response {
    send(Problem {
        transactions: Some(
            transactions
                .into_iter()
                .map(|(id, date)| DatedTransaction {
                    id: id.to_string(),
                    date: date.to_string(),
                })
                .collect(),
        ),
        ..problem(status, problem_type, title)
    })
}

/// What a 422 about part of a recording names: the account or party it is about, by
/// the ID the request gave, and a JSON Pointer to where (ADR-0072, decision 7). An ID
/// says nothing about anyone, so it may be repeated.
#[derive(Default)]
pub(crate) struct About {
    pub account: Option<String>,
    pub party: Option<String>,
    pub pointer: Option<String>,
}

/// 422 about part of a recording, naming what `about` names.
pub(crate) fn about(
    problem_type: ProblemType,
    title: &'static str,
    about: About,
) -> axum::response::Response {
    send(with_about(
        problem(
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            problem_type,
            title,
        ),
        about,
    ))
}

/// 422 `before-opening-balance`, naming the account and where the request names it
/// (ADR-0072, decision 7) and the date of its opening balance (ADR-0014). Names the
/// opening balance's date and the first day tracked, the day after, so no client works
/// it out (ADR-0069, decision 5).
pub(crate) fn before_opening_balance(
    date: String,
    first_day: String,
    about: About,
) -> axum::response::Response {
    send(with_about(
        Problem {
            opening_balance_date: Some(date),
            first_day: Some(first_day),
            ..problem(
                axum::http::StatusCode::UNPROCESSABLE_ENTITY,
                ProblemType::BeforeOpeningBalance,
                "The date is not after the account's opening balance",
            )
        },
        about,
    ))
}

fn with_about(problem: Problem, about: About) -> Problem {
    Problem {
        accounts: about.account.map(|account| vec![account]),
        parties: about.party.map(|party| vec![party]),
        pointer: about.pointer,
        ..problem
    }
}

fn problem(
    status: axum::http::StatusCode,
    problem_type: ProblemType,
    title: &'static str,
) -> Problem {
    Problem {
        problem_type,
        title: title.to_string(),
        status: status.as_u16(),
        parties: None,
        accounts: None,
        pointer: None,
        sum: None,
        opening_balance: None,
        today: None,
        currency: None,
        opening_balance_date: None,
        first_day: None,
        current: None,
        voided: None,
        transactions: None,
    }
}

fn send(body: Problem) -> axum::response::Response {
    use axum::response::IntoResponse;
    let status = axum::http::StatusCode::from_u16(body.status)
        .unwrap_or(axum::http::StatusCode::INTERNAL_SERVER_ERROR);
    let body = serde_json::to_string(&body).unwrap_or_default();
    (
        status,
        [(axum::http::header::CONTENT_TYPE, CONTENT_TYPE)],
        body,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_type_serializes_as_its_uri() {
        for problem_type in ProblemType::ALL {
            assert_eq!(
                serde_json::to_value(problem_type).unwrap(),
                problem_type.uri()
            );
        }
    }
}
