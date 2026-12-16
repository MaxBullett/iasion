# 0068: The calendar's top row names the step, says how to keep one day, and holds Today

- Status: accepted
- Date: 2026-12-17
- Refines: ADR-0066
- Related: ADR-0064, ADR-0067

## Context

ADR-0066 put a button for the start alone ("Only Thu 1 Oct") and a Today button in a
row below the calendar's days. Built, the two bordered buttons weigh as much as the
days, add a row, and sit at the bottom, away from the step name that says what is going
on. Choosing the start a second time already ends the period on that day, since a
period of one day is that date (ADR-0065, decision 4); it only needs saying.

## Decision

1. **One top row, in every mode.** Above the title, the calendar's top row holds the
   step name on the left (ADR-0064) and Today on the right. A date field's calendar
   has the row too, with Today alone in it, so the calendar keeps its shape between
   fields and steps. With a coarse pointer the row is `control-lg` tall, so Today is a
   touch-sized target (ADR-0066, decision 1).
2. **The step name says how to keep one day.** In the end step it reads "Choose the end
   date, or 1 Oct again for one day", naming the start's day and month. Choosing the
   start again closes the calendar with that one day in the field. There is no button
   for it (refines ADR-0066, decision 3).
3. **Today is an action link** (components.md, Button): underlined in `signal`, no
   border, as ADR-0066, decision 5, has it otherwise: it shows today's month and puts
   the focus on today without choosing it, and is disabled while that is already so.
4. **No row below the days.**

## Consequences

- The calendar is one row shorter than built for ADR-0066, and nothing in it moves
  between the steps.
- The single day is chosen in the grid, the way every other day is, with the keyboard
  too: Enter on the start.
- `docs/design/components.md`, Date field, follows.
- The design tool's copy of the design system needs the same change (ADR-0053,
  decision 11).

## Alternatives

- **The buttons below the days (ADR-0066):** heavy, one more row, away from the step.
- **Today as an icon in the header:** compact, but an icon for "today" is ambiguous and
  the header already holds the title and two arrows.
- **No Today:** undoes ADR-0066, decision 5, which exists for a field holding an old
  date.
- **No hint for the single day:** closing the calendar after the start already keeps
  it alone (ADR-0064, decision 4), but nothing says so.
