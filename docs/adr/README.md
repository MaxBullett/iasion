# Architecture decision records

An ADR says why a decision that is expensive to reverse was made, and which options lost. What is
true now is in the specs: nobody needs an ADR to learn how something works. The rules are in
[AGENTS.md](../../AGENTS.md) (rule 5).

- Copy [0000-template.md](0000-template.md) for a new one. About a page.
- When a decision changes, its ADR changes with it. Git keeps the old text.
- Code cites decisions by number, so a decision keeps its number.
- One that no longer decides anything is deleted, and gets a line under Deleted. Numbers are not
  used again.

## Current

| ADR | Decision |
|---|---|
| [0002](0002-rust-backend.md) | Rust for the backend |
| [0003](0003-vue-frontend.md) | Vue 3 and TypeScript for the frontend |
| [0005](0005-plugins-as-compiled-crates.md) | Plugins as compiled-in crates, independent of the frontend |
| [0006](0006-stock-flow-kernel.md) | Stock-flow kernel with two-sided flows |
| [0007](0007-onboarding-present-first.md) | Onboarding starts with the present, and gaps are explicit |
| [0008](0008-responsive-web-no-native.md) | A responsive web app, no native app and no WASM frontend |
| [0009](0009-valid-time-intervals-for-aggregate-flows.md) | A flow may cover an interval, and is never spread over it |
| [0010](0010-corrections-as-versions.md) | A correction is a new version, and never breaks another fact |
| [0011](0011-opening-balance-as-transaction.md) | An opening balance is a transaction with an opening party |
| [0013](0013-a-flow-goes-from-one-account-to-another.md) | A flow goes from one account to another |
| [0014](0014-end-of-day-positions-and-occurred-at.md) | A position is the state at the end of a day |
| [0016](0016-purposes-on-flows.md) | A purpose is on a flow, and follows it through corrections |
| [0018](0018-member-attribution-of-in-and-out.md) | Members are attributed what their accounts pay and receive |
| [0019](0019-exact-shares-and-whole-minor-units.md) | Ownership shares are exact fractions, and splits are in whole cents |
| [0021](0021-figures-carry-flags.md) | A figure carries flags, and a total takes those of its parts |
| [0032](0032-r1-bounded-contexts.md) | Five contexts, one crate each, with dependencies in one direction |
| [0033](0033-persistence-postgresql-versioned-facts.md) | PostgreSQL only, with facts as versions in append-only tables |
| [0036](0036-api-contract.md) | The API's description is generated from the code, and the client from the description |
| [0037](0037-authentication.md) | Cloudflare Access decides who gets in, Iasion who they are |
| [0040](0040-deployment.md) | One image on a VM of its own, which fetches its updates and can go back |
| [0042](0042-license-agpl-3-or-later.md) | The license is AGPL-3.0-or-later |
| [0053](0053-css-approach.md) | Plain CSS with design tokens, no framework |

## Deleted

Where the content went. The text of each is in git: `git log --diff-filter=D -- docs/adr`.

