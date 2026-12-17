# 0069: An account's tracking starts from a day, with the balance at its start

- Status: accepted
- Date: 2026-12-17
- Supersedes: ADR-0015, decision 2
- Refines: ADR-0058
- Related: ADR-0011, ADR-0014, ADR-0020, ADR-0030, ADR-0067

## Context

ADR-0015, decision 2, gave "Start tracking" two options: "From its opening day", which
records 0.00 at the end of the day before, and "From a balance", which asks for a
balance at the end of a date. They record the same fact, an opening balance, and differ
only in the balance and in which day the date names. Put side by side they read as two
different things, and "at the end of" a day is the domain's model (ADR-0014), not how a
person thinks about starting: someone who states the balance at the end of 30 Sep and
then records a flow on 30 Sep is told it is before the opening balance.

## Decision

1. **One option, "From a day".** "Start tracking" offers "From a day" and, while
   registering, "Later" (ADR-0055). It supersedes ADR-0015, decision 2: there is no
   separate option for a new account.
2. **"From a day" asks for the first day and the balance at its start.** "First day", a
   date field, today by default; "Balance at its start", EUR 0.00 by default, with the
   hint "0.00 for a new account". The first day is the first day whose flows are
   recorded.
3. **The fact is unchanged.** It is recorded as an opening balance of that balance at
   the end of the day before the first day (ADR-0011, ADR-0014, ADR-0015, decisions 1
   and 3 to 6). A new account opened on D is 0.00 from D, as before.
4. **The first day is today at the latest, whatever the balance** (refines ADR-0058,
   decision 5, which said so of a new account only). A balance at the end of today is a
   start tomorrow, which is after today.
5. **The API takes the first day.** Recording a starting point, on its own or while
   registering, takes `{"first_day", "balance"}`; `starting_point` with
   `existing_account` and `new_account` goes. A first day after today is `after-today`.
   An opening balance in an answer, and the problem `before-opening-balance`, carry
   `first_day` next to the date they carry now, so no client works out the day after.
   This breaks the API's request; the web app is its only client.
6. **What is shown speaks of the first day.** An account: "Tracked from Thu 1 Oct 2026,
   starting at EUR 2,450.00". A flow before it: "Choose 1 Oct 2026 or later, when
   tracking starts." and, for a period, "Start the period on 1 Oct 2026 or later, when
   tracking starts."

## Consequences

- The domain, the database and the derived positions do not change: only the form, the
  request, two answers and the wording.
- Recording flows before the first day stays backfill, a correction of the opening
  balance to an earlier day, in a later release (ADR-0011, decision 6; OQ-019).
- S-004's acceptance criteria are reworded for the one option, in the same change.
- The design tool's copy of the design system needs the same change (ADR-0053,
  decision 11).

## Alternatives

- **Keep both options:** the same fact behind two forms, and a date that names the day
  before the one the person means.
- **A second date for "From a balance", the day the account opened:** flows between
  the two dates would have no known balance before them. Positions there would be
  guesses, which ADR-0020 rules out; backfill covers that history once its balance is
  known.
- **Map the form onto the old request in the web app:** no API change, but the web app
  would work out the day before, and the request would still accept a balance at the
  end of today, a start tomorrow.
