# 0075: Correcting and voiding start from the fact's row, one dialog per intent

- Status: proposed
- Date: 2026-12-27
- Supersedes: ADR-0074, decision 7
- Refines: ADR-0016, decision 7; ADR-0025, decision 6; ADR-0031, decision 1; ADR-0061,
  decision 8; ADR-0062, decision 3; ADR-0074, decisions 2 and 8
- Related: ADR-0010, ADR-0015, ADR-0017, ADR-0051, ADR-0062, ADR-0067, ADR-0069,
  ADR-0072, S-008, S-015, OQ-048, OQ-049, OQ-052

## Context

S-008 corrects and voids transactions and opening balances. What a correction is was
decided before: a new version of the whole fact (ADR-0010), of anything but its identity
(ADR-0017), naming the version it replaces (ADR-0031). Open were where a member starts
one, what it looks like, what happens on a conflict, which flows of the new version
continue the old ones, and the API.

S-015 corrects and voids parties, accounts and purposes, S-011 checkpoints. What S-008
builds is the pattern for them, so this decides that part of OQ-048.

ADR-0074, decision 7 has an "Undo" button on each recent entry. It is the void of
ADR-0010, which is final, on a row that may be weeks old: "Undo" says less than it does.

## Decision

### Where it starts

1. **Each fact's row has two icon-only buttons: a pencil that corrects it and a trash
   can that voids it.** They are always visible, neutral in colour, and named after what
   they do to which fact ("Correct EUR 54.20 to Corner Grocer, Wed 14 Oct 2026"). The
   tooltip on hover and focus says only "Correct" or "Void": the row says the rest, and a
   sentence does not fit a small screen. A transaction with movements the form has no
   fields for, recorded through the API, has no pencil.
2. **For a transaction, the row is its recent entry** (ADR-0074). The list holds what the
   signed-in member recorded, so in the UI a member corrects their own entries until
   S-016 lists an account's transactions. The API lets any member correct or void any
   transaction.
3. **For an opening balance, it is the line of its own in the account's row** ("Tracked
   from …"), not the row as a whole: the account is another fact, and S-015 gives it its
   own pair. The line has only the pencil.
4. **Taking an opening balance back is a correction of the account, not a void of its
   own.** To the member, an account without a starting point is still there, only not
   tracked yet, as when "Later" was chosen while registering it (ADR-0069). So the
   pencil's form asks "Start tracking" as registering does, and "Later" voids the opening
   balance. A new one can be recorded, so nothing asks for confirmation. The question
   shows only while the opening balance can be voided: while the account has no flow or
   checkpoint besides it (ADR-0015, decision 6). After that, what is wrong is the balance
   or the first day. The trash can is the account's own, and comes with S-015: it voids
   the account with its opening balance, which does not count as a fact that refers to it,
   as a party's implicit account does not (ADR-0025, decision 7). Voiding an account
   together with its flows, or moving them, is OQ-052.

### The dialogs

5. **One dialog per intent.** The pencil opens the form the fact was recorded with, every
   field filled with the current version, "Save correction" and "Cancel". It does not
   void. The trash can opens a confirmation that names the fact, says that it will no
   longer count in any figure and that this cannot be reversed, with "Void transaction"
   and "Keep it", where focus starts, so that pressing Enter
   twice voids nothing. The UI calls an opening balance a starting point, as it does when
   recording one (ADR-0069).
6. **Creating a party from a picker is a detour in the same dialog,** never a second one.
   The dialog's content changes to the party's form, with the task it belongs to on a
   line above its title. "Register" registers the party at once and returns with it
   chosen; "Back" and Escape return without. What was entered in the correction is
   kept. A detour never opens another one. On the page, outside a dialog, the pickers
   keep opening a dialog.
7. **After a correction** the dialog closes, the row shows the new version in its place
   and flashes once, and focus goes back to its pencil. **After a void** the row goes, and
   focus goes to the trash can of the next row, or of the one before it, or with none
   left to the form's first control. Taking an opening balance back puts "No starting
   point" and "Record starting point" back, with focus on that button. Either is said once in the
   visually hidden status region (ADR-0074, decision 4).
