# Kernel primitives

Sections marked *(ADR-0007)* follow from
[ADR-0007](adr/0007-onboarding-present-first.md); their open details are listed in
`docs/open-questions.md`. Flows follow
[ADR-0013](adr/0013-signed-flows-on-accounts.md); the day boundary and occurred-at
follow [ADR-0014](adr/0014-end-of-day-positions-and-occurred-at.md); the life of
an opening balance follows [ADR-0015](adr/0015-life-of-an-opening-balance.md); flow
identity follows [ADR-0016](adr/0016-purposes-on-counterparty-flows.md). Ending
assignments, member attribution and rounding follow ADR-0017 to ADR-0019.

The kernel uses the accounting of stock-flow consistent models: everything is a stock held by
a party, or a flow between stocks, and nothing appears or disappears without a counterparty.
It keeps the household's side of it. What a counterparty holds or owes to others is not
recorded, and neither is a bank's own side of a loan or a deposit. A change in value without a
flow, such as a price that rises, is not modelled yet (OQ-047 for currencies).

These primitives are the **kernel, not the domain language**. Bounded contexts speak in
domain terms (loan, salary, support payment) that are typed compositions of these
primitives. Users and most code should never see `Generator<Flow<Unit>>`.

## Overview

| Primitive | One-liner |
|---|---|
| Party | Who. Anything that can hold value or claims. |
| Account | A container at an institution, owned by one or more parties. |
| Unit | What is being counted. |
| Position | A quantity of a unit held in an account at a point in time. |
| Flow / Transaction | An amount that goes from one account to another; a transaction is one or more flows recorded together. |
| Generator | A process that produces expected flows over time. |
| Series | A time-indexed value, observed or simulated. |
| Dimension | A tag orthogonal to structure, with provenance. |
| Constraint | A predicate over positions and flows. |
| Document | Evidence that facts are derived from. |

## Party

Anything that can hold value or claims: household members, employers, banks, the
state, legal entities, other private persons. The household itself is not a party
([ADR-0023](adr/0023-household-accounts-owned-by-members.md)).

- External parties are modeled explicitly so every flow has two sides.
- Each party outside the boundary, system parties included, has one **implicit
  account**, created with the party, and no other account. Members have none: what a
  member holds is in an account they own, and a member is never a counterparty
  directly ([ADR-0013](adr/0013-signed-flows-on-accounts.md),
  [ADR-0056](adr/0056-registered-accounts-are-owned-by-members.md)).
- Parties have a kind (natural person, legal entity, institution, public body,
  aggregate, system). `system` parties exist for bookkeeping, not in the world, and are
  never used for real counterparties.
- Each household has one **opening party** (kind `system`, outside the boundary). It is
  the counterparty of opening balances; flows on its account never count as in or out
  ([ADR-0011](adr/0011-opening-balance-as-transaction.md)).
- **Aggregate parties** (e.g. "various grocery merchants") keep capture overhead low
  without breaking two-sidedness.
- A **boundary** defines which parties are inside the household for reporting. Parties
  outside it (e.g. a company owned by a member) appear as counterparties; consolidation
  is a later concern.
- In R1 the boundary is the set of members. A registered account is owned by members
  only, so it is a household account; an implicit account is owned by its party
  outside the boundary ([ADR-0023](adr/0023-household-accounts-owned-by-members.md),
  [ADR-0056](adr/0056-registered-accounts-are-owned-by-members.md)).
- *(ADR-0007)* A **suspense party** is the counterparty for flows that book
  unexplained differences at checkpoints. Its kind and scope are open (OQ-011).

## Account

A container that holds positions. Owned by one or more parties with ownership shares.

- The institution is optional. A bank or brokerage account has one; a physical cash
  wallet or a self-custodied crypto wallet does not. If an account names one, it is a
  party of kind institution
  ([ADR-0027](adr/0027-institution-is-a-party-of-kind-institution.md)).
- Cash is held in accounts like any other unit. Withdrawing cash is a transfer between
  two household accounts, not an outflow.
- Shares are exact fractions and sum to exactly 1 per account
  ([ADR-0019](adr/0019-exact-shares-and-whole-minor-units.md)).
- Parties, accounts, ownership shares and purposes are corrected as versions, like
  facts. A corrected ownership share applies to all dates
  ([ADR-0025](adr/0025-corrections-to-household-data.md)).
