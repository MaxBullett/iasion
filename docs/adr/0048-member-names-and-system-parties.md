# 0048: Members' names warn like other parties'; system parties have no name

- Status: accepted
- Date: 2026-11-28
- Refines: ADR-0029
- Resolves: OQ-043

## Context

ADR-0029 warns when a party is registered under a name that already exists (decision
4, S-002). Members are parties too (S-001), but adding a member is not registering a
counterparty, and no spec said whether the warning applies to it. First setup also
creates the opening party (ADR-0011), which no member names, and no spec gave it a
name.

## Decision

1. **Adding a member under a name that is the same as a current party's warns,** with
   the comparison of ADR-0029: members and parties outside the boundary alike. The
   member adding can still proceed, as in S-002.
2. **System parties have no name.** They are identified by their role, in R1 the
   opening party. Where a view shows one, it labels it from that role. They take no
   part in the comparison of decision 1 or of S-002.
3. **Every other party has a name,** which is rejected if it is empty after trimming
   (ADR-0029).

## Alternatives considered

- **Warn only among members:** a member named like a counterparty would pass silently,
  and in a list of parties the two look the same.
- **No warning for members:** two members named "Sam" become a guess on every screen
  that names them.
- **A fixed stored name for system parties, e.g. "Opening balances":** a label of the
  user interface would become recorded data, in one language, and could collide with
  a name a member types.

## Consequences

- S-001 gains criteria for the warning and for an empty name.
- The household's name check and the warning of S-002 share one query: the current
  parties that are not system parties, by name.
- What a view calls the opening party is decided with the first view that shows it.
