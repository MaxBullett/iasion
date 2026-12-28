# 0019: Ownership shares are exact fractions, and splits are in whole cents

- Status: accepted
- Date: 2026-11-15

## Context

Three equal shares cannot be written as decimals that sum to exactly 100%, and half of EUR 54.21
is not a whole cent. Yet shares must sum to 1, and members' figures to the household's (ADR-0018).

## Decision

1. **A share is a fraction** of two integers. The shares of an account sum to exactly 1. The form
   may offer percentages or "split equally".
2. **Splits are in whole minor units** of the flow's unit, cents for EUR.
3. **Largest remainder.** Each member's part is rounded down. The cents left over go, one each, to
   the largest remainders.
4. **Ties are broken by a key from the flow's ID,** not by a fixed order of members, so that the
   extra cent does not always go to the same one.
5. **A flow is split once for each registered account it touches,** by the shares of that account.
6. **A member's figure is the sum of their splits,** so everything reconciles exactly.

EUR 54.21 from an account owned half and half is 27.11 and 27.10.

## Alternatives considered

- **Percentages with fixed decimals:** thirds never sum to 100%.
- **Fractions of a cent in member figures:** rounding for display breaks the sum on screen.
- **Rounding each part on its own:** the parts do not sum to the flow.
- **The remainder to the first owner:** always favours one member.
- **A position as share times balance:** no longer the sum of the member's flows.

## Consequences

- A member's part of a position can differ from share times balance by a few cents.
- The key that breaks ties must never change, or old figures would.
- Every unit needs a known smallest amount.
