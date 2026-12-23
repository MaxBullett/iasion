# Ledger context

Part of the context map in [`architecture.md`](../../architecture.md#bounded-contexts)
([ADR-0032](../../docs/adr/0032-r1-bounded-contexts.md)). Downstream of Household,
upstream of Classification and Views. Persistence: schema `ledger`
([ADR-0033](../../docs/adr/0033-persistence-postgresql-versioned-facts.md)).

## Holds

Accounts with owners, ownership shares, institution and implicit accounts; opening
balances; transactions and flows; checkpoints. Facts, and the figures derived from them
alone: derived positions, which flows count in in and out, and the allocation of flows
to members.

## Aggregates and invariants

- **Account:** ownership shares are exact fractions summing to 1 (ADR-0019), each owner
  named once, each share's denominator storable in a signed 64-bit integer (ADR-0033,
  decision 12); the owners of a registered account all members (ADR-0023, ADR-0056),
  which leaves no system party among them (ADR-0055); an institution, if any, of kind
  institution (ADR-0027); at most one non-void opening balance, and none on an
  implicit account (ADR-0015, ADR-0056); one checkpoint per date (ADR-0030).
- **Opening balance:** one fact whose checkpoint and transaction are written together
  (ADR-0011, ADR-0015). The transaction has two flows: the balance on the account and
  its opposite on the opening party's implicit account (`opening_flows`, ADR-0013).
- **Transaction:** flows net to zero per unit (ADR-0013); flows on registered accounts
  dated after the account's opening balance (ADR-0014, ADR-0015, ADR-0056); flows not
  after today (ADR-0030); a note, if any, part of its version, stored trimmed and never
  empty (ADR-0061, decision 7).
- **Checkpoint:** an end-of-day balance (ADR-0014).

Every party outside the boundary gets one implicit account, owned by it alone with a
share of 1/1; first setup creates the opening party's (ADR-0013, S-001), and
registering a counterparty creates its own in the same transaction (S-002). Implicit
accounts have no name and no institution (ADR-0055).

A registered account (S-003) has a name, stored trimmed and never empty; a name that a
current registered account has already is a warning the member can override (ADR-0029,
ADR-0055). Each version records the name and the institution. The checks that need the
parties (who they are, their kind, which side of the boundary) are the application
layer's, in the transaction that writes the account, under the household's lock
(ADR-0051); the checks on the owners and their shares alone are this context's
(`check_owners`). The exact sum of the shares is taken over 128 bits; shares whose sum
does not fit are rejected as too precise rather than named with a wrong sum.

In R1 an account records no currency: every flow is in EUR, and the API reports EUR as
every account's unit (ADR-0055, OQ-047).

An opening balance (S-004) is recorded under the account's lock (ADR-0051), with the
checks in this order: the balance (whole cents, below 10^18, `docs/conventions.md`), the
account (a current registered account, not an implicit one, ADR-0056), the first day
(not after today in the household's time zone, ADR-0030, ADR-0069), and no non-void
opening balance already (ADR-0015). A starting point is a first day D and the balance
at its start, 0.00 for a new account: the opening balance is that balance at the end of
D-1, so its date is before today (ADR-0069). An opening balance reports D as its first
day, and so does a flow refused for being on or before it. The opening
balance, its checkpoint and its transaction are first versions with one recorded time
and the acting member (ADR-0028, ADR-0033, decision 10). Its date and balance are its
checkpoint's; nothing stores them twice.

Registering an account may carry its starting point; the account and its opening
balance are then written in one transaction, both or neither, with one recorded time
(S-004). The checks run in this order: those of S-003 on the name and the owners, the
balance, those on the parties and the institution, the date, and last the warning about
a name that exists, so that confirming the warning never ends in an error that could
have been fixed first. A new account needs no lock of its own: nobody else knows its ID
until the transaction commits.

A transaction (S-005 to S-007) is recorded as a date or an interval, a list of
movements and an optional note, never from flows the client sends (ADR-0060, ADR-0061,
ADR-0065, ADR-0072). Each movement goes from a side to another, each side a registered
account or a counterparty standing for its implicit account, with an amount without a
sign. This context builds exactly two flows per movement, its amount negated on `from`
and the amount on `to`, in the order of the movements (`movement_flows`), which their
version stores (ADR-0075, decision 13). Nothing is merged: two movements to one account stay two flows, each
of which can carry its own purpose (S-010). Money in is one movement from a
counterparty into an account, money out one from an account to a counterparty or to
another account, and a fee a movement of its own from the same account to whoever
charged it (ADR-0072, decision 9).

The checks run in this order (ADR-0072):

1. The shape of the request: at least one movement; every movement's amount, in order
   (whole cents, below 10^18, then more than zero and without a sign, `check_amount`,
   ADR-0030, ADR-0060); a registered account among the sides
   (`no-household-account`, decision 5); and each movement's sides differing, the same
   account or the same counterparty on both being `same-account` (decision 4).
2. What each movement names, movement by movement, `from` before `to`: an account is a
   current registered account, not an implicit one; a counterparty is a current party
   outside the boundary that is not a system party.
3. The valid time, against every registered account named, in the order each is first
   named (`check_valid_time`: an interval does not end before it starts, the account
   has an opening balance, the date or the interval's first day is after it, and the
   date or the interval's last day is not after today in the household's time zone,
   ADR-0014, ADR-0015, ADR-0030, ADR-0065, decision 6). An account named twice is
   reported where it is named first.

Every error says where in the request it is: the movement, and its `from` or `to`, or
its amount (decision 7). A movement between two counterparties is taken beside one on a
household account, as a payslip's withheld tax will be. Every movement shares the
transaction's valid time; an interval of one day is recorded as that date (ADR-0065,
decision 4). The transaction is recorded under the locks of every registered account
named, taken in the order of their lock keys so that two recordings never wait for
each other in a circle (`lock_accounts`, ADR-0051). The transaction and its flows are
first versions with one recorded time and the acting member (ADR-0028, ADR-0033,
decision 10). Writing an opening balance's transaction and recording one share the same
storage.

