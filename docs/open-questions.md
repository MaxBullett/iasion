# Open questions

Unresolved decisions and unknowns. Agents add entries here instead of assuming. Format: ID,
question, context, status. IDs are never reused.

Once a question is answered, the answer goes into the spec and the entry shrinks to a line
under [Answered](#answered).

## OQ-001: Conditional flows

Do insurance contracts (flows conditional on events) fit the Generator primitive, or do
they need an extension (e.g. event-triggered generators)?

Status: open

## OQ-002: Derivatives

Do option-like instruments (value depends on a series and a payoff function) fit
Position + Generator + Series, or do they need a dedicated valuation abstraction?

Status: open

## OQ-003: Event sourcing for contract lifecycles

R1 uses no event sourcing: facts are versioned, with recorded time (ADR-0010, ADR-0033).
Do contract lifecycles (rate resets, prepayments, end dates) need more than that?

Status: open, decide with the first story on contracts

## OQ-004: Plugin mechanism

Plugins are compiled-in crates for now (ADR-0005). Is a runtime boundary (e.g. WASM components)
needed later, and what would trigger that decision?

Status: open

## OQ-005: Calibration tooling

Estimating models for the scenario engine (e.g. VAR, GARCH) has weak Rust library
support. Proposed: separate calibration (offline, any tool) from simulation (core),
with calibration producing versioned parameter files. Needs an ADR.

Status: proposed

## OQ-007: Contributor licensing

Decide on a CLA or DCO before accepting the first external contribution, to preserve
relicensing options under AGPL-3.0.

Once outside contributions land, deployments of modified versions need the source offer
of AGPL-3.0, section 13; likely a source link with a configurable URL next to the
revision.

Status: open

## OQ-010: Booking differences at checkpoints

ADR-0007 books unexplained differences at checkpoints against the suspense party.
Open details:

- Is the suspense flow booked automatically, or proposed and confirmed by the user?
- Which valid time does it get: the checkpoint date, or spread over the interval since
  the previous checkpoint?
- When the difference is explained later (the missing flows are recorded), how is the
  suspense flow reversed, given facts are append-only?
- For accounts holding non-currency units (e.g. securities), is a checkpoint on
  quantities, on value, or both? How does it relate to a valuation?
- Must a checkpoint reference a document, or can the user enter one directly (e.g. a
  balance read off a banking app)?
- What does a difference inside an interval marked complete mean: an error to
  resolve, or a signal that downgrades the interval to partial?

Status: open

## OQ-011: Scope and kind of the suspense party

One suspense party per household, per account, or per member? Is it inside or outside
the boundary? Which party kind is it (aggregate, or a new kind)? Are flows against it
excluded from income and expense views, or shown as a separate line? Are they excluded
when fitting statistical generators?

Input: [ADR-0011](adr/0011-opening-balance-as-transaction.md) introduces the opening
party (one per household, outside the boundary, kind `system`, excluded from in and
out). The suspense party is likely to follow the same pattern.

Input: the [Views spec](../crates/views/SPEC.md) gives each
system party a line of its own in the reconciliation. The suspense party's is
"Unexplained differences".

Status: open

## OQ-012: How coverage is established

Is coverage declared by the user, derived from attached documents (e.g. statement
periods), or both? Does a coverage assignment carry provenance like a dimension? What
distinguishes partial from unknown? Is coverage tracked per account or per unit within
an account?

Status: open

## OQ-013: Classification coverage

ADR-0007 fits statistical generators only on periods with "sufficient classification
coverage" (glossary: classification coverage). This is a different thing from account
coverage (glossary: coverage). Open:

- How it is measured: share of flows by count or by amount? Per dimension?
- Do unconfirmed suggestions count, or only confirmed assignments?
- What threshold counts as sufficient, and where does it live (e.g. in the
  assumption set)?
- Does fitting also require complete coverage of the period? A fully classified
  period with partial coverage would pass a classification test but still be biased.

Status: open

## OQ-014: Representing parameter uncertainty

Statistical generators carry parameter uncertainty into projections, and all
randomness comes from the scenario engine. How are parameter draws represented (e.g.
one draw per scenario path), and are fitted parameter distributions part of the
versioned assumption set?

Status: open

## OQ-015: Non-random missingness

ADR-0007 forbids assuming missingness is random when fitting statistical generators.
Which approach is used instead (e.g. modeling the missingness mechanism, excluding
affected periods, sensitivity bounds, widening uncertainty)? Needs a spec, ideally
with a cited statistical reference.

Status: open

## OQ-016: State of contracts registered mid-life

Contract state is derived from terms plus lifecycle events (`docs/conventions.md`).
Present-first onboarding (ADR-0007) registers open contracts mid-life, usually without
their past lifecycle events (e.g. earlier prepayments or rate resets on a loan). How is
a contract's state at registration captured: an opening state at a date (analogous to
an opening balance), mandatory backfill of past events, or something else? A gap here
would otherwise show up as a checkpoint difference (e.g. against the outstanding
principal on a loan statement) and end up with the suspense party. Related: OQ-003.

