// S-008: correcting and voiding a flow and a starting point (ADR-0075). Each row of "Last
// recorded" ends in a pencil that corrects it and a trash can that voids it. The line of
// an account that says from when it is tracked has only the pencil: taking the starting
// point back is a correction of the account, to "Later". One dialog per intent: the pencil's holds the form the fact was
// recorded with, filled; the trash can's asks once. Registering a counterparty from the
// correction is a detour in the same dialog. A fact changed meanwhile is a conflict that
// shows the current version. The rules are the backend's; these tests drive the page
// against it. Each test sets up its own household (ADR-0047): Alex and Sam, ACME GmbH,
// Example Bank, Corner Grocer, the joint current account tracked from 2026-10-01 at EUR
// 2,450.00, and Alex's cash wallet tracked from the same day at EUR 20.00.
import type { APIRequestContext, Locator, Page } from '@playwright/test'
import { command, create, expect, setUpHousehold, test } from './instance.ts'

const joint = 'Joint current account'
const wallet = "Alex's cash wallet"

/** The IDs the API gave what the tests name. */
let ids: { alex: string; joint: string; wallet: string; bank: string; grocer: string; acme: string }

type Transaction = {
  id: string
  version: { number: number }
  flows: { id: string; amount: { amount: string } }[]
}

test.beforeEach(async ({ request }) => {
  await setUpHousehold(request, { memberName: 'Alex', timeZone: 'Asia/Tokyo' })
  const session = (await (await request.get('/api/session')).json()) as { member: { id: string } }
  const alex = session.member.id
  const sam = await create(request, '/api/members', { name: 'Sam' })
  const party = async (name: string, party_kind: string) =>
    (await create(request, '/api/counterparties', { name, party_kind })).id
  const acme = await party('ACME GmbH', 'legal_entity')
  const bank = await party('Example Bank', 'institution')
  const grocer = await party('Corner Grocer', 'legal_entity')
  const jointAccount = await create(request, '/api/accounts', {
    name: joint,
    owners: [
      { party: alex, share: { numerator: 1, denominator: 2 } },
      { party: sam.id, share: { numerator: 1, denominator: 2 } },
    ],
    institution: bank,
    opening_balance: { first_day: '2026-10-01', balance: eur('2450.00') },
  })
  const walletAccount = await create(request, '/api/accounts', {
    name: wallet,
    owners: [{ party: alex, share: { numerator: 1, denominator: 1 } }],
    opening_balance: { first_day: '2026-10-01', balance: eur('20.00') },
  })
  ids = { alex, joint: jointAccount.id, wallet: walletAccount.id, bank, grocer, acme }
})

function eur(amount: string) {
  return { amount, unit: 'EUR' }
}

// --- Through the API ------------------------------------------------------------------

/** S-006's groceries: EUR `amount` from the joint account to Corner Grocer at 14 Oct. */
function groceries(amount: string) {
  return {
    date: '2026-10-14',
    movements: [
      { from: { account: ids.joint }, to: { counterparty: ids.grocer }, amount: eur(amount) },
    ],
  }
}

async function recordGroceries(request: APIRequestContext, amount = '54.20') {
  return (await create(request, '/api/transactions', groceries(amount))) as unknown as Transaction
}

/** Another tab's correction of `transaction`, the groceries, to EUR `amount`. */
async function correctElsewhere(
  request: APIRequestContext,
  transaction: Transaction,
  amount: string,
) {
  const body = groceries(amount)
  const [from, to] = transaction.flows
  const response = await command(request, `/api/transactions/${transaction.id}/correction`, {
    ...body,
    version: transaction.version.number,
    movements: [{ ...body.movements[0]!, continues: { from: from!.id, to: to!.id } }],
  })
  expect(response.status(), await response.text()).toBe(200)
}

async function voidElsewhere(request: APIRequestContext, transaction: Transaction) {
  const response = await command(request, `/api/transactions/${transaction.id}/void`, {
    version: transaction.version.number,
  })
  expect(response.status(), await response.text()).toBe(204)
}

/** What Alex recorded, as the API lists it now. */
async function recorded(request: APIRequestContext) {
  const response = await request.get(`/api/transactions?recorded_by=${ids.alex}&limit=50`)
  return ((await response.json()) as { transactions: Transaction[] }).transactions
}

// --- On the page ------------------------------------------------------------------------

function section(page: Page) {
  return page.getByRole('region', { name: 'Record a flow' })
}

