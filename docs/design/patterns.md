# Patterns

How views are put together. Part of the design system ([README](README.md)).

## A view

Every view has the same order, top to bottom:

1. **Title and controls.** The `title` on the left; the controls that change what the
   view shows on the right: the as-of Stepper for a date, period and member Segmented
   controls for a period. On phone they stack under the title, full width.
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
  household's accounts being money out, chosen in one form (ADR-0060, ADR-0072).
- Dates are typed into a date field that reads "30.9", "30 Sep" or "yesterday" and
  shows what it read; a calendar beside it covers the dates near today.
- Amount fields right-align, use tabular figures and the number pad on phone
  (`inputmode="decimal"`), and show the currency as a suffix.
- Desktop: everything reachable by keyboard; Enter saves, Escape closes.
- Phone: one column, controls `control-lg`, the primary button at the bottom within
  thumb reach.
- A draft survives a failed save and a dropped connection.
- Recording a flow asks what is recorded first and shows its fields once chosen. It
  keeps the form after a save: every field goes back to its default, the form folds back
  to the choice with focus on it, Record says "Recorded" for a moment, and what was
  saved appears as a recent entry under the form (ADR-0059, ADR-0073, ADR-0074).
- Nothing moves while you type or leave a field: every control that can carry a
  message keeps one line for it, whether it says anything or not, so a date field's
  reading or a refusal fills room that was there (ADR-0062). A button that moves
  between press and release loses the click.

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
