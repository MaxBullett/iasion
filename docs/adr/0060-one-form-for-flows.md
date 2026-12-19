# 0060: Money in, money out and transfers are recorded in one form

- Status: accepted
- Date: 2026-12-16
- Refined by: ADR-0071, ADR-0073
- Superseded in part by: ADR-0072 (decisions 1 and 2)
- Related: ADR-0013, ADR-0022, ADR-0059

## Context

S-005 to S-007 record three things: money coming in from a counterparty, money going
out to one, and money moving between household accounts, with or without a fee. A
statement mixes all three, and ADR-0059 keeps the form after a save so that its lines
can be entered one after another.

Money in and money out ask the same things: an account, a counterparty, a date or an
interval, an amount and a note. Only the direction differs, and patterns.md (Entering
data) already makes the sign a default that fits what is recorded. A transfer asks for
a second account instead of a counterparty, and optionally a fee (S-007).

The glossary separates in and out, kernel terms for the direction of a flow on a
counterparty's account, from income and spending, view terms for purposes netted over a
period (ADR-0022). A refund from Corner Grocer is money in, but it lowers spending on
groceries; a form that called it "Income" would say something false.

The Toggle group (components.md) picks one of a few fixed values in a form, and
chooses nothing at first unless one value is right nearly every time.

## Decision

1. **One form records all three**, chosen with a Toggle group at its top, labelled
   "Recording", with the options "Money in", "Money out" and "Transfer". The labels use
   the glossary's in and out, not income and spending.
2. **The form asks only what the choice needs** (patterns.md, Entering data): a
   counterparty for money in and out, a second account and an optional fee for a
   transfer. Fields both share keep what was entered when the choice changes.
3. **Amounts are entered without a sign.** The choice gives the direction; a minus
   sign typed into the amount is rejected at the field.
4. **Nothing is chosen at first, nor after a save**, following the Toggle group: no
   option is right nearly every time, and a direction left over from the last entry
   books the next one with the wrong sign, an error twice its amount. Focus goes to the
   toggle after a save (ADR-0059, decision 4), so choosing costs one key.
5. **The choice is not stored.** A transaction is its flows (ADR-0013); whether it is
   in, out or a transfer is read from them. The backend builds the flows from what was
   entered, so the frontend decides no sign (conventions.md, Where logic lives).
6. **S-005 builds the form with money in only**, without the toggle, under a name that
   fits all three ("Record a flow"). The toggle comes with S-006, transfers with S-007.

## Alternatives considered

- **A form per kind:** a statement that mixes them means switching forms between lines,
  which undoes what ADR-0059 is for.
- **Options named "Income" and "Spending":** the stories' words, but view terms in the
  glossary, and wrong for a refund or a reimbursement.
- **Signed amounts without a toggle:** one field fewer, but a sign is easy to miss, a
  transfer is not a sign, and the backend would have to guess what a negative amount
  on which account means.
- **The choice used last as the default:** saves a key on long runs of one kind, but it
  is the default nobody looks at that the Toggle group rules out, and a wrong one
  doubles the error.

## Consequences

- The form's component and its API are named for flows, not for income, so S-006 and
  S-007 extend them instead of renaming them.
- How the API takes what was entered (one request with the choice, or one per kind) is
  specified with S-005.
- A transaction that is neither, such as a transfer with a fee, is entered as a
  transfer; its fee is money out on the bank's implicit account (S-007).
- Patterns.md's "the sign that fits the kind of flow" is now this toggle.