function rows(page: Page) {
  return section(page).getByRole('list', { name: 'Last recorded' }).getByRole('listitem')
}

function announced(page: Page) {
  return section(page).getByRole('status')
}

/** The groceries as the dialogs and the status region name them. */
const groceriesText = (amount: string) =>
  `EUR ${amount} to Corner Grocer from Joint current account, Wed 14 Oct 2026`

/** The groceries as their row's buttons name them, without the account. */
const groceriesName = (amount: string) => `EUR ${amount} to Corner Grocer, Wed 14 Oct 2026`

/** A row's pencil and trash can, by the flow they name (ADR-0075, decision 1). */
function pencil(page: Page, flow: string) {
  return rows(page).getByRole('button', { name: `Correct ${flow}`, exact: true })
}

function trash(page: Page, flow: string) {
  return rows(page).getByRole('button', { name: `Void ${flow}`, exact: true })
}

function correction(page: Page) {
  return page.getByRole('dialog', { name: 'Correct transaction' })
}

function voiding(page: Page) {
  return page.getByRole('dialog', { name: 'Void this transaction?' })
}

function save(dialog: Locator) {
  return dialog.getByRole('button', { name: 'Save correction', exact: true })
}

function amount(dialog: Locator) {
  return dialog.getByRole('textbox', { name: 'Amount' })
}

async function choose(page: Page, combobox: Locator, name: string) {
  await combobox.fill(name.slice(0, 2))
  await page.getByRole('listbox').getByRole('option', { name, exact: true }).click()
}

function account(page: Page, name: string) {
  return page
    .getByRole('list', { name: 'Accounts' })
    .getByRole('listitem')
    .filter({ hasText: name })
}

function startPencil(page: Page, name: string) {
  return account(page, name).getByRole('button', {
    name: `Correct starting point for ${name}`,
    exact: true,
  })
}

function startCorrection(page: Page) {
  return page.getByRole('dialog', { name: 'Correct starting point' })
}

/** How many animations run on a row: the flash of one that just changed. */
function flashes(row: Locator) {
  return row.evaluate((element) => element.getAnimations().length)
}

async function overflow(page: Page) {
  return page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  )
}

// --- The row's buttons --------------------------------------------------------------------

/**
 * Decision 1: a pencil and a trash can on each row, always visible, named after what they
 * do to which flow, with what they do as a tooltip on hover and focus, 44px square on
 * every screen. The page does not scroll sideways for them.
 */
test('offers to correct and to void each row', async ({ page, request }) => {
  await recordGroceries(request)
  await page.goto('/')

  for (const [button, name] of [
    [pencil(page, groceriesName('54.20')), 'Correct'],
    [trash(page, groceriesName('54.20')), 'Void'],
  ] as const) {
    await expect(button).toBeVisible()
    const box = (await button.boundingBox())!
    expect(box.width).toBeGreaterThanOrEqual(44)
    expect(box.height).toBeGreaterThanOrEqual(44)
    await button.focus()
    await expect(page.getByRole('tooltip', { name, exact: true })).toBeVisible()
    await button.blur()
    await expect(page.getByRole('tooltip')).toHaveCount(0)
    await button.hover()
    await expect(page.getByRole('tooltip', { name, exact: true })).toBeVisible()
    await page.mouse.move(0, 0)
  }
  expect(await overflow(page)).toBe(0)
})

/**
 * ADR-0075, consequences: a transaction recorded through the API with movements the form
 * has no fields for can be voided, but not corrected here.
 */
test('offers no correction the form cannot hold', async ({ page, request }) => {
  const body = groceries('54.20')
  const other = {
    from: { account: ids.wallet },
    to: { counterparty: ids.bank },
    amount: eur('1.00'),
  }
  await create(request, '/api/transactions', { ...body, movements: [...body.movements, other] })
  await page.goto('/')

  await expect(rows(page).getByRole('button', { name: /^Void/ })).toHaveCount(1)
  await expect(rows(page).getByRole('button', { name: /^Correct/ })).toHaveCount(0)
})

// --- Correcting a flow ----------------------------------------------------------------------

/**
 * S-008: "Given a recorded flow of EUR 54.20, when I correct the amount to EUR 45.20, then
 * views use EUR 45.20". Decision 5: the dialog has every field filled. Decision 7: it
 * closes, the row shows the new version and flashes once, focus goes back to its pencil,
 * and it is said once.
 */
