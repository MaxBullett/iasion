# S-004: Record an opening balance

- Task: A1.4 Establish starting point
- Release: R1
- Rules:
  - [Ledger: opening balances](../../crates/ledger/SPEC.md#opening-balances)

As a household member, I want to state an account's balance at a date, so that I can start
recording without its full history.

## Acceptance criteria

- Given an account without an opening balance, when I record an opening balance of EUR
  2,450.00 for the end of 2026-09-30, then the derived position at 2026-09-30 is EUR
  2,450.00.
- Given an account with an opening balance, when I record a second one, then it is
  rejected. (Changing it is a correction, see S-008.)
- Given counterparty "ACME GmbH", when I record an opening balance on its implicit
  account, then it is rejected: implicit accounts never take one.
- Given a new account opened on 2026-10-15, when I start tracking it from that day with a
  balance of EUR 0.00 at its start, then an opening balance of EUR 0.00 is recorded for
  the end of 2026-10-14.
- Given an account holding EUR 2,450.00 at the start of 2026-10-01, when I start tracking
  it from that day, then an opening balance of EUR 2,450.00 is recorded for the end of
  2026-09-30.
- Given today is 2026-12-15, when I start tracking an account from 2026-12-16, whatever
  its balance, then it is rejected: tracking starts today at the latest.
- Given an account without an opening balance, when I view the accounts, then it is shown
  as having no starting point, not as zero, with a way to record one.
- Given I am registering an account, then I am asked when to start tracking it: from a day
  or later, with no answer chosen for me.
- Given I register an account and start tracking it from a day, then the account and its
  opening balance are recorded together; when the opening balance is rejected, the account
  is not registered either.
- Given I register an account and choose to start tracking it later, then it is registered
  without an opening balance.
- Given an opening balance of EUR 2,450.00, then it is stored as a checkpoint and a
  transaction with one flow of EUR 2,450.00 from the opening party to the account, and the
  derived position follows from flows alone. A negative balance is a flow from the account
  to the opening party.
- Given an opening balance, then its flow counts as neither in nor out: one side is a
  system party's account. How in and out shows it is S-013's.
- Given a household is created, then exactly one opening party exists for it, with one
  implicit account.
