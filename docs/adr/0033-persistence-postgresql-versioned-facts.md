# 0033: PostgreSQL only, with facts as versions in append-only tables

- Status: accepted
- Date: 2026-11-18

## Context

Facts have versions and are never changed (ADR-0010). Rules that span facts, such as one opening
balance per account, must hold when two people write at once. Some commands span contexts
(ADR-0032). Amounts and shares are exact (ADR-0019). And the data is small: a few thousand facts a
year.

## Decision

Code cites these by number, so the numbers stay.

1. **PostgreSQL 18 is the only store.**
2. **One schema per context.**
3. **Only its context's crate reads and writes a schema.** Foreign keys stay within it. CI checks it.
4. **A command is one database transaction,** across contexts too.
5. **Versions, not events.** A table of identities and an append-only table of versions per kind of
   fact. The latest version counts.
6. **Facts and household data have versions.** Preferences, caches and stored figures do not.
7. **The database enforces append-only.** The app's role may only read and add. A second role owns
   the schemas and migrates.
8. **A command locks what it checks before it reads it,** with an advisory lock that ends with the
   transaction. Its key is the kind of thing and a hash of its ID. Two that collide only wait for
   each other.
9. **Identity and version number are unique,** in case a lock is forgotten.
10. **Recorded time is the transaction's start,** as `timestamptz` in UTC. Valid time is `date`.
11. **Amounts are `NUMERIC`,** and `rust_decimal::Decimal` in Rust.
12. **A share is two integers,** reduced, with a positive denominator.
13. **sqlx with plain SQL, no ORM.** Queries are checked against the schema when compiling.
14. **What those checks need is committed** in `.sqlx/`, so builds need no database.
15. **One sequence of migrations,** in plain SQL. Each touches one schema.
16. **Forward only.** Undoing means restoring the backup taken before.
17. **An applied migration is never edited.**
18. **A migration never changes what a stored version says.** A column added later is NULL on older
    versions, which means "not recorded".
19. **Migrating is a step of its own,** not part of starting the app, whose role could not do it.
20. **Every database test gets a fresh database.**
21. **IDs are UUIDs of version 7, made in `app`,** with a type per entity.

## Alternatives considered

- **More stores, or a database per context:** no transaction spans them.
- **A database role per context:** a transaction has one role.
- **Event sourcing:** nothing needs replay, and versions keep the history (OQ-003).
- **`SERIALIZABLE`:** every command needs retries, and the failure does not say what conflicted.
- **`SELECT … FOR UPDATE`:** needs the right to update, which decision 7 withholds. A table of locks
  would be mutable state next to append-only facts.
- **Amounts as whole cents:** ties every column to two decimals.
- **An ORM:** versions are only added, and the figures are aggregations. It would add a layer.
- **IDs from the database:** a command across contexts needs them before it writes. Version 4 is
  random, which scatters index inserts.

## Consequences

- A forgotten lock shows only in tests that run commands at the same time.
- A version can become visible just after one with a later recorded time. For a household that does
  not matter.
