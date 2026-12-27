# Open questions

Unresolved decisions and unknowns. Agents add entries here instead of assuming.
Format: ID, question, context, status. Resolved entries link to the ADR or spec that
settled them.

## OQ-001: Conditional flows

Do insurance contracts (flows conditional on events) fit the Generator primitive, or do
they need an extension (e.g. event-triggered generators)?

Status: open

## OQ-002: Derivatives

Do option-like instruments (value depends on a series and a payoff function) fit
Position + Generator + Series, or do they need a dedicated valuation abstraction?

Status: open

## OQ-003: Scope of event sourcing

Proposed: event-source contract lifecycles only; the ledger is append-only but not
event-sourced; projections are derived and cached. Needs an ADR.

Update: [ADR-0010](adr/0010-corrections-as-versions.md) stores ledger facts as
versioned facts with recorded time, which covers corrections and "as known on" queries
without full event sourcing. What remains open is whether contract lifecycles go
further.

Update: [ADR-0033](adr/0033-persistence-postgresql-versioned-facts.md) uses no event
sourcing in R1.

Status: resolved for R1; open for contract lifecycles

## OQ-004: Plugin mechanism

Plugins are compiled-in crates for now (ADR-0005). Is a runtime boundary (e.g. WASM components)
needed later, and what would trigger that decision?

Status: open

## OQ-005: Calibration tooling

Estimating models for the scenario engine (e.g. VAR, GARCH) has weak Rust library
support. Proposed: separate calibration (offline, any tool) from simulation (core),
with calibration producing versioned parameter files. Needs an ADR.

Status: proposed

## OQ-006: Persistence

Database choice not decided.

Status: resolved, recorded in
[ADR-0033](adr/0033-persistence-postgresql-versioned-facts.md): PostgreSQL only, one
schema per context, versioned facts in append-only tables.

## OQ-007: Contributor licensing

Decide on a CLA or DCO before accepting the first external contribution, to preserve
relicensing options under AGPL-3.0.

Once outside contributions land, deployments of modified versions need the source offer
of AGPL-3.0, section 13; likely a source link with a configurable URL next to the
revision.

Status: open

## OQ-008: Task IDs in the story map

Activities use `A#` and stories use `S-###`. Tasks have no ID scheme yet. Do tasks need
IDs (e.g. for traceability from stories), and in what format?

Status: resolved. Format `A<activity>.<n>`, never reused or renumbered; defined in
`docs/story-map.md`.

## OQ-009: Recording an opening balance, and backfilling before it

Is an opening balance recorded as flows (which, per ADR-0006, need a counterparty: the
suspense party, a dedicated opening party, something else?) or as a distinct kind of
fact that states positions directly? When history before the opening balance is
backfilled later (ADR-0007, principle 1), does the opening balance move to the new
start, become a checkpoint, or get corrected by a new fact?

Status: resolved by [ADR-0011](adr/0011-opening-balance-as-transaction.md) (a
checkpoint taken as given plus a transaction against the household's opening party;
backfill is a correction of that transaction per ADR-0010).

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

Input: [ADR-0020](adr/0020-reconciliation-line-per-system-party.md) gives each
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

## OQ-017: Valid time of aggregate flows

R1 allows manual aggregate flows (e.g. "groceries, October 2026, EUR 640.00", S-006).
A flow currently happens at a point in time. Does an aggregate flow get a single valid
date (e.g. the last day of the period), or a valid-time interval? If an interval, how
do derived positions inside the interval and period views that cut through it treat
it (e.g. the as-of balance on the 15th)? Related: R2, where imported detail for a
period must replace an aggregate for the same account and period without double
counting.

Status: resolved by [ADR-0009](adr/0009-valid-time-intervals-for-aggregate-flows.md)
(valid-time interval, no proration).

## OQ-018: Member view of transfers between members

In the household view, transfers between household accounts are excluded from in and
out (S-007, S-013). In a member view, a transfer from Alex's account to Sam's account
is an outflow for one member and an inflow for the other. Is it shown, excluded, or
shown as a separate "between members" line? The same applies to transfers into or out
of joint accounts, where ownership shares differ between the two accounts.

