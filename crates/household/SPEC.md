# Household

Who the household is: its members, its time zone and its currency. Also every other party that money comes
from or goes to.

Every other context builds on this one, and refers to its members and parties by ID. Terms are
in the [glossary](../../docs/glossary.md). Links to ADRs lead to reasons, not to further rules.

Parts marked **not built** are decided, but no story has built them yet.

## The household

- An instance holds one household.
- **Boundary:** the set of members. It is not edited on its own. The household itself is not a
  party and owns nothing.
- **Time zone:** an IANA name such as `Asia/Tokyo`, looked up ignoring case. The time zone
  database is compiled into the program, so changed rules arrive with a new release.
- **Today** is the current date in that time zone. The application layer works it out and
  passes it to whatever needs it.
- **Currency:** one of the 155 national currencies of ISO 4217, by its code, such as `JPY`.
  Every amount is recorded and shown in it, with the decimals ISO 4217 gives it. The list is
  compiled into the program ([S-017](../../docs/stories/s-017-choose-the-currency.md), Source).

### Changing the currency

Any member can change it as long as **no amount counts**: no transaction and no checkpoint that
is not void. An opening balance has both, so it holds the currency even at 0.00. Nothing is ever
converted.

Checks, in this order:

1. The new currency is known.
2. The version it replaces is the current one.
3. No amount counts, unless the currency is the one the household has. Then nothing is stored.

Void amounts stay stored in the currency they were recorded in.

## Parties

| | Member | Counterparty | System party |
|---|---|---|---|
| What it is | A person inside the boundary | Anyone outside it | Exists for bookkeeping only |
| Kind | Natural person | Natural person, legal entity, institution, public body or aggregate | System |
| Name | Required | Required | None. Views name it by its role |
| Created | By first setup, then added by a member | Registered by a member | By first setup |
| Implicit account | None | One, created with it | One, created with it |

- There is one system party, the **opening party**. Opening balances come from it.
- An **aggregate** stands for many parties at once, such as "Grocery merchants".
- A party never crosses the boundary: a member cannot become a counterparty, or the reverse.
- A party never becomes a system party, and a system party never becomes anything else.

### Names

- Stored trimmed, in the case they were typed in. A name that is empty after trimming is
  rejected.
- Two names are the same if they are equal ignoring case. That is Unicode's case folding, the
  same in every language: "Straße" and "STRASSE" are the same name.
- Adding a member or registering a counterparty under the name of any current party, member
  or not, is a warning that the member can override. Two parties may share a name.

## First setup

First setup creates, all or nothing:

- the household with its time zone and its currency,
- the first member,
- the opening party with its implicit account,
- the login identity that lets the first member sign in ([Access](../access/SPEC.md)).

All of it is recorded by the first member. Further members are added afterwards.

Checks, in this order:

1. No household exists.
2. The request comes from the email named for first setup.
3. The member's name is not empty.
4. The time zone is known.
5. The currency is known.

Of two first setups at the same moment, one is rejected because a household exists.

## Correcting and voiding

**Not built (S-015),** except that everything here is stored as versions already. The rules for
versions are those of the [ledger](../ledger/SPEC.md#correcting-and-voiding).
([ADR-0010](../../docs/adr/0010-corrections-as-versions.md))

A corrected version says how it always was. Nothing here has a date from which it applies.

- **Names** can be corrected freely.
- **Kinds** can be corrected, but not to or from system, and a member stays a natural person. A
  party stays an institution while an
  account names it as its institution.
- **The time zone** can be corrected. That changes what today is from then on, and never a
  date already recorded. No story covers this yet.
- **The currency** can be [changed](#changing-the-currency) while no amount counts. This one is
  built.
- **Voiding a party** is possible only while no current fact refers to it. Its implicit account
  is part of it and is voided with it. These refer to a party:
  - an account it owns or is the institution of, its implicit account aside,
  - a flow from or to its implicit account,
  - a login identity that maps to it.

## Storage

PostgreSQL schema `household`, which only this crate reads and writes. The household and each
party have a row of identity and a table of versions, to which the application can only add.
([ADR-0033](../../docs/adr/0033-persistence-postgresql-versioned-facts.md))

Whether a party is a member, and whether it is the opening party, is part of its identity, so
no version can change it.

Adding a member and registering a counterparty lock the household before they look at the
names. So of two parties added under one name at the same moment, the second gets the
warning. Changing the currency takes the same lock, and every command that writes an amount
shares it. So amounts can be recorded side by side, but none in a currency the household is just
leaving. First setup needs no lock: the table holds one household at most.

## What it asks other contexts

Before a correction or a void, and only to know whether it is allowed:

- **Ledger:** does an amount count? For changing the currency.
- **Ledger:** does a current fact refer to this party?
- **Access:** does a login identity map to this member?

Household defines the questions and the other context answers them, so that it depends on
neither. ([ADR-0032](../../docs/adr/0032-r1-bounded-contexts.md)) Only the first is built, the
others come with S-015.

## Stories

S-001 and S-002 are built, and S-017 except for its interface. S-015 will add to this spec.
