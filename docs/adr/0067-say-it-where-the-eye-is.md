# 0067: Hints, messages and follow-up actions appear where the person is looking

- Status: accepted
- Date: 2026-12-16
- Related: ADR-0059, ADR-0062, ADR-0064, ADR-0066

## Context

Several decisions have put what the app says next to what it is about: a field's
message in the line under it (ADR-0062), a form's result in a status line under its save
button instead of a toast (ADR-0059). The reason each time was the same: a toast or a
banner appears where the eye is not, is easy to miss, and what it says is hard to check
against what it is about. Building ADR-0064 showed the same failure inside one control:
the line under the date field said what was missing in the end step, but the calendar,
where the person was looking, covered it. The reasoning has been made case by case; it
should be a rule.

## Decision

1. **Say it where the person is looking.** A hint, a message, a confirmation or a
   follow-up action appears in the context it is about, next to it: a field's at the
   field, a form's at its save button, a picker's inside the picker.
2. **The context is what has the focus.** While something open sits over the page, such
   as a calendar or a dialog, that is the context: what it needs to say, it says itself,
   and nothing it covers is used to say it.
3. **No toasts, and no banners away from what they are about.** Nothing appears in a
   corner or at the top of the page about something elsewhere.
4. **When a context closes, what follows from it is said where the focus goes back,**
   usually at the control that opened it.

## Consequences

- `docs/design/README.md`, Principles, gains this rule; the status line (ADR-0059) and
  the line kept under every control (ADR-0062) are instances of it.
- ADR-0066 follows it: the calendar names the step and offers "Only Thu 1 Oct" itself,
  instead of the line under the field it covers.
- ADR-0059 left open whether a toast is needed where a form closes and leaves nothing to
  put a status line next to. Decision 4 answers it: no toast; the result is said where
  the focus goes back. How, in the app shell, is the shell's to design (OQ-049).
- A message about the whole page, such as the server being unreachable, is about the
  page, so it appears at the top of what the person is working in, the view.

## Alternatives

- **Toasts for confirmations:** a common pattern, but they appear away from the work,
  often fade on a timer (WCAG 2.2 success criterion 2.2.1), and are missed.
- **Deciding case by case:** what has happened so far, each time to the same answer.
