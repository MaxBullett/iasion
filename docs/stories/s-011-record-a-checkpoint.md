# S-011: Record a checkpoint

- Task: A1.6 Record checkpoints
- Release: R1
- Rules:
  - [Ledger: checkpoints](../../crates/ledger/SPEC.md#checkpoints)

As a household member, I want to enter a balance I can see on a statement or count in my
wallet, so that I know whether my records are complete.

## Acceptance criteria

- Given an account with a derived position of EUR 310.00 at 2026-10-31, when I record a
  checkpoint of EUR 260.00 at 2026-10-31, then the difference of EUR -50.00 is shown.
- Given a checkpoint with a difference, then no flow is booked automatically.
- Given a checkpoint with a difference, when I record the missing flows, then the
  difference shown updates accordingly.
- Given a checkpoint dated before the account's opening balance, when I record it, then it
  is rejected.
- Given an account without an opening balance, when I record a checkpoint, then it is
  rejected.
- Given a checkpoint dated on or after the first day and before the last day of an
  aggregate flow's interval on that account, then the difference is shown as approximate.
- Given an account with several checkpoints, when I view the account's checkpoints, then
  each is listed with its date, its amount and its current difference.
- Given a checkpoint with a difference followed by a later checkpoint without one, then
  the list still shows the earlier difference at its own date.
- Given a checkpoint of EUR 260.00 at 2026-10-31 against a derived position of EUR 310.00,
  when I correct its amount to EUR 310.00, then its difference is shown as EUR 0.00 and
  the earlier version is still stored.
- Given a checkpoint, when I correct its date to a date before the account's opening
  balance, to the date of the opening balance, or to the date of another checkpoint on the
  account, then it is rejected with a typed error.
- Given a checkpoint at 2026-10-31, when I record another checkpoint for the same account
  at 2026-10-31, then it is rejected; the first is corrected instead.
- Given a checkpoint at 2026-10-31 on an account with no flows, when I correct the
  account's first day to a day after 2026-10-31, or void its opening balance, then it is
  rejected with a typed error naming the checkpoint, and the UI does not offer "Later" as
  its starting point. S-008 built these checks for flows.
- Given an opening balance at 2026-09-30, when I record a checkpoint at 2026-09-30, then
  it is rejected: the opening balance is that date's checkpoint.
- Given today is 2026-10-31, when I record a checkpoint dated 2026-11-01, then it is
  rejected.
- Given a checkpoint, when I void it, then it is no longer listed and no view uses it, and
  its versions are still stored.
