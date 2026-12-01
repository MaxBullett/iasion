# 0055: Account names warn like party names; system parties own no registered account; no currency per account in R1

- Status: accepted
- Date: 2026-11-30
- Refines: ADR-0013, ADR-0029
- Refined by: ADR-0056
- Resolves: OQ-046

## Context

S-003 registers an account with a name, owners with ownership shares and an optional
institution (`docs/event-storming/r1.md`, section 3). ADR-0029 says how names are
stored and compared, but decides what a name that exists already means only for
purposes and parties. ADR-0013 lets every party own accounts, which includes system
parties. S-003 says an account in R1 holds only EUR, but not whether an account
records a currency at all.

## Decision

1. **Every registered account has a name,** stored trimmed, and rejected if it is
   empty after trimming (ADR-0029).
2. **Registering an account under a name that is the same as a current registered
   account's warns,** with the comparison of ADR-0029. The member can still proceed,
   as for parties (S-002). Implicit accounts have no name of their own; a view names
   one after its party, and they take no part in the comparison.
3. **A system party owns no account but its implicit account.** Registering an account
   with a system party among its owners is rejected with a typed error.
4. **In R1 an account records no currency.** A flow carries its unit (ADR-0013), and in
   R1 every flow is in EUR (`docs/releases/r1.md`), so every account holds only EUR.
   Whether an account names its currency is open for the multi-currency release
   (OQ-047).

## Alternatives considered

- **Reject a name that exists, as for purposes:** two current accounts at two banks
  may both be called "Current account".
- **No check on account names:** the account a flow is entered on (S-005 to S-007)
  would be chosen from names that look the same, without a hint.
- **Let system parties own registered accounts:** an account of the opening party has
  no meaning beyond its implicit account, and flows on it would drop out of in and out
  unnoticed (ADR-0011).
- **One currency per account now:** a plausible model (OQ-047), but it would be decided
  before the release that has to live with it. Every R1 account is in EUR, so adding
  a currency to accounts later needs no data changed by hand.

## Consequences

- S-003 gains criteria for an empty name, a name that exists and a system party among
  the owners.
- Lists and pickers of accounts show the institution next to the name, so that two
  accounts with the same name can be told apart.
- `ledger.account_versions` gains the name; the institution is stored with it.
- S-003's "holds only EUR" follows from the rule on flows. Until OQ-047 is decided,
  the API reports EUR as the unit of every account, a constant of R1 that is not
  stored.