test('corrects the amount of a flow', async ({ page, request }) => {
  await recordGroceries(request)
  await page.goto('/')

  await pencil(page, groceriesName('54.20')).click()
  const dialog = correction(page)
  await expect(dialog.getByRole('radio', { name: 'Money out' })).toBeChecked()
  await expect(dialog.getByRole('radio', { name: 'Money out' })).toBeFocused()
  await expect(dialog.getByRole('combobox', { name: 'Account' })).toHaveValue(joint)
  await expect(dialog.getByRole('combobox', { name: 'To' })).toHaveValue('Corner Grocer')
  await expect(dialog.getByRole('textbox', { name: 'When' })).toHaveValue('Wed 14 Oct 2026')
  await expect(amount(dialog)).toHaveValue('54.20')
  await amount(dialog).fill('45.20')
  await save(dialog).click()

  await expect(dialog).toBeHidden()
  await expect(rows(page)).toHaveCount(1)
  await expect(rows(page).first()).toContainText('−45.20')
  expect(await flashes(rows(page).first())).toBeGreaterThan(0)
  await expect(pencil(page, groceriesName('45.20'))).toBeFocused()
  await expect(announced(page)).toHaveText(`Corrected ${groceriesText('45.20')}`)
})

/**
 * S-008: "Given I recorded three flows, when I correct the oldest, then it keeps its place
 * in my last recorded flows and shows the new values", also after a reload.
 */
test('keeps a corrected flow in its place', async ({ page, request }) => {
  for (const each of ['1.00', '2.00', '3.00']) await recordGroceries(request, each)
  await page.goto('/')

  await pencil(page, groceriesName('1.00')).click()
  await amount(correction(page)).fill('1.50')
  await save(correction(page)).click()

  await expect(rows(page).nth(2)).toContainText('−1.50')
  await page.reload()
  await expect(rows(page)).toHaveCount(3)
  await expect(rows(page).nth(0)).toContainText('−3.00')
  await expect(rows(page).nth(2)).toContainText('−1.50')
})

/**
 * S-008: "Given a flow recorded on Alex's current account, when I correct its account …",
 * here from the joint account to the wallet; and "Given money in recorded by mistake for
 * money out, when I correct it to money out, then each flow keeps its ID".
 */
test('corrects the account and the direction, keeping the flows', async ({ page, request }) => {
  const before = await recordGroceries(request)
  await page.goto('/')

  await pencil(page, groceriesName('54.20')).click()
  const dialog = correction(page)
  await choose(page, dialog.getByRole('combobox', { name: 'Account' }), wallet)
  await dialog.getByRole('radio', { name: 'Money in' }).check()
  await expect(dialog.getByRole('combobox', { name: 'From' })).toHaveValue('Corner Grocer')
  await save(dialog).click()

  await expect(rows(page).first()).toContainText(`Corner Grocer → ${wallet}`)
  await expect(rows(page).first()).toContainText('+54.20')
  const [after] = await recorded(request)
  expect(after!.version.number).toBe(2)
  expect(after!.flows.map(({ id }) => id)).toEqual([before.flows[1]!.id, before.flows[0]!.id])
})

/**
 * S-008: "when I save a correction that changes nothing, then no new version is stored".
 * Decision 8: there is nothing to save until a value differs, however it is written; what
 * cannot be read can be saved, so that the field says what is wrong with it.
 */
test('saves only what changed', async ({ page, request }) => {
  await recordGroceries(request)
  await page.goto('/')

  await pencil(page, groceriesName('54.20')).click()
  const dialog = correction(page)
  await expect(save(dialog)).toBeDisabled()
  await amount(dialog).fill('45.20')
  await expect(save(dialog)).toBeEnabled()
  await amount(dialog).fill('54.2')
  await expect(save(dialog)).toBeDisabled()
  await amount(dialog).press('Enter')
  await expect(dialog).toBeVisible()
  await amount(dialog).fill('54,2')
  await save(dialog).click()
  await expect(dialog.getByText('Enter the amount as a number, like 3800.00.')).toBeVisible()

  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click()
  expect((await recorded(request))[0]!.version.number).toBe(1)
})

