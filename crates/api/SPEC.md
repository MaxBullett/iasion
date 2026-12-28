# API

How the frontend talks to the backend: JSON over HTTP, under `/api`.

What a command means and when it is rejected is in the specs of the contexts. This one has the
rules that every route shares, the routes, and the problems they answer with. The exact
fields of each request and answer are in [`openapi.json`](openapi.json), which is generated
from the code. Links to ADRs lead to reasons, not to further rules.

The only client is Iasion's own frontend, which is built and deployed with the backend. So
there is no version in the URL, and an old request shape is not kept. How to version the API
for other clients is open (OQ-053).

## Requests

Before a route sees a request, these are checked, in this order:

1. **It comes from the app.** A request other than GET has an `Origin` header equal to
   `IASION_PUBLIC_ORIGIN`, and its content type is `application/json`, even without a body.
   The API sends no CORS headers.
2. **It is signed in,** as a member or, before first setup, with the setup email
   ([Access](../access/SPEC.md#who-a-request-is)).

Then the route checks that a household exists, that the body or query can be read, and hands
the rest to the application layer. A fact is always recorded by the signed-in member. No
request can name someone else.

Queries are GET, commands are POST. A command either does all it says or nothing.

- **A new fact** is posted to its collection and answered with `201` and the fact.
- **A correction** is posted to `/correction` under the fact, with the whole new content and
  the `version` it replaces. It is answered with `200` and the current fact. One that changes
  nothing stores nothing.
- **A void** is posted to `/void` under the fact, with the `version` it replaces.
- A field the route does not know is ignored.

Every response carries its request ID in `x-request-id`. The logs carry the same one.

## Values

| Value | Looks like | Notes |
|---|---|---|
| Amount | `{"amount": "54.20", "unit": "EUR"}` | A decimal string, never a JSON number, which JavaScript would round. A flow's has no sign. The unit is the household's currency, and answers have its decimals |
| Date | `"2026-10-28"` | |
| Interval | `{"first": "2026-10-01", "last": "2026-10-31"}` | Both days count |
| Instant | `"2026-10-28T14:32:05Z"` | In UTC |
| Share | `{"numerator": 1, "denominator": 2}` | |
| ID | `"0199…"` | Opaque: a client only passes it on |
| Version | `{"number": 2, "recorded_at": …, "recorded_by": …}` | `recorded_by` is a member's ID |

- Field names are glossary terms.
- **A name that exists already** is refused with `same-name`, unless the request says
  `"despite_same_name": true`. So the frontend can warn, and the member can go ahead.
- **Not built (S-012, S-013):** a figure that is approximate or partial says so in fields next to
  its number. An unknown figure has no number.

## Routes

| Route | What it does | Spec |
|---|---|---|
| `GET /api/session` | Who is signed in, whether first setup is pending, today, the household's time zone and currency, and the running release | [Access](../access/SPEC.md) |
| `POST /api/household` | First setup. The only command before a household exists | [Household](../household/SPEC.md#first-setup) |
| `POST /api/household/currency` | Changes the currency. Names the `version` of the household it replaces, and answers with the household as the session shows it | [Household](../household/SPEC.md#changing-the-currency) |
| `GET /api/currencies` | The currencies to choose from, with their decimals. Served before a household exists | [Household](../household/SPEC.md#the-household) |
| `GET /api/members`<br>`POST /api/members` | Members, in the order they were added | [Household](../household/SPEC.md#parties) |
| `GET /api/counterparties`<br>`POST /api/counterparties` | Counterparties, in the order they were registered | [Household](../household/SPEC.md#parties) |
| `GET /api/accounts`<br>`POST /api/accounts` | Registered accounts with their owners and opening balance. Registering can record the opening balance too, all or nothing | [Ledger](../ledger/SPEC.md#accounts) |
| `POST /api/accounts/{id}/opening-balance` | Records it. Answers with the account | [Ledger](../ledger/SPEC.md#opening-balances) |
| `POST /api/opening-balances/{id}/correction`<br>`POST /api/opening-balances/{id}/void` | Both answer with the account | [Ledger](../ledger/SPEC.md#correcting-and-voiding) |
| `GET /api/transactions`<br>`POST /api/transactions` | What one member recorded, a page at a time; recording a transaction | [Ledger](../ledger/SPEC.md#transactions) |
| `POST /api/transactions/{id}/correction`<br>`POST /api/transactions/{id}/void` | A void answers `204`, without a body | [Ledger](../ledger/SPEC.md#correcting-and-voiding) |

Any other path under `/api` is `not-found`.

### Recording a transaction

A withdrawal of EUR 200.00 with a fee of EUR 2.00:

```json
{
  "date": "2026-10-10",
  "flows": [
    {
      "from": { "account": "<account ID>" },
      "to": { "account": "<account ID>" },
      "amount": { "amount": "200.00", "unit": "EUR" }
    },
    {
      "from": { "account": "<account ID>" },
      "to": { "counterparty": "<party ID>" },
      "amount": { "amount": "2.00", "unit": "EUR" }
    }
  ],
  "note": "Cash for the market"
}
```

- It has a `date` or an `interval`, never both. An interval of one day is stored and answered
  as a date.
- Each side of a flow is an `account`, meaning a registered one, or a `counterparty`, which
  stands for its implicit account.
- The answer has the flows in the order sent, each with its ID and the accounts on both
  sides. Flows are never merged.
- In a **correction**, a flow that was there before names itself in `continues`. A flow
  without it is new.

### Opening balances

- They are recorded with `first_day`, the first day whose flows count, and the `balance` at its
  start. Answers have the `date` of the balance too, which is the day before.
- They have an ID of their own, because an account whose opening balance was voided can get a
  new one, which starts at version 1 again.
- An answer says in `can_void` whether it can be voided at the moment.
- The transaction of an opening balance is not found under `/api/transactions`.

### Pages

`GET /api/transactions` needs `recorded_by`, and takes a `limit` from 1 to 50 (10 without).
Its `next` is passed back as `after` to get the page that follows, and is `null` on the last
one. It marks where the page ended, so it stays right while more is recorded.

## Problems

An error is a problem detail (RFC 9457, `application/problem+json`) with a `type`, a `title`
and the `status`. A client goes by the `type`, which is a path under `/problems/`. The title is
the same for every problem of a type, and never quotes the request.

The status says what to do about it:

| Status | Meaning |
|---|---|
| 400 | The request could not be read. A bug in the client, or input it should have caught |
| 401, 403 | Not signed in, or not allowed |
| 404 | What the path names does not exist |
| 409 | It clashes with what is stored now. Another state would accept it |
| 415 | Not JSON |
| 422 | It could be read, and breaks a rule |
| 503 | The database, or a key to check tokens with, is missing. Trying again later may work |

A problem about a flow has a `pointer` to the part of the request at fault, such as
`/flows/1/amount`.

| Type | Status | When | Names |
|---|---|---|---|
| `unauthenticated` | 401 | No valid token | |
| `access-denied` | 403 | The email may not use the app | |
| `cross-origin` | 403 | Not from the app's own origin | |
| `unsupported-media-type` | 415 | Not JSON | |
| `access-keys-unavailable` | 503 | No key to check the token with | |
| `database-unavailable` | 503 | No database | |
| `not-found` | 404 | No such route, or no such account in the path | |
| `unknown-transaction`, `unknown-opening-balance` | 404 | No such fact in the path | |
| `invalid-body` | 400 | The body is not what the route takes | |
| `invalid-query` | 400 | The query is not what the route takes | |
| `first-setup-pending` | 409 | No household yet | |
| `household-exists` | 409 | First setup was done already | |
| `same-name` | 409 | The name exists, see [Values](#values) | `parties` or `accounts` |
| `empty-name` | 422 | A name is empty after trimming | |
| `unknown-time-zone` | 422 | Not an IANA time zone | |
| `unknown-currency` | 422 | Not a national currency of ISO 4217 | |
| `currency-in-use` | 409 | The currency cannot change while an amount counts | |
| `not-the-household-currency` | 422 | An amount in another currency than the household's. A unit that is no currency at all is `invalid-body` | The household's in `currency`, and for a flow `pointer` |
| `shares-do-not-sum-to-one` | 422 | | `sum` |
| `shares-too-precise` | 422 | A share is too large to store | |
| `not-an-institution` | 422 | An account's institution is another kind of party | `parties` |
| `owner-not-a-member` | 422 | | `parties` |
| `duplicate-owner` | 422 | A member owns the account twice | `parties` |
| `unknown-party` | 422 | | `parties` |
| `unknown-account` | 422 | | `accounts` |
| `not-a-counterparty` | 422 | The party is a member or a system party | `parties` |
| `implicit-account` | 422 | Named where a registered account is needed | `accounts`, if in a flow |
| `opening-balance-exists` | 409 | The account has one already | `opening_balance` |
| `not-tracked` | 422 | The account has no opening balance | `accounts` |
| `before-opening-balance` | 422 | A flow before the account's first day | `accounts`, `opening_balance_date`, `first_day` |
| `after-today` | 422 | A date in the future | `today` |
| `ends-before-it-starts` | 422 | An interval | |
| `zero-amount`, `not-whole-minor-units`, `amount-out-of-range` | 422 | An amount of zero, with more decimals than its currency, or of 10^18 or more | |
| `same-account` | 422 | A flow to where it comes from | |
| `no-household-account` | 422 | A flow with no registered account on either side | |
| `version-not-current` | 409 | The fact was corrected meanwhile | `current`: the whole fact as it is now |
| `already-void` | 409 | The fact was voided | `voided`: who did it and when |
| `unknown-flow` | 422 | A correction continues a flow that is not there, or one twice | |
| `facts-before-first-day` | 422 | Transactions before an opening balance's new first day | `transactions` |
| `opening-balance-in-use` | 409 | Transactions need the opening balance to be voided | `transactions` |

`transactions` has each one's `id` and `date`, earliest first. The date of an interval is its
first day.

## The description and the client

- `openapi.json` is generated from the routes with `cargo xtask openapi`, which also
  generates the frontend's types from it. Both are committed, and CI fails if either does not
  match the code. So every change to the API shows in review, and the backend and the client
  change together. ([ADR-0036](../../docs/adr/0036-api-contract.md))
- A new route or a new problem goes into the tables above in the same change.
- Tests are in `crates/api/tests/`. They cover routes, statuses and problems, against a stand-in
  for the application layer. The rules themselves are tested in `crates/app/tests/`.

## Everything outside `/api`

`iasion serve` also serves the built frontend. Those files are public code, so they need no
token.

- A path that names a file gets that file, or 404. Any other path gets `index.html`, so that a
  view's address can be opened directly.
- Files under `/assets/` have a hash in their name and are cached for good. Everything else
  is checked again on every load.
- Every response, the API's too, has a `Content-Security-Policy` that allows only the app's own
  content and no framing, `X-Content-Type-Options: nosniff` and `Referrer-Policy: no-referrer`.
- `/licenses/` has the license notices of the third-party code in the image.
