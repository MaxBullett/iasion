# Ledger

What the household has and what moved: accounts, opening balances, transactions with their
flows, and checkpoints. Also the figures that follow from these alone: positions, what
counts as in or out, and what a transaction moves for each member.

Refers to Household's parties by ID. Classification and Views build on it. Terms are in the
[glossary](../../docs/glossary.md), the kernel's rules in
[primitives.md](../../docs/primitives.md). Links to ADRs lead to reasons, not to further
rules.

Parts marked **not built** are decided, but no story has built them yet.

## Accounts

There are two kinds.

| | Registered account | Implicit account |
|---|---|---|
| Created | By a member | With its party: first setup creates the opening party's, registering a counterparty its own |
| Owned by | Members only | Its party alone, share 1/1 |
| Name | Required | None. Views name it after its party |
| Institution | Optional | None |
| Opening balance | Needed before anything else is recorded on it | Never |

- A party outside the boundary has its implicit account and no other. A loan is a registered
  account with a negative position, held at the lender.
- Members have no implicit account: what a member holds is in an account they own.
- **Owners:** each is named once. Shares are exact fractions greater than 0 that sum to
  exactly 1. Shares are rejected as too precise if a denominator does not fit a signed 64-bit
  integer, or their exact sum does not fit 128 bits.
  ([ADR-0019](../../docs/adr/0019-exact-shares-and-whole-minor-units.md))
- **Name:** stored trimmed, never empty. A name that another registered account has, ignoring
  case, is a warning that the member can override.
