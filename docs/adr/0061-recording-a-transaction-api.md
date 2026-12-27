# 0061: A flow is recorded with one request to the transactions, tagged with what is recorded

- Status: accepted
- Date: 2026-12-16
- Refined by: ADR-0065, ADR-0071, ADR-0075
- Superseded in part by: ADR-0072 (decisions 1 to 4)
- Related: ADR-0010, ADR-0013, ADR-0017, ADR-0030, ADR-0031, ADR-0036, ADR-0060

## Context

ADR-0060 records money in, money out and transfers in one form, with a toggle the
transaction does not store, and leaves to S-005 how the API takes what was entered:
one request with the choice, or one endpoint per kind.

The transaction, not the flow, is the versioned unit (ADR-0010). S-008 corrects and
voids transactions, a correction may change anything but identity (ADR-0017), so money
booked as out can be corrected to money in, and every correction names the version it
replaces (ADR-0031). The API already takes a choice of the entry form as a tag: an
opening balance is one request whose `starting_point` names the option (S-004,
ADR-0015). The stories, ADRs and glossary plan the API (ADR-0036, decision 1).

## Decision

1. **One endpoint, `POST /api/transactions`**, for everything the form records. Its body
   is tagged with `recording`, named like the form's toggle: `money_in` with S-005,
   `money_out` with S-006, `transfer` with S-007. A tag added later breaks no request
   that exists.
2. **Money in names an account, a counterparty, a date, an amount and an optional
   note:**

   ```json
   {
     "recording": "money_in",
     "account": "<account ID>",
     "counterparty": "<party ID>",
     "date": "2026-10-28",
     "amount": { "amount": "3800.00", "unit": "EUR" },
     "note": "October salary, includes bonus"
   }
   ```

   The account is a registered account. The counterparty is a party outside the
   boundary that is not a system party; its flow is on its implicit account (glossary,
   Implicit account).
3. **The amount has no sign and is more than zero.** The tag gives the direction
   (ADR-0060). A minus sign makes the body malformed (`invalid-body`); zero is rejected
   with `zero-amount` (ADR-0030).
4. **The backend builds the flows.** For money in: the amount on the account, its
   negation on the counterparty's implicit account (ADR-0013).
5. **The answer is `201` with the transaction:** its ID, its version and that version's
   recorded time, its valid time, its note, and its flows, each with its account (ID,
   name, and for an implicit account its party) and its signed amount. It is what the
   status line names (ADR-0059) and what a correction refers to (ADR-0031).
6. **Typed errors**, as problem details (ADR-0036, decision 9), besides those that
   exist (`invalid-body`, `first-setup-pending`, `after-today`,
   `not-whole-minor-units`, `amount-out-of-range`, `unknown-party`, `implicit-account`
   for an implicit account given as the account):
   - `unknown-account`: no account has the ID given;
   - `not-a-counterparty`: the party is a member or a system party;
   - `not-tracked`: the account has no opening balance (ADR-0015);
   - `before-opening-balance`: the date is on or before the date of the account's
     opening balance, naming that date (ADR-0014);
   - `zero-amount`: the amount is zero (ADR-0030).
7. **A note that is empty after trimming is no note.** A note is stored trimmed, like a
   name (ADR-0029), and otherwise as written.
8. **Corrections and voids go to the transaction, whatever was recorded**:
   `/api/transactions/{id}`, specified with S-008.

## Alternatives considered

- **An endpoint per kind** (`/api/income`, `/api/spending`, `/api/transfers`): three
  routes for one resource, a form that switches its endpoint with its toggle, and no
  clean place for a correction that changes money out into money in.
- **Signed flows in the request:** the frontend would decide the signs and which
  account a counterparty's flow is on, which is a rule of the domain
  (conventions.md, Where logic lives), and a sign is the error a person misses most.
- **Flows under the account (`/api/accounts/{id}/flows`):** a transfer is on two
  accounts and a transaction is versioned as a whole, so it belongs to neither.

## Consequences

- S-006 adds `money_out` and, for aggregate flows, an interval as an alternative to
  `date`, in its own decision; S-007 adds `transfer`.
- The unbalanced transaction of S-005 is covered by the ledger's own tests: the
  endpoint takes no flows, so no request can be unbalanced.
- `crates/ledger/SPEC.md` gains recording a transaction with S-005.
