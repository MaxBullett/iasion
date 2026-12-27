# 0062: Every control that can carry a message keeps one line for it

- Status: accepted
- Date: 2026-12-16
- Related: ADR-0057, ADR-0058, ADR-0059
- Refined by: ADR-0063, ADR-0075

## Context

A field has its label above and at most one message below (components.md, Field). The
message appears when there is something to say: a rejection, a warning, a note, help
text, or a date field's reading while typing.

To keep a button from moving between press and release, the date field keeps the line
for its reading under it even when it is empty (patterns.md, Entering data;
components.md, Date field), and the status line keeps its room under the save button
(ADR-0059). No other control does. In the flow form of S-005 that leaves 24px between
every two fields but 50px after the date: the reserved line reads as a gap that
belongs to nothing. The other controls still move what is below them when a message
appears after a refused save.

Forms also space their fields apart differently: `space-5` on the page, `space-4` in
dialogs.

## Decision

1. Every control that can carry a message keeps one line for it under the control,
   always, whether it says anything or not: Field, Combobox, Date field, Toggle group
   and Ownership split, and any such control built later. The line is one line of
   label text (`label-size` × `label-line`), `space-2` below the control.
2. The line holds whatever the control says, of any kind: a rejection, a warning, a
   note, help text, or the date field's reading. What is said does not change the room
   kept, only what fills it. A control that never says anything in a given form, such
   as an optional note, keeps the line too: the spacing is the same under every
   control.
3. Text longer than one line, such as a message that wraps on a phone or a toggle
   group's help text followed by its message, makes the room grow and moves what is
   below. That happens after an action, a choice or a save, never between pressing and
   releasing a button.
4. The kept line is part of the spacing between controls: in a form, controls are
   `space-2` apart, on the page and in dialogs alike. Between two silent controls that
   leaves the line and two `space-2`, about 34px.
5. The status line keeps its room under the save button (ADR-0059); it is one more
   line of the same kind.

## Consequences

- Forms are taller: about 10px more per control on the page than today, about 18px in
  dialogs.
- A refusal shown at a field moves nothing, unless it wraps.
- Help text that appears with a chosen option (a toggle group's "From a balance")
  fills the line it already had; text of two lines still moves what is below by one.
- The design tool's copy of the design system needs the same change (ADR-0053,
  decision 11).

## Alternatives

- **Reserve the line only where something appears while typing** (the rule so far):
  leaves the spacing uneven, one taller control among shorter ones, and a refusal
  still moves the form.
- **No line kept anywhere, the date field's reading inside the input**, like an
  amount's suffix: nothing to reserve, but an interval's reading ("Thu 1 Oct – Sat
  31 Oct 2026 · 31 days", S-006) does not fit inside an input at 360px.
- **Lay the message over the gap below the control**, absolutely positioned: keeps the
  spacing, but a message that wraps covers the next control's label.
