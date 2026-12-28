# 0007: Onboarding starts with the present, and gaps are explicit

- Status: accepted
- Date: 2026-09-27

## Context

A household never starts with a complete history. Statements go back a limited time, some accounts
are only partly recorded, and classification is uneven. Deciding where the next surplus should go
needs current balances, contracts and incomes far more than history. If full history comes first,
people stall. If missing history is read as zero, balances drift, generators are fitted to biased
data, and projections look more certain than they are.

## Decision

1. **The present first.** Onboarding starts with current balances, open contracts and incomes.
   History is added later, to improve statistical generators.
2. **Coverage per account.** Each account has its own opening balance and coverage. Missing data is
   never read as zero.
3. **Gaps are explicit.** A statement's balance is a checkpoint. A difference to it that nothing
   explains is booked against a suspense party, whose balance measures data quality.
4. **Data quality flows into uncertainty.** Generators are fitted only where enough is classified,
   carry their uncertainty into projections, and do not assume that data is missing at random.

## Alternatives considered

- **History first:** accurate where data exists, but slow to be of use and still incomplete.
- **One cutoff date for the household:** accounts are opened, closed and documented at different
  times.
- **Forcing balances to match silently:** hides the problem, and money appears from nowhere.
- **Missing data as zero:** biases every figure.

## Consequences

- A useful balance sheet comes quickly.
- Every figure over time has to respect coverage (ADR-0021).
- Coverage and the suspense party are not built yet. Details are open in OQ-010 to OQ-016.
