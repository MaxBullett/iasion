# 0010: A correction is a new version, and never breaks another fact

- Status: accepted
- Date: 2026-11-15

## Context

Facts entered by hand are often wrong at first. Bookkeeping corrects by reversal: an entry that
mirrors the wrong one, then the right one, so that closed periods are never rewritten. Iasion
has no closed periods, and the time a fact was recorded already gives the audit trail.

## Decision

1. **A fact has an ID and versions.** Each version says when it was recorded and by whom.
2. **A correction is a new version.** It replaces the one before in every current figure. Earlier
   versions stay stored, unchanged.
3. **A void is a last version.** The fact then counts nowhere.
4. **The transaction is the versioned unit,** not the single flow.
5. **A correction applies to all dates.** What was known on an earlier day can still be asked for.
6. **No reversal entries.** A refund from a shop is no correction. It is a transaction of its own.
7. **A correction never breaks an independent fact.** If another transaction or a checkpoint
   would break a rule, the correction is rejected and names it. A dependent fact, such as a
   purpose on a flow, follows and never blocks.
8. **A correction or void names the version it replaces.** If that is no longer the current one,
   it is rejected and answered with the current one. Nothing is merged.
9. **Household data works the same way:** parties, accounts, ownership shares, purposes.

## Alternatives considered

- **Reversal entries:** a second audit trail, and offsetting amounts in every period view.
- **Versioning single flows:** the flows of a transaction happened together, and a version of one
  could contradict the others.
- **Cascading corrections,** such as voiding the flows that a later first day leaves behind: one
  correction would silently rewrite other facts.
- **The last write wins:** the first member's correction vanishes from every view, and nobody
  notices.
- **Merging two corrections field by field:** each may be right alone and the mix wrong.
- **Locking a fact while someone edits it:** needs expiry and a way to break the lock, for a
  household of a few people.
- **Household data with dates from which it applies:** needed once shares change over time, but
  no story has that yet.

## Consequences

- Every query says whether it uses current knowledge or what was known on an instant.
- Commands carry the version they replace, and every answer carries the current one.
- Undoing a mistake that others build on takes several steps. For an account with flows, that is
  OQ-052.
