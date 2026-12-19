# 0071: A transfer names two accounts and an optional fee, charged on the account it comes from

- Status: superseded by 0072
- Date: 2026-12-18
- Refines: ADR-0060, ADR-0061
- Related: ADR-0009, ADR-0013, ADR-0014, ADR-0015, ADR-0027, ADR-0030, ADR-0051,
  ADR-0065

## Context

ADR-0060 records transfers in the flow form, asking "a second account and an optional
fee" in place of a counterparty, and ADR-0061 reserves the tag `transfer` for S-007.
Neither says what a transfer's request holds, whose implicit account the fee is on,
which account pays it, or what the form shows.

S-007's withdrawal with a fee is EUR -202.00 on the current account, EUR +200.00 on the
wallet and EUR +2.00 on Example Bank's implicit account: the fee comes off the account
the money leaves, and the amount is what arrives. The bank that charges a fee is often
the account's institution (ADR-0027), but not always: an ATM operator may charge its
own, and a cash wallet has no institution.

## Decision

1. **A transfer names the account it comes from and the account it goes to,** both
   registered accounts, a date or an interval (ADR-0065), an amount without a sign, an
   optional fee and an optional note:

   ```json
   {
     "recording": "transfer",
     "from": "<account ID>",
     "to": "<account ID>",
     "date": "2026-10-10",
     "amount": { "amount": "200.00", "unit": "EUR" },
     "fee": {
       "amount": { "amount": "2.00", "unit": "EUR" },
       "counterparty": "<party ID>"
     },
     "note": "Cash for the market"
   }
   ```

2. **The amount is what arrives; the fee is charged on the account it comes from.** The
   backend builds the flows (ADR-0013, ADR-0061, decision 4): the amount and the fee,
   negated, on `from`; the amount on `to`; the fee on its counterparty's implicit
   account. Without a fee there are two flows. A fee the receiving bank deducts is
   recorded as the transfer and money out on the receiving account.
3. **The fee names its counterparty,** checked as money out's is: a current party
   outside the boundary that is not a system party, of any kind. The fee is money out
   on that party's implicit account. Its amount follows the amount's rules: whole
   cents, without a sign, more than zero (ADR-0030, ADR-0061, decision 3).
4. **A fee shares the transfer's valid time,** a date or an interval: an aggregate
   transfer may carry the fees of its interval in one amount (ADR-0009).
5. **Both accounts are tracked, and the valid time is after both opening balances**
   (ADR-0014, ADR-0015). The ledger locks both accounts (ADR-0051).
6. **The two accounts differ.** A transfer from an account to itself is rejected with
   `same-account`.
7. **Problems say which field they are about.** A problem about one of the two accounts
   (`unknown-account`, `implicit-account`, `not-tracked`, `before-opening-balance`)
   names it in `accounts`, as the problems about one party name it in `parties`. A
   problem about an amount (`not-whole-minor-units`, `amount-out-of-range`,
   `zero-amount`) carries `pointer`, a JSON Pointer (RFC 6901) into the request:
   `/amount` or `/fee/amount`, for every kind of recording. A problem about the fee's
   counterparty names it in `parties`, as for money in and out.
8. **The form, with "Transfer" chosen** (ADR-0060, decision 2):

   | Label | Control | Behaviour |
   |---|---|---|
   | From | Account combobox | The Account field, relabelled; keeps its value when the choice changes. |
   | To | Account combobox | In place of the counterparty. Lists every tracked account; the same account as From gets `same-account`'s message here. |
   | When | Date field | Unchanged: a date or an interval. |
   | Amount | Amount | What arrives. |
   | Fee | Amount | Optional; empty is no fee. |
   | Charged by | Counterparty combobox | Shown once a fee is entered (patterns.md, Entering data). Prefilled with From's institution, if it has one; "New counterparty…" as for money in and out. |
   | Note | Text | Unchanged. |

## Consequences

- A transfer with a fee is one transaction with three flows. Its flows on household
  accounts do not count in in and out; the fee does, as out (S-007,
  `counts_in_in_and_out`).
- S-007's criteria on household in and out and on the per-member view are verified
  against the ledger's figures until S-013 shows them; the allocation of a transfer to
  members ("between members", ADR-0012, ADR-0018) is built in the Ledger with S-007.
- S-007 gains criteria for a transfer to the same account and a fee on an aggregate
  transfer.
- `crates/ledger/SPEC.md` and the OpenAPI description follow these decisions with
  S-007's implementation.

## Alternatives

- **The fee on the institution of the account it comes from, without asking:** a field
  fewer, but wrong for an ATM operator's fee, and a cash wallet has no institution. The
  prefill gives the same speed in the common case.
- **A choice of which account pays the fee:** covers a fee the receiving bank deducts,
  a rare case between one's own accounts, with one more control on the most frequent
  form. Money out on the receiving account records it.
- **The amount as what leaves, fee included:** a statement shows what arrived at the
  wallet and the fee separately, so the person would have to add them up.
- **A fee only on a transfer on one date:** an aggregate transfer's fees would need a
  transaction of their own, for no rule of the domain.
- **Hiding From's account in To's list:** the rule stays the backend's, and an account
  missing from a list reads as a fault.
- **`accounts` or `parties` for the amounts too:** an amount has no ID to name.
