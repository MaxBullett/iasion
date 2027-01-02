# Structure

How the app fits together: its places, what each one answers, and how to get around. Part of
the design system ([README](README.md)). How a single view is built is in
[patterns.md](patterns.md).

**Not built yet.** Today everything is on one page. The places are decided; what holds a form
and how the Overview looks are tried in mockups first
([OQ-048](../open-questions.md#oq-048-what-holds-a-form),
[OQ-049](../open-questions.md#oq-049-the-app-shell)).

## Look up or enter

People open Iasion either to look something up or to enter something.

- What you look up has a **place**, named after the question it answers and not after what the
  database holds.
- Entering is an **action**. It starts from wherever you are and brings you back there.

## The places

| Place | Question | In R1 | Later |
|---|---|---|---|
| **Overview** | Where do we stand? | Net worth today, what was recorded lately, what needs a look | The weeks ahead, findings of checks |
| **Accounts** | What do we have? | Every account's balance and net worth at a date; each account with its transactions and checkpoints | Loans, investments, property |
| **In and out** | What happened? | Money in and out over a period, by purpose, for the household or a member | Budgets, how fair the split is, a tax year with an export |
| **Plan** | What could happen? | Not there | Repeating flows, contracts, scenarios, comparing choices |

- The app opens on the Overview.
- Plan appears once it has something in it. With it there are four places, the most a phone's tab
  bar takes ([Navigation](components.md#navigation)). Whatever comes next goes into one of them.
- **Household** is not a place. It holds what is set up once and rarely changed, so it is a menu
  at the top: members, counterparties, purposes, currency and time zone, later the checks.

## The map

```
[Record]                  on every page

Overview                  /
Accounts                  /accounts
  Register an account
  One account             /accounts/<id>
    One transaction       /transactions/<id>       correct, void, assign purposes
    Import a statement    /accounts/<id>/import
In and out                /in-and-out
  One purpose             /in-and-out/<purpose>    the transactions behind it
Plan                      /plan                    later

Household                 a menu
  Members                 /household/members
  Counterparties          /household/counterparties
  Purposes                /household/purposes
  Settings                /household/settings      currency, time zone
  Checks                  /household/checks        later
```

- Every page has an address, so back, reload and a link to it work. What a page shows, such as its
  date, period and member, is in the address too.
- Before first setup, the app shows only first setup.

## The Overview

It answers its question without a choice to make first: always today, always the household. It
has no controls. Another date or one member is a question for Accounts or In and out, and each
part leads to the page behind it.

1. **Net worth**, with what has to be said about it
   ([Honest figures](patterns.md#honest-figures)). Opens Accounts.
2. **To check**: an unexplained checkpoint difference, flows without a purpose, an account
   without a starting point. Each says what to do about it. Left out when there is nothing.
3. **Recorded lately**, by any member, with who recorded it. Opens the transaction.

In an empty household it says what to do first: register an account.

## In and out

- **Period:** a month, a quarter, a year, or any two dates. It opens on the current month. The
  arrows move by the length chosen; with own dates, by as many days as those cover.
- **Whose:** the household, or one member's part.
- **By:** purpose, counterparty or account. In and out at the top stay the same; only the
  lines and the chart change ([Views](../../crates/views/SPEC.md#in-and-out)).
- **Views:** the same figures can be looked at in more than one way. A toggle above them
  switches, and the device remembers the choice. Period, member and grouping stay as they are.

| View | Shows | Starts with it |
|---|---|---|
| **Chart** | The [Sankey](charts.md#in-and-out-the-sankey), with the list below it | Desktop |
| **List** | The lines, each with a bar for its size | Phone |
| Between accounts, later | A graph of the accounts, joined by what went between them (A2.8) | |

Both views exist on every device. In, out and how they lead from the opening to the closing
figure are the same in each and stay outside the toggle.

- Picking a period pushes the page down instead of covering it, so its effect is visible.
- If nothing was tracked in the first part of the period, the figures say from which day they
  count ("Counted from 1 Dec only"), in the attention colour. One account missing among others is
  only "Partial".
- An empty period offers the way to one that has something.
- On phone, grouping and view share one row, the view as icons with names for screen readers.

## Two ways to enter

| | Record | Import a statement |
|---|---|---|
| For | One flow as it happens, mostly on a phone | Catching up on many, mostly at a desk |
| Starts from | Every page | One account, with its bank's export |
| Account | Asked, starting with the one used last | Set |
| Date | Today | From the statement |
| Ends with | The flow saved | The statement's closing balance, which becomes a checkpoint. It fits, or the difference is shown |

### Importing a statement

Iasion knows no bank by name. The first file of an account asks **what is in which column**: day,
amount, counterparty, description. The columns are guessed from what is in them, and some
lines are shown as they will be read, with money in among them if the file has any, so that a
wrong sign shows. A column that cannot be read as what it is meant to be
says so and blocks the way on. The answer is kept for the account, so the next file goes
straight to the review, where it can still be changed.

Nothing is recorded until every line has been seen and every unclear one decided. The bank's
closing balance is entered by hand where the file has none. Ours is next to it throughout
and follows each decision. That both are equal does not prove every decision: a flow moved to the
wrong account gives the same balance here.

1. **To decide** comes first: what almost matches. It reads like a merge conflict: the
   statement's line on the left, our flow on the right, and what differs as the heading ("Same
   amount, one day apart"). The choices are always the same and in that order: **Use
   statement**, **Keep both**, **Use ours**. Under them it says what the choice does.
2. A flow of ours that is **not on the statement** is there too, in the same order:
   **Void**, **Change account**, **Keep as is**. "Change account" then asks
   which one, in a field that can be searched, and shows what it does to that account's balance.
   Next to it stands which days the file covers, and how that is known.
3. A line whose **counterparty cannot be guessed** is the last thing to decide.
4. **Other lines** are one list by date. Each has **Record** and **Skip**. A line that matches a
   recorded flow starts on Skip and says which flow it matches, so a wrong match can be
   overruled. All others start on Record, with a guessed counterparty and purpose.

- Each decision is one toggle with all its choices visible. None of the first two kinds is
  made in advance.
- The button says what it will do: "Record 4 flows, correct 2".
- At the end, every change is listed, with the way to the account. The whole import can be undone
  at once.

## What needs a look

Iasion has opinions, and each one shows what it rests on ([README](README.md#principles)). A
**check** looks at the household's facts and reports a **finding** when something stands out. In
R1 there are only the fixed ones under To check. Later:

- An opinion rests on one of three things: a budget or target the household set, its own history,
  or a default we ship, which has a source and can be changed.
- A finding says what stands out and by how much: "Eating out is EUR 330 this month. It is
  usually EUR 150 to 220."
- "Usually" is a range that is wider the less there is to go by, so with little history nothing
  stands out. A finding also has to be above a minimum amount.
- A finding appears on the Overview and where it belongs, such as at its purpose in In and out.
  "Why am I seeing this?" shows what it rests on, and changes it or turns it off.
- **Household: Checks** lists every check, also those turned off: on or off, its settings, and
  what it found last.
- Each check is a module in the backend that declares what it needs, its settings with their
  defaults, and its findings. The Overview, the places and the list all draw from that, so
  a new check needs no new page. The shared interface comes after two or three real checks.

## Where today's page goes

| Today | Then |
|---|---|
| Who is signed in, time zone, currency | Household: Settings |
| Members, Counterparties | Household |
| Accounts, starting points | Accounts |
| Record a flow | Record, on every page |
| Last recorded | Under the form for your own entries, and on the Overview for everyone's |
