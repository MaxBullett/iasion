# 0047: Each end-to-end test gets a database and a server of its own

- Status: accepted
- Date: 2026-11-28
- Refines: ADR-0043, ADR-0044
- Refined by: ADR-0070

## Context

The end-to-end tests run against `iasion serve` and a migrated database (ADR-0043,
decision 10). Locally, Playwright reuses a server that already listens on port 8080,
which under `./dev up` is the dev API on the dev database, and `./dev e2e` migrates
that same database. The dev database keeps the maintainer's dev data across
`./dev down` (ADR-0044, decision 4).

As long as the tests only read, that is harmless. S-001 writes, and first setup works
once per instance (ADR-0024): a test that runs it leaves a household behind, in the
dev data, and every later test that expects no household fails. Playwright runs four
projects in parallel (Chromium and Firefox, each at two widths), so even one fresh
database per run is shared by tests that need different states.

## Decision

1. **Each end-to-end test gets an instance of its own:** a database created for it and
   an `iasion serve` started for it on free ports, with the settings of
   `.env.example`. A test never uses the dev database or a server that is already
   running, and starts with no household. A test that needs one runs first setup
   itself.
2. **A run starts from a template.** `cargo xtask e2e` drops every database whose name
   starts with `iasion_e2e`, creates `iasion_e2e_template` with the owner role and the
   grants of `deploy/postgres/init-roles.sh`, migrates it as the owner role, builds the
   server and the frontend, and runs Playwright with the arguments it is given.
3. **A test's database is a copy of the template** (`CREATE DATABASE ... TEMPLATE`),
   named `iasion_e2e_` plus an ID of the test. A Playwright fixture creates it, starts
   the built binary against it with the application role, waits until that server says it
   listens, and stops it after the test. The databases stay until the next run drops them,
   so a failed test's data can be inspected.
4. **The fixture is the only way a test reaches the app.** Playwright's `webServer`
   setting is removed.
5. **The superuser connection is `DATABASE_URL`,** which development and CI already
   have for `#[sqlx::test]` (`.env.example`). The e2e databases live on the same
   PostgreSQL server as the dev database, under names of their own; the roles are the
   cluster's, created by the init script.
6. **`./dev e2e` and CI both run `cargo xtask e2e`** (ADR-0044, decision 7). CI's own
   migrate and Playwright steps are replaced by it.

## Alternatives considered

- **One fresh database per run:** the four projects run in parallel against it, and
  the first test that runs first setup breaks the tests that expect no household.
- **One database and server per project:** tests within a project still share state,
  so they would have to run in a fixed order, one at a time.
- **An endpoint or a flag that resets the database:** it would exist in the binary
  that runs in production, and the application role may not delete (ADR-0033,
  decision 7).
- **Migrating each test's database from scratch:** correct, but slower than copying a
  migrated template, for the same result.

## Consequences

- No test depends on another test or on the order they run in. The dev database is
  never touched by a test.
- Every test pays for starting a server, which is the built binary, not `cargo run`.
- `web/e2e/` gains the fixture; existing tests use it.
- The template is migrated by the same `iasion migrate` as an instance, so a
  migration that fails there fails the run.
