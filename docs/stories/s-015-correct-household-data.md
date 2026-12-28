# S-015: Correct household data

- Task: A1.8 Correct the past
- Release: R1
- Rules:
  - [Household: correcting and voiding](../../crates/household/SPEC.md#correcting-and-voiding)
  - [Ledger: correcting and voiding](../../crates/ledger/SPEC.md#correcting-and-voiding)
  - [Classification: purposes](../../crates/classification/SPEC.md#purposes)

As a household member, I want to fix a party, an account, ownership shares or a purpose I
entered wrongly, so that mistakes there do not stay in the figures either.

## Acceptance criteria

- Given party "Corner Grocer", when I correct its name, then views use the new name and
  the earlier version is still stored with its recorded time.
- Given the joint current account with shares 1/2 and 1/2, when I correct them to 3/5 and
  2/5, then every member view uses 3/5 and 2/5 for all dates, including dates before the
  correction was recorded.
- Given that correction, when I view figures as known on a time before it was recorded,
  then they use 1/2 and 1/2.
- Given corrected shares that do not sum to 1, then the correction is rejected with a
  typed error naming the actual sum.
- Given a party of kind legal entity, when I correct its kind to system, then it is
  rejected. The kind of a system party cannot be corrected either.
- Given member Sam, when I try to make Sam a party outside the boundary, or party "ACME
  GmbH" a member, then it is rejected.
- Given member Sam, when I correct their name, then views use the new name and the earlier
  version is still stored with its recorded time.
- Given member Sam owns an account, or a login identity maps to them, when I void Sam,
  then it is rejected with a typed error naming what refers to them. Given neither, then
  Sam is voided.
- Given a purpose with a current assignment, when I void it, then it is rejected with a
  typed error naming the facts that refer to it.
- Given a purpose that no current fact refers to, when I void it, then it can no longer be
  assigned, and its versions are still stored.
- Given an account with an opening balance and no flow or checkpoint besides it, when I
  void the account, then it is voided together with its opening balance. Given an account
  with other flows or checkpoints, then it is rejected (OQ-052).
- Given a party with a flow on its implicit account, when I void the party, then it is
  rejected. Given a party that no current fact refers to, then it is voided together with
  its implicit account.
- Given a correction of a party, an account or a purpose that names a version which is no
  longer current, then it is rejected with a typed error naming the current version.