| ADR | It was about | Now in |
|---|---|---|
| 0001 | Spec-driven, test-first development | [AGENTS.md](../../AGENTS.md) |
| 0004 | AGPL-3.0 license | [0042](0042-license-agpl-3-or-later.md) |
| 0012 | Transfers between members appear on a separate line in member views | [0018](0018-member-attribution-of-in-and-out.md), [Views](../../crates/views/SPEC.md) |
| 0015 | An opening balance is one fact, comes first, and corrections never invalidate independent facts | [0010](0010-corrections-as-versions.md), [0011](0011-opening-balance-as-transaction.md), [Ledger](../../crates/ledger/SPEC.md) |
| 0017 | Purpose assignments end without blocking, and a correction may change anything but identity | [0016](0016-purposes-on-flows.md), [Classification](../../crates/classification/SPEC.md) |
| 0020 | The reconciliation has one line per system party | [Views](../../crates/views/SPEC.md) |
| 0022 | In and out are kernel terms; income and spending are view terms, netted per purpose | [Views](../../crates/views/SPEC.md), [Ledger](../../crates/ledger/SPEC.md) |
| 0023 | In R1 a household account is owned by members only, and the household is not a party | [Ledger](../../crates/ledger/SPEC.md), [Household](../../crates/household/SPEC.md) |
| 0024 | First setup by a configured email, and login identities map to members | [0037](0037-authentication.md), [Access](../../crates/access/SPEC.md), [Household](../../crates/household/SPEC.md) |
| 0025 | Parties, accounts, ownership shares and purposes are corrected as versions | [0010](0010-corrections-as-versions.md), [Household](../../crates/household/SPEC.md), [Ledger](../../crates/ledger/SPEC.md), [Classification](../../crates/classification/SPEC.md) |
| 0026 | The last login identity cannot be removed, and recovery is an operator task | [0037](0037-authentication.md), [Access](../../crates/access/SPEC.md) |
| 0027 | An account's institution is a party of kind institution | [Ledger](../../crates/ledger/SPEC.md), [Household](../../crates/household/SPEC.md) |
| 0028 | Every fact version records the member who recorded it; sign-ins are not facts | [0010](0010-corrections-as-versions.md), [Ledger](../../crates/ledger/SPEC.md), [Access](../../crates/access/SPEC.md) |
| 0029 | Names are stored trimmed and compared ignoring case | [Household](../../crates/household/SPEC.md), [Classification](../../crates/classification/SPEC.md) |
| 0030 | Limits on recorded values: no future dates, no zero flows, one checkpoint per date | [Ledger](../../crates/ledger/SPEC.md), [Household](../../crates/household/SPEC.md) |
| 0031 | A correction names the version it replaces | [0010](0010-corrections-as-versions.md), [Ledger](../../crates/ledger/SPEC.md), [API](../../crates/api/SPEC.md) |
| 0034 | Workspace layout: one crate per context, persistence behind a feature | [0032](0032-r1-bounded-contexts.md), [Development](../development.md) |
| 0035 | axum is the web framework, used only in `api` and `server` | [0036](0036-api-contract.md), [Development](../development.md) |
| 0038 | Dev environment: Docker Compose and a devcontainer, cargo xtask as the entry point | [Development](../development.md) |
| 0039 | CI and secret scanning: GitHub Actions, Betterleaks, local private-terms checks | [Development](../development.md) |
| 0041 | Git hooks are shell scripts that need only git, grep and Betterleaks or Docker | [Development](../development.md) |
| 0043 | Frontend tooling: Vite, ESLint and Prettier, served by the backend | [Development](../development.md) |
| 0044 | `./dev up` runs the whole app in development and reloads it on change; `cargo xtask` stays the entry point for checks | [Development](../development.md) |
| 0045 | In development the API rebuilds on `./dev restart`, not on every change | [Development](../development.md) |
| 0046 | A pull request that changes only Markdown skips the build jobs in CI | [Development](../development.md) |
| 0047 | Each end-to-end test gets a database and a server of its own | [Development](../development.md) |
| 0048 | Members' names warn like other parties'; system parties have no name | [Household](../../crates/household/SPEC.md) |
| 0049 | IDs are UUIDv7; dates and time zones use chrono with a built-in time zone database | [0033](0033-persistence-postgresql-versioned-facts.md), [Conventions](../conventions.md) |
| 0050 | The Access policy stays an allowlist, kept by hand | [0037](0037-authentication.md), [Deployment](../deployment.md) |
| 0051 | A command locks its aggregate with a transaction-level advisory lock | [0033](0033-persistence-postgresql-versioned-facts.md), [Ledger](../../crates/ledger/SPEC.md) |
| 0052 | Dates, instants and time zones use jiff, with jiff-sqlx at the database | [Development](../development.md) |
| 0054 | Third-party license notices are generated at build time and served by the app | [Development](../development.md) |
| 0055 | Account names warn like party names; system parties own no registered account; no currency per account in R1 | [Ledger](../../crates/ledger/SPEC.md) |
| 0056 | Registered accounts are owned by members; implicit accounts take no opening balance | [Ledger](../../crates/ledger/SPEC.md) |
| 0057 | Dates are typed into a field that reads them, with a calendar for near dates | [Components](../design/components.md), Date field |
| 0058 | The date field picks months and years, uses the system picker on touch, and an account opens today at the latest | [Components](../design/components.md), Date field; [Ledger](../../crates/ledger/SPEC.md) |
| 0059 | Flows are recorded in a form that stays after a save and resets for the next entry | [Patterns](../design/patterns.md) |
| 0060 | Money in, money out and transfers are recorded in one form | [Patterns](../design/patterns.md) |
| 0061 | A flow is recorded with one request to the transactions, tagged with what is recorded | [API](../../crates/api/SPEC.md) |
| 0062 | Every control that can carry a message keeps one line for it | [Components](../design/components.md), Field |
| 0063 | The message line sits closer to its control than to the next one | [Components](../design/components.md), Field |
| 0064 | An interval is picked in two steps, start then end, the same on every device | [Components](../design/components.md), Date field |
| 0065 | A transaction is recorded with a date or an interval, and money out mirrors money in | [API](../../crates/api/SPEC.md) |
| 0066 | The date field's own calendar on every device, naming the step and opening on what the field holds | [Components](../design/components.md), Date field |
| 0067 | Hints, messages and follow-up actions appear where the person is looking | [Design system](../design/README.md) |
| 0068 | The calendar's top row names the step, says how to keep one day, and holds Today | [Components](../design/components.md), Date field |
| 0069 | An account's tracking starts from a day, with the balance at its start | [Ledger](../../crates/ledger/SPEC.md), [Patterns](../design/patterns.md) |
| 0070 | Local end-to-end runs use Chromium, and a passed test's database is dropped | [Development](../development.md) |
| 0071 | A transfer names two accounts and an optional fee, charged on the account it comes from | Replaced by 0072 before it was built |
| 0072 | A transaction is recorded as a list of flows, and a fee is one of them | [0013](0013-a-flow-goes-from-one-account-to-another.md), [Ledger](../../crates/ledger/SPEC.md), [API](../../crates/api/SPEC.md), [Patterns](../design/patterns.md) |
| 0073 | The flow form shows what is recorded first, and its fields once chosen | [Patterns](../design/patterns.md) |
| 0074 | A form shows what it saved as a recent entry, and its button the request | [Components](../design/components.md), Recent entries; [API](../../crates/api/SPEC.md) |
| 0075 | Correcting and voiding start from the fact's row, one dialog per intent | [0016](0016-purposes-on-flows.md), [Components](../design/components.md), [Patterns](../design/patterns.md), [Ledger](../../crates/ledger/SPEC.md), [API](../../crates/api/SPEC.md) |