- A member may own many accounts; one account may have many owners.
- An implicit account is owned by its party alone, and is the other side of every flow
  with that party. No other account is registered for a party outside the boundary: a
  loan is a household account with a negative position, held at the lender
  ([ADR-0013](adr/0013-signed-flows-on-accounts.md),
  [ADR-0056](adr/0056-registered-accounts-are-owned-by-members.md)).
- Attribution to members (e.g. for tax) runs through ownership shares, never through
  the account itself.
- Attribution allocates each flow to members in whole minor units. Money out is
  attributed to the members whose money paid it, money in to the members whose
  account received it, and what remains of a member's change in positions is between
  members ([ADR-0018](adr/0018-member-attribution-of-in-and-out.md),
  [ADR-0019](adr/0019-exact-shares-and-whole-minor-units.md)).
- Each registered account has at most one **opening balance**: its positions at the
  end of a stated date, taken as given. It is recorded as a checkpoint plus a
  transaction against the opening party, so positions at every date follow from flows
  alone ([ADR-0011](adr/0011-opening-balance-as-transaction.md)). All other flows on
  the account are dated after it
  ([ADR-0014](adr/0014-end-of-day-positions-and-occurred-at.md)). Implicit accounts
  never have one ([ADR-0056](adr/0056-registered-accounts-are-owned-by-members.md)).
- An opening balance is one fact with its own identity and versions; its checkpoint
  and its transaction are parts that are written together. An account has at most one
  non-void opening balance, and a household account takes no flow or checkpoint
  without one. A correction of it is rejected if it would invalidate a recorded flow
  or checkpoint ([ADR-0015](adr/0015-life-of-an-opening-balance.md)).
- *(ADR-0007)* Each registered account has **coverage** intervals, each marked
  complete, partial or unknown. Registered accounts have independent opening balances
  and coverage; there is no household-wide cutoff date.

## Unit

What is being counted: a currency, units of a security, a property, an index unit.

- Converting a unit to money requires a price or valuation (a Series).
- Money is `decimal + currency`. The household has one reporting currency.

## Position

A party's holding of a quantity of a unit, inside an account, at a point in time.

- Claims between parties (loans, receivables) are positions: an asset for one party,
  a liability for the other.
- A position has a **nominal value** and may have one or more **valuations**. These can
  differ materially (e.g. a claim against an entity that cannot repay it).
- *(ADR-0007)* A **checkpoint** is a position observed at the end of a date, e.g. a
  statement balance. It does not replace the derived position. A difference between
  the two is booked as a flow against the suspense party (OQ-010).

## Flow and Transaction

A flow is an amount of a unit that goes from one account to another. A transaction is one or
more flows recorded together ([ADR-0013](adr/0013-signed-flows-on-accounts.md)).

- An amount has no sign. The flow lowers the position of the account it leaves and raises
  that of the account it reaches by the same amount.
- **Invariant:** the positions of all accounts sum to zero per unit. It holds because a flow
  always has two sides.
- Every flow is between accounts, never directly between parties. At least one of the two is
  a registered account.
- Example, a cash withdrawal with a fee: 200.00 from the current account to the cash wallet,
  and 2.00 from the current account to the bank.
- What someone withholds before paying a member is recorded in full: the whole amount
  arrives, and what was withheld leaves again.
- A transaction's valid time is a civil date or a closed interval of civil dates, and
  all its flows share it. An **aggregate flow** uses an interval and stands in for many
  flows over that period. It is never prorated: derived positions from the first day of
  the interval up to, but not including, its last day are approximate, and period
  views that only partly overlap it are partial
  ([ADR-0009](adr/0009-valid-time-intervals-for-aggregate-flows.md), [ADR-0014](adr/0014-end-of-day-positions-and-occurred-at.md)).
- A transaction may carry an optional **note**, free text written by a member. It is
  part of the transaction's version.
- A transaction may carry an optional **occurred-at**, a UTC instant, only when its
  source provides one. It orders transactions within one valid date and never changes
  the valid date ([ADR-0014](adr/0014-end-of-day-positions-and-occurred-at.md)).