Status: open

## OQ-036: Order of same-day transactions without an occurred-at

For the investment release.

ADR-0014 lets a transaction carry an optional occurred-at, which orders transactions
within one valid date. When the source gives none, the order of several buys and sells
of one security on the same date is not defined, and lot matching depends on it. Open:

- What decides the order then (e.g. order of recording, order in the source document,
  a sequence stated by the user), or is a method used that does not depend on it?
- How do transactions with and without an occurred-at on the same date order relative
  to each other?
- A lot matching method prescribed by tax law is a domain rule and needs a primary
  source (`AGENTS.md`, rule 2).

Status: open, parked until the investment release

## OQ-037: Booking date and value date in imports

For R1, since a statement can be imported there (A1.15).

Bank statements distinguish a booking date and a value date, and statement balances
follow the booking date. This is stated by the domain expert; once it becomes a rule in
a spec it needs a primary source (`AGENTS.md`, rule 2). Open:

- Which of the two dates becomes the valid time of an imported transaction? With the
  value date, positions derived at a date would not match statement balances at that
  date, and checkpoints would show differences around it.
- Is the other date kept, and where?
- Does the answer differ per importer or source?

Related: ADR-0014, OQ-010, OQ-057.

Status: open, decide with the story for A1.15

## OQ-038: Exchanges of units in in and out

For the investment release.

Household in and out are the flows from and to counterparties (ADR-0013), attributed
per unit (ADR-0018). An exchange with an outside party, e.g. buying a security from a
broker, then shows as out in one unit (the money paid) and in in another (the security
received), although the household is no richer or poorer. Open:

- Should in and out show exchanges that way, exclude them, or show them separately?
- If they are to be compared or netted, that needs a valuation of the non-currency
  unit, which R1 does not have.

Status: open, parked until the investment release

## OQ-039: Accounts owned by a member together with a party outside the boundary

For the consolidation release.

R1 rejects mixed ownership. When it is allowed, how do net worth, in and
out, transfers and member attribution treat the share held outside the boundary?

It also rejects accounts registered for parties outside the boundary: such a
party has only its implicit account. Accounts of a party outside the boundary that are
worth tracking, e.g. those of a company a member owns, come with consolidation too. Do
they take an opening balance, and how do views show them?

Status: open, parked until the consolidation release

## OQ-041: Ownership shares that change over time

For a later release.

Ownership shares are corrected retroactively: a correction says how it always
was. A real change of ownership from a date on needs shares with an effective date.
Attribution (ADR-0018, ADR-0019) would then use the shares valid on each flow's date,
and a change of shares itself moves attributed positions between members. How is that
shown?

Status: open, parked

## OQ-042: Archiving: closing an account, a member leaving, retiring a purpose

For a later release.

A party, an account or a purpose is voided only while no current fact refers to
it. Something that is in use cannot be voided, and R1 has no other way to end it.
Confirmed in review: closing an account, a member leaving the household and retiring
a purpose are not R1. Open for the release that adds them:

- Does an archived thing have an end date (valid time), and what do views show for
  dates before and after it?
- What happens to the position of a closed account, to the ownership shares of a
  member who left (OQ-041), and to the assignments of a retired purpose?
- Can an archived thing still be corrected, and can it be restored?

Status: open, parked

## OQ-044: The In and out chart and S-013

