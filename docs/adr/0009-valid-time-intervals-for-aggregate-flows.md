# 0009: A flow may cover an interval, and is never spread over it

- Status: accepted
- Date: 2026-11-15

## Context

Recording every purchase by hand is more than most people keep up. An aggregate flow keeps it
cheap: groceries, October, EUR 640.00. Booked on one date, such as the end of the month, it
makes the account look 640.00 too rich all month, and a checkpoint on the 15th shows a
difference that does not exist. An import (R2) that brings the detail also has to know which
period the aggregate stood for.

## Decision

1. **Valid time is a date or a closed interval of dates,** shared by all flows of a
   transaction.
2. **No proration.** An aggregate flow is never spread over its interval.
3. **Inside the interval, positions are approximate.** The flow counts in full from its last
   day (ADR-0014).
4. **In a period view** it counts in full if the period contains its interval. If the two only
   overlap, it is left out, and the figure is partial and names it.
5. **A checkpoint inside an interval** has an approximate difference.

## Alternatives considered

- **One date, with the period as a remark:** the kernel would not know the period, so positions
  inside it are silently wrong.
- **Spreading it evenly:** smooth charts and no flags, but precision the data does not have.

## Consequences

- Everything computed over time has to handle intervals and flags (ADR-0021).
- Detail imported for an account and an interval can replace the aggregates inside it.
- Statistical generators have to treat an aggregate as one observation of an interval.