- A flow has a stable identity within its transaction across versions. Facts that
  depend on a flow, such as dimension assignments, reference the transaction and the
  flow, and follow it when the transaction is corrected or voided
  ([ADR-0016](adr/0016-purposes-on-counterparty-flows.md)).
- Facts use exact decimals and are append-only. A correction is a new version of the
  whole transaction; voiding is a final version marking it void
  ([ADR-0010](adr/0010-corrections-as-versions.md)).
- A realized flow may be linked to the generator that predicted it (matching).
- *(ADR-0007)* **Missing data is never zero.** An aggregate of flows over an
  interval that is not completely covered is partial or unknown, and must say so.
- A figure carries flags (approximate; partial, with named exclusions), and a total
  takes the union of the flags of its parts
  ([ADR-0021](adr/0021-figures-carry-flags.md)).

## Generator

A process that produces expected flows over time. A generator is to flows what a
data-generating process is to observations.

Generator kinds:

| Kind | Source of flows | Example |
|---|---|---|
| Contractual | Typed contract terms | Loan annuity, employment contract |
| Scheduled | Fixed recurrence | Standing order, recurring fee |
| Statistical | Fitted to historical flows | Groceries, utilities |
| Policy | A decision rule | Surplus allocation strategy |

Control classification (orthogonal to kind):

- **Committed:** the household is bound by it.
- **Discretionary:** the household can change it at will.
- **Exogenous:** driven mainly by the world (rates, prices, benefit rules).

Generators read the world only through Series from the shared scenario engine.
They never generate their own randomness.

*(ADR-0007)* Statistical generators:

- carry parameter uncertainty into projections. Parameter draws come from the
  scenario engine, like all other randomness (OQ-014);
- are fitted only on periods with sufficient classification coverage (OQ-013);
- must not assume missingness is random (OQ-015).

## Series

A time-indexed value: prices, rates, indices, inflation, income shocks.

- Observed history and simulated paths use the same shape.
- All modules in one projection run read the same simulated paths, so correlations
  are preserved.
- A series has its own time resolution. Intraday market prices are series, not ledger
  facts ([ADR-0014](adr/0014-end-of-day-positions-and-occurred-at.md)).

## Dimension

A tag orthogonal to structure: purpose, pool, tax category, productive/unproductive.

- Every assignment carries **provenance**: who or what assigned it (user, plugin,
  importer), confidence, and whether it has been confirmed.
- Plugins may define dimension vocabularies (e.g. a jurisdiction plugin defines
  deductible categories).
- A purpose is assigned to a single flow that counts in in and out
  ([ADR-0016](adr/0016-purposes-on-counterparty-flows.md)).

## Constraint

A predicate over positions and flows: goals, budgets, liquidity floors.

## Document

Evidence that facts are derived from: statements, receipts, contracts, assessments.

- Facts, import batches and dimension assignments may reference documents.

## Cross-cutting

### Time

- All facts are **bitemporal**: valid time (when it happened in the world) and recorded
  time (when the system learned it).
- Valid time is a civil date or an interval of civil dates, never a time of day. A
  position at a date is its end-of-day state: it includes every flow with a valid date
  on or before it. Opening balances and checkpoints are end-of-day balances
  ([ADR-0014](adr/0014-end-of-day-positions-and-occurred-at.md)).
- Computations run relative to an **as-of date**. Before it: state folded from facts and
  contract events. After it: projections.
- Projections are derived, never stored as facts. They are keyed by as-of date,
  assumption set version and seed, and are reproducible.

### Assumptions

- Generators and series are parameterized by **assumption sets**, which are versioned.
- Without versioned assumptions, outcome attribution (did reality change, or did we
  change our minds?) is impossible.

## Composition examples

- **Pool:** a dimension over positions and flows, with an owner. A budget is a
  constraint on a pool's flows. Pools are not a primitive.
- **Recurring benefit paid to a member:** a contractual generator (rules from a
  jurisdiction plugin) producing flows from a public-body party into the member's
  account, with an end date that projections must respect.
- **Mortgage:** a claim position held by the bank against the owners, plus a
  contractual generator built from the loan terms.
- **Shareholder loan to an owned company:** a claim position against a party outside
  the household boundary, growing with each payment. Nominal value and valuation may
  diverge.

## Open points

See `docs/open-questions.md` (OQ-001 to OQ-003, OQ-010 to OQ-016).
