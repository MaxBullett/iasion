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
  (ADR-0011, ADR-0015).
- **Transaction:** flows net to zero per unit (ADR-0013); flows on registered accounts
  dated after the account's opening balance (ADR-0014, ADR-0015, ADR-0056); flows not
  after today (ADR-0030).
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

## Implements

Household's port "does the Ledger refer to this party?" (ADR-0025, ADR-0027).

## Stories

S-002 (implicit accounts), S-003 (registered accounts), S-004 to S-008, S-011, S-015 (accounts), S-016.
