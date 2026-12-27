# 0018: In and out are attributed to whose money paid and whose account received

- Status: accepted
- Date: 2026-11-15
- Refines: ADR-0012
- Refined by: ADR-0019, ADR-0020
- Resolves: OQ-035

## Context

Member views show in, out and between members (ADR-0012). Which member is a payment
attributed to when it is made from an account that several own, and which one is income
attributed to?

## Decision

1. **One principle.** Money out is attributed to the members whose money paid it, money in to
   the members whose account received it. Both run through ownership shares, per unit.
2. **Each flow on its own** (ADR-0013). Out is split by the shares of the account it leaves,
   in by the shares of the account it reaches.
3. **A transfer is between members.** Each member gets their share of the account it reaches
   minus their share of the account it leaves. With the same owners and shares on both, that
   is zero for everyone.
4. **The kernel never infers intent.** A fee meant to be Alex's alone is recorded from
   Alex's own account.

Examples, reference household, joint current account owned half and half:

| Transaction | In | Out | Between members |
|---|---|---|---|
| 3,000.00 from ACME GmbH to Alex's current account, 800.00 from ACME GmbH to the joint account | Alex 3,400.00, Sam 400.00 | none | 0 |
| 200.00 from the joint account to Alex's cash wallet, 2.00 from the joint account to Example Bank | none | Alex 1.00, Sam 1.00 | Alex +100.00, Sam -100.00 |
| 3,800.00 from ACME GmbH to Alex's current account, 5.00 from there to Example Bank | Alex 3,800.00 | Alex 5.00 | 0 |

## Alternatives considered

- **Let the member state who bears a flow:** flexible, but the kernel would store
  intent, and the same payment could give different figures depending on who entered it.
- **Attribute by the member who benefits** (in the second example, the fee to Alex,
  who got the cash): needs a notion of benefit that the flows do not contain.
- **Attribute over the whole transaction,** all of its out in proportion to all that its
  members paid. Needed while a flow did not say which account paid it. With two payments from
  accounts with different owners, it blurs who paid for what.

## Consequences

- Each member reconciles, between-members lines sum to zero across the household, and members'
  in and out sum to the household's. They are property tests.
- An opening balance changes attributed positions without being in, out or between members. It
  has a line of its own (ADR-0020).
- "Per unit" is trivial in R1, which is EUR only. Later, buying a security is out in one unit
  and in in another under this rule. Whether in and out should show that is open (OQ-038).
- Amounts are attributed in whole minor units (ADR-0019).
