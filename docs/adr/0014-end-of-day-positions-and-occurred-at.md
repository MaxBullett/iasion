# 0014: A position is the state at the end of a day

- Status: accepted
- Date: 2026-11-15

## Context

"The position on 30 September" can mean before or after what happened that day. Opening balances
used one meaning and checkpoints the other, so the two could contradict each other. Most sources
give a date without a time, but some state one, and for some uses the order within a day matters.

## Decision

1. **End of day.** A position at a date includes every flow dated on or before it.
2. **Opening balances and checkpoints are end-of-day balances.**
3. **Flows on an account come after its opening balance:** they are dated later than it.
4. **An aggregate flow** makes positions approximate from its first day to the day before its last.
   From its last day it counts in full.
5. **A period** opens with the position at the end of the day before it and closes with that of its
   last day.
6. **This is Iasion's own definition,** not a banking convention.
7. **No invented times.** Valid time stays a date or an interval of dates.
8. **Occurred-at:** a transaction may carry the instant a source gives. It orders transactions
   within one date and never changes the date.
9. **Occurred-at is not built.** There is no column for it, since nothing in R1 records one.
10. **Prices within a day** are series, not facts of the ledger.

## Alternatives considered

- **Opening balance at the start of the day, checkpoints at the end:** a statement's closing
  balance would have to be entered a day later. The form asks for a first day instead, and works
  out the date.
- **Timestamps as valid time:** most would be invented, and time zones would enter every position.
- **Occurred-at in place of the date:** two kinds of valid time, and the day could differ from the
  document's.

## Consequences

- A statement's closing balance is entered as it is, with its date.
- Transactions of one date have no order without an occurred-at. Positions do not need one, lots
  of securities will (OQ-036).
- An import has to choose between booking date and value date (OQ-037).