Status: resolved by [ADR-0012](adr/0012-between-members-line.md) (separate "between
members" line, never in or out).

## OQ-019: Flows before the opening balance

R1 has no backfill (ADR-0007, principle 1, is later). Is a flow dated before an
account's opening balance rejected in R1, or accepted and ignored by derived
positions? Proposed for R1: rejected, with a typed error.

Status: resolved. Rejected with a typed error in R1 (S-005); backfill later is a
correction of the opening balance ([ADR-0011](adr/0011-opening-balance-as-transaction.md)).

Update: [ADR-0014](adr/0014-end-of-day-positions-and-occurred-at.md)
makes an opening balance the end-of-day balance of its date, so a flow dated on or
before it is rejected, not only one dated before it.

## OQ-020: Correcting a flow

Facts are append-only and corrections are new facts (`docs/conventions.md`). For a
wrongly entered flow (S-008), is the correction a superseding fact that replaces the
original in all views, or a reversing flow plus a new flow? The first keeps views
clean and maps naturally onto bitemporal queries; the second is the classic
bookkeeping approach and keeps every effect visible as a flow. Also: how is voiding
represented, and can an opening balance be corrected the same way?

Status: resolved by [ADR-0010](adr/0010-corrections-as-versions.md) (new version of
the transaction; voiding is a final version; opening balances version the same way).

## OQ-021: The first household, and mapping sign-ins to members

Raised by R1 event storming (H-01, H-02).

S-014 serves a request only if its Access email maps to a member. S-001 creates the
household "given no household exists", when no member exists yet. Open:

- Who may create the household, and how does the first member's email get mapped?
- May an instance hold more than one household? Multi-household hosting is out of scope
  (`goal-and-requirements.md`), but no spec says a second "create household" is
  rejected.
- Where does the email-to-member mapping live, and which command sets it: an attribute
  of the member, a separate mapping, or instance configuration (r1.md: "No user
  management in the app")? When a member is added (S-001), how do they become able to
  sign in?
- What is the member a request is served for used for in R1, beyond the provenance of
  purpose assignments (S-010)? Does every version of a fact record which member
  recorded it?
- Are sign-ins or denied requests recorded?

Related: the authentication enabler in r1.md (ADR to write).

Status: decided in review in part, recorded in
[ADR-0024](adr/0024-first-setup-and-login-identities.md): an environment
variable names the email allowed to run first setup; setup creates the household and
the first member; login identities map to members, are kept on their own and are
managed in the app; a second household is rejected. The remaining points are recorded
in [ADR-0028](adr/0028-fact-versions-record-the-member.md): every version
of a fact records the member who recorded it; sign-ins and denied requests are not
facts and appear in operational logs only. What happens when no login identity is
left: OQ-040.

## OQ-022: Account owners, household accounts and the boundary

Raised by R1 event storming (H-03, H-05).

Update: [ADR-0013](adr/0013-signed-flows-on-accounts.md) lets every party own accounts and gives each party outside the boundary an implicit account. What
remains:

- "Household account" is used by the glossary (transfer), ADR-0013 and S-007, S-012 and
  S-013, but is not defined. Is it an account all of whose owners are inside the
  boundary? If a member and a non-member share an account, is it a household account,
  and how do net worth and in and out treat the non-member's share?
- May the household itself, which `docs/primitives.md` lists as a party, own an
  account?
- Is the boundary something a member changes, or in R1 simply the set of members?
- Must an account's institution be a party of kind institution?

Status: decided in review except for the last point, recorded in
[ADR-0023](adr/0023-household-accounts-owned-by-members.md): a household
account is an account all of whose owners are members; mixed ownership is rejected in
R1 (parked as OQ-039); the household is not a party; the boundary is the set of
members. The last point is recorded in
[ADR-0027](adr/0027-institution-is-a-party-of-kind-institution.md):
an account's institution is a party of kind institution.

## OQ-023: Correcting parties, accounts, ownership shares and purposes

Raised by R1 event storming (H-04).

S-008 corrects transactions and opening balances. ADR-0010 names transactions, opening
balances, checkpoints and dimension assignments as versioned facts. Parties, accounts,
ownership shares and purposes are not mentioned, and no story changes them except
renaming a purpose (S-009). Open:

- Is correcting a wrongly entered name, party kind, institution or ownership share part
  of R1?
- Are these versioned like facts (ADR-0010)? r1.md requires valid time and recorded
  time on "every fact". Is a previous name kept?
- A corrected ownership share changes every member view retroactively. Is that
  intended, and how does it differ from a change of shares over time (later, ADR-0012)?
- Closing an account, removing a member, retiring a purpose: confirm these are not R1.
- Purpose names are unique (S-009). How are names compared (case, surrounding
  whitespace), and does renaming to an existing name fail the same way?

Status: decided in review in part, recorded in
[ADR-0025](adr/0025-corrections-to-household-data.md): they are corrected as
versions in R1; names freely; a corrected ownership share applies to all dates (shares
with an effective date are parked as OQ-041); a party's kind cannot change to or from
system, and a party cannot cross the boundary; voiding only while no current fact
refers to it. Still open:

- How purpose names are compared, and whether renaming to an existing name fails:
  recorded in [ADR-0029](adr/0029-comparing-names.md). Names are
  stored trimmed and compared ignoring case; renaming a purpose to the name of
  another is rejected.
- How an account, a member or a purpose that is in use is retired (closing an
  account, a member leaving, a purpose no longer offered): confirmed not R1, parked
  as OQ-042.

## OQ-024: Representation of ownership shares and rounding of attributed amounts

Raised by R1 event storming (H-06).

Ownership shares sum to 100% and facts use exact decimals. Open:

- How is a share represented: a percentage with fixed precision, a fraction, something
  else? Three equal owners cannot be written as decimals that sum to exactly 100%.
- How are attributed amounts rounded? Half of EUR 54.21 is not a whole cent. Do member
  figures keep sub-cent precision, or is there a rounding rule that allocates the
  remainder?

Whatever the answer, member figures must still sum to the household figures and
between-members lines must sum to zero (S-012, S-013, ADR-0012).

Status: resolved by
[ADR-0019](adr/0019-exact-shares-and-whole-minor-units.md): shares are
exact fractions summing to exactly 1; each flow is allocated to members in whole
minor units by largest remainder, with a tie-break derived from the flow's ID; member
figures are sums of these allocations.

## OQ-025: Shape of a flow and its counterparty end

Raised by R1 event storming (H-07).

`docs/primitives.md`: "A flow moves a quantity of a unit from one position to another",
and positions are held in accounts. The stories record flows "from ACME GmbH into the
account" (S-005) and a transaction "between the account and the opening party" (S-004).
Open:

- Is a flow a movement with two ends, or a signed entry on one position, with the
  transaction holding several? With two ends, every flow nets to zero by construction,
  so the netting invariant can never fail and S-008's "a version that does not net to
  zero is rejected" cannot occur. With signed entries, S-007's "the fee is a second
  flow" no longer fits: a withdrawal with a fee is more than two entries.
- What is the counterparty end: the party itself, or a position in an account of that
  party? ADR-0011 speaks of the opening party's "balance per account".
- Must every transaction have at least one end in a household account?
- May a member be the counterparty end directly, e.g. money handed to Sam that enters
  no registered account? Is that in, out or between members?

Status: resolved by [ADR-0013](adr/0013-signed-flows-on-accounts.md): flows are signed
and one-sided and can fail to net; every flow is on an account, with an implicit account
per party outside the boundary; a transaction need not touch a household account; a
member is never a counterparty directly.

## OQ-026: Day boundary of positions, opening balances and checkpoints

Raised by R1 event storming (H-08).

Valid time is a civil date. The stories imply that the derived position at a date
includes the flows of that date (S-005). Open:

- Is an opening balance at date D the balance before or after the flows dated D? S-005
  rejects only flows dated before D, so flows dated D are added on top, which reads as
  "before". A statement's closing balance for D would then have to be entered at D+1.
  And once a flow dated D exists, the derived position at D no longer equals the
  opening checkpoint (S-004, ADR-0011).
- Is a checkpoint at D compared with the position including all flows dated D (S-011
  suggests so)? Then opening balances and other checkpoints use different boundaries,
  although an opening balance is a checkpoint (ADR-0011).
- ADR-0009 marks positions approximate for as-of dates "strictly inside" an aggregate
  flow's interval. On the interval's first day the aggregate is excluded as well, and
  spending may already have happened. Exact or approximate?
- In period views, is a member's opening figure (S-013, ADR-0012) the position at the
  end of the day before the period, or at the start of its first day? The ADR-0012
  example shows an opening of 2,000 for October.
- If the answer follows a banking convention (e.g. statement balances are end-of-day
  balances), it needs a primary source (`AGENTS.md`, rule 2).

Status: resolved by [ADR-0014](adr/0014-end-of-day-positions-and-occurred-at.md):
one rule,
end of day. A position at a date includes every flow dated on or before it; opening
balances and checkpoints are end-of-day balances; flows are dated after the opening
balance; positions are approximate from the first day of an aggregate interval up to,
but not including, its last; a period's opening figure is the position on the day
before it. This is Iasion's own definition, not a banking convention.

## OQ-027: Life of an opening balance, and accounts without one

Raised by R1 event storming (H-09, H-10).

- An opening balance is corrected to a later date than flows or checkpoints already
  recorded on the account. Rejected, or what happens to those facts? (ADR-0011 only
  covers moving it earlier, as backfill.)
- May an opening balance be voided while the account has flows or checkpoints? After
  voiding, may a new one be recorded ("at most one", S-004)?
- Is an opening balance one fact with its own identity (ADR-0010 lists it as a kind of
  fact) or two linked facts, a checkpoint and a transaction (ADR-0011: "a new version
  of the opening transaction and its checkpoint")? Which identity does a correction
  target, and which aggregate enforces "at most one per account"?
- An account without an opening balance: is a flow that touches it rejected or
  accepted? OQ-019 only settled flows dated before an existing opening balance. This
  includes being the destination of a transfer. Is a checkpoint on it accepted?
- An aggregate flow whose interval starts on or before the opening date and ends after
  it: rejected as a whole? ADR-0014 says yes: the interval must start after the
  opening date.
- Implicit accounts have no opening balance and accept flows without one (ADR-0013).
  Do the opening-balance rules apply to accounts registered for a party outside the
  boundary (e.g. a loan account), or to household accounts only?

Status: resolved, except for the last point, by
[ADR-0015](adr/0015-life-of-an-opening-balance.md): a household account takes
no flow or checkpoint without an opening balance, and a new account gets one of 0.00;
the opening balance is one fact, at most one non-void per account, enforced by the
Account; its amount is always correctable, its date moves earlier but never onto or
past a recorded flow or checkpoint; void only while the account has no other facts.
The last point by [ADR-0056](adr/0056-registered-accounts-are-owned-by-members.md):
no account is registered for a party outside the boundary, and an implicit account
never takes an opening balance.

## OQ-028: Limits on recorded values

Raised by R1 event storming (H-11).

No spec states a rule for:

- Valid time after the day of recording: a flow or checkpoint dated in the future, or a
  view with an as-of date in the future. Domain code never reads the clock
  (`docs/conventions.md`), so any rule needs "now" as an input.
- A flow with amount zero, or an opening balance of zero.
- Negative derived positions. An overdraft is plausible; a cash wallet cannot be
  negative in the world, but rejecting it would make the order of entry matter.
- Two checkpoints for the same account and date. This includes a checkpoint on the
  date of the opening balance, whose difference no flow could explain (ADR-0014).
  ADR-0015 already rejects moving an opening balance onto the date of an existing
  checkpoint.

Status: resolved in review, recorded in
[ADR-0030](adr/0030-limits-on-recorded-values.md): no fact is
dated after today, in the household's time zone set at first setup; a flow of zero is
rejected except in an opening balance's transaction; negative positions are allowed;
one checkpoint per account and date, and none on the date of the opening balance.

## OQ-029: Flow identity across transaction versions, and purpose assignments

Raised by R1 event storming (H-14).

A purpose is assigned to a flow (S-010) and the assignment is a versioned fact of its
own (ADR-0010). The transaction is the versioned unit, and a correction restates the
whole transaction (ADR-0010). Open:

- Does a flow keep a stable identity across versions of its transaction?
- What happens to a flow's assignment when a correction changes its amount, moves it
  to another account, removes it or splits it in two?
- What happens to the assignments of a voided transaction?
- Is there a limit to what a correction may change (accounts, parties, valid time,
  number of flows), or is the fact's ID the only thing that stays?
- Removing a purpose without replacing it: is that voiding the assignment?
- Provenance includes a confidence (glossary). What is it for a manual assignment?

Related: OQ-034 (what an assignment attaches to).

Status: resolved in part by
[ADR-0016](adr/0016-purposes-on-counterparty-flows.md): a flow keeps a stable
ID within its transaction across versions; an amount correction keeps the flow and its
purpose; when a flow is split, one part keeps the ID and the assignment; when a flow
is removed or the transaction voided, its assignments stop being current and stay in
history. Assignments are dependent facts and never block a correction (ADR-0015).
Still open:

- Removing a purpose without replacing it.
- The confidence of a manual assignment.
- Whether there is any limit to what a correction may change.
- A correction that keeps a flow but makes it unable to carry a purpose, e.g. by
  moving it to a household account: is the assignment dropped like that of a removed
  flow, or is the correction rejected?

Update: these four are resolved by
[ADR-0017](adr/0017-ending-assignments-and-limits-of-corrections.md):
a purpose can be removed, leaving the flow Unclassified; a manual assignment has
confidence certain; a correction may change anything but identity; a flow that can no
longer carry a purpose loses its assignment, and the UI warns before saving.

## OQ-030: Concurrent corrections

Raised by R1 event storming (H-15).

Two members may correct or void the same fact, or record an opening balance for the
same account, at the same time. Must a correction name the version it replaces and be
rejected when that version is no longer current? Otherwise the last one silently wins.

Status: resolved in review, recorded in
[ADR-0031](adr/0031-corrections-name-the-version-they-replace.md):
every correction or void names the version it replaces and is rejected if that
version is no longer current; new facts are checked against the current state in one
step.

## OQ-031: "As known on" in R1

Raised by R1 event storming (H-16).

S-008 requires viewing "figures as known on a date before the correction was recorded".
r1.md says R1 has no UI for recorded time. Open:

- Is "as known on" available through the API only in R1, or does S-008 need a UI?
- Recorded time is a UTC timestamp (`docs/conventions.md`). "As known on a date" needs
  a rule for which instant of which day is meant, including the time zone.
- Do names, ownership shares and purposes also apply as known on that time (OQ-023)?
  Yes (ADR-0025).

Status: resolved in review: in R1 "as known on" is a query capability of the backend,
covered by tests, with no UI. Its parameter is a UTC instant, not a date (S-008).

## OQ-032: Finding recorded transactions

Raised by R1 event storming (H-17).

Correcting a flow (S-008), assigning a purpose (S-010), recording the flows missing at
a checkpoint (S-011) and the R1 done criterion "every checkpoint difference can be
explained" all presuppose that a member can find recorded transactions, e.g. per
account and period. No R1 story provides that. Is a story missing, or is it meant to be
part of an existing one?

Also: no story gives a transaction a free-text note. Intended? Decided in review: a
transaction carries an optional note, versioned with it (S-005, S-008).

Input: S-011 now lists an account's checkpoints, a first piece of an account detail
view.

Status: resolved in review: new story S-016 lists an account's transactions over a
period, with end-of-day positions and checkpoints, as the entry point for correcting
and classifying. Lines of the in and out view expand to their flows (S-013). No search
in R1.

## OQ-033: Figure states and other open points in the R1 views

Raised by R1 event storming (H-21, H-22).

- Figures can be exact, approximate, partial or unknown (ADR-0009). How do these
  combine in a total? S-012 only says approximate propagates. What is net worth when
  one account is unknown (as-of date before its opening balance)? The glossary defines
  partial for period figures only.
- S-013: for a period starting before an account's opening balance, "the figures for
  that account are partial". The view is grouped by purpose, not by account. Which
  figures are marked?
- ADR-0012 requires opening + in - out + between members = closing. With ADR-0014 this
  holds for a period that starts after every opening balance. If a period starts on or
  before an account's opening balance, the opening figure is unknown and the opening
  flow is excluded from in (ADR-0011). What does the member view show then? The
  change the opening flow causes is not between members either (ADR-0018).
- S-012 shows a difference for an account's "latest checkpoint". Latest overall, or
  latest at or before the as-of date? What if an earlier checkpoint has a difference
  and a later one has none?
- A refund is a new transaction (ADR-0010). In in and out, is it an inflow under its
  purpose, or does it reduce the outflow?
- The stories say "income" and "spending" (S-005, S-006, ADR-0011) as well as "in" and
  "out" (S-013, ADR-0012). Are these the same, and which terms go into the glossary?

Status: resolved:

- The reconciliation of a period that contains an opening balance:
  [ADR-0020](adr/0020-reconciliation-line-per-system-party.md) (one line per
  system party, "Opening balances" in R1).
- How figure states combine, and which figures are marked:
  [ADR-0021](adr/0021-figures-carry-flags.md) (flags, and a total takes the union).
- Terms and refunds: [ADR-0022](adr/0022-in-out-and-income-spending.md) (in and
  out are kernel terms; income and spending are view terms, netted per purpose).
- The latest checkpoint: the latest on or before the as-of date; an account's
  checkpoints are listed with their current differences (S-011, S-012).
- A purpose whose in and out net to exactly zero: listed in a group of its own,
  "Netted to zero", with its gross in and out on expansion (S-013).

## OQ-034: Where a purpose assignment attaches

Raised by R1 event storming (H-24), after ADR-0013.

S-010 assigns a purpose to a flow. With signed, one-sided flows (ADR-0013), open:

- Does a purpose attach to one flow or to the whole transaction?
- If to a flow, on which side: the flow on the household account, or the flow on the
  counterparty's account? Household in and out are read from the flows on
  non-household accounts (ADR-0013). In a split, e.g. joint current account -80.00,
  Corner Grocer +50.00 and +30.00, the flows that differ by purpose are on the
  counterparty's account. In a cash withdrawal with a fee, only the flow on the bank's
  account is out.
- If to the transaction, a split cannot be one transaction, so one statement line
  would no longer be one flow.
- Which flows may carry a purpose? The flows of a transfer and flows on a system
  party's account are excluded from in and out (S-013). Is assigning a purpose to them
  rejected, or accepted and ignored?
- An aggregate flow has a flow on each side like any other transaction. Same answer?

Related: OQ-029.

Status: resolved by
[ADR-0016](adr/0016-purposes-on-counterparty-flows.md): a purpose attaches
to a single flow on the account of a party outside the boundary that is not a system
party, in a transaction that has a flow on a household account. Assigning one to any
other flow is rejected. Aggregate flows follow the same rule.

## OQ-035: Member attribution in transactions with flows in both directions

Raised by R1 event storming (H-25), after ADR-0013.

Member views attribute through ownership shares, and each member reconciles: opening +
in - out + between members = closing (ADR-0012). ADR-0012 words its rule for a transfer
with one source, one destination and one amount. A transaction can now have any number
of flows (ADR-0013), and household in and out are the flows on non-household accounts.
Which member is each of them attributed to?

- When all flows on household accounts point the same way, attributing in proportion
  to them suggests itself, but no spec says so. Example: ACME GmbH -3,800.00, Alex's
  current account +3,000.00, joint current account +800.00.
- When they point both ways and the accounts have different owners, the answer is not
  determined. Example: joint current account -202.00 (Alex 50%, Sam 50%), Alex's cash
  wallet +200.00, Example Bank +2.00. Attributed positions change by +99.00 for Alex
  and -101.00 for Sam, and household out is 2.00. If the fee follows the account it
  left, each has out 1.00 and between members is +100.00 and -100.00. If it follows
  the member who got the cash, Alex has out 2.00 and between members is +101.00 and
  -101.00. Both reconcile.
- Deriving movements (ADR-0013) needs the same decomposition: which account did the
  fee come from?
- Does ADR-0012 need a successor?

Status: resolved by
[ADR-0018](adr/0018-member-attribution-of-in-and-out.md): out is attributed to
the members whose money paid it, in to the members whose account received it, in
proportion to the household flows of the opposite sign (same sign if there are none).
Between members is the remainder. In the second example out is 1.00 each and between
members +100.00 and -100.00. ADR-0012 is refined, not superseded.

## OQ-036: Order of same-day transactions without an occurred-at

Raised in review of OQ-026. For the investment release.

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

Raised in review of OQ-026 (H-26). For R2.

Bank statements distinguish a booking date and a value date, and statement balances
follow the booking date. This is stated by the domain expert; once it becomes a rule in
a spec it needs a primary source (`AGENTS.md`, rule 2). Open:

- Which of the two dates becomes the valid time of an imported transaction? With the
  value date, positions derived at a date would not match statement balances at that
  date, and checkpoints would show differences around it.
- Is the other date kept, and where?
- Does the answer differ per importer or source?

Related: ADR-0014, OQ-010.

Status: open, parked until R2

## OQ-038: Exchanges of units in in and out

Raised in review of OQ-035 (H-28). For the investment release.

Household in and out are the flows on non-household accounts (ADR-0013), attributed
per unit (ADR-0018). An exchange with an outside party, e.g. buying a security from a
broker, then shows as out in one unit (the money paid) and in in another (the security
received), although the household is no richer or poorer. Open:

- Should in and out show exchanges that way, exclude them, or show them separately?
- If they are to be compared or netted, that needs a valuation of the non-currency
  unit, which R1 does not have.

Status: open, parked until the investment release

## OQ-039: Accounts owned by a member together with a party outside the boundary

Raised in review of OQ-022 (H-29). For the consolidation release.

ADR-0023 rejects mixed ownership in R1. When it is allowed, how do net worth, in and
out, transfers and member attribution treat the share held outside the boundary?

ADR-0056 also rejects accounts registered for parties outside the boundary: such a
party has only its implicit account. Accounts of a party outside the boundary that are
worth tracking, e.g. those of a company a member owns, come with consolidation too. Do
they take an opening balance, and how do views show them?

Status: open, parked until the consolidation release

## OQ-040: No login identity left

Raised in review of OQ-021 (H-30).

Login identities are managed in the app (ADR-0024). Open:

- May the last login identity of the last member who can sign in be removed? If it is,
  nobody can reach the household's data.
- Does the email named for first setup keep any role after setup, e.g. to recover from
  that?
- Is a login identity versioned like other facts, and is a removed one kept in
  history?

Status: resolved, recorded in
[ADR-0026](adr/0026-last-login-identity-and-recovery.md): removing the
last login identity is rejected; the email named for first setup has no role after
setup; recovery from a lost login identity is an operator task, described in the
deployment docs; an admin command comes later; login identities are versioned like
other household data.

## OQ-041: Ownership shares that change over time

Raised in review of OQ-023 (H-31). For a later release.

ADR-0025 corrects ownership shares retroactively: a correction says how it always
was. A real change of ownership from a date on needs shares with an effective date.
Attribution (ADR-0018, ADR-0019) would then use the shares valid on each flow's date,
and a change of shares itself moves attributed positions between members. How is that
shown?

Status: open, parked

## OQ-042: Archiving: closing an account, a member leaving, retiring a purpose

Raised in review of OQ-023 (H-32). For a later release.

ADR-0025 voids a party, an account or a purpose only while no current fact refers to
it. Something that is in use cannot be voided, and R1 has no other way to end it.
Confirmed in review: closing an account, a member leaving the household and retiring
a purpose are not R1. Open for the release that adds them:

- Does an archived thing have an end date (valid time), and what do views show for
  dates before and after it?
- What happens to the position of a closed account, to the ownership shares of a
  member who left (OQ-041), and to the assignments of a retired purpose?
- Can an archived thing still be corrected, and can it be restored?

Status: open, parked

## OQ-043: Names of members and of the opening party

Raised in S-001.

ADR-0029 warns when a party is registered under a name that already exists (S-002).
Open:

- Does adding a member warn the same way, and against which parties' names?
- What is the opening party called? No member names it, and no spec gives it a name.

Status: resolved in review, recorded in
[ADR-0048](adr/0048-member-names-and-system-parties.md): adding a member warns like
registering a party, against every party that is not a system party; system parties
have no name.

## OQ-044: The In and out chart and S-013

Raised when the design system was written into `docs/design/` (ADR-0053).

The design system draws In and out as a Sankey from income by purpose to spending by
purpose, with a node for what stays in the household, labelled "Left over"
(`docs/design/charts.md`). It was drawn before S-013 was specified in full. Open:

- S-013 shows unclassified flows as in and out separately. Does the chart show an
  unclassified node on both sides?
- Purposes that net to exactly zero are listed in a group of their own, "Netted to
  zero". Are they left out of the chart, and is that said near it?
- A member view has between members (ADR-0018). Is it a node of its own, on which
  side, and how is a negative amount drawn?
- What stays is in minus out over the period. No glossary term names it, and with
  between members it is not the change in a member's positions. Is it a view term
  ("Left over"), and does it show when out exceeds in?

Status: open, to be settled with S-013.

## OQ-045: Licence notices of third-party code in the image

Raised when Manrope's licence text was added to the build (ADR-0053, decision 8).

The published image contains third-party code: the Rust crates compiled into the
server, and Vue and the other packages bundled into the frontend. Most of their licences
(MIT, BSD, ISC, Zlib, Apache-2.0 and the rest of the allow list in `deny.toml`) ask that
the copyright and licence notice go with every copy, and Apache-2.0 also asks for any
`NOTICE` file. Today none do: the minified frontend keeps no licence comments, and the
image has no notices file. Only Manrope's licence is served, at `/licenses/manrope.txt`.
Open:

- Is the notices file generated from `Cargo.lock` and the pnpm lockfile at build time,
  or kept by hand?
- Where does it go: served by the app under `/licenses/`, a file in the image, or both?
- Does Manrope's file fold into it?
- Does CI fail when a dependency changes and the file is not current?

Status: resolved by [ADR-0054](adr/0054-third-party-license-notices.md).

## OQ-046: Registering an account

Raised in S-003.

ADR-0029 decides what a name that exists already means for purposes and parties, but
not for accounts. ADR-0013 lets every party own accounts, system parties included.
S-003 says an account holds only EUR, but not whether an account records a currency.
Open:

- Is an account's name required, and does a name that exists warn, get rejected, or
  pass?
- May a system party own a registered account?
- Does an account record its currency in R1?

Status: resolved in review, recorded in
[ADR-0055](adr/0055-registering-accounts.md): a name is required and one that exists
warns, like a party's; a system party owns no registered account; in R1 an account
records no currency (OQ-047).

## OQ-047: Accounts with a currency

Raised in review of OQ-046. For the multi-currency release.

In R1 every flow is in EUR and an account records no currency (ADR-0055). One model
for later: each household account names one currency, and an institution that holds
several has one account per currency, as banks show them. Statements, checkpoints and
opening balances are then single-currency, and a flow in the wrong currency is
rejected. An exchange is a transaction with flows in both currencies, netting per unit
through the party that exchanged (ADR-0013); the rate paid follows from the amounts.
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

## OQ-048: Where forms live: in the section or in a dialog

Raised in review of S-003. Decide with the app shell (OQ-049), or with S-015 if that
comes first.

The forms of S-001 to S-003 sit in their sections under the lists, and a party created
from a picker opens a dialog with the same form (docs/design/components.md, Dialog).
One pattern for every form may serve better: each section a list with a "New …"
button that opens the form in a dialog, a full-screen sheet on phone, and the same form
for correcting an item (S-015). Open:

- Adding and correcting in the same dialog: does a correction show what changes, and
  name the version it corrects (ADR-0031)?
- Creating from a picker inside a form that is itself a dialog: the design system rules
  out a dialog on a dialog. Stack them anyway, create the party inline in the combobox,
  or turn the second dialog into a step of the first?
- Phone: a sheet over the view, or a page of its own with the browser's back button?
- Does recording flows (S-005 to S-007), the most frequent task, follow the same
  pattern, or keep a form that stays open for the next entry? Decided:
  [ADR-0059](adr/0059-flow-form-resets-after-save.md), a form that stays after a save and
  resets to its defaults.

Status: decided in part with S-008, in
[ADR-0075](adr/0075-correcting-and-voiding.md): correcting and voiding open a dialog from
the item's row, for every kind of fact; a correction names the version it replaces and
shows the current one on a conflict; creating from a picker inside a dialog is a detour
in the same dialog. Still open, decided with the app shell (OQ-049), which is next after
S-008: whether a dialog is what holds a form at all. Trying S-008, dialogs felt dated,
and on a phone the back gesture leaves the page instead of closing them. Proposed, to
be tried in mockups: each form has an address of its own, a full page on phone and a
panel beside the list on desktop, so back closes it everywhere, and creating from a
picker is one page further. Only a short question, such as the confirmation of a void,
stays a dialog. An action beyond the two at the end of a form goes into a menu at its
top

## OQ-049: When the app gets its shell and navigation

Raised while starting S-005.

The walking skeleton and S-001 to S-004 put everything on one page: members,
counterparties and accounts, each section with its form below its list. The page was
never meant to last, but nothing schedules what replaces it. The design system
describes navigation (docs/design/components.md, Navigation: a top bar on desktop, a
tab bar on phone) and puts the primary action in the header (docs/design/patterns.md,
Phone), but Navigation is not built yet. Open:

- When in R1 does an app shell with navigation between views replace the page?
- Which views does it navigate between, and where do forms go (OQ-048)?

Status: first point resolved, recorded in [r1.md](releases/r1.md#enablers): an
enabler of R1, built before the first view story (S-012, S-013, S-016) and starting
from mockups. Until then each form is built so that it does not depend on where it is
placed, and goes on the page. The second point is decided with the enabler, in an ADR.
It comes next, after S-008 and before S-009: the single page is most of what makes the
app awkward to use. It starts from what the household does most often and how each of
those should go, then mockups for phone and desktop.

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
refers to it (ADR-0025), and its opening balance only once it has no flow or checkpoint
(ADR-0015). With flows on it, a member has to correct or void each one first. A task that
does it in one go would run in steps, the second only if the flows are moved:

1. Void the flows, or move them to another account?
2. Move them to which account?
3. An overview of what will happen, to confirm.

It would be the first use of a dialog's trail (docs/design/components.md, Dialog), and
would start from the account's trash can (ADR-0075, decision 4). Open:

- Is it one command, all or nothing? ADR-0015 rejected a cascade because it rewrites
  facts silently; this one would name them and ask.
- What happens to flows the other account cannot take, being before its opening balance,
  or a transfer between the two accounts?
- What happens to the checkpoints of the voided account?

Status: open, decide with S-015 or S-016
