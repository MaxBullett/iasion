# 0057: Dates are typed into a field that reads them, with a calendar for near dates

- Status: accepted
- Date: 2026-12-15
- Related: ADR-0009, ADR-0014, ADR-0030
- Refined by: ADR-0058, ADR-0064, ADR-0066

## Context

S-004 asks for dates with the browser's `<input type="date">`. It works on phones, where
the operating system's picker opens, but on desktop it is awkward:

- Its format follows the browser's locale, so the same field shows day and month in a
  different order on two devices.
- Typing means stepping through day, month and year segments, which the arrow keys
  also increment and decrement.
- It knows nothing about intervals, which S-006 needs for aggregate flows (ADR-0009),
  nor about words such as "yesterday".

Dates are entered in two ways. Recording flows as they happen needs today and the days
just before it. Adding or correcting older entries needs any date in the past, and
paging back through a calendar is slow there.

Published guidance agrees on the split. NN/g ("Date-Input Form Fields: UX Design
Guidelines", Angie Li, 2017): calendar pickers for dates close to the present, typing
for the rest, no required separators or leading zeros, month names spelled out. The
GOV.UK Design System ("Dates" pattern): a calendar only for near dates, the day of the
week or dates in relation to each other, always with a text input beside it; accept
relative dates such as "yesterday"; allow approximate dates such as "December 2017".

Two rules of the domain shape what a date without a year can mean: no fact is dated
after today (ADR-0030), and valid time is a civil date or an interval of civil dates,
never a time of day (ADR-0014).

## Decision

1. **Every date and interval of dates a person enters is a date field** (`UiDateField`,
   [components.md](../design/components.md), Date field), not `<input type="date">`.
   S-004's "At the end of" and "Opened on" move to it.
2. **Typed text, read as it is typed.** The field reads what is typed with a fixed
   grammar and shows its reading below ("Wed 30 Sep 2026"). On leaving the field or on
   Enter, the text becomes the reading, so what is saved is what is shown.
3. **Day before month, always.** Numbers are read day first whatever the browser's
   locale, as the UI shows dates ("Tue 20 Oct 2026"). A four-digit year in front is ISO
   (2026-09-30). Month and weekday names are English, the language of the UI.
4. **A missing year means the most recent occurrence.** A date without a year, a
   two-digit year and a weekday name each mean the latest matching date on or before
   the field's latest date. The latest date is today unless the field allows later
   ("Opened on" allows tomorrow). This follows from ADR-0030: no later date could be
   saved.
5. **No guessing.** A date that does not exist is rejected, not rolled over ("31.9":
   "September has 30 days."). Words whose meaning in everyday English is unclear are
   left out ("last Friday", "this month", "last month"). An interval that is ambiguous
   is rejected with the readings it could have, which can be chosen with one click.
6. **Intervals take one field.** A month name means the whole month, a year alone the
   whole year, and two dates joined by "to" or a dash a start and an end; either end
   takes what it leaves out from the other. Both ends count (S-006: 1 to 31 Oct
   includes the 31st). The month that is still running is ambiguous as a whole month,
   so it is rejected with "1 Dec to 15 Dec" and "Dec 2025" offered.
7. **A calendar for near dates.** A button at the end of the field opens it; focus does
   not. It pages by month, has no year control (years back are typed), starts weeks on
   Monday on every device, and follows the WAI-ARIA Authoring Practices date picker
   dialog for the keyboard.
8. **No steppers in a date field.** Neither the field nor the calendar increments a
   day, month or year. The view Stepper (moving the as-of date a view shows) is a
   different control and stays.
9. **Today is the default where a flow is entered** (patterns.md, Entering data), shown
   with "Today" beside it so that a default left unchanged is visible.
10. **Hand-built, without a library.** The grammar is a plain TypeScript module that
    turns text and a latest date into a date, an interval or a reason, unit- and
    property-tested (`docs/conventions.md`, Where logic lives). Rules of the domain stay
    in the backend: the field uses the latest date only to read missing years and to
    disable days in the calendar; "after today" is still the API's answer.

## Alternatives considered

- **Keep `<input type="date">`:** locale-dependent order, segment steppers on desktop,
  no intervals, no words.
- **Follow the browser's locale for day and month order:** the same text would mean
  different dates on two devices, and the UI shows day first anyway.
- **From and To fields for an interval:** two controls for the common case, a whole
  month, which one word covers.
- **A parsing library** such as chrono-node: a wider grammar than we want, with
  readings we would have to pin down and test anyway, for a dependency.
- **Relative counts ("3 days ago", "2 weeks ago"):** weekday names cover the last week
  and typing the date is as fast beyond it.
- **A radial picker** (a dial per level, a spiral for years): a ring of days hides the
  week, intervals across a month are hard to show, it needs the typed field as a
  fallback for keyboard and screen readers anyway, and the year spiral solves what
  typing already solves. A dial fits times of day, which no fact has (ADR-0014).

## Consequences

- `UiDateField` and its grammar module are built before S-006, which needs intervals,
  and S-004's two date fields switch to it in the same change.
- The calendar is part of the field, not a Dialog, so it may open inside one (the
  "Record starting point" dialog).
- The view Stepper's date picker reuses the calendar when that view is built.
- Another UI language needs its own month and weekday names and a review of the
  grammar.
- The latest date a field allows must be the household's today (glossary, Today), as
  the API's is, or a date typed near midnight reads differently.
