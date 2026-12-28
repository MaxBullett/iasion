# 0032: Five contexts, one crate each, with dependencies in one direction

- Status: accepted
- Date: 2026-11-17

## Context

The rules of R1 decide what belongs together: an account enforces its shares and its opening
balance, whether a flow is in or out depends on both its sides, purposes follow flows through
corrections, and voiding a party depends on what refers to it. The map itself is in
[architecture.md](../../architecture.md).

## Decision

1. **R1 has five contexts:** Household, Access, Ledger, Classification and Views.
2. **Ownership shares belong to Ledger,** with the account.
3. **Dependencies point one way,** without cycles: Household to Access and Ledger, Ledger to
   Classification, all but Access to Views.
4. **An upstream context asks through a port.** To know whether something downstream refers to its
   data, it defines the question, and the downstream context answers it.
5. **Contexts refer to each other's things by ID only.**
6. **Work across contexts runs in the application layer,** as one unit of work.
7. **Views composes answers of the other contexts** and never reads their storage.
8. **One crate per context,** with its database code in a module `pg` behind a feature. CI checks the
   dependencies between crates against the map, and that the domain code compiles without the
   database code.
9. **The backend's shared code is `shared-kernel`.** "Kernel" alone means the primitives.
10. **One repository** for backend, frontend and docs.

## Alternatives considered

- **Shares in Household:** splits the rules of one account over two contexts.
- **Parties in Ledger:** members are parties, and Access needs them without the ledger.
- **Purposes in Ledger:** classification will grow, and the ledger would change each time.
- **Views in Ledger:** in and out by purpose needs Classification, which builds on Ledger.
- **Access in Household:** reaching the app and being a member are two questions (ADR-0037).
- **Events between contexts:** nothing in R1 needs them (OQ-003).
- **Two crates per context, domain and database:** the same guarantee as the feature, for twice the
  crates.
- **Repositories per part:** specs, backend and frontend change together, and the generated client
  must match in one commit.

## Consequences

- One transaction has to span Household, Ledger and Access (ADR-0033).
- A context that arrives later gets its place in the map here.
