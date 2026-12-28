# S-010: Assign a purpose to a flow

- Task: A1.7 Classify
- Release: R1
- Rules:
  - [Classification: assignments](../../crates/classification/SPEC.md#assignments)

As a household member, I want to assign a purpose to a flow, so that I can see where money
goes.

## Acceptance criteria

- Given spending of EUR 54.20 at Corner Grocer and the purpose "Groceries", when I assign
  it, then the assignment is on that flow and has provenance: assigned by me, confirmed,
  with confidence certain.
- Given a payment of EUR 80.00 from the joint current account to Corner Grocer, recorded
  as two flows of EUR 50.00 and EUR 30.00, when I assign "Groceries" to the first and
  "Household goods" to the second, then each flow has its own purpose.
- Given a cash withdrawal with a EUR 2.00 fee (S-007), when I assign the purpose "Bank
  fees", then it is on the flow of EUR 2.00 to Example Bank.
- Given the aggregate flow of EUR 640.00 (S-006), when I assign "Groceries", then the
  assignment is on that flow.
- Given a flow between two household accounts, or one from or to a system party, when I
  assign a purpose to it, then it is rejected with a typed error.
- Given a flow that can carry a purpose and has none, when I view in and out, then it
  appears under "Unclassified", never dropped.
- Given a flow with a purpose, when I change the purpose, then the previous assignment is
  kept with its recorded time.
- Given a flow with a purpose, when I correct its amount (S-008), then the flow keeps its
  purpose.
- Given a flow with a purpose, when a correction splits it in two, then one part keeps the
  purpose and the other appears under "Unclassified".
- Given a flow with a purpose, when a correction removes the flow or the transaction is
  voided, then the assignment is no longer current and is still stored.
- Given a flow with a purpose, when a correction makes it a transfer, then I am warned
  before saving, and afterwards the assignment is no longer current and is still stored.
- Given a flow with a purpose, when I remove the purpose, then the flow appears under
  "Unclassified" and the previous assignment is kept with its recorded time.