/** A refusal shows at its field, as when recording, and Cancel changes nothing. */
test('says a refusal at its field and leaves the flow alone on Cancel', async ({
  page,
  request,
}) => {
  await recordGroceries(request)
  await page.goto('/')

  await pencil(page, groceriesName('54.20')).click()
  const dialog = correction(page)
  await dialog.getByRole('textbox', { name: 'When' }).fill('30.9.2026')
  await save(dialog).click()
  await expect(dialog.getByText('Choose 1 Oct 2026 or later, when tracking starts.')).toBeVisible()
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click()

  await expect(dialog).toBeHidden()
  await expect(pencil(page, groceriesName('54.20'))).toBeFocused()
  expect((await recorded(request))[0]!.version.number).toBe(1)
})

/** The form on the page is not touched: a half-entered flow is still there afterwards. */
test('leaves a flow being entered on the page as it was', async ({ page, request }) => {
  await recordGroceries(request)
  await page.goto('/')
  const form = section(page).getByRole('form', { name: 'Record a flow' })
  await form.getByRole('radio', { name: 'Money in' }).check()
  await form.getByRole('textbox', { name: 'Amount' }).fill('3800')

  await pencil(page, groceriesName('54.20')).click()
  await amount(correction(page)).fill('45.20')
  await save(correction(page)).click()

  await expect(correction(page)).toBeHidden()
  await expect(form.getByRole('radio', { name: 'Money in' })).toBeChecked()
  await expect(form.getByRole('textbox', { name: 'Amount' })).toHaveValue('3800')
})

// --- The detour --------------------------------------------------------------------------------

/** Opens the correction, changes the amount, and goes to "New counterparty" from To. */
async function detour(page: Page, typed: string) {
  await pencil(page, groceriesName('54.20')).click()
  await amount(correction(page)).fill('45.20')
  await correction(page).getByRole('combobox', { name: 'To' }).fill(typed)
  await page.getByRole('option', { name: 'New counterparty…' }).click()
  return page.getByRole('dialog', { name: 'New counterparty' })
}

/**
 * S-008: "Given I am correcting a flow and its counterparty is not registered, when I
 * register it from the picker, then I return to the correction with it chosen and
 * everything else I entered kept". Decision 6: in the same dialog, with the task above
 * the title.
 */
test('registers a counterparty on a detour in the same dialog', async ({ page, request }) => {
  await recordGroceries(request)
  await page.goto('/')

  const step = await detour(page, 'Tax office')
  await expect(page.getByRole('dialog')).toHaveCount(1)
  await expect(step.getByText('Correct transaction', { exact: true })).toBeVisible()
  const name = step.getByRole('textbox', { name: 'Name' })
  await expect(name).toHaveValue('Tax office')
  await expect(name).toBeFocused()
  await step.getByRole('radio', { name: 'Public body' }).check()
  await step.getByRole('button', { name: 'Register', exact: true }).click()

  const to = correction(page).getByRole('combobox', { name: 'To' })
  await expect(to).toHaveValue('Tax office')
  await expect(to).toBeFocused()
  await expect(amount(correction(page))).toHaveValue('45.20')
  await save(correction(page)).click()
  await expect(rows(page).first()).toContainText(`${joint} → Tax office`)
})

/**
 * Decision 6: Back and Escape return to the correction with what was entered; a second
 * Escape closes the dialog. The order matters: some browsers close a dialog on a second
 * Escape whatever the page says, so the first must not count as one.
 */
test('goes back from the detour with Back and with Escape', async ({ page, request }) => {
  await recordGroceries(request)
  await page.goto('/')

  const step = await detour(page, 'Tax office')
  await step.getByRole('button', { name: 'Back', exact: true }).click()
  await expect(amount(correction(page))).toHaveValue('45.20')
  await expect(correction(page).getByRole('combobox', { name: 'To' })).toBeFocused()

  for (let i = 0; i < 2; i++) {
    await correction(page).getByRole('combobox', { name: 'To' }).fill('Tax office')
    await page.getByRole('option', { name: 'New counterparty…' }).click()
    await expect(step).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(step).toHaveCount(0)
    await expect(correction(page)).toBeVisible()
    await expect(amount(correction(page))).toHaveValue('45.20')
  }

  await page.keyboard.press('Escape')
  await expect(correction(page)).toBeHidden()
  await expect(pencil(page, groceriesName('54.20'))).toBeFocused()
})

