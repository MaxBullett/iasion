# 0074: A form shows what it saved as a recent entry, and its button the request

- Status: accepted
- Date: 2026-12-19
- Supersedes: ADR-0059, decision 3; ADR-0073, the Status line in decisions 1 and 3
- Refined by: ADR-0075
- Superseded in part by: ADR-0075 (decision 7)
- Related: ADR-0059, ADR-0062, ADR-0067, ADR-0073, S-008

## Context

ADR-0059, decision 3 has a Status line under the flow form say what was saved, in room
reserved for it, until the next save. Testing S-007, it did not read as a success: it
is a sentence in `ink-2` like any other, and since ADR-0073 the form folds back after a
save, so the line is all that is left of what happened.

Styling it was tried on a design canvas, in both themes: a check icon with `ink` text,
the text in `signal`, and the text on a green tint. None worked. `signal` is the one
action colour (docs/design/README.md, Colour), so green text under the green Record
button reads as something to press, and the design system has no success colour to use
instead: a second green would sit next to `signal` in hue. A box makes every routine
save as loud as a failure.

A toast is ruled out by ADR-0067: it appears away from the button that was pressed.
What it gets right is that a confirmation need not stay on the page's base layer once
it has been seen. What has to stay is what was saved: entering a statement line by line
means checking each entry against the paper (ADR-0059, Alternatives).

S-008 will void a flow. An undo after a save is that void, so it can come at any time,
not only within a window after the save.

## Decision

1. **The button says what its request is doing.** While the request runs, the form's
   save button says so ("Recording…") and cannot be pressed again. For about two
   seconds after a save it says it is done, with a check ("Recorded"), then turns back,
   at once if the next entry starts sooner.
   In both states it takes the secondary look, as nothing can be done with it then: the
   `signal` fill is for a button that can be pressed. It keeps one width throughout, so
   nothing moves when its label changes (ADR-0062).
