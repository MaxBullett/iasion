# 0013: A flow goes from one account to another

- Status: accepted
- Date: 2026-12-28

Until this date, a flow was a signed change to one account, and a transaction a set of flows that
nets to zero.

## Context

EUR 50.00 paid at Corner Grocer can be one flow of 50.00 from the current account to Corner
Grocer, or two signed ones, -50.00 and +50.00. We stored the second. People record the first, and
the API called that a "movement": three terms for one payment. The reasons for signed flows had
gone, too. One statement line was no longer one flow, two flows can split a payment by purpose as
well, and an unbalanced transaction is better made impossible than checked for.

## Decision

1. **A flow is an amount of one unit that goes from one account to another.** The accounts differ.
   The amount has no sign and is more than zero, except in an opening balance of 0.00.
2. **A transaction is one or more flows recorded together,** such as a withdrawal and its fee.
   They share its valid time.
3. **There is one shape.** A flow is entered, sent, stored and answered as from, to and amount.
4. **A position is what arrived minus what left.** Signs appear only there. Over all accounts,
   positions sum to zero per unit.
5. **Each party outside the boundary has one implicit account.** Members have none: what a member
   holds is in an account they own.
6. **Every flow has a registered account on at least one side.** What someone withholds before
   paying a member is recorded in full: a salary of 4,000.00, then 1,000.00 of it from the current
   account to the tax office.
7. **In and out follow from the two sides:** from a counterparty is in, to a counterparty is out.
   Between registered accounts it is a transfer, and with a system party an opening balance. Both
   count as neither.

## Alternatives considered

- **Signed flows:** they allow transactions that do not say who paid whom, such as three payers
  and two receivers. Nothing planned needs that, and attributing flows to members needs the answer.
- **Flows between two outsiders,** so that withheld tax goes from the employer to the tax office.
  Such a flow is income and spending at once. It would need two purposes, and a rule for which
  member it belongs to.
- **Signed lines in storage only,** under another name: two rows and two IDs for one flow, and code
  to translate.
- **A type on a flow, such as fee:** a purpose answers that for every fee, not only for those
  entered as one.

## Consequences

- An import (R2) compares a statement line with what a transaction changes on the account, not with
  a single flow.
- A withheld amount shows as arriving and leaving on the same day, which the statement does not.
- **The update was one-way,** the one exception to ADR-0040, decision 10. Going back means restoring
  the backup. The old rows stay in a table nothing reads.
- Flows between two outsiders recorded before this stay as they are and count as neither in nor
  out.
- "Flow" now means what it does in the stock-flow literature: "every monetary flow comes from
  somewhere and goes somewhere" ([Nikiforos and Zezza
  2017](https://levyinstitute.org/wp-content/uploads/2024/02/wp_891.pdf), p. 6).