/** Decision 6: who charged the fee is registered on a detour too, as an institution. */
test('registers who charged the fee on a detour', async ({ page, request }) => {
  await recordGroceries(request)
  await page.goto('/')

  await pencil(page, groceriesName('54.20')).click()
  await correction(page).getByRole('textbox', { name: 'Fee' }).fill('1.00')
  await correction(page).getByRole('combobox', { name: 'Charged by' }).fill('Other Bank')
  await page.getByRole('option', { name: 'New institution…' }).click()
  const step = page.getByRole('dialog', { name: 'New institution' })
  await step.getByRole('button', { name: 'Register', exact: true }).click()

  await expect(correction(page).getByRole('combobox', { name: 'Charged by' })).toHaveValue(
    'Other Bank',
  )
  await save(correction(page)).click()
  await expect(rows(page).first()).toContainText('fee 1.00 to Other Bank')
})

// --- Voiding a flow ------------------------------------------------------------------------------

/**
 * S-008: "Given a recorded flow, when I void it, then it no longer affects any view".
 * Decision 5: the dialog names the flow, says what follows and that it cannot be
 * reversed; focus starts on "Keep it", so pressing Enter twice voids nothing. Decision 7:
 * focus goes to the next row's trash can, then the one before, then the form.
 */
test('voids a flow after asking once', async ({ page, request }) => {
  for (const each of ['1.00', '2.00', '3.00']) await recordGroceries(request, each)
  await page.goto('/')

  await trash(page, groceriesName('2.00')).click()
  const dialog = voiding(page)
  await expect(dialog).toContainText(groceriesText('2.00'))
  await expect(dialog).toContainText('It will no longer count in any figure.')
  await expect(dialog).toContainText('This cannot be reversed')
  await expect(dialog.getByRole('button', { name: 'Keep it', exact: true })).toBeFocused()
  await dialog.getByRole('button', { name: 'Void transaction', exact: true }).click()

  await expect(dialog).toBeHidden()
  await expect(rows(page)).toHaveCount(2)
  await expect(announced(page)).toHaveText(`Voided ${groceriesText('2.00')}`)
  await expect(trash(page, groceriesName('1.00'))).toBeFocused()

  await trash(page, groceriesName('1.00')).click()
  await dialog.getByRole('button', { name: 'Void transaction', exact: true }).click()
  await expect(trash(page, groceriesName('3.00'))).toBeFocused()

  await trash(page, groceriesName('3.00')).click()
  await dialog.getByRole('button', { name: 'Void transaction', exact: true }).click()
  await expect(section(page).getByRole('radio', { name: 'Money in' })).toBeFocused()
  await expect(rows(page)).toHaveCount(0)
  expect(await recorded(request)).toEqual([])
})

/** "Keep it" and Escape change nothing, and give focus back to the trash can. */
test('keeps a flow', async ({ page, request }) => {
  await recordGroceries(request)
  await page.goto('/')

  await trash(page, groceriesName('54.20')).click()
  await voiding(page).getByRole('button', { name: 'Keep it', exact: true }).click()
  await expect(voiding(page)).toBeHidden()
  await expect(trash(page, groceriesName('54.20'))).toBeFocused()
  await trash(page, groceriesName('54.20')).click()
  await page.keyboard.press('Escape')
  await expect(voiding(page)).toBeHidden()

  await expect(rows(page)).toHaveCount(1)
  expect(await recorded(request)).toHaveLength(1)
})

// --- Conflicts --------------------------------------------------------------------------------------

/**
 * S-008, ADR-0031, here in two tabs. Decision 9: the dialog says who corrected it, when
 * and what it is now, keeps what was typed, and saves nothing until "Use current version"
 * has filled the form with it.
 */
test('shows the current version when a correction comes too late', async ({ page, request }) => {
  const transaction = await recordGroceries(request)
  await page.goto('/')
  await pencil(page, groceriesName('54.20')).click()
  await correctElsewhere(request, transaction, '45.20')

  const dialog = correction(page)
  await amount(dialog).fill('44.20')
  await save(dialog).click()

  await expect(
    dialog.getByText(/^Alex corrected this at \d\d:\d\d\. It is now EUR 45\.20 to Corner Grocer/),
  ).toBeVisible()
  await expect(amount(dialog)).toHaveValue('44.20')
  await expect(save(dialog)).toBeDisabled()
  await expect(rows(page).first()).toContainText('−45.20')

  await dialog.getByRole('button', { name: 'Use current version', exact: true }).click()
  await expect(amount(dialog)).toHaveValue('45.20')
  await expect(save(dialog)).toBeDisabled()
  await amount(dialog).fill('44.20')
  await save(dialog).click()
  await expect(dialog).toBeHidden()
  await expect(rows(page).first()).toContainText('−44.20')
  expect((await recorded(request))[0]!.version.number).toBe(3)
})