8. **A correction that changes nothing cannot be saved:** "Save correction" is disabled
   until a value differs from the current version. Values are compared, not how they are
   written: "54.2" is 54.20. Input that cannot be read counts as a change, so that saving
   says at the field what is wrong. The backend stores nothing for such a correction
   either and answers with the current version.

### Conflicts

9. **The typed error carries the current version in full,** with the member who recorded
   it and when, not only its number. In the correction dialog, an error box above the
   buttons says who corrected it, when and what it is now, and offers "Use current
   version", which fills the form with it. "Save correction" cannot be pressed until
   then, and what was typed stays visible. There is no way to save over it. The
   confirmation of a void shows the new values and has to be pressed again.
10. **If the fact was voided meanwhile,** both dialogs say by whom and when ("Sam voided
    this transaction at 14:32.") and offer only "Close", and the row goes. The typed error
    carries the version that voided it.

### Which flows continue

11. **A flow keeps its identity by its role in the transaction, not by its values.** The
    main movement continues the main movement and the fee the fee, whatever changes:
    amount, valid time, account, counterparty, who charged it.
    - From money in to money out or back, each flow stays on its side: the
      counterparty's flow is still the counterparty's, with the other sign.
    - A fee that is removed ends its two flows. A fee added later has new ones.
    - A counterparty changed to an account of the household keeps the flow, which can no
      longer carry a purpose and loses it (ADR-0017, decision 1).
12. **A movement of a correction names the flows it continues,** the one on its `from` and
    the one on its `to`, or neither if it is new. A flow that is not in the version being
    replaced, or is named twice, is rejected (`unknown-flow`).
13. **A version stores the order of its flows.** Until now they were read in the order of
    their IDs, which is the order of the movements only in a first version: turning money
    in into money out would list `to` before `from`. Flows stored without an order are
    first versions and keep the order of their IDs.

### The recent entries

14. **A corrected transaction keeps its place.** The list holds and orders transactions by
    their first version: who recorded it and when. A correction, by whoever, neither moves
    the row nor takes it to another member's list. A row does not say that it was
    corrected.

### The API

15. **Commands are POST to the fact** (ADR-0036, decision 6), and each names the version
    it replaces:
    - `POST /api/transactions/{id}/correction`: the body of recording (ADR-0072, decision
      1) with `version`, and on each movement an optional `continues`:

      ```json
      {
        "version": 1,
        "date": "2026-10-10",
        "movements": [
          {
            "from": { "account": "<account ID>" },
            "to": { "counterparty": "<party ID>" },
            "amount": { "amount": "45.20", "unit": "EUR" },
            "continues": { "from": "<flow ID>", "to": "<flow ID>" }
          }
        ],
        "note": "Groceries for the weekend"
      }
      ```

      It answers `200` with the transaction as recording does (ADR-0061, decision 5).
    - `POST /api/transactions/{id}/void` with `{"version": 1}` answers `204`.
    - `POST /api/opening-balances/{id}/correction` with `version`, `first_day` and
      `balance` (ADR-0069), and `POST /api/opening-balances/{id}/void` with `version`,
      answer `200` with the account. The path names the opening balance, not the account:
      after a void a new one starts again at version 1, so the account and a version
      number could mean either.
    - An opening balance in an answer gains `id`, `version` (number, when and by whom, as
      for a transaction) and `can_void`.
    - An opening balance's own transaction is not found under `/api/transactions/{id}`:
      it is corrected with its opening balance (ADR-0015, decision 3).
16. **New problems,** besides those of recording:
    - `version-not-current` (409): with `current`, the current transaction, or the
      account for an opening balance (decision 9);
    - `already-void` (409): the fact is void; with `voided`, the version that voided it:
      its number, when and by whom (decision 10);
    - `unknown-transaction`, `unknown-opening-balance` (404): no such fact, or a path
      whose ID is not one;
    - `unknown-flow` (422, decision 12), with a `pointer` such as
      `/movements/0/continues/from`;
    - `facts-before-first-day` (422): flows or checkpoints on the account are before the
      first day given, naming them. The form says how many and the date of the first: "3
      flows are before 15 Oct 2026, the first on 2 Oct. Void them or choose an earlier
      day.";
    - `opening-balance-in-use` (409): the opening balance cannot be voided, naming the
      facts that need it.

    The last two name flows by their transactions, in `transactions`: each with its `id`
    and its `date`, an interval's first day, earliest first. S-011 adds checkpoints.
17. **The checks run in this order:** the shape of the request, whether the fact exists,
    whether it is void, the version, and then those of recording.
18. **A correction locks the transaction first, then every registered account named by the
    version it replaces or by the new one,** in the order of their keys (ADR-0051). A void
    locks the same way. An opening balance is corrected and voided under its account's
    lock. Recording takes account locks only, so no two commands wait in a circle.

### Where things are

19. **What can be done is in the same place everywhere,** on the page as in a dialog.
    - The buttons that end a form or a dialog are at its right edge on desktop, the
      primary one last, and stacked at full width on phone, the primary one on top. They
      are `space-6` below what they end, and each is at least 7rem wide. At most two; a
      third action needs another place.
    - What can be done with a row or a line of it is at its right edge, icons in one
      column.
    - An error box's button is beside words that fit on its line, else below them at the
      right; on phone it is below them at full width.
20. **A toggle group keeps room for the longest of its help texts** at the width it has, so
    choosing an option moves nothing even where one wraps. ADR-0062 let the line grow.

21. **Every field that holds something has a button that empties it,** the "x" a combobox
    already has: at the end of the field, named after it ("Clear first day"), with the
    focus in the field afterwards. A correction starts with filled fields, so replacing a
    value is as common as entering one. Its room is kept, so the text does not move. Tab
    goes past it, unlike a combobox's: text can be selected and deleted with the
    keyboard, and an extra stop after each field would slow down entering a statement.

## Alternatives considered

- **Undo on each row (ADR-0074):** see Context.
- **One button per row, with void inside the correction dialog:** shorter rows, but one
  dialog then serves two intents.
- **No confirmation:** the two icons sit side by side, and a void cannot be taken back.
- **Correcting in the form on the page:** overwrites a half-entered flow, and looks like
  recording.
- **A trail of steps, or answered steps folding into lines:** both were tried as clickable
  mockups next to the detour. They suit a task whose later questions depend on earlier
  answers; most corrections change one field, and each adds a screen to that. The trail is
  kept as the pattern for such tasks (docs/design/components.md, Dialog).
- **Creating the party in the picker's list:** it needs a kind as well as a name.
- **A trash can on the opening balance's line:** built first. On an account just
  registered by mistake it reads as "remove this account", and only the starting point
  went.
- **Buttons at the left of a page's form, and at the right of a dialog's:** a common
  convention, but the same form has its buttons in two places.
- **"Save mine anyway" on a conflict:** the last write wins, which ADR-0031 rejects.
- **Matching flows by account and amount:** the backend would guess, and guess wrong when
  the account is what is corrected.
- **Ordering the recent entries by the current version:** correcting an old entry would
  make it look like the place where work stopped.

## Consequences

- A migration adds the order of flows within a version. The index behind the recent
  entries serves first versions as it is.
- `UiDialog` gains the detour. Escape goes back a step by preventing the key press, not
  the dialog's `cancel` event: a browser may close a dialog on a second Escape whatever
  `cancel` says. Tested in Chromium and Firefox; Safari is not.
- The accounts are read again after a flow is recorded, corrected or voided, so that an
  opening balance's "Later" comes and goes with the account's flows.
- The form can hold one movement and a fee. That is all the UI records; a transaction
  recorded through the API with other movements needs a form of its own.
- Purposes do not exist before S-009 and S-010. S-008 stores what lets them follow their
  flow; the warning before a correction ends one (ADR-0017) comes with S-010.
- Figures as known on an instant are a capability of the backend, without UI (OQ-031).
- On phone the stack is painted in reverse order, so that the primary button is on top;
  the keyboard still reaches it last, as on desktop.
- S-015, S-011 and S-016 use the same row buttons and conflict handling. What holds their
  forms is reconsidered with the app shell (OQ-048): a dialog has no address, so a phone's
  back gesture may leave the page instead of closing it. The forms do not depend on it.
