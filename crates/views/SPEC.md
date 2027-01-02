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
- **The sign says what it is:** a position above zero is something the household has, one below
  zero is a **debt**. Each has its own sum, and together they are net worth. It goes by the
  position at the date, not by the kind of account: a mortgage is a debt until it is paid off,
  and a current account is one while it is overdrawn.
- An account says so if its latest checkpoint on or before the date has a difference. Later
  checkpoints do not count.

## In and out

What came in and went out over a period, grouped by purpose, counterparty or account, and how
that leads from the opening balance to the closing balance.

### In, out and what is between them

**In** is everything that came in, **out** everything that went out, refunds included. Nothing is
netted, so both are the same however the view is grouped. EUR 54.20 spent at Corner Grocer and
EUR 20.00 refunded is EUR 20.00 in and EUR 54.20 out.

### By purpose

The lines are netted per purpose, because the question is what something cost in the end: the
same two flows are EUR 34.20 of spending on groceries. A line with both says what it is made of
("20.00 in, 54.20 out"), and the view says how much was taken off on both sides, so that the lines
can be added up to in and out.

| Group | What is in it |
|---|---|
| Income | Purposes with more in than out |
| Spending | Purposes with more out than in |
| Netted to zero | Purposes whose in and out are equal. They show both, and never disappear |
| Unclassified | Flows without a purpose, in and out apart and never netted, so that it shows how much is left to classify |

- So a purpose can be income in one period and spending in another, or income for one member
  and spending for the household.
- Transfers and opening balances are in none of them.

### By counterparty, by account

Every flow that is in or out has one counterparty and one household account. Grouped by either,
nothing is netted and nothing is unclassified, so the lines add up to in and to out.

| Grouped by | Out | In |
|---|---|---|
| Counterparty | Who it went to | Who it came from |
| Account | Which account it went out of | Which account it came into |

A counterparty or an account with both has a line on each side. A landlord who gets the rent and
gives a present is not a cheaper landlord.

Whatever the grouping, each line opens into its flows, and each flow into its transaction.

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

### What became of the difference

In minus out is what the household gained, but not all of it can be spent: a mortgage
payment is neither in nor out, and the money is gone from the account. So the difference is
split where each position crosses zero:

in - out + between members = change in what the accounts hold + change in debt, paid off counting
as positive

- Each account counts from its opening figure, or from its opening balance if that lies
  within the period.
- In 5,000.00, out 3,000.00, and 800.00 moved to the mortgage: the mortgage is 800.00 lower and
  1,200.00 stayed in the accounts.
- A current account that goes from -200.00 to 500.00 paid off 200.00 of debt and holds 500.00 more.
- A debt that grew, through a loan paid out or interest charged to it, counts the other way:
  money that was borrowed.

### What the period cuts off

- **An account that is not tracked yet** when the period starts is left out of the opening
  figure, which names it. If its opening balance falls in the period, that has its line, and the
  figures still add up. The view says once that it is partial, not on every purpose.
- **A flow over an interval** counts in full if the period contains the whole interval.
  ([ADR-0009](../../docs/adr/0009-valid-time-intervals-for-aggregate-flows.md)) If it contains only part
  of it, the flow is left out. Its line in the grouping shown and the totals are partial and
  name it. How opening and closing still add up then is open (OQ-055).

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