/**
 * S-008: "Given Sam corrected a transaction after Alex opened it, when Alex voids it, then
 * the void is rejected …, and Alex sees the current values before voiding it again".
 */
test('asks again when a void comes too late', async ({ page, request }) => {
  const transaction = await recordGroceries(request)
  await page.goto('/')
  await trash(page, groceriesName('54.20')).click()
  await correctElsewhere(request, transaction, '45.20')

  const dialog = voiding(page)
  await dialog.getByRole('button', { name: 'Void transaction', exact: true }).click()
  await expect(dialog.getByText(/^Alex corrected this at \d\d:\d\d/)).toBeVisible()
  await expect(dialog).toContainText(groceriesText('45.20'))
  expect(await recorded(request)).toHaveLength(1)

  await dialog.getByRole('button', { name: 'Void transaction', exact: true }).click()
  await expect(dialog).toBeHidden()
  expect(await recorded(request)).toEqual([])
})

/**
 * Decision 10: void meanwhile. Both dialogs say by whom and when, offer only "Close", and
 * the row goes.
 */
test('says when the flow was voided meanwhile', async ({ page, request }) => {
  for (const [open, dialog, act] of [
    [pencil, correction, 'Save correction'],
    [trash, voiding, 'Void transaction'],
  ] as const) {
    const transaction = await recordGroceries(request)
    await page.goto('/')
    await open(page, groceriesName('54.20')).click()
    await voidElsewhere(request, transaction)

    if (dialog === correction) await amount(dialog(page)).fill('45.20')
    await dialog(page).getByRole('button', { name: act, exact: true }).click()
    await expect(
      dialog(page).getByText(/^Alex voided this transaction at \d\d:\d\d\.$/),
    ).toBeVisible()
    await expect(dialog(page).getByRole('button')).toHaveText(['Close'])
    await dialog(page).getByRole('button', { name: 'Close', exact: true }).click()
    await expect(rows(page)).toHaveCount(0)
  }
})

// --- The starting point -------------------------------------------------------------------------------

/**
 * S-008: "Given an opening balance at 2026-09-30, when I correct its date to an earlier
 * date, then it is accepted", and its amount with it. Decision 3: from the line that says
 * from when the account is tracked.
 */
test('corrects a starting point', async ({ page }) => {
  await page.goto('/')

  await startPencil(page, joint).click()
  const dialog = startCorrection(page)
  const firstDay = dialog.getByRole('textbox', { name: 'First day' })
  const balance = dialog.getByRole('textbox', { name: 'Balance at its start' })
  await expect(firstDay).toHaveValue('Thu 1 Oct 2026')
  await expect(balance).toHaveValue('2,450.00')
  await expect(save(dialog)).toBeDisabled()
  await firstDay.fill('15.9.2026')
  await balance.fill('2,540.00')
  await save(dialog).click()

  await expect(dialog).toBeHidden()
  await expect(account(page, joint)).toContainText(
    'Tracked from Tue 15 Sep 2026, starting at EUR 2,540.00',
  )
  await expect(startPencil(page, joint)).toBeFocused()
  await expect(account(page, wallet)).toContainText('starting at EUR 20.00')
})

/**
 * S-008: "Given an opening balance at 2026-09-30 and a flow on the account at 2026-10-14,
 * when I correct the opening date to 2026-10-14 or later, then it is rejected": at the
 * first day, saying how many flows are in the way.
 */
test('refuses a first day after a flow at the first day', async ({ page, request }) => {
  await recordGroceries(request)
  await page.goto('/')

  await startPencil(page, joint).click()
  const dialog = startCorrection(page)
  await dialog.getByRole('textbox', { name: 'First day' }).fill('15.10.2026')
  await save(dialog).click()

  await expect(
    dialog.getByText('1 flow is before 15 Oct 2026, on 14 Oct. Void it or choose an earlier day.'),
  ).toBeVisible()
})

/**
 * S-008: "Given an opening balance on an account with no other facts, when I void it, then
 * a new opening balance can be recorded for that account." Decision 4: taking it back is
 * correcting the account to "Later". Decision 7: the account has no starting point again,
 * with focus on the button that records one.
 */
