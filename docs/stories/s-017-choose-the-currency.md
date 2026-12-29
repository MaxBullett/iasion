# S-017: Choose the household's currency

- Task: A1.1 Set up household
- Release: R1
- Rules:
  - [Household: first setup](../../crates/household/SPEC.md#first-setup)
  - [Primitives: Unit](../primitives.md)

As a household member, I want to say which currency we count in, so that Iasion works for us
wherever we live.

The household has one currency, its reporting currency. Everything is recorded and shown in it,
and nothing is converted. Several currencies at once are for a later release (OQ-047).

## Acceptance criteria

Choosing it:

- Given first setup, then it asks for the currency, with nothing chosen beforehand, and cannot be
  completed without one.
- Given first setup, when I search the currencies for "yen" or "JPY", then I find "Japanese yen
  (JPY)".
- Given first setup, when the currency is not one of the national currencies in ISO 4217, such as
  "XAU" (gold) or "ABC", then it is rejected with a typed error.
- Given a household set up before this story, then its currency is EUR, and every recorded fact
  and every figure is unchanged.

Using it:

- Given a household in USD, when I record an opening balance or a flow, then it is stored in USD,
  and every amount I see or enter says USD.
- Given a household in USD, when a request names an amount in EUR, then it is rejected with a typed
  error and nothing is recorded.

Decimals, as ISO 4217 gives them:

- Given a household in JPY, when I record a flow of JPY 1,200, then it is stored and shown without
  decimals, and JPY 1,200.50 is rejected: the yen has no smaller unit.
- Given a household in KWD, when I record a flow of KWD 1.250, then it is stored and shown with
  three decimals, and KWD 1.2505 is rejected.
- Given a household in JPY and the joint account owned 50/50, when I record spending of JPY 1,201
  from it, then the members' parts are whole yen and sum to JPY 1,201.

Reading what is typed. People write 1200.50 as "1,200.50" or "1.200,50", and a phone may offer
only one of the two separators:

- Given a household in EUR, when I type an amount as "1.200", "1,200" or "1200", then it is
  EUR 1,200.00: the euro has no third decimal, so three digits after a separator are thousands.
- Given a household in EUR, when I type "12,50" or "12.50", then it is EUR 12.50, and "1.200,50"
  and "1,200.50" are both EUR 1,200.50.
- Given a household in EUR, when I type "0.500", then it is rejected: it cannot be thousands, and
  the euro has no third decimal.
- Given a household in JPY, when I type "1.200" or "1,200", then it is JPY 1,200, and "12,50" is
  rejected for its decimals.
- Given a household in KWD, when I type "1.200", then it is KWD 1.200, and "1,200" is KWD 1,200.000:
  with three decimals both are possible, so the period is for decimals and the comma for thousands,
  as amounts are shown.
- Given an amount that is typed with separators that fit neither, such as "1,2345.00", then it is
  rejected and nothing is recorded.
- Given an amount that can be read, when I leave its field, then the field shows how it was read,
  such as "1,200.00". One that cannot be read or has too many decimals stays as typed.

Changing it:

- Given a household in EUR with no recorded amount, when I change its currency to JPY, then
  amounts are recorded in JPY from then on, and the version in EUR is still stored.
- Given a household whose only recorded amounts are void, when I change its currency, then it is
  accepted: nothing that counts is in the old one.
- Given a household with an opening balance or a flow that is not void, when I try to change its
  currency, then it is rejected with a typed error, and the page does not offer it.
- Given two requests at the same moment, one that changes the currency and one that records the
  first amount, then one of them is rejected.

## Source

ISO 4217, list one, published by its maintenance agency
([SIX](https://www.six-group.com/en/products-services/financial-information/market-reference-data/data-standards.html)),
as of 2026-09-17: 155 national currencies, 132 with two decimals, 16 with none and 7 with three.
Left out are precious metals, funds and accounting units, and codes for testing.