2. **What was saved appears as a recent entry under the form**, latest first, in a list
   of its own ("Last recorded" for flows): one row per transaction, naming what
   identifies it, as the Status line did, and its note in full as a third line when it
   has one. A row shows which way the money went by sign and direction, never by
   colour (docs/design/README.md, Voice and copy): the amount of its first flow is
   signed for the household, "+" for money in, "−" for money out, and has no sign for
   a move between the household's accounts, which is neither (ADR-0012). An icon in `ink-3`
   at the row's start shows the same, horizontally as the title reads: an arrow into a
   box on the right for money in, out of a box on the left for money out (the box is
   the household's account, on the side the title names it), two opposing arrows for a
   move. Nothing points up or down, which would read as a gain or a loss. The icon
   names the direction to screen readers ("Money in", "Money out", "Transfer"). The second
   line says "Transfer" for a move; money in and money out need no word there. The
   list is read from the ledger, not kept in the page: it holds what the
   signed-in member recorded, by when it was recorded, with no time limit, so it
   survives a reload and shows where work stopped when it is picked up again weeks
   later. Opening balances are not listed: they are recorded in the accounts section.
   Three rows show at first; "Show more" fetches the next ten and goes once there are no
   more. A save adds its row at the top from the answer to the save, without reading
   the list again. The list sits on `surface` and grows downwards, so nothing above it
   moves. While it loads, its heading and three skeleton rows in the shape of a row
   stand in (docs/design/patterns.md, Empty, loading and error): a list with rows is
   the norm, an empty one only comes before the first save, after which the skeleton
   goes and nothing is shown. The room of the three rows stays, unseen, whatever arrives:
   without it the page got shorter, and one scrolled down to the form jumped, so that a
   click on the form could miss. While "Show more" fetches, three skeleton rows take its
   place under the rows. If the list cannot be read, an error box with "Try again"
   stands in its place; if more cannot be read, the rows shown stay and the error box
   goes under them (docs/design/components.md, States).
3. **The new row flashes once**: it arrives with a `surface-3` fill that fades out over
   about 1.5 seconds. Under `prefers-reduced-motion: reduce` the fill holds for two
   seconds and goes without fading. It never repeats.
4. **Screen readers hear one sentence per save.** A visually hidden status region
   (`role="status"`) says what was saved, in the words the Status line used ("Recorded
   EUR 3,800.00 from ACME GmbH into Joint current account, Wed 28 Oct 2026"). The list
   itself is not live.
5. **A failed save is shown as before**: at the field it is about, or in the error box
   above the button (ADR-0059, decision 5). The list does not change.
6. **Each form has its own list.** There is no shared activity log on the page: it
   would sit away from the button that was pressed. A form whose result already shows
   in a list next to it may use that list as its recent entries, flashing the new row
   the same way.
7. **Undo comes with S-008**, as a button on each row that voids what the row saved.
   Until then the rows have no action. Once a transaction can be voided, a void one is
   not listed.
8. **The API lists transactions by who recorded them.** `GET /api/transactions` with
   `recorded_by` (a member's ID) answers that member's transactions, each as recording
   answers it (ADR-0061, decision 5), latest recorded first: `{"transactions": [...],
   "next": "<cursor>"}`. `limit` takes 1 to 50 and defaults to 10; `next` is `null` when
   there are no more, and passed back as `after` it answers the ones that follow. The
   cursor is opaque to the frontend and stays right while more are recorded, as it
   marks where the last page ended, not how many came before it. A request without
   `recorded_by`, with a `limit` out of range or with an `after` that is no cursor is
   refused with a new problem, `invalid-query`; other filters come when a view needs
   them. A `recorded_by` that is no member answers an empty list.

The Status line component goes; the Recent entries component takes its place in
docs/design/components.md.

## Alternatives considered

- **Keep the Status line and style it as a success** (a check icon and `ink`, `signal`
  text, a green box): tried on a canvas in both themes; see Context.
- **A toast at the button or the pointer**, short-lived, as some games do: close to
  where the person looks, but a keyboard user has no pointer, a thumb covers the button
  on a phone, it covers what is below it, and an undo inside it is a moving target
  with a time limit (WCAG 2.2, success criterion 2.2.1).
- **Only the button:** says that the save worked, but neither what was saved nor where
  to undo it.
- **One activity log for every form on the page:** the result would show away from the
  form that saved it, the problem a toast has. A view of everything recorded recently
  may come later as a place to go to, not as the feedback for a save.
- **Undo with a countdown**, as email clients do: the void of S-008 needs no time limit,
  and a countdown is a time limit WCAG 2.2.1 asks to be adjustable.
- **Keep the list in the page, or in the browser's storage:** in the page it is gone
  after a reload, which loses the place in a statement; in storage it copies facts into
  the browser, which ADR-0028 keeps for preferences, and goes stale when a transaction
  is recorded elsewhere or voided.
- **Only what was recorded today:** survives a reload, but not the gap of a few weeks
  after which knowing where work stopped matters most.
- **Nothing while loading:** the list is the last thing in the section, so its
  arriving moves nothing; but a member who has recorded before, the usual case, would
  see the section end at Record and then grow, with no sign that more is coming.
- **Count the rest ("Show 7 more"):** a second query on every load, for a number that
  says little once the list reaches back weeks.
- **Page by offset:** a save between two pages shifts every row, so "Show more" would
  repeat one; a cursor does not.

## Consequences

- ADR-0059, decision 3 is superseded: no status line, no room reserved for one under
  the form. ADR-0073, decisions 1 and 3 name the Status line; the button and the recent
  entries take its place there.
- The flow form is the only form with a Status line, so it is the only one that
  changes now. The other forms take this on when a story touches them.
- The flow form's tests that read the Status line change to the hidden status region,
  the button's states and the list's rows.
- The Ledger gains a query for a member's transactions by when they were recorded, with
  an index on who recorded a version and when, and the API a route for it; both specs
  change with them. Which version of a corrected transaction orders it comes with
  S-008.
- The Motion section of docs/design/README.md gains the fade of a new row.
- Where forms live in the app shell is still open (OQ-048, OQ-049). The recent entries
  go with their form wherever it ends up.
- The design system canvas that mirrors docs/design/ is updated once this lands.
