# 0058: The date field picks months and years, uses the system picker on touch, and an account opens today at the latest

- Status: accepted
- Date: 2026-12-15
- Refines: ADR-0015, ADR-0057
- Refined by: ADR-0064, ADR-0069
- Superseded in part by: ADR-0066 (decision 4)

## Context

Trying the date field of ADR-0057 in the dev environment showed four problems:

- "Today" and "Yesterday" beside the field add nothing the date does not already say,
  and appearing and going they change the input's width as you type. Nothing should
  move while you type (docs/design/patterns.md, Entering data).
- The calendar has no way to another month or year but paging, one month at a time.
  ADR-0057 left years to typing, but a calendar that is open is where people look for
  them.
- On a phone the calendar did not fit: below a field low in a dialog it ran off the
  screen, out of reach. The operating systems' own date pickers fit the screen, are
  familiar, and work with their assistive technology.
- "Opened on" allowed tomorrow. ADR-0015 records an account opened on D as EUR 0.00
  at the end of D-1, so with D tomorrow the fact is dated today and ADR-0030 allows it.
  But it records an account that does not exist yet, and every other date a person
  types is today at the latest.

Ctrl+Page Up and Page Down were also asked for, to change the year. Browsers use them to
switch tabs, and Chrome does not pass them to the page.

## Decision

1. **No "Today" or "Yesterday" beside a date field.** The field still starts on today
   where a flow is entered (ADR-0057, decision 9); the date and its weekday say which
   day it is. This replaces the marking in ADR-0057, decision 9.
2. **The calendar's title chooses the month and the year.** The title is a button.
   From the days it shows the twelve months of the year; from the months, twelve years
   around it. Choosing a year shows its months, choosing a month its days. The arrows
   page by month, by year and by twelve years in the three views, and months and years
   that start after the latest date are disabled. This replaces "no year control" in
   ADR-0057, decision 7. Shift+Page Up and Page Down still move by a year (WAI-ARIA
   date picker); Ctrl+Page Up and Page Down are left to the browser.
3. **The calendar stays in the window.** It opens below the field if it fits there,
   above if not, and is moved into the window if it fits neither.
4. **On touch devices the button opens the system's date picker.** Where the primary
   pointer is coarse (`pointer: coarse`), the button opens the picker of a date input
   behind it with `showPicker()`, limited to the latest date with `max`, and the date
   picked is written into the field as if it had been typed. Typing works as on every
   device. The calendar of ADR-0057 is for fine pointers.
5. **An account opens today at the latest.** "New account, opened on D" takes D up to
   today, in the form and in the API, which rejects a later D as it rejects any date
   after today (ADR-0030). This refines ADR-0015, decision 2. Every date field's latest
   date is therefore today.

## Alternatives considered

- **Keep "Today" in a reserved space:** it would not move, but it still says nothing
  the date does not.
- **A year field or drop-downs in the calendar:** more controls in a small space, where
  the title is already there to press.
- **Ctrl+Page Up and Page Down for years:** taken by the browser for switching tabs.
- **Our calendar on phones as a sheet from the bottom of the screen:** it would fit, but
  it would be one more picker to learn, and its accessibility ours to get right, where
  the system's is already familiar and tested.
- **The system picker on every device:** on desktop it brings back the locale-dependent
  order and the segment steppers that ADR-0057 replaced.
- **Keep tomorrow for "Opened on":** correct by ADR-0015 and ADR-0030, but it invites
  recording an account before it exists, and it makes one date field unlike the rest.

## Consequences

- S-004 gains a criterion: a new account opened after today is rejected.
- The API and the app reject `opened_on` after today with the problem of a date after
  today; S-004's tests that allow tomorrow change.
- How the system picker honours `max` differs between systems. Where it does not, a
  later date is still refused by the field's reading and by the API.
- The system pickers choose one date. How a phone chooses an interval is decided with
  S-006, the first story that needs one; typing one ("oct", "1.10 to 15.10") works
  everywhere.
- `docs/design/components.md`, Date field, follows these decisions.