A transaction's valid time is a date or, for an aggregate flow, an interval of dates
whose ends both count (`ValidTime`, ADR-0009). It is stored as a closed interval of
dates, one date when both ends are the same; a flow counts from the last day (ADR-0009,
ADR-0014). The derived position is a figure (`position`, ADR-0021): the sum of the flows
whose last day is on or before its date, approximate when that date is on or after the
first day and before the last day of an aggregate flow's interval on the account
(glossary, Approximate (position)). The derived position of a registered account is unknown (`None`) on a date it is not tracked: without
an opening balance or before its date (ADR-0020). An implicit account is never tracked
by a view, but its derived position is the sum of its flows, as the suspense balance
will be (ADR-0056). Which flows count in in and out is `counts_in_in_and_out`: a flow on
a counterparty's implicit account in a transaction with a flow on a household account;
never one on a system party's (ADR-0011, ADR-0013).

What one transaction moves for each member is `member_movements` (ADR-0012, ADR-0018,
ADR-0019, ADR-0020), per member who owns one of its household accounts and per unit: the
change in the member's attributed positions, in, out, between members and opening
balances, in whole minor units. Each flow on a household account is allocated by its
account's ownership shares, by largest remainder. A flow on a counterparty's account is
in (negative) or out (positive), allocated the same way with the amounts each member got
from the household flows of the opposite sign as weights, or of the same sign if there
are none. A flow on a system party's account is weighted the same way and is the opening
balances line, seen from the household. Between members is the remainder: change - in +
out - opening balances. Minor units left over go to the largest remainders; ties are
broken by a key derived from the flow's ID and the member's, deterministic but not a
fixed order of members (ADR-0019, decision 4). A transaction without a flow on a
household account moves nothing for any member. S-013 shows these figures over a
period; until then S-007 verifies them per transaction.

The transactions a member recorded are `transactions_recorded_by` (ADR-0074, decision
8; ADR-0075, decision 14): the non-void ones whose first version the member recorded,
each in its current version, latest first by when the first was recorded, ties broken by the transaction's ID, at most a given number, after a
given place (when recorded and the ID) if one is given. Opening balances are not among
them; they are recorded in the accounts section. A place marks where a page ended, so a
transaction recorded or corrected between two pages neither repeats a row nor skips one.
An index on who recorded a version, when, and the transaction keeps the query to the
member's versions.

A transaction is corrected as a whole (S-008; ADR-0010, ADR-0075): the movements, valid
time and note of the new version, each movement naming the flows of the replaced version
it continues, or none. A continued flow keeps its ID, whatever else changes; every other
flow gets a new one. A flow the replaced version does not have, or one named twice, is
rejected. A void is a last version with nothing after it. The checks run in this order:
the transaction exists and is not an opening balance's, it is not void, the version named
is the current one (ADR-0031), then those of recording. A correction that changes nothing
stores no version. The transaction's lock is taken first, then those of every registered
account the replaced or the new version names, in the order of their keys (ADR-0051,
ADR-0075, decision 18).

An opening balance is corrected and voided under its account's lock, its checkpoint and
its transaction with it (ADR-0015). Its balance may always change; its first day only so
that no flow or checkpoint on the account is before it, an aggregate flow counting from
its interval's first day. It is voided only while the account has no other current flow
or checkpoint; whether that is so is reported with it.

The derived position can be asked for as known on an instant: from each fact's latest
version recorded at or before it, void ones left out (ADR-0010, OQ-031).

## Implements

Household's port "does the Ledger refer to this party?" (ADR-0025, ADR-0027).

## Stories

S-002 (implicit accounts), S-003 (registered accounts), S-004 to S-008, S-011, S-015 (accounts), S-016.
