# Household context

Part of the context map in [`architecture.md`](../../architecture.md#bounded-contexts)
([ADR-0032](../../docs/adr/0032-r1-bounded-contexts.md)). Upstream of Access, Ledger
and Views. Persistence: schema `household`
([ADR-0033](../../docs/adr/0033-persistence-postgresql-versioned-facts.md)).

## Holds

The household, its members, its boundary and its time zone, and all parties with their
kinds, including the opening party.

## Aggregates and invariants

- **Household:** one household per instance (ADR-0024), held by a unique constraint
  (ADR-0051, decision 5); exactly one opening party, a system party without a name,
  created with it (ADR-0011, ADR-0048); a time zone, an IANA name set at first setup
  (ADR-0030, ADR-0049); the boundary is the set of members (ADR-0023). Adding a member
  locks it with an advisory lock (ADR-0051) and warns on a name a current party has
  (ADR-0048).
- **Party:** members are parties of kind natural person inside the boundary; a party
  never crosses the boundary and never changes kind to or from system; voided only
  while no current fact refers to it (ADR-0025); names stored trimmed and compared
  ignoring case (ADR-0029); every party but a system party has a name (ADR-0048).
  Registering a counterparty (S-002) takes any kind but system, which a member cannot
  name (`CounterpartyKind`); it locks the household like adding a member (ADR-0051)
  and warns on a name a current party has, members included (ADR-0048). The
  counterparties are the current parties outside the boundary that are not system
  parties.

## Ports it owns

- Does the Ledger refer to this party? Asked before voiding a party or correcting its
  kind away from institution (ADR-0025, ADR-0027).
- Does a login identity map to this member? Asked before voiding a member (ADR-0026).

## Stories

S-001, S-002, S-015 (parties).
