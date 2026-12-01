# 0056: Registered accounts are owned by members; implicit accounts take no opening balance

- Status: accepted
- Date: 2026-12-02
- Refines: ADR-0013, ADR-0015, ADR-0023, ADR-0055
- Resolves: OQ-027, the point left open by ADR-0015

## Context

ADR-0013 gives each party outside the boundary an implicit account and allows "more
specific accounts" to be registered for such a party, e.g. a loan account. ADR-0023
lets an account be owned by members only or by parties outside the boundary only, and
S-003 implements both. ADR-0015 left open (OQ-027) whether the opening-balance rules
apply to accounts registered for a party outside the boundary, and nothing said
whether an opening balance may be recorded on an implicit account. S-004 needs both
answered.

An account owned by parties outside the boundary adds nothing the implicit account does
not already provide: it is the other end of household flows, and in and out read the
flows on it the same way (ADR-0013, decision 8). Its position is nobody's holding the
household observes, and no view shows it. It is also a trap. A mortgage registered as
a loan account owned by the bank, as an S-003 criterion did, puts the debt outside the
boundary: net worth, the sum of household accounts, never shows it. The debt belongs on
a household account owned by the borrowing members, with a negative position
(ADR-0030), held at the bank as its institution (ADR-0027).

## Decision

1. **A registered account is owned by members only.** Every registered account is a
   household account (ADR-0023). Registering or correcting an account so that a party
   outside the boundary is among its owners is rejected with a typed error.
2. **A party outside the boundary has its implicit account and no other** (refines
   ADR-0013, decision 4). The implicit account is the other end of every flow with
   that party.
3. **An implicit account never takes an opening balance.** Recording one on it is
   rejected with a typed error. It takes flows without one (ADR-0013), and is never
   tracked.
4. **Every registered account takes an opening balance before its first flow or
   checkpoint** (ADR-0015, unchanged): the rules of ADR-0015 apply to every account a
   member registers, and to no other.

## Alternatives considered

- **Keep accounts owned by parties outside the boundary, without opening balances:**
  rules for a kind of account no view uses, and a modelling choice that hides
  liabilities from net worth.
- **Keep them, with the rules of ADR-0015:** the household would state a balance taken
  from the counterparty's books before recording a single flow with it.
- **Allow an opening balance on an implicit account:** starting equity on a
  counterparty, which no view shows. On the opening party's own implicit account it
  would be a transaction with itself.

## Consequences

- OQ-027 is resolved. OQ-039 gains a point: accounts of parties outside the boundary
  that are worth tracking, e.g. those of a company a member owns, come with
  consolidation, together with mixed ownership.
- ADR-0055, decision 3 (a system party owns no registered account) follows from
  decision 1: a system party is outside the boundary.
- S-003 changes: an owner outside the boundary is rejected; the owner picker offers
  members only; the loan account criterion becomes a mortgage owned by members, held
  at Example Bank. The fix lands before S-004.
- S-004 gains a criterion: an opening balance on an implicit account is rejected.
- Accounts already registered with owners outside the boundary keep their versions
  (ADR-0033, decision 18). A correction of one must make its owners members.
- Recording a transaction (S-005 to S-007) checks the opening balance for flows on
  registered accounts only.
