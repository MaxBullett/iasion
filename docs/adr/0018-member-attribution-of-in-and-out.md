# 0018: Members are attributed what their accounts pay and receive

- Status: accepted
- Date: 2026-11-15

## Context

The household wants to see in and out per member. Accounts can belong to several members, and money
moves between members. If Alex pays EUR 500.00 into the joint account, that is neither income nor
spending of the household, but Alex has less of their own.

## Decision

1. **Money out is attributed to the members whose money paid it, money in to those whose account
   received it,** by the ownership shares of that account.
2. **Each flow on its own.** Out is split by the account it leaves, in by the account it reaches.
3. **A transfer is between members,** on a line of its own: each member's share of the account it
   reaches minus their share of the one it leaves. It is never in or out.
4. **The kernel never infers intent.** A fee meant to be Alex's alone is recorded from Alex's
   account.

Examples, with the joint current account owned half and half:

| Transaction | In | Out | Between members |
|---|---|---|---|
| 3,000.00 from ACME GmbH to Alex's account, 800.00 to the joint account | Alex 3,400.00, Sam 400.00 | none | 0 |
| 200.00 from the joint account to Alex's cash wallet, 2.00 from it to Example Bank | none | Alex 1.00, Sam 1.00 | Alex +100.00, Sam -100.00 |

## Alternatives considered

- **Leaving transfers out:** a member's figures no longer add up from opening to closing.
- **Transfers as in and out:** members' out no longer sums to the household's, and moving money
  looks like income.
- **Letting the member say who bears a flow:** the same payment could give different figures
  depending on who entered it.
- **Attributing to who benefits:** the flows do not say.
- **Splitting a transaction as a whole:** with payments from accounts with different owners, it
  blurs who paid for what.

## Consequences

- Each member's figures reconcile, between members sums to zero, and members' in and out sum to the
  household's. Property tests check all three.
- The line between members shows who funds shared costs.
- Buying a security will be out in one unit and in in another (OQ-038).
