# S-013: View in and out

- Task: A2.2 View in and out
- Release: R1
- Rules:
  - [Views: in and out](../../crates/views/SPEC.md#in-and-out)
  - [Ledger: per member](../../crates/ledger/SPEC.md#per-member)

As a household member, I want to see inflows and outflows for a period by purpose,
counterparty or account, so that I know where money comes from and where it goes.

## Acceptance criteria

- Given flows in October 2026, when I view in and out for October 2026, then in and out
  are netted per purpose, purposes with net in are listed as income and purposes with net
  out as spending, and flows without a purpose are shown under "Unclassified" as in and
  out separately.
- Given spending of EUR 54.20 at Corner Grocer and a refund of EUR 20.00 from Corner
  Grocer in the same period, both with the purpose "Groceries", then Groceries shows
  spending of EUR 34.20.
- Given the same spending and refund and nothing else in the period, then in is EUR 20.00 and
  out is EUR 54.20, whichever grouping is shown.
- Given the same spending and refund, when I view by purpose, then the Groceries line says that
  it is EUR 20.00 in and EUR 54.20 out, and the view says that EUR 20.00 was taken off on both
  sides.
- Given the same spending and refund, when I group by counterparty, then Corner Grocer is listed
  with EUR 54.20 under what went out and with EUR 20.00 under what came in.
- Given flows on Alex's current account and on the joint account, when I group by account, then
  each account is listed with what went out of it and what came into it, transfers between them
  are left out, and the view says so.
- Given in of EUR 5,000.00, out of EUR 3,000.00 and a transfer of EUR 800.00 from the joint account
  to the mortgage in the same period, then the chart shows EUR 800.00 that went into the
  mortgage and EUR 1,200.00 that stayed in our accounts.
- Given a current account that opens the period at EUR -200.00 and closes it at EUR 500.00, then the
  chart shows EUR 200.00 as paid off on that account and EUR 500.00 as stayed.
- Given any period, when I group by counterparty or by account, then the lines add up to in and
  to out.
- Given a purpose whose in and out net to exactly zero in the period, then it is listed in
  a group of its own, "Netted to zero", below income and spending, with its gross in and
  out visible on expansion. It never disappears.
- Given a transaction whose flows are all between household accounts, then it adds nothing
  to the household view.
- Given flows from or to a system party (e.g. the opening party, for opening balances),
  then they are neither in nor out. They appear on that party's line of the
  reconciliation, "Opening balances".
- Given spending of EUR 54.20 from the joint account with shares 50/50, when I view per
  member, then each member shows out EUR 27.10.
- Given spending of EUR 54.21 from that account, then one member shows out EUR 27.11 and
  the other EUR 27.10, and between members is zero for both.
- Given income of EUR 3,800.00 from ACME GmbH, of which EUR 3,000.00 arrive on Alex's
  current account and EUR 800.00 on the joint account, then in is EUR 3,400.00 for Alex
  and EUR 400.00 for Sam, and between members is zero.
- Given a cash withdrawal of EUR 200.00 from the joint account into Alex's cash wallet
  with a EUR 2.00 fee, then out is EUR 1.00 for each member, and between members is EUR
  +100.00 for Alex and EUR -100.00 for Sam.
- Given income of EUR 3,800.00 from ACME GmbH from which Example Bank withholds a fee of
  EUR 5.00, so that EUR 3,795.00 arrive on Alex's current account, recorded in full, then
  Alex shows in EUR 3,800.00 and out EUR 5.00.
- Given one transaction that pays EUR 50.00 from the joint account and EUR 10.00 from
  Alex's current account, then out is EUR 35.00 for Alex and EUR 25.00 for Sam, and
  between members is zero: each flow is split by the shares of its own account.
- Given a period that starts on or before the date of an account's opening balance, then
  the view is flagged partial once, with a note naming the account as not tracked before
  that date. Purpose lines are not flagged one by one.
- Given an aggregate flow for 2026-10-01 to 2026-10-31, when I view October 2026 or any
  period containing it, then it counts in full.
- Given the same aggregate flow, when I view 2026-10-15 to 2026-11-15, then it is
  excluded, and its line in the grouping shown ("Unclassified" by purpose, if it has none) and the
  totals are flagged partial, naming the aggregate.
- Given the October example in the views spec with opening balances at 2026-09-30, when I
  view per member, then Alex shows opening 2,000, in 3,000, out 300, between members -500,
  closing 4,200, and Sam shows opening 2,000, in 2,500, out 300, between members +500,
  closing 4,700.
- Given Sam's cash wallet with an opening balance of EUR 80.00 at 2026-10-10 and all other
  accounts with opening balances at 2026-09-30, when I view October 2026, then the opening
  figure leaves the wallet out and names it as not tracked, the line "Opening balances"
  shows EUR 80.00 for Sam and for the household, and the view reconciles.
- Given any period, then each member reconciles (opening + opening balances + in - out +
  between members = closing), between-members lines sum to zero across the household, and
  members' in and out sum to the household's in and out, all in whole cents.
- Given the in and out view, when I choose a month, a quarter, a year, or a first and a last
  day of my own, then it shows that period, both days included.
- Given a first day after the last day, then the field says so and the view keeps the period it
  showed.
- Given the in and out view, when I switch between chart and list, then period, member, grouping
  and figures stay the same, and this device opens with that view from then on. Before I have
  chosen, a desktop starts with the chart and a phone with the list.
- Given the in and out view, when I open a line (a purpose, a counterparty, an account, or
  Unclassified in or out), then its flows are listed with their transactions, and I can open
  each transaction (S-016).