test('takes a starting point back by correcting it to later', async ({ page }) => {
  await page.goto('/')

  await startPencil(page, wallet).click()
  const dialog = startCorrection(page)
  await expect(dialog.getByRole('radio', { name: 'From a day' })).toBeChecked()
  await dialog.getByRole('radio', { name: 'Later' }).check()
  await expect(dialog.getByRole('textbox')).toHaveCount(0)
  await save(dialog).click()

  await expect(dialog).toBeHidden()
  await expect(account(page, wallet)).toContainText('No starting point')
  await expect(startPencil(page, wallet)).toHaveCount(0)
  const record = page.getByRole('button', { name: `Record starting point for ${wallet}` })
  await expect(record).toBeFocused()

  await record.click()
  await page
    .getByRole('dialog', { name: 'Starting point' })
    .getByRole('button', { name: 'Record', exact: true })
    .click()
  await expect(startPencil(page, wallet)).toBeVisible()
})

/**
 * Decision 21: a starting point's form opens filled, and each field is emptied with one
 * press, to type another value.
 */
test("empties the first day of a starting point's correction", async ({ page }) => {
  await page.goto('/')
  await startPencil(page, wallet).click()
  const dialog = startCorrection(page)
  const firstDay = dialog.getByRole('textbox', { name: 'First day' })

  await dialog.getByRole('button', { name: 'Clear first day', exact: true }).click()

  await expect(firstDay).toHaveValue('')
  await expect(firstDay).toBeFocused()
  await firstDay.pressSequentially('2.10.2026')
  await save(dialog).click()
  await expect(dialog).toBeHidden()
  await expect(account(page, wallet)).toContainText('Tracked from Fri 2 Oct 2026')
})

/**
 * S-008: "Given an opening balance on an account with other flows …, and the UI does not
 * offer it". Decision 4: "Later" is no answer once the account has a flow, recorded on
 * this page, and is one again when that flow is voided, both without a reload.
 */
test('offers to take a starting point back only while the account has no flow', async ({
  page,
}) => {
  const later = startCorrection(page).getByRole('radio', { name: 'Later' })
  const offered = async (count: number) => {
    await expect(async () => {
      await startPencil(page, joint).click()
      try {
        await expect(
          startCorrection(page).getByRole('textbox', { name: 'First day' }),
        ).toBeVisible()
        expect(await later.count()).toBe(count)
      } finally {
        await page.keyboard.press('Escape')
      }
    }).toPass()
  }
  await page.goto('/')
  await offered(1)

  const form = section(page).getByRole('form', { name: 'Record a flow' })
  await form.getByRole('radio', { name: 'Money out' }).check()
  await choose(page, form.getByRole('combobox', { name: 'Account' }), joint)
  await choose(page, form.getByRole('combobox', { name: 'To' }), 'Corner Grocer')
  await form.getByRole('textbox', { name: 'When' }).fill('14.10.2026')
  await form.getByRole('textbox', { name: 'Amount' }).fill('54.20')
  await form.getByRole('button', { name: 'Record', exact: true }).click()
  await expect(rows(page)).toHaveCount(1)
  await offered(0)

  await trash(page, groceriesName('54.20')).click()
  await voiding(page).getByRole('button', { name: 'Void transaction', exact: true }).click()
  await offered(1)
})

/** The backend decides: a flow recorded in another tab keeps the starting point. */
test('says that a flow recorded meanwhile needs the starting point', async ({ page, request }) => {
  await page.goto('/')
  await startPencil(page, joint).click()
  const dialog = startCorrection(page)
  await recordGroceries(request)

  await dialog.getByRole('radio', { name: 'Later' }).check()
  await save(dialog).click()

  await expect(
    dialog.getByText('This account has flows now, so it needs its starting point.'),
  ).toBeVisible()
})

