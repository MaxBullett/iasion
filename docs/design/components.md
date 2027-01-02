# Components

The guidelines per component. Part of the design system ([README](README.md)).

Each component is a Vue component `Ui<Name>` in `web/src/ui/`, styled only in its own
scoped style from the tokens; views compose them and add layout only. Class names are
internal; tests select by role and accessible name (ADR-0053, decision 7). A component
is built with the first story that needs it, following its section here.

| Component | In `web/src/ui/` |
|---|---|
| Button | `UiButton` |
| Field | `UiField` |
| Toggle group | `UiToggleGroup` |
| Combobox | `UiCombobox` |
| Dialog | `UiDialog` |
| Ownership split | `UiOwnershipSplit` |
| Error box (States) | `UiErrorBox` |
| Pill | `UiPill` |
| Date field | `UiDateField`, its calendar `UiDateCalendar` |
| Recent entries | `UiRecentEntries` |
| Figure, Table, List row, Notice, Member split, Navigation, Segmented control, Stepper, Empty and Loading (States), Flow chart | not yet |

## Button

Buttons start an action; they are the only rounded rectangles that are filled or
outlined, so anything shaped like this can be pressed.

Use:

- Primary: the one main action of a view or form, in `signal` with `on-signal` text.
  One per view.
- Secondary: every other action, `surface-2` with a `control` border.
- Icon-only: square, with an `aria-label` ("Previous day").
- The buttons that end a form or a dialog (`UiActions`): at its right edge on desktop, the
  primary one last; stacked at full width on phone, the primary one on top. `space-6`
  below what they end, each at least 7rem wide, at most two. The same on the page and in a
  dialog.
- Row actions: a pencil that corrects the row's fact and a trash can that voids it, in
  that order at the row's end, icon-only, 44px square on every screen, `space-1` apart. The icon in `ink-2`, never `error`. Always visible, not on hover only. The
  `aria-label` names the fact ("Correct EUR 54.20 to Corner Grocer, Wed 14 Oct 2026"); a
  tooltip on hover and focus says only the act ("Correct"), as the row says the rest. What
  can be done with a line in a list, icon or button, is at its right edge, icons in one
  column across lists; a button wraps to full width on phone.
- Large (`control-lg`): on phone, and for the save button of a form.
- A form's save button says what its request is doing: while it runs ("Recording…"),
  and for about two seconds after it succeeds, with a check ("Recorded"), or until the
  next entry starts. In both it
  takes the secondary look and cannot be pressed, and it keeps one width throughout.
- Action link: an action inside text or a list, underlined in `signal`, when a button
  would be too heavy ("Show 25 Oct"). Every `<a>` looks like this by default.

Provide:

- A `<button type="button">` (or `type="submit"` in a form), or an `<a href>` when it
  navigates. Never a clickable `div`.
- A label that says what happens: "Record", "Assign purposes", not "OK" or "Submit".
- An inline icon before the label only where it helps recognition (plus for Record).

Don't:

- Two primary buttons in one view.
- A pill or a coloured word that behaves like a button.
- Disabled without a reason: say nearby why it can't be pressed yet, unless it is obvious,
  as in a correction in which nothing differs yet.

## Field

A field takes one value, with its label above and at most one message below, at one of
the three validation levels ([patterns.md](patterns.md), Validation).

Use:

- Every field is `control-lg` tall on every screen.
- One line kept under the control for the message, `space-1` below it, whether there
  is a message or not; it grows only for text longer than a line.
- While it holds something, a button at its end, inside the border, that empties it and
  puts the focus in the field ("Clear amount"). Its room is kept, so the text does not
  move, and Tab goes past it.
- Amounts: right-aligned, tabular figures, `inputmode="decimal"`, the currency as a
  suffix. Left, or on Enter, the field shows how it read what was typed: "1,200.00" for
  "1.200" in euros. What it cannot read or refuses stays as typed.
- An amount that can be below zero, such as a starting balance, has a ± button at its start that
  sets or removes the minus, because a phone's number pad may have none. **Not built yet.** Its
  help text says "What you owe has a minus."
- Rejected: a 2px `error` border, the error icon and a message with the actual values
  and what is needed; `aria-invalid="true"`.
