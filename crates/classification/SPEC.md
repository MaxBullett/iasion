# Classification

What flows were for: the household's purposes, and which flow has which.

Refers to Ledger's flows by ID, and Views build on it. Terms are in the
[glossary](../../docs/glossary.md). Links to ADRs lead to reasons, not to further rules.

**Nothing here is built yet.** S-009 and S-010 will build it, and S-015 the voiding of purposes.

## Purposes

A purpose is what the household calls a reason for money to move, such as "Groceries" or
"Rent". Members create them. None come with the app.

- **Names** are stored trimmed, are never empty, and are compared ignoring case, like a
  [party's](../household/SPEC.md#names).
- Unlike a party's, a purpose's name is unique. Creating or renaming one to another purpose's
  name is rejected, not warned about: it would merge the two.
- Changing only the case of a name is allowed. The name of a voided purpose can be used again.
- Renaming keeps every assignment, for all dates.
- A purpose can be voided only while no flow currently has it.

## Assignments

An assignment gives one flow one purpose.
([ADR-0016](../../docs/adr/0016-purposes-on-counterparty-flows.md))

- Only a flow that is in or out can have one. A transfer or an opening balance cannot, and
  assigning one is rejected. Ledger says which flows can.
- A flow has one purpose at most. A payment for two purposes is recorded as two flows with the
  same sides: EUR 80.00 at Corner Grocer as 50.00 for groceries and 30.00 for household goods.
- The fee on a withdrawal is a flow of its own, so it has a purpose of its own.
- A flow over an interval has one purpose, like any other.
- A flow that can have a purpose and has none is **Unclassified**. Views show it as such and
  never leave it out.
- A flow's purpose can be changed or removed. What it was before stays stored.
- Every assignment says where it came from. One made by a member is assigned by that member,
  confirmed, and certain. Suggestions with less confidence come later.

### When a transaction is corrected or voided

An assignment follows its flow. It never stands in the way of a correction.

| The correction | The purpose |
|---|---|
| Changes the amount, date, note, account, counterparty or direction | Stays |
| Splits a flow in two | Stays on the flow that continues the old one. The other is Unclassified |
| Makes the flow a transfer | Ends |
| Removes the flow, or the transaction is voided | Ends |

- An assignment that ended is no longer current, and stays stored.
- Before a correction that ends one is saved, the member is warned. The API says which would
  end, so that the rule stays in the backend.
- Whether a purpose comes back when its flow can have one again is open (OQ-054).

## Storage

PostgreSQL schema `classification`, which only this crate reads and writes. It exists, without
tables. Purposes and assignments will be stored as versions, like every fact.
([ADR-0033](../../docs/adr/0033-persistence-postgresql-versioned-facts.md))

## Stories

S-009, S-010, and S-015 for purposes.
