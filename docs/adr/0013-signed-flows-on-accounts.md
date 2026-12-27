# 0013: A flow goes from one account to another

- Status: proposed
- Date: 2026-12-27

Until this date the decision was that a flow is a signed change to one account, and a
transaction a set of flows that nets to zero.

## Context

Money is modelled as stocks and flows (ADR-0006). There are two ways to write down EUR 50.00
paid at Corner Grocer:

- one flow of 50.00 from the current account to Corner Grocer, or
- two signed flows, -50.00 on the current account and +50.00 on Corner Grocer's.

We stored the second. People record the first: the form says "Record a flow", and since S-007
the API takes it too, under a third term, "movement". Three terms for one payment confused
everyone who read the specs. The reasons for signed flows had also gone:

- *One statement line is one flow.* No longer: a withdrawal of 200.00 with a fee of 2.00 is
  stored as -200.00 and -2.00, where a bank may print -202.00.
- *A payment can be split by purpose.* Two flows to the same counterparty do that as well.
- *The check that flows net to zero can fail.* It is better if what it guards against cannot
  be written down.

## Decision

1. **A flow is an amount of one unit that goes from one account to another.** The accounts
   differ. The amount has no sign and is more than zero, except in an opening balance of 0.00.
2. **A transaction is one or more flows recorded together,** such as a withdrawal and its fee.
   They share its valid time.
3. **There is one shape.** A flow is entered, sent, stored and answered as from, to and amount.
   "Movement" is no longer a term.
4. **A position is what arrived minus what left.** Signs appear only there. Over all accounts,
   positions sum to zero per unit, because every flow takes from one what it gives to another.
5. **Each party outside the boundary has one implicit account,** created with it. Members have
   none: what a member holds is in an account they own.
6. **Every flow has a registered account on at least one side.** What someone withholds before
   paying a member is recorded in full: a salary of 4,000.00 of which 1,000.00 is withheld as
   tax is 4,000.00 from the employer to the current account, and 1,000.00 from there to the
   tax office. The account ends the day with the 3,000.00 that arrived.
7. **In and out follow from the two sides:**

   | From | To | Counts as |
   |---|---|---|
   | Counterparty | Registered account | In |
   | Registered account | Counterparty | Out |
   | Registered account | Registered account | Neither: a transfer |
   | System party, on either side | | Neither: an opening balance |

## Alternatives considered

- **Signed flows on one account each** (as before). It allows transactions with no pairing of
  who paid whom, such as three payers and two receivers. Nothing we plan needs that, and
  somebody has to say who paid whom anyway, to attribute it to members.
- **Flows between two outsiders,** so that withheld tax goes straight from the employer to the
  tax office. That is how the money moves, but such a flow is income and spending at once. It
  would need two purposes, and a rule for which member it belongs to.
- **Renaming only,** keeping signed lines in storage under a name such as "entry". It fixes the
  words, but keeps two rows and two IDs for one flow, and code to translate between them.

## Consequences

- A purpose is on a flow that is in or out. There is no side to choose (ADR-0016).
- Member attribution needs no weights: out is split by the shares of the account it left, in by
  those of the account it reached. The figures change only for a transaction paid from accounts
  with different owners. There, each flow is now split by its own account instead of by the
  transaction as a whole, which is more accurate per purpose (ADR-0018, ADR-0019).
- A correction names one flow to continue instead of two (ADR-0075).
- An import (R2) compares a statement line with what a transaction changes on the account, not
  with a single flow. Fees need that already.
- A withheld amount shows on the account as arriving and leaving on the same day, which the
  bank's statement does not show.
- The API's requests and answers change, and stored flows are rewritten once. No amount, date
  or account of a stored version changes. Of the two IDs a flow had, one is kept.
- **The update is one-way,** as a single exception to ADR-0040, decision 10. The previous
  release cannot run on the migrated database, because that would mean writing every flow in
  both shapes for a while. Going back means restoring the backup taken before the update. The
  old rows stay in a table nothing reads.
- A flow between two outsiders, which only the API could record, is kept as it is and counts
  as neither in nor out. Decision 6 applies to what is recorded or corrected from now on.
- The kernel now uses "flow" as the stock-flow literature does: "every monetary flow comes from
  somewhere and goes somewhere" ([Nikiforos and Zezza
  2017](https://levyinstitute.org/wp-content/uploads/2024/02/wp_891.pdf), p. 6).