- Warned: the warning icon and a message; saving stays possible.
- Noted: the info icon and a message.
- Help text only when the label alone leaves a real question, in the message line
  while there is no message ("0.00 for a new account", "0" in yen), `ink-2`.

Provide:

- A visible label tied to the input, and `aria-describedby` pointing at the message.
- The level and message from the API's answer (patterns.md, Validation).

Don't:

- Clear a field that was rejected.
- Show more than one message per field; show the most severe.
- Use placeholder text instead of a label.

## Pill

A pill states a fact about something next to it; it is information, never an action,
which is why it alone is fully round.

Use:

- Info: honest-figure markers and notes: "Approximate", "Partial", "Not tracked yet",
  "Unclassified".
- Attention: something deserves a look: "Difference 12.00", "Name exists already". With
  the warning icon.
- Error: rejected input, in summaries of a form. With the error icon.
- Neutral (`ink-2` on `surface-2`): a plain property: "One aggregate flow".

Provide:

- A `<span>` with a short phrase, at most about five words. Specifics go in the text
  beside it or in a Notice.
- An icon only for attention and error.

Don't:

- Make a pill clickable or give it hover. If the reader should act, add a button or a
  link next to it.
- Use a pill for a count or a figure that matters on its own; use a Figure.

## Figure

A figure is a labelled amount: the label above, the amount with its unit, and any
markers that qualify it.

Use:

- Size l: the one main figure of a view (`figure-l`). One per view.
- Size m: up to three summary figures in a row (`figure-m`); smaller on phone.
- Approximate: "≈ " in `ink-3` before the amount, and an "Approximate" info pill when it
  is the main figure.
- Unknown: the word "unknown" in `info` instead of an amount. Never show 0 for unknown.
- Partial: an info pill naming what is missing, and one sentence in `ink-2`
  explaining it.

Provide:

- The label, the formatted amount (two decimals, grouped thousands) and the unit once.
- The flags the backend reports; the frontend never decides that a figure is
  approximate.

Don't:

- Colour an amount by whether it is good or bad.
- Put two large figures in one view.

## Table

A table lists the detail behind a view's main figure, on the view's one `surface`.

Use:

- The first column names the row (`th scope="row"`), as a link when the row opens
  something, with a secondary line in the `label` style.
- Amounts right-aligned and tabular, bold for the main column, `ink-2` for breakdowns
  such as per member.
- A status column holds pills; leave a cell empty when there is nothing to say.
- A `tfoot` total row at the figure weight. A total that includes an approximate amount
  is approximate.
- The currency once, in the footer or the column header.
- `line` hairlines between rows.

Provide:

- Column headers (`th scope="col"`), rows, and the totals as the backend computed them.

Don't:

- Zebra stripes or vertical rules.
- Put a table on phone; use List rows.

## List row

A list row is one item of a phone list: its name, a secondary line, the amount, and a
chevron because the whole row opens it.

Use:

- On phone instead of a table. At least 48px tall; the whole row is the link.
- One amount per row, the one the view is about. Breakdowns go into the detail view.
- A pill may sit in the secondary line or under the amount.

Provide:

- An `<a href>` with the name, the secondary line and the formatted amount.

Don't:

- Put buttons inside a row; the row is the action.

## Notice

A notice is one item of a "To check" list: what deserves a look, where, why, and what
to do about it.

Use:

- In the side column on desktop, as a section after the main figure on phone (there
  each notice is a tappable row on `surface`).
- Order by level: attention first, then info.
- The heading is "To check" with the count.

Provide:

- A pill naming the kind, the subject (account, purpose), one sentence with the
  specifics, and the action as a secondary button or an action link, if there is one.

Don't:

- List rejected input here; that belongs at the field.
- Show the list when it is empty; leave the section out.

## Member split

A member split shows how a household figure divides between the members, as a bar with
each member's amount named under it.

Use:

- Under a household figure, at most the width of the main column.
- Members in `member-1` and `member-2`, told apart by lightness; the names and amounts
  are always in text.
- Each member's share of the bar is a runtime value, set through a `:style` object as a
  custom property (ADR-0053, decision 9).

