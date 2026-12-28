# S-006: Record spending

- Task: A1.5 Record flows
- Release: R1
- Rules:
  - [Ledger: transactions](../../crates/ledger/SPEC.md#transactions)
  - [Ledger: position](../../crates/ledger/SPEC.md#position)

As a household member, I want to record money leaving, individually or as an aggregate, so
that capture stays cheap.

## Acceptance criteria

- Given an account and party "Corner Grocer", when I record spending of EUR 54.20 at
  Corner Grocer at 2026-10-14, then one transaction is stored with one flow of EUR 54.20
  from the account to Corner Grocer, and the derived position decreases by EUR 54.20 from
  that date.
- Given an account and aggregate party "Grocery merchants", when I record an aggregate
  flow of EUR 640.00 for 2026-10-01 to 2026-10-31, then it is stored as one transaction
  with that valid-time interval and one flow from the account to Grocery merchants.
- Given that aggregate flow, when I view the derived position as of 2026-10-15, then it
  excludes the EUR 640.00 and is marked approximate.
- Given that aggregate flow, when I view the derived position as of 2026-10-01, the first
  day of the interval, then it is marked approximate as well.
- Given that aggregate flow, when I view the derived position as of 2026-10-31 or later,
  then it includes the full EUR 640.00 and is not marked approximate.
- Given an account and aggregate party "Tips", when I record an aggregate flow of money in
  of EUR 120.00 for 2026-10-01 to 2026-10-31, then it is stored as one transaction with
  that interval and one flow from Tips to the account. Money in and money out take an
  interval alike.
- Given an interval whose end is before its start, when I record the flow, then it is
  rejected.
- Given Alex's cash wallet with a derived position of EUR 20.00, when I record spending of
  EUR 30.00 from it, then it is accepted and the derived position is EUR -10.00. Negative
  positions are allowed on every account.
- Given that aggregate flow and an individual flow of EUR 54.20 at Corner Grocer on the
  same account at 2026-10-14, then both count. R1 does not detect that the same spending
  may be recorded twice; a checkpoint shows it as a difference. In R2, imported detail for
  an account and interval replaces the aggregates on that account whose interval lies
  within it.
