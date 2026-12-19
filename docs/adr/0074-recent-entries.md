# 0074: A form shows what it saved as a recent entry, and its button the request

- Status: proposed
- Date: 2026-12-19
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
2. **What was saved appears as a recent entry under the form**, newest first, in a list
   of its own ("Recorded just now" for flows): one row per save, naming what identifies
   it, as the Status line did. The list holds everything saved since the page was
   opened, five rows shown and the rest behind "Show N more", and starts empty after a
   reload. It sits on `surface` and grows downwards, so nothing above it moves.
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
   Until then the rows have no action.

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

## Consequences

- ADR-0059, decision 3 is superseded: no status line, no room reserved for one under
  the form. ADR-0073, decisions 1 and 3 name the Status line; the button and the recent
  entries take its place there.
- The flow form is the only form with a Status line, so it is the only one that
  changes now. The other forms take this on when a story touches them.
- The flow form's tests that read the Status line change to the hidden status region,
  the button's states and the list's rows.
- The Motion section of docs/design/README.md gains the fade of a new row.
- Where forms live in the app shell is still open (OQ-048, OQ-049). The recent entries
  go with their form wherever it ends up.
- The design system canvas that mirrors docs/design/ is updated once this lands.
