# 0051: A command locks its aggregate with a transaction-level advisory lock

- Status: accepted
- Date: 2026-11-28
- Refines: ADR-0033

## Context

ADR-0033 locks the row of an aggregate root with `SELECT ... FOR UPDATE` before a
command checks the version it names and the invariants (decision 8), and gives the
application role only SELECT and INSERT on identity and version tables (decision 7).
PostgreSQL requires UPDATE privilege on a table for `FOR UPDATE`, `FOR NO KEY UPDATE`,
`FOR SHARE` and `FOR KEY SHARE`. Tried on the dev database as the application role,
each was refused with "permission denied". The two decisions cannot both hold. S-001
is the first command that needs the lock: adding a member checks the names of the
current parties under the household's lock.

## Decision

1. **A command locks its aggregate with `pg_advisory_xact_lock`,** inside its
   transaction, before it reads what it checks. The lock is released when the
   transaction ends. Decision 8 of ADR-0033 stands otherwise: lock first, then check
   the version and the invariants, then insert.
2. **The key names the aggregate:** the two-integer form, the first naming the kind of
   aggregate, fixed per kind in the context that owns it, the second the aggregate's
   identity. For an aggregate of which an instance has one, such as the household,
   the second is 0. For one with a UUID, it is a hash of the UUID.
3. **A collision only serialises.** Two aggregates whose keys collide wait for each
   other; neither sees the other's data, and no invariant depends on the key.
4. **The application role keeps SELECT and INSERT only** on identity and version
   tables (ADR-0033, decision 7). The unique constraint on (identity, version number)
   still backs the lock up (decision 9).
5. **Creating the one household needs no lock.** A unique constraint allows one row in
   its identity table; a second first setup fails on it and is rejected as "a
   household exists".

## Alternatives considered

- **A lock column with UPDATE on that column only:** `FOR UPDATE` would work as
  written, but the application role could then update an identity table, which
  decision 7 rules out.
- **A lock table per schema, one row per aggregate, with UPDATE for the application
  role:** keeps identity tables insert-only, but every new aggregate needs a lock row
  written with it, and the lock table is mutable state next to append-only facts.
- **`SERIALIZABLE` transactions with retries:** no explicit lock, but every command
  needs a retry loop, and a conflict surfaces as a serialisation failure, not as the
  typed error the command should give.

## Consequences

- Each context crate defines the lock key of each aggregate it owns, in its `pg`
  module.
- A forgotten lock is not caught by the database, as with `FOR UPDATE`; the unique
  constraint of decision 9 catches two versions with the same number, and the
  acceptance tests run concurrent commands where an invariant depends on the lock.
- Advisory locks are visible in `pg_locks`, so a stuck command can be found.
