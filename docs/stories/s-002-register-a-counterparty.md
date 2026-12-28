# S-002: Register a counterparty

- Task: A1.2 Register parties
- Release: R1
- Rules:
  - [Household: parties](../../crates/household/SPEC.md#parties)

As a household member, I want to register the parties money comes from and goes to, so
that every flow has a counterparty.

## Acceptance criteria

- Given a household, when I register "ACME GmbH" with kind legal entity, then it exists as
  a party outside the boundary.
- Given a household, when I register an aggregate party "Grocery merchants", then it can
  be used as a counterparty like any other party.
- Given a registered party, then it has exactly one implicit account, owned by it.
- Given a party name that already exists, when I register it again, then I am warned and
  can still proceed (two different parties may share a name).
- Given party "ACME GmbH", when I register " acme gmbh", then I get the same warning:
  names are stored trimmed and compared ignoring case.
- Given a household, when I register a party of any kind but system, then it is accepted.
  A system party cannot be registered.
- Given member Alex, when I register a party "alex", then I am warned as for any other
  party with that name.
- Given a name that is empty after trimming, then registering is rejected.
