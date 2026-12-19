# 0073: The flow form shows what is recorded first, and its fields once chosen

- Status: accepted
- Date: 2026-12-19
- Related: ADR-0059, ADR-0060, ADR-0062, ADR-0072
- Superseded in part by: ADR-0074 (decisions 1 and 3, where they name the Status line)

## Context

ADR-0060 records money in and money out in one form, chosen with the "Recording"
toggle, with nothing chosen at first nor after a save (decision 4). Since S-006 the form
has shown the fields both kinds share before a choice, the other side under the neutral
label "Counterparty", so that nothing moved when an option was chosen. That worked
while both kinds asked the same things.

ADR-0072 gave them different fields: money in asks who it is from, money out where it
goes and a fee, with "Charged by" once a fee is entered. Before a choice the form now
shows money in's fields under labels that fit neither kind, beside a toggle with
nothing chosen. Testing S-007, it read as a form in a wrong state, and it is the same
after every save.

ADR-0062, decision 3 lets a form grow after a choice or a save, never while typing or
between pressing and releasing a button.

## Decision

1. **Before a choice, the form shows only the toggle**, the Record button and the
   Status line. Pressing Record still says "Choose what you are recording." at the
   toggle (ADR-0060, decision 4).
2. **Choosing an option shows that kind's fields** between the toggle and Record, under
   their own labels: Account and From for money in; Account, To, Fee and, once a fee is
   entered, Charged by for money out (ADR-0072, decision 9). Switching between the two
   keeps what both share, as before (ADR-0060, decision 2).
3. **After a save the form folds back to the toggle.** Every field still goes back to
   its default (ADR-0059, decision 2), shown once an option is chosen again; focus goes
   to the toggle and the Status line says what was saved (ADR-0059, decisions 3 and 4).
4. **Nothing is chosen at first nor after a save**, as ADR-0060, decision 4 has it. This
   decision changes what is shown before the choice, not whether one is made.

## Alternatives considered

- **Keep the shared fields before a choice:** nothing moves on a choice, but the form
  shows fields under labels that fit neither kind, and Fee appears on a choice anyway.
- **The kind used last as the default:** the form would always be in a real state, but
  it is the default nobody looks at that ADR-0060 rejected, and a wrong one books the
  entry with the opposite sign.
- **A form in steps, choosing first on a page of its own:** the same order, with a step
  to go back through. It may come with forms that branch more than this one; for two
  options, showing the fields in place is enough.

## Consequences

- The form grows when an option is chosen and shrinks after a save. Neither happens
  while typing or under a press (ADR-0062, decision 3).
- The neutral "Counterparty" label goes: the other side is always From or To.
- Entering a run of one kind costs one key per entry, as before, now also the only way
  to reach the fields.
- The e2e tests that expect fields before a choice change with S-007.