Provide:

- Each member's share as computed by the backend (attribution is a domain rule, never
  done in the frontend), and an `aria-label` on the bar.

Don't:

- Use it for more than the household's members, or for anything that doesn't add up to
  the figure above it.

## Navigation

Navigation moves between views: a top bar on desktop, a tab bar at the bottom on phone.

Use:

- Desktop: the mark and name, the views as items, then the primary action ("Record") at
  the right.
- Phone: the header keeps the mark and the primary action; the views move to the tab
  bar, at most four, each with an icon above its label.
- The current view has `aria-current="page"`: `surface-2` fill, bold `ink`.
- Household, which is no view but what is set up once, is a menu at the top on both
  ([structure.md](structure.md#the-places)).

Provide:

- `<nav>` with an `aria-label`, links to the views.

Don't:

- Hide views behind a menu on desktop.
- Put more than four items in the tab bar.

## Segmented control

A segmented control picks one of two to five views of the same content, such as the
period length or whose figures to show.

Use:

- Two to five short options, all visible. More than five: a select.
- Segments are `control-sm` tall on desktop. The selected segment inverts: `ink` fill
  with `bg` text.
- On phone it spans the full width, with segments of equal size.

Provide:

- A container with `role="group"` and an `aria-label` ("Whose view").
- Buttons with `aria-pressed="true"` on exactly one.

Don't:

- Use it to start an action; it only changes what is shown.
- Use it to enter a value in a form; that is a toggle group.

## Toggle group

A toggle group picks one value of a few fixed ones in a form, all visible, such as the
kind of a party. It is a field: the value is entered, not a view switched.

Use:

- Two to five options that do not change, for a field that needs a value. A list that
  grows, or more than five options: a combobox.
- Nothing chosen at first unless one value is right nearly every time: a default
  nobody looks at stays wrong unnoticed.
- Joined segments of equal width, filling the row, where they fit; `control-lg` tall,
  text at label size; in a container narrower than 34rem the options stack full width,
  apart, at body
  size. The chosen option inverts: `ink` fill with `bg` text.
- Rejected (nothing chosen): a 2px `error` outline around the row, or a 2px `error`
  border on each option when stacked, and the field's message below.
- Help text, in `ink-2` at label size below the options, only where an option's label
  leaves a real question about what choosing it means: "From a day" says that earlier
  transactions are left out. It follows the chosen option and comes before the
  message. Both sit in the line kept under the options, as on a field, which
  is as tall as the longest of the help texts at this width, so choosing moves nothing.

Provide:

- A visible label, and a container with `role="radiogroup"` labelled by it, with
  `aria-invalid` and `aria-describedby` for the help text and the message.
- Real radio inputs with one shared `name`, each covering its option invisibly, so that
  arrow keys move the choice and a click anywhere on the option chooses it.

Don't:

- Use it to switch what a view shows; that is a segmented control.
- Preselect a value to save a click when the value matters later.

## Combobox

A combobox picks one value, or several, from a list that grows, such as parties,
filtered by what is typed. It is a field.

Use:

- More than five options, or options the household adds to: owners, an institution.
- `control-lg` tall, the width of its column, label above and at most one message
  below in the line kept for it, as on a field. Rejected: a 2px `error` border.
- Several values: each chosen one is a chip in the field, `surface-2`, with a button to
  remove it; chosen values leave the list. One value: its name in the field, with a
  button to clear it, so that an empty field means none ("Institution" of a cash
  wallet).
- When the value may not exist yet, a last option that creates it ("New member…",
  "New institution…") in a Dialog that starts with what was typed.
- The list opens on a click, on typing or on the down arrow, below the field, at most
  16rem tall; the active option is on `surface-2`.
- Options of more than one kind in groups, each under a heading in `ink-2` at label
  size, with a line between groups: money out's To lists "Counterparties", then "Your
  accounts". Groups keep the order given; typing filters within them, and a
  group with no match is left out. The create option then ends the group of what it
  creates ("New counterparty…" after the counterparties, before the accounts), so a long
  list never buries it; that group stays, with only it, when nothing in it matches. The
  arrow keys follow the order shown.

Provide:

- The WAI-ARIA combobox pattern: an input with `role="combobox"`, labelled by the
  visible label, with `aria-expanded`, `aria-controls` and `aria-activedescendant`;
  a `role="listbox"` of `role="option"` items, grouped in `role="group"` lists
  labelled by their heading where there are groups. Focus stays in the input: the arrow
  keys move the active option, Enter picks it, Escape closes the list, Backspace in an
  empty field removes the last chip.
- Buttons named after what they do to which value ("Remove Alex", "Clear
  institution").

Don't:

- Use it for two to five fixed options; that is a toggle group.
- Put a placeholder in the field instead of the label.

## Date field

A date field takes a date, or an interval of dates, as typed text and shows how it
reads it, with a calendar beside it for the dates near today. It is a field.

Use:

- Every date and interval of dates a person enters; never `<input type="date">`.
- A text input, `control-lg` tall, the label above and at most one message below, as on
  a field.
- The button that empties it inside the field, as on every field; the calendar's button
  stays outside, beside it.
- While typing, the reading below in `ink-2`: "Wed 30 Sep 2026", or "Thu 1 Oct – Sat
  31 Oct 2026 · 31 days" for an interval. It sits in the line kept for the message,
  as on every field; a message replaces it, so nothing below moves as the
  reading appears and goes.
- On leaving the field or on Enter, the text becomes the reading ("Tue 15 Dec 2026")
  and the reading below goes. Nothing is shown beside it: the weekday and date say
  which day it is.
- The latest date is today, in the household's time zone. It decides what a missing year means and which calendar
  days are disabled; rejecting a later date is the API's answer.
- Where a flow is entered, today as the default (patterns.md, Entering data). That
  field is an interval field labelled "When": one date is an individual flow, an
  interval an aggregate one.
- An interval field holds the hint "A date, or a period like “oct”" in its line until
  something is typed or picked.

It reads (English, any case; a name may be shortened to its first three letters or
more: "sep", "sept", "september"):

- **Numbers, day first:** "30.9", "30/9", "30-9", "30 9", "01.09", with any of these
  separators and no leading zeros needed. "30.9.25" and "30.9.2025" with a year. A
  four-digit year in front is ISO: "2026-09-30".
- **Names:** a day and a month name in either order, with or without a year: "30 sep",
  "sep 30", "30 september 2025", "30 sep 25". Beside a month name, one or two digits
  are the day and four the year; with two numbers, the first is the day.
- **Words:** "today", "yesterday", "tomorrow" (read, then refused as after today), and a
  weekday name: "fri", "friday". A weekday before a date is checked against it, never
  used to pick another date: "Tue 15 Dec 2026".
- **A missing year** (and a two-digit year, and a weekday) means the latest matching
  date on or before the latest date: on Tue 15 Dec 2026, "30.12" is 30 Dec 2025, "fri"
  is Fri 11 Dec, "tue" is today and "1.1.99" is 1 Jan 1999.
- **Intervals,** in an interval field only: a month ("oct", "oct 2025") is the whole
  month; a year alone ("2025") the whole year; two dates joined by "to", "–" or a
  hyphen with spaces around it ("1.10 to 15.10", "1.10 - 15.10") a start and an end;
  one date is one day. Either end takes what it leaves out from the other: "1 to 15
  oct", "1.10 to 15"; a start without a year takes the end's, so an interval across
  the new year needs the start's year: "1.12.25 to 15.1". A month as the start is its
  first day and as the end its last: "sep to nov". Both ends count. A start followed
  by a joining word and nothing after it is that one day: "1.10 to ".

It rejects, saying what to type instead:

- Nothing typed, on saving: "Enter a date."
- What it cannot read, a day alone ("15") included: "Can't read “xyz” as a date. Try
  30.9 or 30 Sep."
- A date that does not exist: "September has 30 days.", "February 2025 has 28 days.",
  "February has 28 or 29 days." without a year. Never rolled over to 1 Oct. Beyond any
  month: "No month has 32 days.", "Days start at 1.", "There are only 12 months.",
  "Months start at 1."
- A weekday that does not match the date: "15 Dec 2026 is a Tuesday."
- "last" before a weekday: "Type just the weekday: fri."
- A month or a year without a day in a date field: "Add a day, e.g. 15 Sep." and "Add
  a day and month, e.g. 30 Sep 2025."
- Two dates in a date field: "Enter one date, not two."
- An interval that ends before it starts: "It ends before it starts."
- The month still running, as a whole month: "December isn't over yet: 1 Dec to 15 Dec,
  or Dec 2025?", both offered as buttons that fill the field. With its year typed, only
  the first ("December 2026 isn't over yet: 1 Dec to 15 Dec?"); the year still running
  likewise ("2026 isn't over yet: 1 Jan to 15 Dec?").

The calendar, the same on every device:

- Opened by an icon button at the end of the field ("Choose date", "Choose dates"),
  never on focus. Below the field if it fits there, above if not, and moved into the
  window if it fits neither; at least 16rem wide, the field's width if wider. With a
  coarse pointer (touch, `pointer: coarse`) its days, months and years are at least
  `control-lg` tall and wide.
- Opens on the month of what the field holds: its date, or its period's first day;
  on today's month when it holds neither. Today and the chosen date or interval are
  marked; days after the latest date are shown, disabled.
- A top row above the title, in every mode: the step's name on the left in an interval
  field, and on the right "Today", an action link that shows today's month and puts the
  focus on today, without choosing it; disabled while today's month is shown with the
  focus on today. `control-lg` tall with a coarse pointer.
- Its title, the month and year, is a button ("Choose month and year"): from the days
  it shows the twelve months of the year, from the months twelve years, ending with
  the latest date's year when that is among them. Choosing a year shows its months,
  choosing a month its days. Previous and next buttons page by month, year or twelve
  years ("Previous month", "Previous year", "Previous years"); months and years that
  start after the latest date are disabled, and so is "Next" when what it would show
  starts after it.
- Weeks start on Monday.
- Choosing a day writes it into the field and closes the calendar. An interval is
  picked in two steps, below.

Typing works the same on every device.

An interval is picked with the button in two steps, start then end, the same on every
device. What the field holds decides
the step:

- Start: the calendar icon, "Choose dates". The date picked is written followed by
  " to " ("Thu 1 Oct 2026 to "), the cursor at its end.
- End: the button's icon is a calendar with an end mark (accessible name "Choose the
  end date"); nothing else about it changes, so nothing moves. The line
  under the field reads the start alone, as for any text. The date picked completes
  the interval and the button is back to the start.
- Clearing the field or deleting " to " is the start step again; Escape closes the
  calendar without changing the step. Leaving the field in the end step takes the
  start alone.
- The calendar names the step in its top row ("Choose the start date", "Choose the end
  date, or 1 Oct again for one day") and stays open after the start, which is marked;
  the range follows the pointer, a day before the start becomes the new start, and the
  start chosen again closes it with that one day.

Provide:

- The field: a labelled text input with `aria-describedby` on the reading or message,
  and `aria-invalid="true"` when rejected.
- The calendar: the WAI-ARIA Authoring Practices date picker dialog. A dialog labelled
  by its month and year, holding a grid of days, each named by its reading ("Tue 15 Dec
  2026"), today with `aria-current="date"`, the chosen day `aria-selected`, later days
  `aria-disabled`. The arrow keys move by day and week,
  Home and End to the start and end of the week, Page Up and Page Down by month, Shift
  with them by year (Ctrl with them is the browser's, for switching tabs); Enter or
  Space chooses; Escape closes; focus goes back to the button. In the months and years,
  the arrow keys move between them and Enter chooses.
- The grammar as a plain TypeScript module, from text and a latest date to a date, an
  interval or a reason, unit- and property-tested (e.g. every date's reading reads back
  as the same date).

Don't:

- Step the value: no buttons, arrow keys or scroll wheel that add or take away a day,
  month or year in the field. Moving through dates is the view Stepper's job. (The
  calendar's keys move the focus between days, not the value.)
- Open the calendar on focus, or let it take the place of typing.
- Guess past what was typed: no rollover, no "last Friday", no silent choice for the
  running month.
- Treat the calendar as a Dialog: it is part of the field and may open inside one.

## Dialog

A dialog is a short task on top of a view that leaves what was entered beneath it as
it was, such as registering a party from a picker.

Use:

- One form with its own title ("New institution"), the same form the task has
  elsewhere, with Cancel before its primary button, opened from a combobox's last
  option and starting with what was typed there.
- At most 28rem wide, centred, `bg` on a backdrop of `ink` at 40%; on phone the width
  of the window less `space-2` on each side, so that a period fits its field.
- A list that opens in a dialog shorter than it reaches past the dialog's edge.
- On success, it closes and the new value is chosen in the picker that opened it.
- To correct a fact: the form it was recorded with, filled with the current version,
  opened from the row's pencil, with "Save correction" and "Cancel". The save button is
  disabled until a value differs. Values are compared, not how they are written: "54.2" is
  54.20. What cannot be read counts as different, so that saving says what is wrong with it.
  One dialog serves one intent: it does not void.
- After a correction, focus goes back to the row's pencil. After a void, it goes to the trash
  can of the next row, or the one before it, or to the form's first control if none is left.
  Either is said once to screen readers.
- To confirm a void: a title that asks ("Void this transaction?"), what the fact is, what
  follows and that it cannot be reversed, then a button named after the act ("Void
  transaction") and "Keep it", where focus starts.
- A conflict: an Error box above the buttons says who changed the fact, when
  and what it is now, with "Use current version". The save button is disabled until then.
  What was typed stays visible, and there is no way to save over the other version. The
  dialog that voids shows the new values and has to be pressed again.
  If the fact was voided, only who did it and when ("Sam voided this transaction at
  14:32."), with "Close".

Detour: creating something a picker in the dialog lacks.

- The same dialog changes its content to the other form, with the task it belongs to on a
  line in `label`, `ink-3`, above the title ("Correct transaction", then "New
  counterparty").
- "Register" returns with the new value chosen; "Back", in the place of "Cancel", and
  Escape return without. What was entered before stays. One level: a detour has no
  detour.
- Focus goes to the detour's first field, and back to the picker on return. The width
  stays and the height follows the content, without animation.

Trail (not built yet; its first use is likely OQ-052): a task whose later questions
depend on earlier answers.

- One step at a time, with "Next", "Back" and "Cancel", and a last step that sums up what
  will be saved. Nothing is saved before it.
- A trail under the title names the steps. One that an answer calls for appears then, and
  one no longer needed goes, but what was entered in it is kept in case it comes back.
  Any step reached before can be opened from the trail.
- Not for a form that fits one screen, nor for correcting: changing one field should take
  one screen.

Provide:

- A native modal `<dialog>` (`showModal()`), labelled by its title: focus moves into
  it, stays there, Escape closes it, and the view behind is inert.
- Its content made afresh each time it opens, and focus back on the control that
  opened it when it closes.

Don't:

- Open a dialog from a dialog; use a detour.
- Use it for a message that needs no input or decision; that is a notice or a field's
  message.

## Recent entries

Recent entries show what a form saved, latest first, so each entry can be checked
against what it was entered from, while the form stays for the next one, and so work
picked up again starts where it stopped.

Use:

- Under the form, in a list of its own with a heading that says what it holds ("Last
  recorded"). One form, one list; never one list for several forms.
- One row per entry, naming what identifies it: for a flow, from and to, the date, the
  amount with its unit, and a fee in the second line. A note follows in full as a third
  line, only when there is one.
- Which way the money went, by sign and direction, never by colour: the amount signed
  for the household ("+" in, "−" out, no sign for a move between the household's
  accounts), an icon in `ink-3` at the row's start, horizontal as the title reads (an
  arrow into a box on the right for in, out of a box on the left for out, two opposing
  arrows for a move; never up or down, which reads as a gain or a loss), named for
  screen readers ("Money in", "Money out", "Transfer"), and "Transfer" in the second
  line for a move.
- What the signed-in member saved, read from the API, so it survives a reload. Starting
  points are not listed: they are recorded with the accounts. Three
  rows at first; the action link "Show more" fetches the next ten and goes once there
  are no more. Not shown while empty.
- With fewer than three rows, or none, the room of the skeleton's three rows stays below,
  unseen (States, Loading).
- While loading: the heading and three skeleton rows (States, Loading), the list
  `aria-busy="true"`; while "Show more" fetches, three skeleton rows in its place. If
  the list cannot be read, an Error box with "Try again" (States) in its place; if
  more cannot be read, the rows stay and the Error box goes under them.
- The new row arrives with a `surface-3` fill that fades out over about 1.5 seconds,
  once. Under reduced motion the fill holds for two seconds and goes without fading.
- Each row ends in its row actions (Button). A corrected row keeps its place and flashes
  the same way; a void one goes.
- Where the form's result already shows in a list next to it, that list is its recent
  entries; the new row flashes the same way.

Provide:

- A list (`<ul>`) on `surface`, rows apart by `line` hairlines, amounts in tabular
  figures.
- A visually hidden `role="status"` region beside it that says each save in one
  sentence: "Recorded EUR 3,800.00 from ACME GmbH into Joint current account, Wed 28 Oct
  2026". The list itself is not live.

Don't:

- Reserve room for it on the page, or show anything in it for a failed save: a failure
  is at the field or in an Error box (States).
- Fade the rows away on a timer, or float the list over the view as a toast: it is missed,
  covers something, and a time limit has to be adjustable (WCAG 2.2, 2.2.1).
- Put an action in a row other than its row actions (Button).

## Ownership split

An ownership split shows how the shares entered for an account fill the whole of it,
while they are entered.

Use:

- Under the shares, as a line of text ("100% allocated", "16.7% left", "8% too much")
  and a bar with one segment per owner in the series colours, `space-3` tall.
- The text in `ink` when the shares make the whole, `ink-2` while some is left, and
  `error` when they exceed it; then the bar is drawn full, scaled, with an `error`
  outline.
- The backend's message about the shares below it, in a line kept for it, as on a
  field.

Provide:

- The text in an `aria-live="polite"` paragraph; the bar is `aria-hidden`, since the
  text says everything it shows.
- The segments' widths as runtime values, set through a `:style` object as a custom
  property (ADR-0053, decision 9).

Don't:

- Use it for a figure the backend computes; that is a member split.
- Decide in it whether the shares are valid; the sum to 1 is the backend's rule
  (ADR-0019).

## Stepper

A stepper moves the date or period a view shows one step at a time, and opens a picker
for bigger jumps.

Use:

- As-of date: previous day, the date as a button that opens the date field's calendar,
  next day, then "Today".
- Period: previous, the period name as a button, next. The button opens the length (month,
  quarter, year, own dates) as a Segmented control. Choosing a length closes it; own dates
  keep it open for the first and the last day.
- On phone the date button takes the remaining width and every button is `control-lg`.

Provide:

- A container with `role="group"` and an `aria-label` ("As-of date").
- Icon buttons with labels that name the step ("Previous day", "Next month").
- Dates as "Tue 20 Oct 2026".

Don't:

- Let "Next" go past today for an as-of date; disable it instead.

## States

What a view shows when it has nothing yet, while it loads, and when something fails.

Use:

- Empty: what will be here and how to add the first one, with the primary button.
  Never an empty table.
- Loading: blocks in `surface-2` in the shape of what is coming, on a container with
  `aria-busy="true"`. No spinners for content; the pulse stops under reduced motion.
  What arrives never takes less room than the blocks did: a page that gets shorter jumps
  when it is scrolled near its end, and a click on it can miss.
- Error box (`role="alert"`, `error` on `error-bg`, with the error icon): what failed,
  in plain words. When loading failed, with a "Try again" button; when a form's request
  failed as a whole, above its save button. Its button is beside words that fit on its
  line, else below them at the right; on phone below them at full width.

Provide:

- The view's own words for the empty state, and the failure from the API turned into a
  sentence.

Don't:

- Show technical errors or codes as the message; log them instead.

## Flow chart

The Sankey of the In and out view: see [charts.md](charts.md).

Provide:

- The flows per purpose for the period as the backend aggregates them, an `aria-label`
  that states every value, and the same values in a table or list next to it.

Don't:

- Draw transfers between the household's own accounts; they are neither in nor out.
- Use red or green for in and out.
