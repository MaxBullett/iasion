# S-009: Define purposes

- Task: A1.7 Classify
- Release: R1
- Rules:
  - [Classification: purposes](../../crates/classification/SPEC.md#purposes)

As a household member, I want to define our own purposes (e.g. groceries, rent,
transport), so that spending is grouped the way we think about it.

## Acceptance criteria

- Given a household, when I create the purpose "Groceries", then it can be assigned to
  flows.
- Given a purpose with assigned flows, when I rename it, then the assignments keep
  pointing to it.
- Given the purpose "Groceries", when I create "groceries " (other case, a trailing
  space), then it is rejected: names are stored trimmed and compared ignoring case.
- Given the purposes "Groceries" and "Rent", when I rename "Rent" to "groceries", then it
  is rejected: that would be a merge, which is not R1.
- Given the purpose "groceries", when I rename it to "Groceries", then it is renamed.
