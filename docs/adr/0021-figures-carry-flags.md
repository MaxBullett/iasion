# 0021: A figure carries flags, and a total takes those of its parts

- Status: accepted
- Date: 2026-11-15

## Context

Missing data is never read as zero (ADR-0007), and inside an aggregate flow's interval a position
is approximate (ADR-0009). What does that make a total? What is net worth when one account is not
tracked yet?

## Decision

1. **A figure is a value and a set of flags:** approximate, and partial with a list of what is left
   out and why.
2. **A total takes the union.** It is approximate if any part is, and partial with everything its
   parts leave out.
3. **An unknown part is left out and named.** The total is then partial. A single figure that cannot
   be stated is unknown, never zero.
4. **In and out by purpose:** what is missing flags the line it belongs to. If that is not known, as
   for an account not tracked yet, the view gets one note.
5. **Totals of a view follow the same rule.**

## Alternatives considered

- **One state per figure, the worst one wins:** the reasons are lost.
- **A total with an unknown part is unknown:** one untracked wallet would blank the net worth.
- **Flagging every line when an account is not tracked:** flags that mean something would drown.

## Consequences

- A figure can be approximate and partial at once. "Exact" means no flags.
- The API sends flags as fields of their own, and the frontend says them in words.
- A member's figure takes the flags of the figure it is split from.
