# Story map

What people do with Iasion, from activities to tasks to stories, and what is built. Stories
beyond R1 follow. Where each task lives in the app is in
[design/structure.md](design/structure.md).

Left to right is the user's flow, not build order. Build order comes from release slices.

## Backbone

| ID | Activity | Description |
|---|---|---|
| A1 | Capture & maintain | Record parties, accounts, positions, flows and contracts, and keep them current as life changes. Manual first, import later. |
| A2 | Understand the present | Balance sheet, net worth, cash flows, where money comes from and goes, per member and per pool. |
| A3 | Explore the future | Projections and scenarios, shown as distributions. |
| A4 | Decide | Compare strategies and commit to a plan. |
| A5 | Monitor | Plan vs. actual, forecast error, drift, outcome attribution. |

## Tasks

Task IDs are `A<activity>.<n>`, numbered in order of addition. An ID is never reused or
renumbered, even if a task is renamed, moved or dropped; new tasks get the next free
number for their activity. The release column shows the first release that touches a
task; later releases may extend it.

### A1: Capture & maintain

Onboarding follows [ADR-0007](adr/0007-onboarding-present-first.md).

| ID | Task | Description | Release |
|---|---|---|---|
| A1.1 | Set up household | Members and boundary. | R1 |
| A1.2 | Register parties | Including aggregate parties. | R1 |
| A1.3 | Register accounts | Owners, ownership shares, optional institution. | R1 |
| A1.4 | Establish starting point | Opening balance per account, i.e. its opening positions. | R1 |
| A1.5 | Record flows | Income, spending, transfers between own accounts. | R1 |
| A1.6 | Record checkpoints | Observed balances, compared against derived positions. | R1 |
| A1.7 | Classify | Assign dimensions, confirm suggestions. | R1 (manual purpose only) |
| A1.8 | Correct the past | Corrections are new facts with the correct valid time. | R1 (correct or void a flow; correct household data) |
| A1.9 | Register contracts | Each contract creates a contractual generator. | later |
| A1.10 | Record valuations | | later |
| A1.11 | Attach documents | | later |
| A1.12 | Maintain contracts over time | Rate resets, prepayments, end dates. | later |
| A1.13 | Import from more sources | Further file formats and sources, LLM-assisted import, matching transfers between imported accounts. | R2 |
| A1.14 | Set up recurring flows | A scheduled generator from a fixed recurrence, e.g. rent by standing order. Its expected flows become realized ones by confirmation or matching (OQ-051). | later |
| A1.15 | Import a statement | Catch up on an account from its bank's export: review every line, decide the unclear ones, then record them with the closing balance as a checkpoint. | R1 |

### A2: Understand the present

| ID | Task | Description | Release |
|---|---|---|---|
| A2.1 | View balance sheet | Positions and net worth as of a date, per member and household. | R1 |
| A2.2 | View in and out | Inflows and outflows by purpose over a period, per member and household. | R1 |
| A2.3 | View account activity | An account's transactions over a period, with its positions and checkpoints. | R1 |
| A2.4 | See where we stand | Net worth today, what was recorded lately and what needs a look, on one page. | R1 |
| A2.5 | Understand spending | What spending is made of, what changed, and where money could be saved. | later |
| A2.6 | Assess the split | Whether what each member pays and earns is balanced, by the household's own idea of fair. | later |
| A2.7 | Prepare taxes | The figures of a tax year, with the flows and documents behind them, to export. | later |
| A2.8 | Explore flows between accounts | A graph of all accounts, joined by lines as thick as the net of what went between them over a period. | later |

### A3: Explore the future

| ID | Task | Description | Release |
|---|---|---|---|
| A3.1 | Look ahead | What is expected to come in and go out over the next weeks and months. | later |
| A3.2 | Explore a scenario | Project a change, such as an investment, with its risk, its return and what the money could have done instead. | later |

### A4: Decide

| ID | Task | Description | Release |
|---|---|---|---|
| A4.1 | Size the buffer | How much to keep at hand, e.g. in overnight savings, and how much can be tied up for longer. | later |
| A4.2 | Weigh a purchase | Whether it is reasonable, given current and expected flows. | later |
| A4.3 | Compare uses of surplus | E.g. investing against an extra mortgage payment. The [first guiding question](../goal-and-requirements.md#first-guiding-question-mvp-driver). | later |

### A5: Monitor

| ID | Task | Description | Release |
|---|---|---|---|
| A5.1 | Hear what stands out | Findings about spending and about risks in the household's finances, and control over the checks behind them. | later |
| A5.2 | Set budgets and targets | Suggested from the household's own history, then compared with what happened. | later |

## Release slices

| Release | Theme | Definition |
|---|---|---|
| R1 | Manual ledger | [releases/r1.md](releases/r1.md) |
| R2 | More imports and checkpoint differences (provisional) | More formats and sources, transfer matching, resolving checkpoint differences |

## Stories

Each story has a file in [`stories/`](stories/) with its acceptance criteria (Given/When/Then).
The IDs `S-###` are numbered like the tasks. What a story needs to know beyond its criteria is in
the specs it links to. This table is the only place that says what is built.

| Story | Task | Release | Status |
|---|---|---|---|
| [S-001](stories/s-001-set-up-the-household.md) Set up the household | A1.1 | R1 | built |
| [S-002](stories/s-002-register-a-counterparty.md) Register a counterparty | A1.2 | R1 | built |
| [S-003](stories/s-003-register-an-account.md) Register an account | A1.3 | R1 | built |
| [S-004](stories/s-004-record-an-opening-balance.md) Record an opening balance | A1.4 | R1 | built |
| [S-005](stories/s-005-record-income.md) Record income | A1.5 | R1 | built |
| [S-006](stories/s-006-record-spending.md) Record spending | A1.5 | R1 | built |
| [S-007](stories/s-007-record-a-transfer.md) Record a transfer between own accounts | A1.5 | R1 | built |
| [S-008](stories/s-008-correct-or-void-a-flow.md) Correct or void a flow | A1.8 | R1 | built |
| [S-009](stories/s-009-define-purposes.md) Define purposes | A1.7 | R1 | not built |
| [S-010](stories/s-010-assign-a-purpose.md) Assign a purpose to a flow | A1.7 | R1 | not built |
| [S-011](stories/s-011-record-a-checkpoint.md) Record a checkpoint | A1.6 | R1 | not built |
| [S-012](stories/s-012-view-the-balance-sheet.md) View the balance sheet | A2.1 | R1 | not built |
| [S-013](stories/s-013-view-in-and-out.md) View in and out | A2.2 | R1 | not built |
| [S-014](stories/s-014-sign-in.md) Sign in | - | R1 | in part: a request is served as the member its email maps to; mapping and removing emails is not built |
| [S-015](stories/s-015-correct-household-data.md) Correct household data | A1.8 | R1 | not built |
| [S-016](stories/s-016-view-an-accounts-transactions.md) View an account's transactions | A2.3 | R1 | not built |
| [S-017](stories/s-017-choose-the-currency.md) Choose the household's currency | A1.1 | R1 | built |

The app shell (OQ-049) comes next, before S-009. A1.15 and A2.4 are in R1 and get their stories
when the shell is settled.
