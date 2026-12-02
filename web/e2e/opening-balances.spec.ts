// S-004: recording an account's starting point, its opening balance (ADR-0014,
// ADR-0015, ADR-0030). An account without one shows that it has no starting point, not
// zero, with a button to record one. The dialog records either an existing account's
// balance at the end of a date, or a new account opened on a date, which starts at
// EUR 0.00 at the end of the day before (ADR-0015). Amounts are EUR in whole cents
// (ADR-0019); no date is after today in the household's time zone (ADR-0030). The
// instance runs on the real clock, so the tests take today from the session. Each test
// sets up its own household (ADR-0047), with its accounts registered through the API.
import type { APIRequestContext, Page } from '@playwright/test'
import { create, expect, setUpHousehold, test } from './instance.ts'

const joint = 'Joint current account'
const wallet = "Alex's cash wallet"

test.beforeEach(async ({ request }) => {
  await setUpHousehold(request, { memberName: 'Alex', timeZone: 'Asia/Tokyo' })
  await registerAccounts(request)
})

/** The session as the API shows it: the member first setup mapped, and today. */
async function session(request: APIRequestContext) {
  const response = await request.get('/api/session')
  expect(response.status(), await response.text()).toBe(200)
  const body = (await response.json()) as {
    member: { id: string }
    household: { today: string }
  }
  return { member: body.member.id, today: body.household.today }
}

/** Today in the household's time zone (ADR-0030), `YYYY-MM-DD`. */
async function today(request: APIRequestContext) {
  return (await session(request)).today
}

/** The civil date `days` after `date`, both `YYYY-MM-DD`. */
function addDays(date: string, days: number) {
  const day = new Date(`${date}T00:00:00Z`)
  day.setUTCDate(day.getUTCDate() + days)
  return day.toISOString().slice(0, 10)
}

/** The reference household's joint current account and Alex's cash wallet. */
async function registerAccounts(request: APIRequestContext) {
  const { member: alex } = await session(request)
  const sam = await create(request, '/api/members', { name: 'Sam' })
  const bank = await create(request, '/api/counterparties', {
    name: 'Example Bank',
    party_kind: 'institution',
  })
  await create(request, '/api/accounts', {
    name: joint,
    owners: [
      { party: alex, share: { numerator: 1, denominator: 2 } },
      { party: sam.id, share: { numerator: 1, denominator: 2 } },
    ],
    institution: bank.id,
  })
  await create(request, '/api/accounts', {
    name: wallet,
    owners: [{ party: alex, share: { numerator: 1, denominator: 1 } }],
  })
}

function account(page: Page, name: string) {
  return page
    .getByRole('list', { name: 'Accounts' })
    .getByRole('listitem')
    .filter({ hasText: name })
}

function recordButton(page: Page, name: string) {
  return page.getByRole('button', { name: `Record starting point for ${name}` })
}

function dialog(page: Page) {
  return page.getByRole('dialog', { name: 'Starting point' })
}

function form(page: Page) {
  return dialog(page).getByRole('form', { name: 'Record starting point' })
}

function kind(page: Page, name: 'Existing account' | 'New account') {
  return form(page).getByRole('radiogroup', { name: 'Account' }).getByRole('radio', { name })
}

function balance(page: Page) {
  return form(page).getByRole('textbox', { name: 'Balance' })
}

function atTheEndOf(page: Page) {
  return form(page).getByRole('textbox', { name: 'At the end of' })
}

function openedOn(page: Page) {
  return form(page).getByRole('textbox', { name: 'Opened on' })
}

/** Records and waits for the answer. */
async function submit(page: Page) {
  const answered = page.waitForResponse(
    (response) =>
      response.url().endsWith('/opening-balance') && response.request().method() === 'POST',
  )
  await form(page).getByRole('button', { name: 'Record', exact: true }).click()
  await answered
}

/** The account shows no starting point and offers to record one. */
async function expectNoStartingPoint(page: Page, name: string) {
  await expect(account(page, name).getByText('No starting point', { exact: true })).toBeVisible()
  await expect(recordButton(page, name)).toBeVisible()
  await expect(account(page, name).getByText(/^Opening balance/)).toHaveCount(0)
}

/** The account shows its opening balance, and neither the pill nor the button. */
async function expectOpeningBalance(page: Page, name: string, text: string) {
  await expect(account(page, name).getByText(text, { exact: true })).toBeVisible()
  await expect(account(page, name).getByText('No starting point')).toHaveCount(0)
  await expect(recordButton(page, name)).toHaveCount(0)
}

async function expectNoOverflow(page: Page) {
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  )
  expect(overflow).toBe(0)
}

// --- No starting point -------------------------------------------------------------

/**
 * S-004: "Given an account without an opening balance, when I view the accounts, then it
 * is shown as having no starting point, not as zero, with a way to record one."
 */
test('shows an account without an opening balance as having no starting point, not zero', async ({
  page,
}) => {
  await page.goto('/')

  for (const name of [joint, wallet]) {
    await expectNoStartingPoint(page, name)
    await expect(account(page, name).getByText(/0\.00/)).toHaveCount(0)
  }
})

