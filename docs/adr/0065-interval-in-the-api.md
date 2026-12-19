# 0065: A transaction is recorded with a date or an interval, and money out mirrors money in

- Status: accepted
- Date: 2026-12-16
- Refines: ADR-0061
- Superseded in part by: ADR-0072 (decision 1)
- Related: ADR-0009, ADR-0014, ADR-0030, ADR-0060, ADR-0064

## Context

ADR-0061 records a flow with `POST /api/transactions`, tagged with what is recorded, and
leaves two things to S-006: `money_out`, and for aggregate flows an interval "as an
alternative to `date`". The ledger already stores valid time as a closed interval of
dates, one date when both ends are the same (ADR-0009, crates/ledger/SPEC.md), and the
form takes a date or an interval in one field (ADR-0064). Money in takes an interval as
well as money out (S-006).

## Decision

1. **`money_out` takes the same fields as `money_in`:** an account, a counterparty, a
   date or an interval, an amount without a sign and an optional note, under the same
   rules. The backend builds the flows the other way round: the amount's negation on the
   account, the amount on the counterparty's implicit account (ADR-0013).
2. **A request has `date` or `interval`, never both and never neither:**

   ```json
   {
     "recording": "money_out",
     "account": "<account ID>",
     "counterparty": "<party ID>",
     "interval": { "first": "2026-10-01", "last": "2026-10-31" },
     "amount": { "amount": "640.00", "unit": "EUR" }
   }
   ```

   Both, or neither, is a malformed body (`invalid-body`). Every request ADR-0061
   allows stays valid.
3. **An interval's ends are `first` and `last`,** both of which count (ADR-0009), named
   as they are stored.
4. **An interval whose first and last day are the same is that date.** It is stored and
   answered as a date: an aggregate flow of one day does not exist (ADR-0064,
   decision 1).
5. **The answer's `valid_time` is `{"date"}` or `{"first", "last"}`,** like the request.
6. **Typed errors for an interval**, as problem details (ADR-0036, decision 9):
   - `ends-before-it-starts`, new: `last` is before `first`;
   - `after-today`: `last` is after today, naming today (ADR-0030);
   - `before-opening-balance`: `first` is on or before the date of the account's
     opening balance, naming that date. The whole interval is after it, as a date is
     (ADR-0014, ADR-0015).

## Consequences

- The ledger's date check takes a valid time, not a date: it checks the last day
  against today and the first against the opening balance.
- S-005's criterion that an aggregate flow ending after today is rejected is covered.
- A correction (S-008) can turn a date into an interval or back, since both are the same
  transaction's valid time.
- `crates/ledger/SPEC.md` and the OpenAPI description follow these decisions.

## Alternatives

- **One `valid_time` field, `{"date"}` or `{"first", "last"}`, in the request too:**
  symmetric with the answer, but it breaks every `money_in` request S-005 sends.
- **`start` and `end`:** "end" leaves open whether the last day counts.
- **An interval of one day kept as an interval:** two shapes for the same fact, and an
  aggregate flow nobody could tell from an individual one.
- **Checking only `first` against today:** would accept an interval still running,
  which ADR-0030 refuses for any date after today.
