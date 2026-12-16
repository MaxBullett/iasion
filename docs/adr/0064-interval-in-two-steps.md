# 0064: An interval is picked in two steps, start then end, the same on every device

- Status: accepted
- Date: 2026-12-16
- Refines: ADR-0057, ADR-0058
- Related: ADR-0009, ADR-0060, ADR-0062
- Refined by: ADR-0066

## Context

S-006 records aggregate flows, whose valid time is an interval (ADR-0009), and money in
takes one as well as money out. The date field already reads intervals in an interval
field (ADR-0057, decision 6: "oct", "1.10 to 15.10", "sep to nov"; one date is one
day), and its calendar picks one with two clicks, the range following the pointer. Two
things are open:

- ADR-0058 left how a phone picks an interval to S-006. On touch the button opens the
  system's date picker (ADR-0058, decision 4), which picks one date, and `showPicker()`
  needs a user gesture each time: a second picker cannot open by itself when the first
  closes.
- Nothing tells a person that the field takes a period at all, or, halfway through
  picking one, what comes next. A calendar that silently waits for a second click, and
  a phone that needs a second tap nobody mentions, are two different interfaces to
  learn, and neither is discoverable.

## Decision

1. **The flow form's date field is an interval field, labelled "When".** It takes a date
   or an interval: one date records an individual flow, an interval an aggregate one,
   for every kind of flow that takes one. An interval of one day is that day.
2. **An interval field says that it takes a period.** Until something is typed or
   picked, its line (ADR-0062) holds the hint "A date, or a period like “oct”".
3. **The button picks an interval in two steps, start then end, on every device:**
   - Step one: the button is the calendar icon, labelled "Choose dates". The date picked
     is the start; the field then holds it followed by " to " ("Thu 1 Oct 2026 to "),
     with the cursor at its end, so typing goes on from there.
   - Step two: the button shows a visible label, "End date", beside a calendar icon with
     an end marker, its accessible name "Choose the end date", with a `signal` outline
     as the next thing to do. The line reads "From Thu 1 Oct 2026. Choose the end date,
     or leave it for one day." The date picked is the end, and the button goes back to
     step one.
   - The field leads the steps, not the picker: what it holds decides the step. A start
     followed by " to " and nothing after it is step two; clearing the field, or
     deleting " to ", is step one again. Escape closes a picker without changing the
     step.
4. **A start with nothing after " to " is one day.** Leaving the field, or saving, in
   step two takes the start alone, as a date.
5. **Only the picker behind the button differs between devices:**
   - With a coarse pointer, each step's tap opens the system's date picker, in step two
     limited to on or after the start (`min`) as well as to the latest date (`max`).
   - With a fine pointer, the calendar names the step above its title ("Choose the start
     date", "Choose the end date"), in the words the button uses. After the start it
     stays open in step two, the start marked and the range following the pointer; a
     day before the start becomes the new start. Closed in between, the field is in step
     two as on a phone.
6. **A date field that takes one date is unchanged.**

## Consequences

- A phone, a desktop and a person switching between them see the same steps, in the
  same words, from the field and its button. The only difference left is that the
  desktop calendar goes on to the end without a second press of the button.
- The grammar gains one reading: in an interval field, a date followed by a joining
  word and nothing after it is that date.
- `docs/design/components.md`, Date field, follows these decisions: the hint, the two
  steps, and the calendar's step heading.
- The design tool's copy of the design system needs the same change (ADR-0053,
  decision 11).

## Alternatives

- **One field for a date and another for an end, or a switch between "one day" and
  "a period":** a control and a choice on every entry for the rarer case, where
  ADR-0057 gives an interval one field.
- **Opening the system picker twice in a row:** refused by the browser without a second
  gesture.
- **Our calendar in a sheet on phones:** rejected for single dates by ADR-0058, for the
  same reasons.
- **`<input type="month">` for whole months:** not in every browser the app is tested
  in, and "oct" already does it.
- **Only a different icon in step two:** easy to miss; a word is found.
- **Closing the desktop calendar after the start as well,** to match the phone exactly:
  one more click, and nothing learned that the step heading does not already say.
