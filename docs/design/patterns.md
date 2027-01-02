# Patterns

How views are put together. Part of the design system ([README](README.md)).

## A view

Every view has the same order, top to bottom:

1. **Title and controls.** The `title` on the left; the controls that change what the
   view shows on the right: the as-of Stepper for a date; for a period its Stepper, and a
   Segmented control for the member. On phone they stack under the title, full width.
2. **The main thing.** One Figure (size l) or one chart: the answer to the view's
   question. Its markers (pills) and one sentence of context sit directly under it.
3. **Supporting figures.** At most three Figures of size m in a row (for example in,
   out and their difference), or a Member split.
4. **Detail.** One `surface` holding the table or list behind the main thing. Rows open
   what they show.
5. **To check.** A side column on desktop, a section after the main thing on phone:
   Notices for what deserves a look, each with what to do about it.

Not every view has every part, but none adds a second main thing.

## Information or action

- Information: a Pill, plain text, or a Figure. Never clickable, never hovered.
- Action: a Button (primary in `signal` once per view, secondary for the rest) or an
  action link underlined in `signal`.
- A row that opens something is a link: the whole row is the target and it ends in a
  chevron.
- A pill inside a clickable row is fine: the row is the action, the pill describes it.

## Honest figures

Figure flags follow [ADR-0021](../adr/0021-figures-carry-flags.md); the backend reports
them and the frontend shows them, never decides them.

| State | How it shows | Example |
|---|---|---|
| Approximate | "≈ " before the amount in `ink-3`, and an `info` pill "Approximate" where the figure is the main one | a position whose as-of date falls inside an aggregate flow's interval |
| Unknown | the word "unknown" in `info` instead of a number, never 0 | an account's position before its opening balance |
| Partial | an `info` pill "Partial" naming what is missing, and a sentence | net worth without an account that is not tracked yet |
| Checkpoint difference | an `attention` pill with the amount, and a Notice | a checkpoint shows 12.00 more than the derived position |
| Unclassified | its own hatched band or row, never folded into a purpose | flows without a purpose in In and out |

Totals that include an approximate or partial amount are approximate or partial too.

## Validation

Three levels, decided by the backend and shown where the input is:

| Level | Token | Can save | Shows |
|---|---|---|---|
| Rejected | `error` | No | 2px `error` border on the field, an icon and a message with the actual values and what is needed |
| Warned | `attention` | Yes, after a look | an icon and a message under the field; saving stays possible |
| Noted | `info` | Yes | an icon and a message under the field |

- The API is asked on save. Asking as soon as a field is complete, e.g. for a date before
  tracking starts, is wanted but not built.
- Keep what was typed when something is rejected; never clear a field.
- One message per field, the most severe first. A failure of the whole request (the
  server refused it or cannot be reached) sits above the save button, in an Error box.
- Example, rejected: "Ownership shares add up to 90%. They must add up to 100%."
  Warned: "A party named “ACME GmbH” exists already. Add another one anyway?"

## Entering data

- Ask only what applies: a question whose answer is already settled is not shown,
  e.g. the ownership shares of an account with one owner. It appears once it matters.
- Defaults: today's date, the account used last. Amounts are entered without a sign;
  the direction comes from what is recorded: money in or money out, a move between the
  household's accounts being money out, chosen in one form.
- Dates are typed into a date field that reads "30.9", "30 Sep" or "yesterday" and
  shows what it read; a calendar beside it covers the dates near today.
- Amount fields right-align, use tabular figures and the number pad on phone
  (`inputmode="decimal"`), and show the currency as a suffix. Defaults, examples and
  refusals have the currency's decimals: "like 3800.00" in euros, "like 3800" in yen.
- Amounts are read with "." or "," for decimals, whichever was typed, since a phone may
  offer only one:
  - With both, the last one is for decimals. One that is repeated is for thousands.
  - A single one with three digits after it is for thousands ("1.200" is 1,200.00), unless
    it cannot be: "0.500" and "2450.000" are refused, as the euro has no third decimal.
  - With any other number of digits after it, it is for decimals: "12,50".
  - In a currency with three decimals, "1.200" and "1,200" can each be either, so "." is for
    decimals and "," for thousands, as amounts are shown.
- Desktop: everything reachable by keyboard; Enter saves, Escape closes.
- Phone: one column, controls `control-lg`, the primary button at the bottom within
  thumb reach.
