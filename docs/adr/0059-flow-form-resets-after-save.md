# 0059: Flows are recorded in a form that stays after a save and resets for the next entry

- Status: accepted
- Date: 2026-12-16
- Related: ADR-0057, OQ-048, OQ-049
- Refined by: ADR-0067
- Superseded in part by: ADR-0074 (decision 3)

## Context

Recording flows (S-005 to S-007) is the most frequent task in R1. R1 is done when the
maintainers have entered at least a month of flows by hand (r1.md, Done when), often by
walking through one account's statement line by line.

The forms of S-001 to S-004 are entered once and are done: a member, a counterparty, an
account. OQ-048 asks where forms live, in their section or in a dialog, and its last
point asks whether recording flows follows the same pattern or keeps a form that stays
open for the next entry. Where forms live waits for the app shell (OQ-049); how the
flow form behaves after a save does not depend on where it sits.

The design system already sets the defaults of a form that records a flow (patterns.md,
Entering data: today's date, the account used last), asks that a draft survive a failed
save, and that nothing move while typing.

Other ways to enter several things were considered: a form that closes on save with a
second button to record another, a grid of rows, and one question per step (see
Alternatives).

## Decision

1. **The form stays after a save.** Recording a flow does not close the form or leave
   the view; the next entry can start at once. If the app shell puts the form in a
   dialog or a sheet, closing it is one action (Escape or Close), as for any dialog.
2. **On save, every field goes back to its default**: the date to today, the account to
   the account used last, the other fields to empty. One rule for every field, with no
   value carried over that is not a default.
3. **A status line says what was saved**, naming the amount, the counterparty, the
   account and the date ("Recorded EUR 3,800.00 from ACME GmbH into Current account,
   Wed 28 Oct 2026"). It sits under the form in room reserved for it, so nothing moves
   when it appears, is announced to screen readers as a status, and stays until the
   next save: it does not fade on a timer. It is a design-system component that any
   form may use (components.md, Status line), not a toast.
4. **Focus goes to the first field after a save**, so the next entry starts without a
   click.
5. **A failed save clears nothing** (patterns.md, Entering data) and shows no status
   line.
6. **The form does not depend on where it is placed.** Until the app shell exists it
   goes on the page; the shell decides where it lives (OQ-048, OQ-049).

## Alternatives considered

- **A dialog per entry, as OQ-048 considers for all forms:** a click to open and a
  close for every line of a statement, the task where friction costs most.
- **"Save" closes, "Save and record another" stays:** works in a dialog or a sheet, but
  the common case, several flows in a row, then needs the second button every time.
- **Keep the date and the counterparty from the last entry:** saves typing when lines
  share them, but a carried-over value is easy to miss and books the next line wrong.
  The account is kept anyway, as the account used last is its default.
- **A grid of rows, saved together:** fast for many lines on desktop, but poor on a
  phone and with per-field messages, and bulk entry is what import is for (R2).
- **One question per step:** suits a rare, involved task such as first setup, but makes
  every line of a statement several screens.
- **A toast:** it usually fades on a timer, which WCAG 2.2 success criterion 2.2.1
  (Timing Adjustable) allows only if the person can turn it off or extend it; it
  appears away from the form; and what it says is there to be checked against the
  statement, which is easiest next to the form.

## Consequences

- S-005 to S-007 use this behaviour, whatever the kind of flow; whether they share one
  form is decided separately.
- The status line is built with S-005, as `UiStatusLine`.
- OQ-048's last point is decided; its other points still wait for the app shell. A
  toast may still be needed where a form closes and leaves nothing to put a status line
  next to; that is decided with the shell.
- End-to-end tests check that every field is back at its default, where focus goes, and
  that the save button does not move when the status line appears.
- Once flows can be corrected (S-008), the status line may offer to correct the entry
  it names. That is decided with S-008.
