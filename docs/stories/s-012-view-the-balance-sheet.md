# S-012: View the balance sheet

- Task: A2.1 View balance sheet
- Release: R1
- Rules:
  - [Views: balance sheet](../../crates/views/SPEC.md#balance-sheet)
  - [Views: honest figures](../../crates/views/SPEC.md#honest-figures)

As a household member, I want to see what we own at a date, so that I know where we stand.

## Acceptance criteria

- Given accounts with opening balances and flows, when I view the balance sheet as of
  2026-10-31, then each account shows its derived position as of that date.
- Given a joint account with shares 50/50 and a position of EUR 1,000.00, when I view the
  balance sheet per member, then each member is attributed EUR 500.00.
- Given all accounts, then household net worth equals the sum of all positions of
  household accounts, and equals the sum of the per-member figures.
- Given a joint account with EUR 1,000.00, Alex's current account with EUR -200.00 and a mortgage
  with EUR -180,000.00, then the balance sheet shows EUR 1,000.00 as what we have, EUR -180,200.00
  as debts, and net worth of EUR -179,200.00.
- Given the day after, on which EUR 500.00 arrive on Alex's current account, then that account
  is among what we have, and debts are EUR -180,000.00.
- Given an account whose latest checkpoint on or before the as-of date has a difference,
  then the balance sheet shows that the account has an unexplained difference. Later
  checkpoints are not considered.
- Given an as-of date before an account's opening balance, then that account is shown as
  unknown, not as zero, and net worth is the total of the other accounts, flagged partial
  and naming that account as not tracked.
- Given an account without an opening balance, then it is shown as having no starting
  point, not as zero, and net worth is flagged partial, naming it (S-004).
- Given an as-of date on or after the first day and before the last day of an aggregate
  flow's interval, then the affected account and the totals it feeds into are marked
  approximate.
