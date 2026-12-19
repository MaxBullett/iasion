# 0072: A transaction is recorded as movements, each from an account or a counterparty to another, making two flows

- Status: accepted
- Date: 2026-12-19
- Supersedes: ADR-0071; ADR-0060, decisions 1 and 2; ADR-0061, decisions 1 to 4;
  ADR-0065, decision 1
- Related: ADR-0009, ADR-0012, ADR-0013, ADR-0014, ADR-0015, ADR-0016, ADR-0022,
  ADR-0027, ADR-0030, ADR-0051, ADR-0062, ADR-0065

## Context

ADR-0060 records money in, money out and transfers with a toggle of three options, and
ADR-0061 tags the request with the option chosen. ADR-0071 gives a transfer two
accounts and an optional fee. Trying S-007 showed three problems:

- A move between one's own accounts is money leaving one of them, which is what Money
  out says. A third option makes the person sort a payment into a kind the
  transaction does not store (ADR-0060, decision 5).
- A fee is charged on more than transfers: a payment abroad to a friend, a card
  payment in another currency.
- Each new shape of recording becomes a new tag or a new special field. The scope
  already holds shapes no tag covers: a loan payment of principal and interest, a
  purchase of securities paid in one unit and received in another, a payslip, and
  whatever an importer reads.

The kernel already has the general form: a transaction is flows that net to zero per
unit (ADR-0013), and the glossary's movement is units going from one account to
another. What a fee was for is not a property of the recording: S-010 answers "how much
went on bank fees" with a purpose on the fee's flow, which also catches a monthly
account fee recorded as plain money out (ADR-0016, ADR-0022).

S-010 has a payment with two flows on Corner Grocer's implicit account, each with its
own purpose, so flows on one account in one transaction are not merged.

## Decision

1. **A transaction is recorded as a list of movements,** with a date or an interval
   (ADR-0065), at least one movement and an optional note. There is no `recording`
   tag: whether it is in, out or between household accounts is read from the flows
   (ADR-0060, decision 5).

   ```json
   {
     "date": "2026-10-10",
     "movements": [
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

2. **A movement's `from` and `to` are each an account or a counterparty.** An account is
   a registered account; an implicit account given as one is rejected
   (`implicit-account`). A counterparty is a current party outside the boundary that
   is not a system party (`not-a-counterparty`), standing for its implicit account. The
   amount has no sign, is more than zero and in whole minor units (ADR-0030, ADR-0061,
   decision 3). An empty list, or a movement that names both or neither key, is a
   malformed body (`invalid-body`).
3. **A movement makes exactly two flows,** in the order of the movements: the amount
   negated on `from`'s account, the amount on `to`'s. Nothing is merged, so each flow
   on a counterparty's account can carry its own purpose (S-010), and a fee on the
   statement's own line is its own flow. The answer is ADR-0061's (decision 5), its
   flows in that order.
4. **A movement's two sides differ.** The same account, or the same counterparty, on
   both sides is rejected with `same-account`.
5. **A transaction has a flow on a household account.** One that has none is rejected
   with `no-household-account`, new. A movement between two counterparties is allowed
   beside one that has a household account, as a payslip's withheld tax will be.
6. **Every household account a transaction names is tracked, and the valid time is
   after its opening balance** (ADR-0014, ADR-0015). The ledger locks every one of them
   (ADR-0051).
7. **Problems say which field they are about.** A problem about something a movement
   names, or about its amount, carries `pointer`, a JSON Pointer (RFC 6901) into the
   request: `/movements/1/amount`, `/movements/0/to`. A problem about an account also
   names it in `accounts`, one about a party in `parties`.
8. **The form's toggle is Money in and Money out** (ADR-0060), each with help text
   (components.md, Toggle group):
   - Money in: "Arriving from a counterparty."
   - Money out: "Leaving one of your accounts, to a counterparty or to another of your
     accounts."

   A move between household accounts is recorded only as Money out, so each has one
   way to be entered.
9. **The form's fields:**

   | Label | Control | Money in | Money out |
   |---|---|---|---|
   | Account | Account combobox | Where it arrives | Where it leaves |
   | From | Counterparty combobox | Counterparties; "New counterparty…" | Not shown |
   | To | Combobox | Not shown | Counterparties, then tracked accounts, in two groups; "New counterparty…" |
   | When | Date field | A date or an interval | A date or an interval |
   | Amount | Amount | What arrives | What arrives at To |
   | Fee | Amount | Not shown | Optional; empty is no fee |
   | Charged by | Counterparty combobox | Not shown | Shown once a fee is entered. Institutions only; prefilled with Account's institution, if it has one; "New institution…" |
   | Note | Text | Unchanged | Unchanged |

   Money in sends one movement, from the counterparty to the account. Money out sends
   one from the account to To and, with a fee, a second from the account to Charged by.
   Fields both share keep their values when the choice changes (ADR-0060, decision 2).
10. **A fee is the form's, not the API's.** It is a movement like any other. That only
    institutions charge one is the form's narrowing of Charged by, to keep its list
    short; the backend takes any counterparty.
11. **The party kind toggle gets help text,** since a bank is also a legal entity:
    - Natural person: "A person, such as a friend or a landlord."
    - Legal entity: "A company or association that is not a bank, such as a shop or an
      employer."
    - Institution: "A bank or other provider that holds accounts or handles payments."
    - Public body: "A government office or authority, such as the tax office."
    - Aggregate: "Stands in for many small counterparties, such as grocery merchants."

## Alternatives considered

- **Keep `transfer` and add a fee to `money_out`:** additive, but one choice in the
  form becomes two tags, and every later shape a further tag or field.
- **One body with a single `from`, `to` and a `fee` field:** covers two parties and a
  fee, not a loan payment, a purchase in another unit or a payslip.
- **Merge the flows on one account:** the withdrawal's current account would show
  -202.00, but two purposes on one counterparty's account could not be told apart
  (S-010), and merging only the household side is a special case for nothing a view
  needs.
- **A type on movements, such as fee:** only fees entered through Fee would count, not
  a monthly account fee recorded as money out; a purpose answers the question for both.
- **The backend enforcing institutions for fees:** it would need a movement to say it
  is a fee, a role with one value. Paying a fee to a non-institution is not invalid
  data.
- **No toggle in the form, From and To each an account or a counterparty:** the
  account used last (ADR-0059, decision 2) would have to move between From and To
  from one statement line to the next, both lists would hold everything, and Fee
  would depend on what From holds. A form for a payslip or a loan payment, with
  several movements, is where free From and To belongs.
- **Fee on money in, where From is one of the household's accounts:** a field that
  depends on a combobox's choice, and a second way to enter one move.
- **"Financial institution" as the kind's label:** wraps in a toggle of five options,
  and drifts from the glossary's term.

## Consequences

- The API's request body breaks for money in and money out: S-005's and S-006's API
  tests are rewritten, and the change is marked breaking. Nothing outside the repo
  calls the API yet.
- The ledger builds the flows of a movement in one function, in place of one per kind.
- S-007's withdrawal with a fee is four flows: EUR -200.00 and EUR -2.00 on the current
  account, EUR +200.00 on the wallet and EUR +2.00 on Example Bank's implicit account.
  Its criteria are reworded.
- The combobox gets groups with a heading (components.md), for To.
- A loan payment, a purchase in another unit or a payslip needs no new request shape,
  only the form or importer that builds its movements.
- `crates/ledger/SPEC.md`, the OpenAPI description and the glossary follow these
  decisions.