Raised when the design system was written into `docs/design/` (ADR-0053). Mockups settled most
of it ([charts.md](design/charts.md#in-and-out-the-sankey)): unclassified on both sides, a node
for what is between members, and "Stayed in your accounts" or "From your accounts" instead of "Left
over". Open:

- **Which account is a debt?** "Into the mortgage" shows money that went into one apart from
  money that stayed. An account does not say that it is a debt: a mortgage is an account
  like any other with a negative position (S-003). Proposal: registering an account asks whether
  the household has it or owes it, which also gives the opening balance its sign. That needs
  a field in the ledger and a glossary term.
- **Borrowing:** a loan paid out to a current account is a transfer, neither in nor out. Is
  it a node on the left, "From the loan"?
- **Netted to zero:** purposes that net to exactly zero have a group of their own in the list. Are
  they left out of the chart, and is that said near it?

Status: open, to be settled with S-013. The debt question comes earlier if the Overview or Accounts
show debts apart (OQ-049).

## OQ-047: Accounts with a currency

Raised in review of OQ-046. For the multi-currency release.

In R1 every flow is in the household's currency (S-017) and an account records none. One model
for later: each household account names one currency, and an institution that holds
several has one account per currency, as banks show them. Statements, checkpoints and
opening balances are then single-currency, and a flow in the wrong currency is
rejected. An exchange is a transaction of two flows, one in each currency, to and from the
party that exchanged (ADR-0013); the rate paid follows from the amounts.
Open:

- Implicit accounts receive several currencies (a merchant abroad, the party that
  exchanges). Are they exempt from the rule, or does a party get one implicit account
  per currency?
- Securities and other units (r1.md, out of scope): one unit per account, or does the
  rule cover only currencies?
- Net worth is converted to the reporting currency at the rates of the as-of date. Where
  do rates come from (a published series such as the ECB's reference rates, or entered
  by a member), and what figure state does a converted figure have (OQ-033)?
- Holding a foreign currency changes net worth without a flow. How do views and member
  attribution show the revaluation, so that the change in net worth still reconciles
  with in and out?
- A card payment abroad (USD 50.00, EUR -46.30 on the statement): is it recorded as an
  exchange and a purchase, or as a purchase in EUR?

Status: open, parked until the multi-currency release

## OQ-048: What holds a form

Today forms sit on the page, and correcting, voiding and creating from a picker open a
dialog. Trying S-008, dialogs felt dated, and on a phone the back gesture leaves the page
instead of closing them.

Proposed, to be tried in mockups: each form has an address of its own, a full page on phone
and a panel beside the list on desktop, so back closes it everywhere, and creating from a
picker is one page further. Only a short question, such as the confirmation of a void,
stays a dialog. An action beyond the two at the end of a form goes into a menu at its top.

Status: open, decide with the app shell (OQ-049)

## OQ-049: The app shell

The walking skeleton and S-001 to S-008 put everything on one page. A shell with places and
navigation replaces it. Its places are decided ([structure.md](design/structure.md)). Open, to be
tried in mockups for phone and desktop:

- How does the Overview look?
- Where do forms go (OQ-048)?
- What is the Overview's main figure once there are accounts that are not money, such as a
  mortgage: net worth, or the money the household can use?
- Does recording several flows in a row keep the form open and the date? Today the form folds up
  after each save and the date goes back to today.

To settle on the way, since the docs or the app contradict themselves:

- Where the currency goes: once per column or figure (docs/design/README.md) or on every
  row (Recent entries); before the amount ("EUR 2,450.00" in text) or after it
  ("200.00 EUR" in fields and rows).
- "Flow" or "transaction": the page says "Record a flow", then "Correct transaction".

Status: open, next, before S-009

## OQ-050: How charts over time show aggregate flows

Raised while starting S-006.

An aggregate flow is never spread across its interval (ADR-0009, decision 2). A figure
over a period counts it in full if the period contains its interval, leaves it out and
is flagged partial if the period overlaps it only in part, and ignores it otherwise
(ADR-0009, decision 4; ADR-0021). A chart over time, such as income per week, is one
period per bar: a month of tips recorded as one aggregate lands in no weekly bar at
all, and every week it overlaps is flagged partial. Honest, but it hides the money.

R1 has no chart over time (its chart is the in and out Sankey over one period,
docs/design/charts.md), so this waits for the first one. Options:

- **The aggregate as a mark of its own,** spanning the bars it covers, outside their
  stacks ("Tips, Oct · EUR 120"): shows it without inventing a split. Preferred so far.
- **Bars no shorter than the aggregates in view:** simple, but one monthly aggregate
  forces the whole chart to months.
- **Spread over its days:** ruled out by ADR-0009, decision 2.

Status: open, decide with the first chart over time

## OQ-051: How an expected flow from a scheduled generator becomes a realized one

Raised while starting S-006.

A recurring flow, such as rent by standing order or a monthly fee, is a scheduled
generator: it produces expected flows (docs/primitives.md, Generator). The ledger
records only what happened, so an expected flow never books itself: a standing order
that bounced, or a fee that changed, would otherwise stand as a fact nobody saw
(ADR-0007). A realized flow "may be linked to the generator that predicted it", but
nothing says how that link is made.

Generators are out of scope for R1 (docs/releases/r1.md, Later), and once import
exists (R2) a standing order arrives as a statement line like any other. Options:

- **Confirmed by hand:** the expected flow is offered for recording with one action
  ("Rent, EUR 1,150.00, due 1 Nov: record it"), and the recorded flow is linked.
- **Matched on import:** an imported flow that fits an expected one is linked to it.
- **Both:** confirming by hand for accounts without import, matching for those with
  it. Preferred so far.

Status: open, decide with the first story on scheduled generators (A1.14)

## OQ-052: Voiding an account that has flows, or moving them to another

Raised while starting S-008.

An account registered by mistake, or twice, can be voided only once no current fact
refers to it, and its opening balance only once it has no flow or checkpoint. With flows on it, a member has to correct or void each one first. A task that
does it in one go would run in steps, the second only if the flows are moved:

1. Void the flows, or move them to another account?
2. Move them to which account?
3. An overview of what will happen, to confirm.

It would be the first use of a dialog's trail (docs/design/components.md, Dialog), and
would start from the account's trash can. Open:

- Is it one command, all or nothing? ADR-0010 rejects a cascade because it rewrites
  facts silently; this one would name them and ask.
- What happens to flows the other account cannot take, being before its opening balance,
  or a transfer between the two accounts?
- What happens to the checkpoints of the voided account?

Status: open, decide with S-015 or S-016

## OQ-053: Versions of the API for other clients

Raised while building ADR-0013, which changed requests and answers without keeping the old
shape. That works while the only client is our own frontend, which ships with the API
(ADR-0036). A client we do not ship would break.

Proposal: versions named by date, as Stripe does it. A client is pinned to a version and
keeps it until it moves on by itself. The code knows only the newest shape. Every breaking
change comes with a converter that turns a request of the version before into the new one, and
an answer back. An older client's request passes through all converters since its version, and
the answer passes back through them. Open:

- Where is a client's version kept, and can a single request ask for another one, to try it?
- What happens when the old shape can say something the new one cannot? A converter cannot
  help there: ADR-0013 no longer takes a flow between two outsiders.
- How long is a version served? Each converter needs its tests for that long.
- Which changes count as breaking and need a version?

Status: open, decide before the first client that we do not ship ourselves

## OQ-054: Does a purpose come back when its flow can carry one again?

Raised while writing the classification spec.

A correction that makes a flow a transfer ends its purpose. If that was a mistake
and the next correction makes the flow in or out again, it is still the same flow. Is its
purpose current again, or is the flow Unclassified?

Proposal: it is current again. Undoing a mistake should not cost the purpose, and it follows if
"current" is worked out from the flow instead of being stored.

Status: open, decide with S-010

## OQ-055: Does a period that cuts through an aggregate flow add up?

Raised while writing the views spec.

S-013 asks for two things that cannot both hold. Every period leads from opening to closing
through in, out and between members. And an aggregate flow whose interval only partly
overlaps the period is left out of in and out (ADR-0009, ADR-0021). But positions include it
from its last day.

Example: groceries of EUR 640.00 for 1 to 31 Oct, viewed from 15 Oct to 15 Nov. The opening
figure is from before the flow, the closing figure includes it, and in and out leave it out.
The view is off by EUR 640.00. If the interval ends after the period, no figure has the flow
and the view adds up.

Proposal: a line of its own between opening and closing for what is left out, naming each such
flow. The view adds up, and shows the money without claiming when it was spent. The line needs
a name in the glossary.

Status: open, decide with S-013

## OQ-056: Does a budget sit on a purpose or on a pool?

Raised when the app's structure was written down.

A budget is a constraint on a pool's flows (docs/primitives.md, Composition examples). In the app
it is wanted per purpose: "Eating out is EUR 80 over your budget of EUR 250". Open:

- Can a constraint sit on a purpose directly, or does a purpose with a budget become a pool?
- Is a budget the household's, a member's, or either?

Status: open, decide with the first story on budgets (A5.2)

## OQ-057: How does importing a statement work?

Raised when importing moved into R1 (A1.15). What the page looks like is in
docs/design/structure.md (Importing a statement). Open:

- **Source:** a CSV export in R1, from any bank: its columns are assigned once per account. Later an Open Banking provider can deliver the same lines to the same review. That
  hands the household's transactions to a third party, and the consent has to be renewed
  regularly. Calling banks directly probably needs a registration as an account
  information service, which is not checked against the law yet.
- **Reading the file:** which encodings, separators, and ways to write a day or an amount are
  recognized? What about a day that can be read two ways (03/04), money in and out in two
  columns, or a file whose columns have changed since?
- **Which day:** the household picks the column. Is the booking date suggested, because balances
  follow it (OQ-037)?
- **A payment in another currency:** a file may have its original amount and rate. Are they kept
  (OQ-047)?
- **Without a closing balance:** can an import be recorded without one, and then leaves no
  checkpoint?
- **When a line matches a flow:** proposal: same account, amount, day and counterparty is a match
  and starts on Skip. The same amount within a few days, or the same day with a slightly
  different amount, is asked. A flow matches one line at most, so two equal payments on
  one day need two flows. How many days, and how much is slightly?
- **Many matches:** lines that match a flow stay in the list, so that a wrong match is noticed. With
  80 lines that may be too long. To be looked at with a file of real length.
- **A decision for someone else:** Alex may not know what Sam's flow was. Can a line be left open
  for Sam while the rest is recorded? Until then it is kept as it is.
- **The same file twice:** a CSV may have no reference per line. How is a line recognized again,
  so that it stays skipped after its flow was corrected or voided?
- **An account without a starting point:** does the statement's opening balance become it? And
  what happens to lines before an account's first day?
- **Undoing an import:** it voids and corrects many flows at once. What if one of them
  was corrected since?
- **Where it belongs:** architecture.md has Ingestion as a later context. Does R1 need it?
- **The file:** is it kept? It holds personal data, and documents are not in R1.

Status: open, decide with the story for A1.15

## Answered

| ID | Question | Answered in |
|---|---|---|
| OQ-006 | Which database | ADR-0033 |
| OQ-008 | Task IDs in the story map | docs/story-map.md, Tasks |
| OQ-009 | Recording an opening balance, and backfilling before it | ADR-0011 |
| OQ-017 | Valid time of aggregate flows | ADR-0009 |
| OQ-018 | Transfers between members in a member view | ADR-0018 |
| OQ-019 | Flows before the opening balance | S-005, ADR-0014 |
| OQ-020 | Correcting and voiding a flow | ADR-0010 |
| OQ-021 | The first household, and mapping sign-ins to members | ADR-0037, Household spec |
| OQ-022 | Account owners, household accounts and the boundary | Ledger spec, Accounts |
| OQ-023 | Correcting parties, accounts, ownership shares and purposes | ADR-0010, Household and Ledger specs |
| OQ-024 | Ownership shares, and rounding of attributed amounts | ADR-0019 |
| OQ-025 | Shape of a flow | ADR-0013 |
| OQ-026 | Day boundary of positions, opening balances and checkpoints | ADR-0014 |
| OQ-027 | Life of an opening balance, and accounts without one | ADR-0011, Ledger spec |
| OQ-028 | Limits on recorded values | Ledger spec |
| OQ-029 | Flow identity across versions, and purpose assignments | ADR-0016 |
| OQ-030 | Concurrent corrections | ADR-0010 |
| OQ-031 | "As known on" in R1: a query of the backend with a UTC instant, no UI | S-008 |
| OQ-032 | Finding recorded transactions | S-016, S-013 |
| OQ-033 | Figure states, refunds, income and spending | ADR-0021, Views spec |
| OQ-034 | Where a purpose assignment attaches | ADR-0016 |
| OQ-035 | Member attribution with flows in both directions | ADR-0018 |
| OQ-040 | No login identity left | ADR-0037, Access spec |
| OQ-043 | Names of members and of the opening party | Household spec, Names |
| OQ-045 | License notices of third-party code | docs/development.md, Dependencies |
| OQ-046 | Registering an account | Ledger spec, Accounts |
