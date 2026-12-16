# 0066: The date field's own calendar on every device, naming the step and opening on what the field holds

- Status: accepted
- Date: 2026-12-16
- Supersedes: ADR-0058, decision 4
- Refines: ADR-0057, ADR-0064
- Refined by: ADR-0068
- Related: ADR-0062, ADR-0067

## Context

ADR-0058 opened the system's date picker on touch devices: our calendar had run off a
phone's screen, and the system's pickers are familiar and come with their own
accessibility. Building ADR-0064 on it showed its limits:

- The system picker picks one date: no period, no month or year to jump to, nothing
  to say which step of a period is being picked.
- It opens only from a tap, once per tap. A period needs two pickers, so the field's
  button had to change between them, with a visible "End date" that widened it and
  moved the field beside it.
- How it honours `min` and `max` differs between systems (ADR-0058, Consequences), and
  it looks different on each.
- Its reasons have worn thin. ADR-0058, decision 3, keeps our calendar in the window,
  so it no longer runs off the screen; and our calendar's accessibility is ours to get
  right on desktop anyway, so a second picker is a second behaviour to keep, not one
  fewer.

Trying the period in two steps also showed that the line under the field, where
ADR-0064 says what is missing in the end step, is covered by the calendar while it is
open; that "leave it for one day" does not say how; and that the calendar opened on
today's month even with a period in the field.

## Decision

1. **The date field's own calendar on every device.** The system's date picker is not
   used, on touch devices neither (supersedes ADR-0058, decision 4). With a coarse
   pointer (`pointer: coarse`) its days, months and years are at least `control-lg`
   tall and wide, so it is at least seven of them wide, within the window.
2. **In the end step, the button changes its icon only:** a calendar with an end mark,
   its accessible name "Choose the end date". No visible label, no other outline: the
   button keeps its size, and nothing beside it moves (refines ADR-0064, decision 3).
   With the calendar on every device, the end step stays open after the start, so the
   button shows it only when the calendar is closed halfway.
3. **The calendar says what is missing, not the line under the field** it covers
   (ADR-0067). Above its
   title, "Choose the start date" or "Choose the end date"; in the end step, below
   that, a button named for the start alone ("Only Thu 1 Oct"), which closes the
   calendar with that one day in the field. The line under the field shows, as for any
   text, what the field reads: the start alone (refines ADR-0064, decision 3).
4. **The calendar opens on what the field holds:** the month of its date, or of its
   period's first day, with the date or period marked; on today's month when it holds
   neither.
5. **A "Today" button in the calendar** shows today's month and puts the focus on
   today, without choosing it: choosing stays one click or key, and in the end step
   going to today is not picking it as the end. It is disabled while today's month is
   shown with the focus on today.

## Consequences

- A phone, a desktop and a person switching between them use one calendar, one way.
- The field's date input behind the button, and `showPicker()`, go.
- The calendar on a phone is taller: six weeks of `control-lg` rows. It still opens
  below or above the field and stays in the window (ADR-0058, decision 3).
- "Today" in the calendar is not ADR-0057's "Today" beside the field, which ADR-0058,
  decision 1, removed: it moves the calendar, not the value.
- `docs/design/components.md`, Date field, follows these decisions.
- The design tool's copy of the design system needs the same change (ADR-0053,
  decision 11).

## Alternatives

- **Keep the system picker on touch:** one date per tap, no periods, no step, and
  behaviour that differs by system.
- **Our calendar as a sheet from the bottom on phones:** rejected by ADR-0058 as one more
  picker to learn; a calendar anchored to the field, with larger targets, is the same
  one.
- **"Choose the end date, or leave it for one day":** an instruction that does not say
  how; the button does it, and names the day it keeps.
- **"Today" choosing today:** one click saved for one date, but in the end step it would
  end the period today unasked.