- A draft survives a failed save and a dropped connection.
- Recording a flow asks what is recorded first and shows its fields once chosen. It
  keeps the form after a save: every field goes back to its default, the form folds back
  to the choice with focus on it, Record says "Recorded" for a moment, and what was
  saved appears as a recent entry under the form.
- Nothing moves while you type or leave a field: every control that can carry a
  message keeps one line for it, whether it says anything or not, so a date field's
  reading or a refusal fills room that was there. A button that moves
  between press and release loses the click.

### First setup

Asks for "Your name", "Time zone", filled in from the browser, and "Currency", a combobox with
nothing chosen: the browser does not know it, and a wrong guess is easily passed over. A currency
is written "Japanese yen (JPY)", its name first, so that typing either finds it.

### The household's currency

The page shows it under the time zone, with a pencil that opens "Change currency", as long as no
account has a starting point. A flow needs one, so then no amount counts
([Household](../../crates/household/SPEC.md#changing-the-currency)).

- "Change currency" is disabled until another one is chosen.
- Changed by someone else meanwhile: as any conflict (components.md, Dialog).
- An amount recorded meanwhile: "An amount has been recorded, so the currency can no longer
  change.", with "Close".
- A page left open since before a change still sends the old currency, which is refused: "The
  household now counts in Japanese yen (JPY). Reload the page to go on."

### The flow form

One form records every flow. It is for one flow and an optional fee, which is a second flow. A
transaction with others, recorded through the API, needs a form of its own, so its recent entry
has no pencil.

"Recording" is a toggle group with nothing chosen at first, nor after a save: a direction left
over from the last entry would book the next one the wrong way round.

| Option | Help text |
|---|---|
| Money in | "Arriving from a counterparty." |
| Money out | "Leaving one of your accounts, to a counterparty or to another of your accounts." |

A move between the household's accounts is entered only as money out, so there is one way to
enter it.

| Label | Control | Money in | Money out |
|---|---|---|---|
| Account | Account combobox | Where it arrives | Where it leaves |
| From | Combobox | Counterparties | Not shown |
| To | Combobox | Not shown | Counterparties, then tracked accounts, in two groups |
| When | Date field | A date or an interval | A date or an interval |
| Amount | Amount | What arrives | What arrives at To |
| Fee | Amount | Not shown | Optional; empty is no fee |
| Charged by | Combobox | Not shown | Institutions, once a fee is entered. Starts with the account's institution |
| Note | Text | Optional | Optional |

- Switching between the two keeps what both have.
- A minus sign in an amount is rejected at the field.
- After a save, every field goes back to its default, and none keeps the last entry's value but
  the account. A value carried over is easy to miss and books the next line wrong.
- That only institutions charge a fee is this form's choice, to keep the list short. The backend
  takes any counterparty.

### The counterparty form

"Kind" is a toggle group with a help text for each option, since a bank is a legal entity too:

| Option | Help text |
|---|---|
| Natural person | "A person, such as a friend or a landlord." |
| Legal entity | "A company or association that is not a bank, such as a shop or an employer." |
| Institution | "A bank or other provider that holds accounts or handles payments." |
| Public body | "A government office or authority, such as the tax office." |
| Aggregate | "Stands in for many small counterparties, such as grocery merchants." |

### The starting point form

- "Start tracking" offers "From a day" and "Later". From a day asks for "First day", today by
  default, and "Balance at its start", zero by default.
- An account says "Tracked from Thu 1 Oct 2026, starting at EUR 2,450.00", or "No starting
  point".
- Its pencil opens the same form. "Later" removes the starting point, without asking again, since
  a new one can be recorded. Once the account has a flow, "Start tracking" is not shown.
- There is no trash can on this line. It would read as removing the account.

## Empty, loading and error

- **Empty:** say what will be here and how to add the first one, with the primary
  button: "No accounts yet. Register the first one to see the balance sheet." Never an
  empty table.
- **Loading:** skeletons in the shape of what is coming, no spinners for content. They
  stop pulsing under reduced motion.
- **Error loading:** an Error box with what failed and a "Try again" button. Keep
  whatever was already shown.

## Phone

- One column, gutter `space-4`, sections `space-5` apart.
- Navigation moves to a tab bar at the bottom; the primary action stays in the header.
- Tables become lists of List rows; the per-member columns move into the Member split
  or the detail view.
- Charts turn to fit: the In and out chart runs top to bottom, with its values in the
  list below it.