/** Decisions 9 and 10 for a starting point: corrected and then voided in another tab. */
test('shows the current starting point when a change comes too late', async ({ page, request }) => {
  type Account = { name: string; opening_balance: { id: string } }
  const accounts = (await (await request.get('/api/accounts')).json()) as Account[]
  const { id } = accounts.find(({ name }) => name === wallet)!.opening_balance
  const elsewhere = async (path: string, body: object) => {
    const response = await command(request, `/api/opening-balances/${id}/${path}`, body)
    expect(response.status(), await response.text()).toBe(200)
  }
  await page.goto('/')

  await startPencil(page, wallet).click()
  const dialog = startCorrection(page)
  const balance = dialog.getByRole('textbox', { name: 'Balance at its start' })
  await elsewhere('correction', { version: 1, first_day: '2026-10-01', balance: eur('30.00') })
  await balance.fill('40.00')
  await save(dialog).click()
  await expect(dialog.getByText(/It is now tracked from .* starting at EUR 30\.00/)).toBeVisible()
  await expect(save(dialog)).toBeDisabled()
  await dialog.getByRole('button', { name: 'Use current version', exact: true }).click()
  await expect(balance).toHaveValue('30.00')

  await elsewhere('void', { version: 2 })
  await balance.fill('40.00')
  await save(dialog).click()
  await expect(dialog.getByText(/^Alex removed this starting point at \d\d:\d\d\.$/)).toBeVisible()
  await dialog.getByRole('button', { name: 'Close', exact: true }).click()
  await expect(
    page.getByRole('button', { name: `Record starting point for ${wallet}` }),
  ).toBeFocused()
})

// --- Where things are ---------------------------------------------------------------------------

async function box(locator: Locator) {
  const found = await locator.boundingBox()
  if (!found) throw new Error('not on the page')
  return { ...found, right: found.x + found.width, bottom: found.y + found.height }
}

/** Whether the page has phone width, as the design system draws the line. */
function onPhone(page: Page) {
  return page.viewportSize()!.width < 560
}

/**
 * Decision 19: a form's buttons are at the right on desktop, the primary one last, and
 * stacked at full width on phone, the primary one on top; in dialogs and on the page.
 */
test('puts the buttons in the same place everywhere', async ({ page, request }) => {
  await recordGroceries(request)
  await page.goto('/')
  const field = await box(section(page).getByRole('radiogroup', { name: 'Recording' }))
  const record = await box(section(page).getByRole('button', { name: 'Record', exact: true }))
  expect(record.right).toBeCloseTo(field.right, 0)

  await pencil(page, groceriesName('54.20')).click()
  const note = await box(correction(page).getByRole('textbox', { name: 'Note' }))
  const primary = await box(save(correction(page)))
  const cancel = await box(correction(page).getByRole('button', { name: 'Cancel', exact: true }))
  expect(primary.right).toBeCloseTo(note.right, 0)
  if (onPhone(page)) {
    expect(primary.x).toBeCloseTo(note.x, 0)
    expect(cancel.width).toBeCloseTo(primary.width, 0)
    expect(cancel.y).toBeGreaterThanOrEqual(primary.bottom)
  } else {
    expect(cancel.y).toBeCloseTo(primary.y, 0)
    expect(cancel.right).toBeLessThan(primary.x)
  }
})

/** Decision 19: the pencil of a starting point is in one column with the rows' last icon. */
test('lines up the icons of accounts and flows', async ({ page, request }) => {
  await recordGroceries(request)
  await page.goto('/')

  const start = await box(startPencil(page, joint))
  const last = await box(trash(page, groceriesName('54.20')))
  expect(start.right).toBeCloseTo(last.right, 0)
})

/** Decision 19: words longer than a line get it to themselves, with the button below. */
test('puts the button below a long conflict', async ({ page, request }) => {
  const transaction = await recordGroceries(request)
  await page.goto('/')
  await pencil(page, groceriesName('54.20')).click()
  await correctElsewhere(request, transaction, '45.20')
  const dialog = correction(page)
  await amount(dialog).fill('44.20')
  await save(dialog).click()

  const said = await box(dialog.getByText(/^Alex corrected this at/))
  const use = await box(dialog.getByRole('button', { name: 'Use current version', exact: true }))
  expect(use.y).toBeGreaterThanOrEqual(said.bottom)
  expect(await overflow(page)).toBeLessThanOrEqual(0)
})

/** Decision 20: help texts of one line and of two leave what is below where it is. */
test('moves nothing when a help text wraps', async ({ page, request }) => {
  await recordGroceries(request)
  await page.goto('/')
  await pencil(page, groceriesName('54.20')).click()
  const dialog = correction(page)
  const field = dialog.getByRole('combobox', { name: 'Account' })
  const before = await box(field)

  await dialog.getByRole('radio', { name: 'Money in' }).check()
  await expect(dialog.getByText('Arriving from a counterparty.')).toBeVisible()
  expect((await box(field)).y).toBeCloseTo(before.y, 0)
})
