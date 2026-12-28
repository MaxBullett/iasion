# S-008: Correct or void a flow

- Task: A1.8 Correct the past
- Release: R1
- Rules:
  - [Ledger: correcting and voiding](../../crates/ledger/SPEC.md#correcting-and-voiding)

As a household member, I want to fix a flow I entered wrongly, so that mistakes do not
stay in the figures.

## Acceptance criteria

- Given a recorded flow of EUR 54.20, when I correct the amount to EUR 45.20, then views
  use EUR 45.20 and the original fact is still stored with its recorded time.
- Given a recorded flow, when I void it, then it no longer affects any view, and the
  original fact is still stored.
- Given a cash withdrawal with a fee, when I correct the fee, then a new version of the
  whole transaction is stored, with both flows.
- Given a corrected flow, when figures are queried as known on a time before the
  correction was recorded, then the original amount is used. The time is a UTC instant,
  not a date. In R1 this is a query capability of the backend, covered by tests, with no
  UI.
- Given a correction, then no reversing flow appears in any view.
- Given Alex and Sam both open the same transaction, when Sam saves a correction after
  Alex has saved one, then Sam's correction is rejected with a typed error naming the
  current version, and Alex's stays current.
- Given a transaction with a note, when I change only the note, then a new version of the
  transaction is stored; its flows and their purposes are unchanged.
- Given a flow recorded on Alex's current account, when I correct its account to the joint
  current account, then its amount no longer counts in the position of Alex's account and
  counts in that of the joint account, and the original version is still stored. Given the
  joint account's opening balance is on or after the flow's date, then it is rejected with
  a typed error.
- Given money in recorded by mistake for money out, when I correct it to money out, then
  the flow keeps its ID and its two sides have changed places.
- Given a payment with a fee, when I correct the fee's amount, then its flow keeps its ID;
  when I remove the fee, then its flow is not in the new version; when I add a fee again,
  then its flow has a new ID.
- Given a recorded flow, when I save a correction that changes nothing, then no new
  version is stored.
- Given a void transaction, when I correct or void it, then it is rejected with a typed
  error.
- Given Sam corrected a transaction after Alex opened it, when Alex voids it, then the
  void is rejected with a typed error naming the current version, and Alex sees the
  current values before voiding it again.
- Given I recorded three flows, when I correct the oldest, then it keeps its place in my
  last recorded flows and shows the new values; when I void it, then it is no longer
  listed.
- Given I am correcting a flow and its counterparty is not registered, when I register it
  from the picker, then I return to the correction with it chosen and everything else I
  entered kept.
- Given an opening balance, when I correct its amount, then a new version of the opening
  balance is stored, with its checkpoint and its transaction written together.
- Given an opening balance at 2026-09-30, when I correct its date to an earlier date, then
  it is accepted.
- Given an opening balance at 2026-09-30 and a flow on the account at 2026-10-14, when I
  correct the opening date to 2026-10-14 or later, then it is rejected with a typed error
  naming the flow. The same holds for a checkpoint on the account.
- Given an opening balance on an account with other flows or checkpoints, when I void it,
  then it is rejected with a typed error naming them, and the UI does not offer it.
- Given an opening balance on an account with no other facts, when I void it, then a new
  opening balance can be recorded for that account. In the UI this is correcting the
  account's starting point to "Later".
- Given Sam voided a transaction after Alex opened it, when Alex corrects or voids it,
  then the typed error and the dialog say that Sam voided it, and when.
