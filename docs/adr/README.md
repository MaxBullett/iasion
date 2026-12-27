# Architecture decision records

Format: [MADR](https://adr.github.io/madr/), simplified. Copy
[0000-template.md](0000-template.md) for new records.

An ADR says why a decision that is expensive to reverse was made. What is true now is in the
specs. The rules are in `AGENTS.md` (rule 5): a decision that changes changes its ADR, and
an ADR that no longer decides anything is deleted, leaving its line here with where its
content went.

Being sorted: most of the records below are older than these rules. Until they are sorted, an
accepted one may hold rules that no spec has yet.

| ADR | Title | Status |
|---|---|---|
| [0001](0001-spec-driven-test-first.md) | Spec-driven, test-first development | Accepted |
| [0002](0002-rust-backend.md) | Rust for the backend | Accepted |
| [0003](0003-vue-frontend.md) | Vue 3 and TypeScript for the frontend | Accepted |
| [0004](0004-agpl-license.md) | AGPL-3.0 license | Accepted |
| [0005](0005-plugins-as-compiled-crates.md) | Plugins as compiled-in crates, independent of the frontend | Accepted |
| [0006](0006-stock-flow-kernel.md) | Stock-flow kernel with two-sided flows | Accepted |
| [0007](0007-onboarding-present-first.md) | Onboarding present first, with explicit coverage and gaps | Accepted |
| [0008](0008-responsive-web-no-native.md) | Responsive web app, installable as a PWA, no native or WASM frontend | Accepted |
| [0009](0009-valid-time-intervals-for-aggregate-flows.md) | Valid-time intervals for aggregate flows | Accepted |
| [0010](0010-corrections-as-versions.md) | Corrections as versions of a fact | Accepted |
| [0011](0011-opening-balance-as-transaction.md) | Opening balance as a transaction against an opening party | Accepted |
| [0012](0012-between-members-line.md) | Transfers between members appear on a separate line in member views | Accepted |
| [0013](0013-signed-flows-on-accounts.md) | A flow goes from one account to another | Proposed |
| [0014](0014-end-of-day-positions-and-occurred-at.md) | Positions are end-of-day, and a transaction may carry an occurred-at time | Accepted |
| [0015](0015-life-of-an-opening-balance.md) | An opening balance is one fact, comes first, and corrections never invalidate independent facts | Accepted, decision 2 superseded by ADR-0069 |
| [0016](0016-purposes-on-counterparty-flows.md) | A purpose attaches to a flow that is in or out, and flows keep their identity across versions | Accepted |
| [0017](0017-ending-assignments-and-limits-of-corrections.md) | Purpose assignments end without blocking, and a correction may change anything but identity | Accepted |
| [0018](0018-member-attribution-of-in-and-out.md) | In and out are attributed to whose money paid and whose account received | Accepted |
| [0019](0019-exact-shares-and-whole-minor-units.md) | Ownership shares are exact fractions, and attribution allocates whole minor units | Accepted |
| [0020](0020-reconciliation-line-per-system-party.md) | The reconciliation has one line per system party | Accepted |
| [0021](0021-figures-carry-flags.md) | Figures carry flags, and a total takes the union | Accepted |
| [0022](0022-in-out-and-income-spending.md) | In and out are kernel terms; income and spending are view terms, netted per purpose | Accepted |
| [0023](0023-household-accounts-owned-by-members.md) | In R1 a household account is owned by members only, and the household is not a party | Accepted |
| [0024](0024-first-setup-and-login-identities.md) | First setup by a configured email, and login identities map to members | Accepted |
| [0025](0025-corrections-to-household-data.md) | Parties, accounts, ownership shares and purposes are corrected as versions | Accepted |
| [0026](0026-last-login-identity-and-recovery.md) | The last login identity cannot be removed, and recovery is an operator task | Accepted |
| [0027](0027-institution-is-a-party-of-kind-institution.md) | An account's institution is a party of kind institution | Accepted |
| [0028](0028-fact-versions-record-the-member.md) | Every fact version records the member who recorded it; sign-ins are not facts | Accepted |
| [0029](0029-comparing-names.md) | Names are stored trimmed and compared ignoring case | Accepted |
| [0030](0030-limits-on-recorded-values.md) | Limits on recorded values: no future dates, no zero flows, one checkpoint per date | Accepted |
| [0031](0031-corrections-name-the-version-they-replace.md) | A correction names the version it replaces | Accepted |
| [0032](0032-r1-bounded-contexts.md) | R1 bounded contexts: Household, Access, Ledger, Classification and Views | Accepted |
| [0033](0033-persistence-postgresql-versioned-facts.md) | Persistence: PostgreSQL only, a schema per context, versioned facts in append-only tables | Accepted, decision 8 (how rows are locked) replaced by ADR-0051 |
| [0034](0034-workspace-layout.md) | Workspace layout: one crate per context, persistence behind a feature | Accepted, decision 12 (specs point to ADRs) replaced by `AGENTS.md`, rule 5 |
| [0035](0035-axum-web-framework.md) | axum is the web framework, used only in `api` and `server` | Accepted |
| [0036](0036-api-contract.md) | API contract: OpenAPI generated from the code, a typed client, both committed | Accepted |
| [0037](0037-authentication.md) | Authentication: verify the Cloudflare Access JWT, map its email to a member | Accepted |
| [0038](0038-dev-environment.md) | Dev environment: Docker Compose and a devcontainer, cargo xtask as the entry point | Accepted, decision 12 (`seed`) not built |
| [0039](0039-ci-and-secret-scanning.md) | CI and secret scanning: GitHub Actions, Betterleaks, local private-terms checks | Accepted, decisions 6 and 11 replaced by ADR-0047 and ADR-0041 |
| [0040](0040-deployment.md) | Deployment: one image, Podman on a dedicated VM, pulled updates with rollback | Accepted |
| [0041](0041-git-hooks-in-shell.md) | Git hooks are shell scripts that need only git, grep and Betterleaks or Docker | Accepted |
| [0042](0042-license-agpl-3-or-later.md) | The license is AGPL-3.0-or-later | Accepted |
| [0043](0043-frontend-tooling.md) | Frontend tooling: Vite, ESLint and Prettier, served by the backend | Accepted |
| [0044](0044-dev-script.md) | `./dev up` runs the whole app in development and reloads it on change | Accepted, decision 5 (the API reloads on change) replaced by ADR-0045 |
| [0045](0045-api-restarts-on-demand.md) | In development the API rebuilds on `./dev restart`, not on every change | Accepted |
| [0046](0046-markdown-only-pull-requests-skip-the-builds.md) | A pull request that changes only Markdown skips the build jobs in CI | Accepted |
| [0047](0047-e2e-tests-get-an-instance-of-their-own.md) | Each end-to-end test gets a database and a server of its own | Accepted |
| [0048](0048-member-names-and-system-parties.md) | Members' names warn like other parties'; system parties have no name | Accepted |
| [0049](0049-ids-and-time-zones.md) | IDs are UUIDv7; dates and time zones use chrono with a built-in time zone database | Accepted, decisions 2 to 4 (chrono) replaced by ADR-0052 |
| [0050](0050-access-policy-stays-an-allowlist-kept-by-hand.md) | The Access policy stays an allowlist, kept by hand | Accepted |
| [0051](0051-aggregates-are-locked-with-advisory-locks.md) | A command locks its aggregate with a transaction-level advisory lock | Accepted |
| [0052](0052-dates-and-time-zones-use-jiff.md) | Dates, instants and time zones use jiff, with jiff-sqlx at the database | Accepted |
| [0053](0053-css-approach.md) | Styling is plain CSS with design tokens as custom properties | Accepted |
| [0054](0054-third-party-license-notices.md) | Third-party license notices are generated at build time and served by the app | Accepted |
| [0055](0055-registering-accounts.md) | Account names warn like party names; system parties own no registered account; no currency per account in R1 | Accepted |
| [0056](0056-registered-accounts-are-owned-by-members.md) | Registered accounts are owned by members; implicit accounts take no opening balance | Accepted |
| [0057](0057-date-field.md) | Dates are typed into a field that reads them, with a calendar for near dates | Accepted, parts of decisions 7 and 9 replaced by ADR-0058 |
| [0058](0058-date-field-after-review.md) | The date field picks months and years, uses the system picker on touch, and an account opens today at the latest | Accepted, decision 4 superseded by ADR-0066 |
| [0059](0059-flow-form-resets-after-save.md) | Flows are recorded in a form that stays after a save and resets for the next entry | Accepted, decision 3 superseded by ADR-0074 |
| [0060](0060-one-form-for-flows.md) | Money in, money out and transfers are recorded in one form | Accepted, decisions 1 and 2 replaced by ADR-0072 |
| [0061](0061-recording-a-transaction-api.md) | A flow is recorded with one request to the transactions, tagged with what is recorded | Accepted, decisions 1 to 5 replaced by ADR-0013 |
| [0062](0062-message-line-under-every-control.md) | Every control that can carry a message keeps one line for it | Accepted, decisions 1, 3 and 4 changed by ADR-0063 and ADR-0075 |
| [0063](0063-message-line-closer-to-its-control.md) | The message line sits closer to its control than to the next one | Accepted |
| [0064](0064-interval-in-two-steps.md) | An interval is picked in two steps, start then end, the same on every device | Accepted |
| [0065](0065-interval-in-the-api.md) | A transaction is recorded with a date or an interval, and money out mirrors money in | Accepted, decision 1 superseded by ADR-0072 |
| [0066](0066-one-calendar-on-every-device.md) | The date field's own calendar on every device, naming the step and opening on what the field holds | Accepted |
| [0067](0067-say-it-where-the-eye-is.md) | Hints, messages and follow-up actions appear where the person is looking | Accepted |
| [0068](0068-calendar-says-it-in-its-top-row.md) | The calendar's top row names the step, says how to keep one day, and holds Today | Accepted |
| [0069](0069-start-tracking-from-a-day.md) | An account's tracking starts from a day, with the balance at its start | Accepted |
| [0070](0070-faster-local-e2e-runs.md) | Local end-to-end runs use Chromium, and a passed test's database is dropped | Accepted |
| [0071](0071-recording-a-transfer.md) | A transfer names two accounts and an optional fee, charged on the account it comes from | Superseded by ADR-0072 |
| [0072](0072-recording-movements.md) | A transaction is recorded as movements, each from an account or a counterparty to another, making two flows | Accepted, decisions 1 to 7 replaced by ADR-0013: a movement is a flow now |
| [0073](0073-recording-choice-first.md) | The flow form shows what is recorded first, and its fields once chosen | Accepted, the Status line in decisions 1 and 3 superseded by ADR-0074 |
| [0074](0074-recent-entries.md) | A form shows what it saved as a recent entry, and its button the request | Accepted, decision 7 superseded by ADR-0075 |
| [0075](0075-correcting-and-voiding.md) | Correcting and voiding start from the fact's row, one dialog per intent | Accepted, decisions 12 and 13 replaced by ADR-0013: a corrected flow names the one it continues |
