# S-007: Record a transfer between own accounts

- Task: A1.5 Record flows
- Release: R1
- Rules:
  - [Ledger: transactions](../../crates/ledger/SPEC.md#transactions)
  - [Ledger: per member](../../crates/ledger/SPEC.md#per-member)

As a household member, I want to record money moving between household accounts, so that
it is not counted as income or spending.

## Acceptance criteria

- Given Alex's current account and Alex's cash wallet, when I record a cash withdrawal of
  EUR 200.00 at 2026-10-10, then it is one transaction with one flow of EUR 200.00 from
  the current account to the wallet.
- Given the same withdrawal with a EUR 2.00 fee, when I record it, then it is one
  transaction with two flows: EUR 200.00 from the current account to the wallet, and EUR
  2.00 from the current account to Example Bank.
- Given that withdrawal with a fee, when I view household in and out, then only the EUR
  2.00 to Example Bank appears, as out; the flow between household accounts does not.
- Given a transfer of EUR 1,000.00 from Alex's account to the joint 50/50 account, when I
  view per member, then Alex shows EUR -500.00 and Sam EUR +500.00 under "between
  members", and neither shows it as in or out.
- Given a transfer into a household account without an opening balance, when I record it,
  then it is rejected with a typed error.
- Given Alex's cash withdrawals in October 2026, when I record them as one aggregate
  transfer of EUR 400.00 from Alex's current account to Alex's cash wallet for 2026-10-01
  to 2026-10-31, then it is accepted, and the derived positions of both accounts are
  approximate as of any date from 2026-10-01 up to, but not including, 2026-10-31.
- Given that aggregate transfer, when I add a fee of EUR 6.00 charged by Example Bank,
  then it is one transaction with that interval and two flows: EUR 400.00 from Alex's
  current account to the wallet, and EUR 6.00 from the current account to Example Bank.
- Given Alex's current account, when I record a transfer from it to itself, then it is
  rejected with a typed error.