// --- Recording ---------------------------------------------------------------------

/**
 * S-004: "Given an account without an opening balance, when I record an opening balance
 * of EUR 2,450.00 for the end of 2026-09-30, then ..." The derived position is not shown
 * in R1 (S-012); the account shows the opening balance it starts from.
 */
test("records an existing account's balance at the end of a date", async ({ page }) => {
  await page.goto('/')

  await recordButton(page, joint).click()
  await balance(page).fill('2450.00')
  await atTheEndOf(page).fill('2026-09-30')
  await submit(page)

  await expect(dialog(page)).toBeHidden()
  await expectOpeningBalance(page, joint, 'Opening balance EUR 2,450.00 at the end of 30 Sep 2026')
  await expectNoStartingPoint(page, wallet)
})

/**
 * S-004: "Given a new account opened on 2026-10-15, when I record its starting point as
 * "new account", then an opening balance of EUR 0.00 is recorded for the end of
 * 2026-10-14 (ADR-0015)."
 */
test('records a new account as EUR 0.00 at the end of the day before it opened', async ({
  page,
}) => {
  await page.goto('/')

  await recordButton(page, wallet).click()
  await kind(page, 'New account').check()
  await openedOn(page).fill('2026-10-15')
  await submit(page)

  await expect(dialog(page)).toBeHidden()
  await expectOpeningBalance(page, wallet, 'Opening balance EUR 0.00 at the end of 14 Oct 2026')
  await expectNoStartingPoint(page, joint)
})

/** Contract: thousands separators "," are removed from the balance before it is sent. */
test('takes a balance typed with thousands separators', async ({ page }) => {
  await page.goto('/')

  await recordButton(page, joint).click()
  await balance(page).fill('2,450.00')
  await atTheEndOf(page).fill('2026-09-30')
  await submit(page)

  await expect(dialog(page)).toBeHidden()
  await expectOpeningBalance(page, joint, 'Opening balance EUR 2,450.00 at the end of 30 Sep 2026')
})

/**
 * S-004, an opening balance is recorded: it is stored, so it is still there after a
 * reload (ADR-0015).
 */
test('keeps the opening balance after a reload', async ({ page }) => {
  await page.goto('/')
  await recordButton(page, joint).click()
  await balance(page).fill('2450.00')
  await atTheEndOf(page).fill('2026-09-30')
  await submit(page)
  await expect(dialog(page)).toBeHidden()

  await page.reload()

  await expectOpeningBalance(page, joint, 'Opening balance EUR 2,450.00 at the end of 30 Sep 2026')
  await expectNoStartingPoint(page, wallet)
})

// --- The dialog --------------------------------------------------------------------

/**
 * docs/design/patterns.md, Entering data: "Defaults: today's date". An existing account
 * is the default; its balance is an amount field (inputmode decimal, EUR suffix) and its
 * date is at most today (ADR-0030).
 */
test("starts with an existing account at today's date", async ({ page, request }) => {
  const now = await today(request)
  await page.goto('/')

  await recordButton(page, joint).click()

  await expect(form(page)).toBeVisible()
  await expect(kind(page, 'Existing account')).toBeChecked()
  await expect(kind(page, 'New account')).not.toBeChecked()
  await expect(balance(page)).toHaveValue('')
  await expect(balance(page)).toHaveAttribute('inputmode', 'decimal')
  await expect(form(page).getByText('EUR', { exact: true })).toBeVisible()
  await expect(atTheEndOf(page)).toHaveAttribute('type', 'date')
  await expect(atTheEndOf(page)).toHaveValue(now)
  await expect(atTheEndOf(page)).toHaveAttribute('max', now)
  await expect(openedOn(page)).toHaveCount(0)
})

/**
 * S-004: an existing account is recorded with its balance at the end of a date, a new
 * one with the date it opened (ADR-0015). The toggle switches between the two. "Opened
 * on" defaults to today and goes up to tomorrow: the day before is at most today.
 */
test('switches between an existing and a new account', async ({ page, request }) => {
  const now = await today(request)
  await page.goto('/')
  await recordButton(page, joint).click()

  await kind(page, 'New account').check()

  await expect(openedOn(page)).toBeVisible()
  await expect(openedOn(page)).toHaveAttribute('type', 'date')
  await expect(openedOn(page)).toHaveValue(now)
  await expect(openedOn(page)).toHaveAttribute('max', addDays(now, 1))
  await expect(balance(page)).toHaveCount(0)
  await expect(atTheEndOf(page)).toHaveCount(0)

  await kind(page, 'Existing account').check()

  await expect(balance(page)).toBeVisible()
  await expect(atTheEndOf(page)).toBeVisible()
  await expect(openedOn(page)).toHaveCount(0)
})

/**
 * ADR-0019, ADR-0033 decision 11: EUR amounts are in whole cents. docs/design/patterns.md,
 * Validation: the message shows at the field, and what was typed is kept.
 */
