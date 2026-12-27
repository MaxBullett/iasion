# 0016: A purpose attaches to a flow that is in or out, and flows keep their identity across versions

- Status: accepted
- Date: 2026-11-15
- Refines: ADR-0010
- Refined by: ADR-0017, ADR-0075
- Resolves: OQ-034, and OQ-029 in part

## Context

S-010 assigns a purpose to a flow. Which flows can carry one, or does the transaction? And
what happens to a purpose when its transaction is corrected or voided, given that ADR-0010
makes the transaction the versioned unit?

## Decision

1. **A purpose attaches to a single flow.**
2. **Only a flow that is in or out can carry one** (ADR-0013). For a transfer or an opening
   balance, assigning a purpose is rejected with a typed error.
3. **A split is two flows.** EUR 80.00 at Corner Grocer for groceries and household goods is
   EUR 50.00 and EUR 30.00 from the same account to the same counterparty, each with its own
   purpose. The fee on a withdrawal is a flow of its own as well.
4. **Aggregate flows follow the same rule.**
5. **Flows have identity.** Each flow has a stable ID within its transaction, across
   versions. An assignment references the transaction and the flow.
6. **Assignments follow their flow.** They are dependent facts in the sense of
   ADR-0015 and never block a correction:
   - A correction that changes a flow's amount keeps the flow and its purpose.
   - When a flow is split, one part keeps the ID and the assignment. New parts start
     unclassified.
   - When a flow is removed, or the transaction is voided, its assignments stop being
     current. They are kept in history.

## Alternatives considered

- **Purpose on the transaction:** a payment for two purposes would have to be recorded as two
  transactions, though it happened as one.
- **Accept and ignore purposes on other flows:** a member would believe something was
  classified that no view will ever show.
- **Assignments block corrections** (ADR-0015 read strictly): every correction of a
  classified transaction would first need its purposes removed.

## Consequences

- In and out by purpose groups exactly the flows that count.
- "Unclassified" means: a flow that can carry a purpose and has none.
- A transaction stores an ID per flow, and a correction states for each flow whether it
  continues an existing one. Flow IDs are part of the persisted format.
- Flows are not versioned on their own (ADR-0010). They have identity, not versions.
- Which flows can carry a purpose is a domain rule. The API exposes it; the frontend
  does not re-implement it (`docs/conventions.md`).
