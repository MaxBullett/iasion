# 0070: Local end-to-end runs use Chromium, and a passed test's database is dropped

- Status: accepted
- Date: 2026-12-17
- Refines: ADR-0043, ADR-0047

## Context

A full end-to-end run takes 165 to 200 seconds on a 16-core development machine, and
a change to a form typically needs several. Measured on 2026-12-17, with 572 tests
over 8 workers:

- Firefox takes 600 of the 992 seconds of test time: its median test takes 2.2 s,
  Chromium's 1.3 s. Opening a page alone takes 0.2 s in Firefox and 0.04 s in
  Chromium.
- The machine is saturated at 8 workers (about 85% of the CPU busy). With 12 workers
  a run takes 175 s and with 16 workers 205 s, and both fail tests that pass with 8.
- Each test's instance costs about 0.2 s (ADR-0047). That is the price of isolation,
  and stays.
- Every test's database is kept until the next run (ADR-0047, decision 3), so each run
  first drops the previous run's 572, about 70 ms each: up to 40 s before the first
  test starts.

The run covers Chromium and Firefox, each at two widths (ADR-0043, decision 10), and
CI runs it on every pull request (ADR-0039).

## Decision

1. **`cargo xtask e2e` runs the Chromium projects by default:** desktop width and
   360 px. With `--all` it runs every project; `--project` still chooses projects, and
   other arguments go to Playwright as before (ADR-0047, decision 2).
2. **CI runs `cargo xtask e2e --all`,** so every pull request is still tested in
   Chromium and Firefox at both widths (ADR-0043, decision 10).
3. **A test's database is dropped when the test passes,** after its server stops, by
   the worker that ran it. A test that fails keeps its database for inspection, as
   before (ADR-0047, decision 3).
4. **A run still starts by dropping every `iasion_e2e` database** (ADR-0047,
   decision 2), which is then only what failed or crashed runs left.

## Alternatives considered

- **More workers:** slower and flaky on a saturated machine, as measured.
- **Firefox locally, Chromium in CI:** Firefox is the slower engine, and Chromium is
  the engine behind most browsers.
- **The phone width only for tests about layout:** halves the run again, but which
  tests a width can break is not always known in advance: text that fits on one line
  at desktop width wraps at 360 px, as the calendar's end step did (ADR-0068).
- **Dropping databases at the start of a run in parallel:** faster than one by one,
  but still before the first test, and the databases of passed tests are never looked
  at.
- **A release build of the server:** the time goes to the browsers, not to the
  server's answers.

## Consequences

- A local run takes about 60 s of tests instead of about 156 s, and starts without
  dropping hundreds of databases.
- A fault only Firefox shows is found in CI, or locally with `--all` or
  `--project firefox`. A change that touches layout or input handling is worth one
  `--all` run before it is pushed.
- `./dev e2e` forwards to `cargo xtask e2e` (ADR-0044, decision 7), so it changes with
  it; `README.md` says which projects it runs.