test('rejects a balance that is not in whole cents at the balance field', async ({ page }) => {
  await page.goto('/')
  await recordButton(page, joint).click()

  await balance(page).fill('2450.005')
  await atTheEndOf(page).fill('2026-09-30')
  await submit(page)

  await expect(
    form(page).getByText('Enter the balance in whole cents, like 2450.00.'),
  ).toBeVisible()
  await expect(dialog(page)).toBeVisible()
  await expect(balance(page)).toHaveValue('2450.005')
  await expect(atTheEndOf(page)).toHaveValue('2026-09-30')
})

/** Contract: a balance that is not an amount is rejected in the browser, and nothing is sent. */
test('rejects a balance that is not an amount without sending it', async ({ page }) => {
  const sent: string[] = []
  page.on('request', (request) => {
    if (request.url().endsWith('/opening-balance')) sent.push(request.url())
  })
  await page.goto('/')
  await recordButton(page, joint).click()

  await balance(page).fill('about 2k')
  await form(page).getByRole('button', { name: 'Record', exact: true }).click()

  await expect(form(page).getByText('Enter the balance as an amount, like 2450.00.')).toBeVisible()
  await expect(balance(page)).toHaveValue('about 2k')
  expect(sent).toEqual([])
})

/**
 * ADR-0030 decision 2: no fact is dated after today in the household's time zone. The
 * date is a month ahead, so the test does not depend on the time of day it runs.
 */
test('rejects a date after today at the date field', async ({ page, request }) => {
  const later = addDays(await today(request), 30)
  await page.goto('/')
  await recordButton(page, joint).click()

  await balance(page).fill('2450.00')
  await atTheEndOf(page).fill(later)
  await submit(page)

  await expect(form(page).getByText('Choose today or an earlier date.')).toBeVisible()
  await expect(dialog(page)).toBeVisible()
  await expect(atTheEndOf(page)).toHaveValue(later)
  await expect(balance(page)).toHaveValue('2450.00')
})

/**
 * ADR-0030 decision 2 and ADR-0015 decision 2: a new account's opening balance is dated
 * the day before it opened, so "Opened on" may be tomorrow at the latest.
 */
test('rejects an opening day after tomorrow at the opened-on field', async ({ page, request }) => {
  const later = addDays(await today(request), 30)
  await page.goto('/')
  await recordButton(page, joint).click()

  await kind(page, 'New account').check()
  await openedOn(page).fill(later)
  await submit(page)

  await expect(form(page).getByText('Choose tomorrow or an earlier date.')).toBeVisible()
  await expect(dialog(page)).toBeVisible()
  await expect(openedOn(page)).toHaveValue(later)
})

/** docs/design/components.md, Dialog: closing it records nothing (Cancel or Escape). */
test('cancelling the dialog records nothing', async ({ page }) => {
  await page.goto('/')

  for (const close of ['Cancel', 'Escape'] as const) {
    await recordButton(page, joint).click()
    await balance(page).fill('2450.00')
    await atTheEndOf(page).fill('2026-09-30')
    if (close === 'Cancel') await form(page).getByRole('button', { name: 'Cancel' }).click()
    else await page.keyboard.press('Escape')

    await expect(dialog(page)).toBeHidden()
    await expect(recordButton(page, joint)).toBeFocused()
    await expectNoStartingPoint(page, joint)
  }

  await page.reload()
  await expectNoStartingPoint(page, joint)
})

/** docs/design/patterns.md, Entering data: a dialog that opens afresh starts from the defaults. */
test('opens afresh after it was cancelled', async ({ page, request }) => {
  const now = await today(request)
  await page.goto('/')
  await recordButton(page, joint).click()
  await kind(page, 'New account').check()
  await form(page).getByRole('button', { name: 'Cancel' }).click()

  await recordButton(page, wallet).click()

  await expect(kind(page, 'Existing account')).toBeChecked()
  await expect(balance(page)).toHaveValue('')
  await expect(atTheEndOf(page)).toHaveValue(now)
})

// --- Layout ------------------------------------------------------------------------

/** ADR-0008, docs/design/README.md: layouts work from 360px wide up. */
test('fits the dialog in the window at phone width', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 740 })
  await page.goto('/')

  await recordButton(page, joint).click()
  const box = await dialog(page).boundingBox()

  expect(box).not.toBeNull()
  expect(box!.x).toBeGreaterThanOrEqual(0)
  expect(box!.x + box!.width).toBeLessThanOrEqual(360)
  await expectNoOverflow(page)
})

/** ADR-0008, docs/design/README.md: an account with its opening balance fits at 360px. */
test('fits the accounts in the window at phone width', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 740 })
  await page.goto('/')
  await recordButton(page, joint).click()
  await balance(page).fill('2450.00')
  await atTheEndOf(page).fill('2026-09-30')
  await submit(page)
  await expect(dialog(page)).toBeHidden()

  await expectNoOverflow(page)
})
