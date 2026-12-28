# 0011: An opening balance is a transaction with an opening party

- Status: accepted
- Date: 2026-11-15

## Context

An account starts with a balance that is taken as given (ADR-0007). Is that a set of flows, which
needs a counterparty (ADR-0006), or a kind of fact of its own that states a position?

## Decision

1. **An opening balance is a checkpoint and a transaction in one.** The member states the balance.
   The transaction books it between the account and the opening party, so that the position
   equals the checkpoint.
2. **The opening party** is a party of kind system, one per household. It exists for bookkeeping
   only.
3. **A position follows from flows alone.** There is no second way to derive one.
4. **Opening flows are neither in nor out.**
5. **One per account.** Changing it is a correction of the one fact. Its two parts are never
   corrected alone.
6. **Recording what happened before it** is a correction too: an earlier day and another amount.
   Until then, earlier flows are rejected.
7. **It comes first.** Nothing else can be recorded on an account without one.

## Alternatives considered

- **A fact that states a position:** no extra party, but two ways to derive a position, and money
  that appears from nowhere.
- **Flows on an account without an opening balance:** its position would be a sum over an unknown
  start, which reads missing data as zero.
- **A separate notion of a new account:** an opening balance of 0.00 says the same.
- **Two linked facts, checkpoint and transaction:** each could be corrected alone, and they would
  drift apart.

## Consequences

- One property test covers every position: what arrived minus what left.
- Every figure for in and out has to leave system parties out. The ledger decides that, not each
  view.
- Booking an unexplained difference against a suspense party (R2) can work the same way.
