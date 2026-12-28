# S-003: Register an account

- Task: A1.3 Register accounts
- Release: R1
- Rules:
  - [Ledger: accounts](../../crates/ledger/SPEC.md#accounts)

As a household member, I want to register an account with its owners, so that positions
and flows are attributed correctly.

## Acceptance criteria

- Given members Alex and Sam, when I register a joint current account at a bank with
  ownership shares 50% and 50%, then the account exists with both owners.
- Given ownership shares that do not sum to 100%, when I register the account, then it is
  rejected with a typed error naming the actual sum.
- Given members Alex and Sam, when I register an account with ownership shares 1/3 and
  2/3, then it is accepted: shares are exact fractions that sum to exactly 1.
- Given member Alex, when I register a cash wallet with no institution and Alex as sole
  owner, then the account exists.
- Given an account with one owner, then I am not asked for shares: the sole owner owns the
  whole account. Given two or more, I am asked, split equally unless I enter them.
- Given member Alex and party "ACME GmbH", when I register an account with ACME GmbH among
  its owners, alone or together with Alex, then it is rejected with a typed error: a
  registered account is owned by members only.
- Given party "ACME GmbH" of kind legal entity, when I register an account with ACME GmbH
  as its institution, then it is rejected with a typed error: an account's institution is
  a party of kind institution.
- Given any account in R1, when I look at its units, then it holds only EUR.
- Given an account "Current account", when I register another account " current account",
  then I am warned and can still proceed: names are stored trimmed and compared ignoring
  case.
- Given a name that is empty after trimming, then registering the account is rejected.
- Given the household's opening party, when I register an account with it among the
  owners, then it is rejected with the same typed error as any owner that is not a member:
  a system party owns no account but its implicit account.
- Given members Alex and Sam, when I register an account owned by both, split equally,
  then each owns exactly 1/2. (Split equally always gives exact fractions, e.g. 1/3 each
  for three owners.)
- Given no institution "Example Bank", when I register it from the account's institution
  picker, then it exists as a party of kind institution and is the account's institution.
- Given members Alex and Sam, when I register a mortgage held at Example Bank, owned by
  both, then it is a household account like any other. (Its debt is a negative position,
  S-004.)
- Given the account's owner picker, then it offers members only, never counterparties.
- Given no member "Sam", when I add Sam from the account's owner picker, then Sam is a
  member as in S-001 and an owner of the account.
- Given an account half entered, when I start registering a party from a picker and
  cancel, then the account keeps what I entered.
