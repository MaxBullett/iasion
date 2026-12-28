# 0016: A purpose is on a flow, and follows it through corrections

- Status: accepted
- Date: 2026-11-15

## Context

What carries a purpose, the transaction or a flow? And what happens to it when the transaction,
which is corrected as a whole (ADR-0010), changes?

## Decision

1. **A purpose is on a single flow.**
2. **Only a flow that is in or out can carry one** (ADR-0013).
3. **A split is two flows:** EUR 50.00 for groceries and EUR 30.00 for household goods, from the
   same account to the same shop.
4. **Aggregate flows follow the same rule.**
5. **A flow has an ID that lasts across versions.** A correction says for each flow which one it
   continues, or that it is new.
6. **An assignment follows its flow and never blocks a correction.** It ends when its flow is
   removed, when the transaction is voided, or when the flow can no longer carry a purpose. The app
   warns before that. The ended assignment stays stored.
7. **A correction may change anything but identity:** accounts, direction and counterparty
   included.
8. **A flow continues by its role, not by its values.** The main flow stays the main flow and the fee
   the fee, whatever changes about them.

## Alternatives considered

- **A purpose on the transaction:** one payment for two purposes would have to be two transactions.
- **Accepting a purpose on any flow:** a member would believe that something was classified which no
  view shows.
- **Assignments that block a correction:** every correction would start with removing purposes.
- **Moving a purpose to another flow on its own:** the app would guess.
- **Matching flows by account and amount:** guesses wrong exactly when the account is what is
  corrected.
- **Keeping accounts fixed:** a wrong account is a common mistake, and voiding and recording again
  loses the link between the two.

## Consequences

- "Unclassified" is a flow that can carry a purpose and has none.
- Flow IDs are part of what is stored and of the API.
- Whether a purpose returns when a correction is undone is OQ-054.
