# Views

What the household sees of its data: the balance sheet, in and out over a period, and an
account's transactions. Views only read. They put together what
[Household](../household/SPEC.md), [Ledger](../ledger/SPEC.md) and
[Classification](../classification/SPEC.md) say, and store nothing.

Terms are in the [glossary](../../docs/glossary.md). Links to ADRs lead to reasons, not to
further rules. How a view looks is in the [design docs](../../docs/design/README.md).

**Nothing here is built yet.** S-012, S-013 and S-016 will build it.

## Rules for every view

- A view takes any date or any period. A period is two dates, and both count.
- It shows the current version of every fact, and no void ones. The backend can also answer
  **as known on** an earlier instant, from the versions recorded by then. The app does not
  offer that.
- Every view can show the household or one member.
- **A member's figures** are sums of their part of each flow, in whole cents
  ([Ledger, Per member](../ledger/SPEC.md#per-member)). So the members always add up to
  the household. A member's part of an account can differ by a few cents from their share of
  its balance.

### Honest figures

A figure is a value and what has to be said about it.
([ADR-0021](../../docs/adr/0021-figures-carry-flags.md))

| The figure is | When | Example |
|---|---|---|
| **Exact** | There is nothing to say | |
| **Approximate** | The date falls within the interval of a flow, before its last day | The balance on 15 Oct of an account with groceries of EUR 640.00 for all of October |
| **Partial** | Something that belongs in it is missing. It names what, and why | Net worth without a wallet that is not tracked yet |
| **Unknown** | It cannot be stated at all. Never shown as 0 | An account's balance before its first day |

- A figure can be approximate and partial at once.
- A total says everything its parts say. It leaves out an unknown part, is partial, and names
  that part.
- A member's figure says what the figure it is part of says.

## Balance sheet

Every registered account with its position at a date, and the **net worth**, which is their sum.

- An account that is not tracked at that date is unknown, and net worth names it. One without
  an opening balance says that it has no starting point.
- An account says so if its latest checkpoint on or before the date has a difference. Later
  checkpoints do not count.

## In and out

What came in and went out over a period, by purpose, and how that leads from the opening
balance to the closing balance.

### By purpose

In and out are netted per purpose:
EUR 54.20 spent on groceries and EUR 20.00 refunded is EUR 34.20 of spending on groceries.

| Group | What is in it |
|---|---|
| Income | Purposes with more in than out |
| Spending | Purposes with more out than in |
| Netted to zero | Purposes whose in and out are equal. They show both, and never disappear |
| Unclassified | Flows without a purpose, in and out apart and never netted, so that it shows how much is left to classify |

- So a purpose can be income in one period and spending in another, or income for one member
  and spending for the household.
- Transfers and opening balances are in none of them.
- Each line opens into its flows, and each flow into its transaction.

### From opening to closing

opening + opening balances + in - out + between members = closing

- **Opening** is the position at the end of the day before the period, **closing** at the end
  of its last day.
- **Opening balances** are those dated within the period. They have a line of their own,
  because they are neither in nor out.
- **Between members** is zero for the household, and adds up to zero over the members.

October 2026, with all accounts opened on 30 Sep:

| | Opening | In | Out | Between members | Closing |
|---|---|---|---|---|---|
| Alex | 2,000.00 | 3,000.00 | 300.00 | -500.00 | 4,200.00 |
| Sam | 2,000.00 | 2,500.00 | 300.00 | +500.00 | 4,700.00 |
| Household | 4,000.00 | 5,500.00 | 600.00 | 0.00 | 8,900.00 |

### What the period cuts off

- **An account that is not tracked yet** when the period starts is left out of the opening
  figure, which names it. If its opening balance falls in the period, that has its line, and the
  figures still add up. The view says once that it is partial, not on every purpose.
- **A flow over an interval** counts in full if the period contains the whole interval.
  ([ADR-0009](../../docs/adr/0009-valid-time-intervals-for-aggregate-flows.md)) If it contains only part
  of it, the flow is left out. Its purpose's line, or Unclassified, and the totals are partial
  and name it. How opening and closing still add up then is open (OQ-055).

## An account's transactions

What was recorded on one account over a period, by date.

- A transaction shows who the money came from or went to, its amount on this account, its
  purposes and its note. It opens to be corrected, voided, or given a purpose.
- Each day shows the position at its end. The order within a day changes no figure.
  Transactions with an occurred-at are ordered by it.
- A flow over an interval is listed on its last day and shows its interval. The positions from
  its first day until the day before its last are approximate.
- The opening balance is listed at its date. The days before it say that the account was not
  tracked.
- A checkpoint is listed at its date with its amount and its **difference**: the checkpoint minus
  the position on that date. Nothing is booked for a difference. It is worked out anew each
  time, so it goes once what was missing is recorded.

## Stories

S-012 (balance sheet), S-013 (in and out) and S-016 (an account's transactions). S-011 adds
the checkpoints.