- **Institution:** a party of kind institution.
- **Unit:** an account records none. Every amount is in the
  [household's currency](../household/SPEC.md#the-household) (OQ-047). One in another is rejected.

### Registering an account

An account can be registered with a starting point. Then both are stored, or neither.
Checks, in this order:

1. The name, then the owners and their shares.
2. The starting point's balance, if there is one.
3. The owners are members, and the institution is one.
4. The first day is not after today.
5. No other registered account has the name. This comes last, so that confirming the warning
   never leads to an error that could have been fixed first.

## Opening balances

An opening balance states what an account held at the end of a date. It is what the UI calls
a starting point: a **first day** and the balance at its start. A first day of 1 Oct with
EUR 2,450.00 is an opening balance of EUR 2,450.00 at the end of 30 Sep. A new account
starts at 0.00.

- It is one fact made of a checkpoint and a transaction, which are only ever written,
  corrected and voided together. The transaction has one flow of the balance, from the opening
  party to the account, or the other way round if the balance is negative. So a position
  always follows from flows alone. ([ADR-0011](../../docs/adr/0011-opening-balance-as-transaction.md))
- An account has at most one that is not void.
- The balance is in the household's currency, in whole minor units (cents for EUR, yen for JPY),
  and below 10^18 either way. It may be negative.
- Every flow and checkpoint on the account is dated on or after the first day.
- The first day is today at the latest.
- Recording what happened before it means correcting it to an earlier day first. Nothing in the
  app helps with that yet.

Checks when recording, in this order: the balance, the account (it exists and is registered),
the first day, and that there is no opening balance yet.

## Transactions

A **flow** is an amount that goes from one account to another: EUR 50.00 from the current
account to Corner Grocer. A **transaction** is one or more flows recorded together, because
they happened together. Most have one flow. A withdrawal of EUR 200.00 with a fee of EUR 2.00
has two:

| Flow | From | To | Amount |
|---|---|---|---|
| Withdrawal | Current account | Cash wallet | 200.00 |
| Fee | Current account | Example Bank | 2.00 |

The current account goes down by 202.00, the wallet up by 200.00.
([ADR-0013](../../docs/adr/0013-a-flow-goes-from-one-account-to-another.md))

- The two sides of a flow are different accounts, and at least one is a registered account. A
  counterparty stands for its implicit account.
- An amount has no sign and is more than zero, except in an opening balance of 0.00.
- The flows keep the order they were recorded in. Two flows with the same sides stay two, so
  that each can have its own purpose.
- What someone withholds before paying a member is recorded in full. A salary of 4,000.00 with
  1,000.00 withheld as tax is 4,000.00 from the employer to the current account, and 1,000.00
  from the current account to the tax office.
- All flows share the transaction's **valid time**: a date, or an interval whose first and
  last day both count. An interval stands for many flows, such as a month of groceries, and
  is never spread over its days. An interval of one day is stored as that date.
  ([ADR-0009](../../docs/adr/0009-valid-time-intervals-for-aggregate-flows.md))
- An optional **note** is stored trimmed. A note that is empty after that is no note.
- An optional **occurred-at**, the instant a source gives for it. **Not built:** nothing
  records one yet, and there is no column for it.
- Positions may go negative, on cash wallets too. Rejecting that would make the order in
  which things are entered matter.

### Recording

Checks, in this order. The first that fails is the answer, and it names the flow and the side
or amount at fault:

1. **Shape:** there is a flow; every amount is in the household's currency, in whole
   minor units, below 10^18 and more than zero;
   then, flow by flow, a side is a registered account and the two sides differ.
2. **What is named,** flow by flow, `from` before `to`: an account exists and is registered; a
   counterparty exists and is neither a member nor a system party.
3. **Valid time:** the interval does not end before it starts. Then, for each registered
   account in the order first named: it has an opening balance, the first day of the valid
   time is not before the account's first day, and the last is not after today. Flows that are
   still to come belong in a projection, not in the ledger.

### Listing what a member recorded

The transactions a member recorded, latest first, in pages. Who recorded the **first**
version counts, and when, so a correction changes neither the list nor the place in it. Void
transactions and opening balances are left out. A page starts after the last transaction of
the one before, so nothing recorded or corrected in between repeats a row or skips one.

## Checkpoints

A checkpoint is a balance observed at the end of a date, such as a statement's. It does not
change the position. Today only opening balances contain one.

**Not built (S-011):** recording one.

- One per account and date. On the opening balance's date there is one already.
- Its account has an opening balance, and it is dated on or after the first day and not after
  today.
- It may be zero or negative.
- It keeps an opening balance from being voided, or from moving past it, as a flow does.

## Correcting and voiding

Facts are never changed. A correction adds a version that replaces the one before it in every
current figure, for all dates. A void adds a last version: the fact counts nowhere, and
nothing can follow. Earlier versions stay stored.
([ADR-0010](../../docs/adr/0010-corrections-as-versions.md))

- Every version records when it was recorded and by which member. All versions one command
  writes share that time. Any member may correct or void any fact.
- A correction or void names the version it replaces. If that is not the current one, it is
  rejected and answered with the current one. Nothing is merged.
- A correction that would break a rule for another fact is rejected and names that fact.
- A correction that changes nothing stores no version.

### Transactions

A transaction is corrected as a whole: flows, valid time and note. Anything can change, its
accounts and direction included.

Each flow of the new version names the flow of the replaced version that it continues, or none.
A continued flow keeps its ID, and with it its purpose, as long as it still counts as in or
out. Every other flow gets a new ID. ([ADR-0016](../../docs/adr/0016-purposes-on-flows.md))

Checks, in this order: the transaction exists and is not part of an opening balance; it is
not void; the version named is current; the flows named are in that version, each named once;
then the checks of recording.

### Opening balances

- The balance can always be corrected.
- The first day can move to any day up to today that leaves no flow before it. For an
  interval, its first day counts. The transactions in the way are named, earliest first.
- It can be voided only while the account has no other flow. After that, a new one can be
  recorded. Lists of accounts say whether it can be.

Checks when correcting, in this order: it exists; it is not void; the version named is
current; the balance; the first day against today, then against the flows.

### Accounts

**Not built (S-015).**

- Name, owners, shares and institution can be corrected, under the rules for registering. The
  owners stay members, and the institution one of kind institution.
- A corrected ownership share applies to all dates.
- An account can be voided while no flow or checkpoint is on it besides its opening balance,
  which is voided with it. Voiding one with flows is OQ-052.

## Figures

### Position

The position of an account at a date is what arrived minus what left, up to the end of that
date. A flow over an interval counts in full from its last day.
([ADR-0014](../../docs/adr/0014-end-of-day-positions-and-occurred-at.md))

- **Approximate** from the first day of such an interval up to the day before its last.
- **Unknown** for a registered account before its opening balance, or without one. Never
  zero.
- An implicit account has a position at every date. It says what the household exchanged with
  that party, not what the party has.
- A position can be asked for **as known on** an instant: from the versions recorded up to
  then.

### In and out

| From | To | Counts as |
|---|---|---|
| Counterparty | Registered account | In |
| Registered account | Counterparty | Out |
| Registered account | Registered account | Neither: a transfer |
| System party, on either side | | Neither: an opening balance |

So a withdrawal counts as neither, and the fee on it is out.

### Per member

What a flow moves for each member, worked out from the shares of the registered accounts it
touches. ([ADR-0018](../../docs/adr/0018-member-attribution-of-in-and-out.md),
[ADR-0019](../../docs/adr/0019-exact-shares-and-whole-minor-units.md))

| Flow | What each member gets |
|---|---|
| In | Their share of the account it reached, as in |
| Out | Their share of the account it left, as out |
| Transfer | Their share of the account it reached minus their share of the one it left, as **between members** |
| Opening balance | Their share of the account, as opening balance |

- Example: EUR 200.00 from the joint account, owned half and half, to Alex's cash wallet is
  between members +100.00 for Alex and -100.00 for Sam.
- For each member, the change in what they own is in - out + between members + opening
  balances. Between members sums to zero over the household.
- Every split is in whole minor units: each member's part is rounded down, and the units left over
  go to the largest remainders. Ties are broken by a key from the IDs of the flow and the
  member, so the same member does not always get the extra unit.

**Not built (S-013):** these figures over a period.

## Storage

PostgreSQL schema `ledger`, which only this crate reads and writes. Every fact has a table of
identities and a table of versions, to which the application can only add.
([ADR-0033](../../docs/adr/0033-persistence-postgresql-versioned-facts.md))

A command is one database transaction. The application layer (`crates/app`) runs it and makes
the checks that need more than the ledger: who a party is, and what today is in the
household's time zone. This crate does not depend on Household.

A command locks what it checks before it reads it:

- A command that writes amounts first shares the household's lock, so that the
  [currency](../household/SPEC.md#changing-the-currency) stays while it runs.
- Recording a transaction locks every registered account it names.
- Correcting or voiding one locks the transaction, then every registered account of the old
  and the new version.
- Anything about an opening balance locks its account.
- Registering an account locks the household, because it checks parties and names.

Accounts are locked in the order of their lock keys, and a transaction always before its
accounts, so two commands never wait for each other in a circle.

## What other contexts ask

Household asks whether any current fact refers to a party before it voids one. **Not built
(S-015).**

## Stories

S-002 to S-008 are built, S-002 for its implicit accounts. S-011, S-013, S-015 and S-016 will
add to this spec.
