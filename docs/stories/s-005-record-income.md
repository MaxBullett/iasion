# S-005: Record income

- Task: A1.5 Record flows
- Release: R1
- Rules:
  - [Ledger: transactions](../../crates/ledger/SPEC.md#transactions)

As a household member, I want to record money coming in, so that I can see where money
comes from.

## Acceptance criteria

- Given an account with an opening balance at 2026-09-30 and employer party "ACME GmbH",
  when I record income of EUR 3,800.00 from ACME GmbH into the account at 2026-10-28, then
  one transaction is stored with one flow of EUR 3,800.00 from ACME GmbH to the account,
  and the derived position at 2026-10-28 has increased by EUR 3,800.00.
- Given any recorded transactions, then what one account gains another loses: the
  positions of all accounts, implicit ones included, sum to zero per unit.
- Given a flow between two counterparties, when I record it, then it is rejected with a
  typed error: every flow has a household account on at least one side.
- Given a salary of EUR 4,000.00 from ACME GmbH of which EUR 1,000.00 is withheld for "Tax
  office", when I record EUR 4,000.00 from ACME GmbH to the account and EUR 1,000.00 from
  the account to Tax office in one transaction, then the position increases by EUR
  3,000.00, the first flow counts as in and the second as out.
- Given any recorded transaction, then it carries a valid time (the date entered) and a
  recorded time (when it was saved).
- Given a transaction I record, when I add a note such as "October salary, includes
  bonus", then the note is stored with the transaction. A note is optional.
- Given an account with an opening balance at 2026-09-30, when I record a flow on it dated
  2026-09-30 or earlier, then it is rejected with a typed error. (The opening balance is
  the end-of-day balance. R1 has no backfill feature; moving the opening balance to an
  earlier date is a correction, see S-008.)
- Given an account without an opening balance, when I record a flow on it, then it is
  rejected with a typed error.
- Given today is 2026-10-28 in the household's time zone, when I record a flow dated
  2026-10-29, then it is rejected with a typed error: no fact is dated after today. An
  aggregate flow whose interval ends after today is rejected the same way.
- Given an account, when I record a flow of EUR 0.00, then it is rejected with a typed
  error.
