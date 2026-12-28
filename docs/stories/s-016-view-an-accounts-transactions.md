# S-016: View an account's transactions

- Task: A2.3 View account activity
- Release: R1
- Rules:
  - [Views: an account's transactions](../../crates/views/SPEC.md#an-accounts-transactions)

As a household member, I want to see what has been recorded on an account over a period,
so that I can find a transaction to correct or classify, and explain a checkpoint
difference.

## Acceptance criteria

- Given the joint current account with an opening balance at 2026-09-30, when I view its
  transactions for October 2026, then every current transaction with a flow on the account
  in the period is listed by valid date, with its counterparty, its amount on the account,
  the purposes of its flows and its note, and each date shows the derived position at the
  end of that day.
- Given a checkpoint on the account in the period, then it is listed at its date with its
  amount and its current difference.
- Given the aggregate flow of EUR 640.00 for 2026-10-01 to 2026-10-31 (S-006), then it is
  listed at 2026-10-31 showing its interval, and the end-of-day positions from 2026-10-01
  up to, but not including, 2026-10-31 are marked approximate.
- Given a period that contains the opening balance, then the opening balance is listed at
  its date, and the dates before it are shown as not tracked.
- Given a corrected transaction, then it is listed in its current version; a voided
  transaction is not listed.
- Given a listed transaction, when I open it, then I can correct or void it (S-008) and
  assign purposes to its flows (S-010).
- Given several transactions on one date, then those with an occurred-at are ordered by
  it. Positions are shown only at the end of each day, so the order within a date changes
  no figure.
