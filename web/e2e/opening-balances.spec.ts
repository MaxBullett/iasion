// S-004: recording an account's starting point, its opening balance (ADR-0014,
// ADR-0015, ADR-0030). The question is when to start tracking the account: from its
// opening day, which records EUR 0.00 at the end of the day before (ADR-0015), or from
// a balance at the end of a date. Registering an account asks it too, with "Later" as a
// third answer; no answer is chosen in advance. An account without a starting point
// shows that, not zero, with a button that asks the question in a dialog. Amounts are
// EUR in whole cents (ADR-0019); no date is after today in the household's time zone
// (ADR-0030). The instance runs on the real clock, so the tests take today from the
// session. Each test sets up its own household (ADR-0047), with the joint current
// account and Alex's cash wallet registered through the API, without a starting point.
import type { APIRequestContext, Locator, Page } from '@playwright/test'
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

type Answer = 'From its opening day' | 'From a balance' | 'Later'

/** The question "Start tracking" in `within`, the dialog's form unless given. */
function startTracking(page: Page, within: Locator = form(page)) {
  return within.getByRole('radiogroup', { name: 'Start tracking' })
}

function answer(page: Page, name: Answer, within: Locator = form(page)) {
  return startTracking(page, within).getByRole('radio', { name })
}

function balance(page: Page, within: Locator = form(page)) {
  return within.getByRole('textbox', { name: 'Balance' })
}

function atTheEndOf(page: Page, within: Locator = form(page)) {
  return within.getByRole('textbox', { name: 'At the end of' })
}

function openedOn(page: Page, within: Locator = form(page)) {
  return within.getByRole('textbox', { name: 'Opened on' })
}

/** "Start tracking" offers exactly `names`, in this order. A radio is named by its label. */
async function expectAnswers(page: Page, names: Answer[], within?: Locator) {
  const radios = startTracking(page, within).getByRole('radio')
  await expect(radios).toHaveCount(names.length)
  for (const [index, name] of names.entries()) {
    await expect(radios.nth(index)).toHaveAccessibleName(name)
  }
}

/** What each answer means, shown once it is chosen. */
const hints = {
  'From its opening day': 'Starts at EUR 0.00. You add every transaction since it opened.',
  'From a balance':
    'Starts at its balance at the end of a day. Transactions before then are left out.',
  Later: 'It shows no starting point until you record one.',
} as const satisfies Record<Answer, string>

/** Starts tracking from a balance: `amount` at the end of `date`. */
async function fromABalance(page: Page, amount: string, date: string, within?: Locator) {
  await answer(page, 'From a balance', within).check()
  await balance(page, within).fill(amount)
  await atTheEndOf(page, within).fill(date)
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
  await fromABalance(page, '2450.00', '2026-09-30')
  await submit(page)

  await expect(dialog(page)).toBeHidden()
  await expectOpeningBalance(page, joint, 'Opening balance EUR 2,450.00 at the end of 30 Sep 2026')
  await expectNoStartingPoint(page, wallet)
})

/**
 * S-004: "Given a new account opened on 2026-10-15, when I start tracking it from its
 * opening day, then an opening balance of EUR 0.00 is recorded for the end of
 * 2026-10-14 (ADR-0015)."
 */
test('records a new account as EUR 0.00 at the end of the day before it opened', async ({
  page,
}) => {
  await page.goto('/')

  await recordButton(page, wallet).click()
  await answer(page, 'From its opening day').check()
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
  await fromABalance(page, '2,450.00', '2026-09-30')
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
  await fromABalance(page, '2450.00', '2026-09-30')
  await submit(page)
  await expect(dialog(page)).toBeHidden()

  await page.reload()

  await expectOpeningBalance(page, joint, 'Opening balance EUR 2,450.00 at the end of 30 Sep 2026')
  await expectNoStartingPoint(page, wallet)
})

// --- The dialog --------------------------------------------------------------------

/**
 * The dialog asks when to start tracking, from its opening day or from a balance, and
 * chooses neither: there is no reason to guess. "Later" is closing the dialog, so it
 * is not an answer here. Until an answer is chosen, nothing else is asked.
 */
test('asks when to start tracking, with no answer chosen', async ({ page }) => {
  await page.goto('/')

  await recordButton(page, joint).click()

  await expect(form(page)).toBeVisible()
  await expectAnswers(page, ['From its opening day', 'From a balance'])
  await expect(answer(page, 'From its opening day')).not.toBeChecked()
  await expect(answer(page, 'From a balance')).not.toBeChecked()
  await expect(balance(page)).toHaveCount(0)
  await expect(atTheEndOf(page)).toHaveCount(0)
  await expect(openedOn(page)).toHaveCount(0)
  for (const hint of Object.values(hints)) {
    await expect(form(page).getByText(hint)).toHaveCount(0)
  }
})

/** S-004: "… with no answer chosen for me": the member answers before anything is sent. */
test('asks for an answer before recording, without sending anything', async ({ page }) => {
  const sent: string[] = []
  page.on('request', (request) => {
    if (request.url().endsWith('/opening-balance')) sent.push(request.url())
  })
  await page.goto('/')
  await recordButton(page, joint).click()

  await form(page).getByRole('button', { name: 'Record', exact: true }).click()

  await expect(form(page).getByText('Choose when to start tracking.')).toBeVisible()
  await expect(dialog(page)).toBeVisible()
  expect(sent).toEqual([])
})

/**
 * From a balance: an amount field (inputmode decimal, EUR suffix) and the date it
 * holds at, today by default and at most today (docs/design/patterns.md, Entering data;
 * ADR-0030). The hint says what the answer means.
 */
test("asks from a balance for the balance at the end of a date, today's by default", async ({
  page,
  request,
}) => {
  const now = await today(request)
  await page.goto('/')
  await recordButton(page, joint).click()

  await answer(page, 'From a balance').check()

  await expect(form(page).getByText(hints['From a balance'])).toBeVisible()
  await expect(balance(page)).toHaveValue('')
  await expect(balance(page)).toHaveAttribute('inputmode', 'decimal')
  await expect(form(page).getByText('EUR', { exact: true })).toBeVisible()
  await expect(atTheEndOf(page)).toHaveAttribute('type', 'date')
  await expect(atTheEndOf(page)).toHaveValue(now)
  await expect(atTheEndOf(page)).toHaveAttribute('max', now)
  await expect(openedOn(page)).toHaveCount(0)
})

/**
 * From its opening day: the day it opened, today by default and tomorrow at the
 * latest, since the day before is at most today (ADR-0015, ADR-0030). Switching
 * answers switches what is asked, and the hint with it.
 */
test('asks from its opening day for the day it opened, and switches answers', async ({
  page,
  request,
}) => {
  const now = await today(request)
  await page.goto('/')
  await recordButton(page, joint).click()

  await answer(page, 'From its opening day').check()

  await expect(form(page).getByText(hints['From its opening day'])).toBeVisible()
  await expect(openedOn(page)).toBeVisible()
  await expect(openedOn(page)).toHaveAttribute('type', 'date')
  await expect(openedOn(page)).toHaveValue(now)
  await expect(openedOn(page)).toHaveAttribute('max', addDays(now, 1))
  await expect(balance(page)).toHaveCount(0)
  await expect(atTheEndOf(page)).toHaveCount(0)

  await answer(page, 'From a balance').check()

  await expect(form(page).getByText(hints['From a balance'])).toBeVisible()
  await expect(form(page).getByText(hints['From its opening day'])).toHaveCount(0)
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

  await fromABalance(page, '2450.005', '2026-09-30')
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

  await answer(page, 'From a balance').check()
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

  await fromABalance(page, '2450.00', later)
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

  await answer(page, 'From its opening day').check()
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
    await fromABalance(page, '2450.00', '2026-09-30')
    if (close === 'Cancel') await form(page).getByRole('button', { name: 'Cancel' }).click()
    else await page.keyboard.press('Escape')

    await expect(dialog(page)).toBeHidden()
    await expect(recordButton(page, joint)).toBeFocused()
    await expectNoStartingPoint(page, joint)
  }

  await page.reload()
  await expectNoStartingPoint(page, joint)
})

/** A dialog that opens afresh asks afresh: no answer chosen, nothing entered. */
test('opens afresh after it was cancelled', async ({ page, request }) => {
  const now = await today(request)
  await page.goto('/')
  await recordButton(page, joint).click()
  await fromABalance(page, '2450.00', '2026-09-30')
  await form(page).getByRole('button', { name: 'Cancel' }).click()

  await recordButton(page, wallet).click()

  await expect(answer(page, 'From a balance')).not.toBeChecked()
  await expect(answer(page, 'From its opening day')).not.toBeChecked()
  await answer(page, 'From a balance').check()
  await expect(balance(page)).toHaveValue('')
  await expect(atTheEndOf(page)).toHaveValue(now)
})

// --- Registering with a starting point ---------------------------------------------

function registerForm(page: Page) {
  return page.getByRole('form', { name: 'Register an account' })
}

/** Starts registering "Alex's current account", owned by Alex. */
async function enterAlexsCurrentAccount(page: Page) {
  await registerForm(page).getByRole('textbox', { name: 'Name' }).fill("Alex's current account")
  await registerForm(page).getByRole('combobox', { name: 'Owners' }).fill('Al')
  await page.getByRole('listbox').getByRole('option', { name: 'Alex', exact: true }).click()
}

/** Registers and waits for the answer. */
async function register(page: Page) {
  const answered = page.waitForResponse(
    (response) =>
      response.url().endsWith('/api/accounts') && response.request().method() === 'POST',
  )
  await registerForm(page).getByRole('button', { name: 'Register', exact: true }).click()
  await answered
}

/**
 * S-004: "Given I am registering an account, then I am asked when to start tracking
 * it: from its opening day, from a balance, or later, with no answer chosen for me."
 */
test('asks when to start tracking while registering, with no answer chosen', async ({ page }) => {
  await page.goto('/')
  const within = registerForm(page)

  await expectAnswers(page, ['From its opening day', 'From a balance', 'Later'], within)
  for (const name of ['From its opening day', 'From a balance', 'Later'] as const) {
    await expect(answer(page, name, within)).not.toBeChecked()
  }
  await expect(balance(page, within)).toHaveCount(0)
  await expect(atTheEndOf(page, within)).toHaveCount(0)
  await expect(openedOn(page, within)).toHaveCount(0)

  await answer(page, 'Later', within).check()

  await expect(within.getByText(hints.Later)).toBeVisible()
  await expect(balance(page, within)).toHaveCount(0)
  await expect(openedOn(page, within)).toHaveCount(0)
})

/** S-004: "… with no answer chosen for me": registering waits for an answer. */
test('asks for an answer before registering, without sending anything', async ({ page }) => {
  const sent: string[] = []
  page.on('request', (request) => {
    if (request.url().endsWith('/api/accounts') && request.method() === 'POST') {
      sent.push(request.url())
    }
  })
  await page.goto('/')
  await enterAlexsCurrentAccount(page)

  await registerForm(page).getByRole('button', { name: 'Register', exact: true }).click()

  await expect(registerForm(page).getByText('Choose when to start tracking.')).toBeVisible()
  await expect(registerForm(page).getByRole('textbox', { name: 'Name' })).toHaveValue(
    "Alex's current account",
  )
  expect(sent).toEqual([])
})

/**
 * S-004: "Given I register an account and start tracking it from a balance …, then the
 * account and its opening balance are recorded together." The form then starts afresh,
 * with no answer chosen.
 */
test('registers an account from a balance', async ({ page }) => {
  await page.goto('/')
  await enterAlexsCurrentAccount(page)

  await fromABalance(page, '2,450.00', '2026-09-30', registerForm(page))
  await register(page)

  await expectOpeningBalance(
    page,
    "Alex's current account",
    'Opening balance EUR 2,450.00 at the end of 30 Sep 2026',
  )
  await expect(answer(page, 'From a balance', registerForm(page))).not.toBeChecked()
  await expect(balance(page, registerForm(page))).toHaveCount(0)

  await page.reload()
  await expectOpeningBalance(
    page,
    "Alex's current account",
    'Opening balance EUR 2,450.00 at the end of 30 Sep 2026',
  )
})

/** S-004: "… or from its opening day …": EUR 0.00 at the end of the day before. */
test('registers an account from its opening day', async ({ page }) => {
  await page.goto('/')
  await enterAlexsCurrentAccount(page)

  await answer(page, 'From its opening day', registerForm(page)).check()
  await openedOn(page, registerForm(page)).fill('2026-10-15')
  await register(page)

  await expectOpeningBalance(
    page,
    "Alex's current account",
    'Opening balance EUR 0.00 at the end of 14 Oct 2026',
  )
})

/**
 * S-004: "Given I register an account and choose to start tracking it later, then it
 * is registered without an opening balance."
 */
test('registers an account to start later, without a starting point', async ({ page }) => {
  await page.goto('/')
  await enterAlexsCurrentAccount(page)

  await answer(page, 'Later', registerForm(page)).check()
  await register(page)

  await expectNoStartingPoint(page, "Alex's current account")
})

/**
 * S-004: "… when the opening balance is rejected, the account is not registered
 * either." The refusal shows at the field, and everything entered is kept.
 */
test('registers nothing when the starting point is rejected, and keeps what was entered', async ({
  page,
  request,
}) => {
  const later = addDays(await today(request), 30)
  await page.goto('/')
  await enterAlexsCurrentAccount(page)
  const within = registerForm(page)

  await fromABalance(page, '2450.005', '2026-09-30', within)
  await register(page)

  await expect(within.getByText('Enter the balance in whole cents, like 2450.00.')).toBeVisible()
  await expect(account(page, "Alex's current account")).toHaveCount(0)
  await expect(within.getByRole('textbox', { name: 'Name' })).toHaveValue("Alex's current account")
  await expect(answer(page, 'From a balance', within)).toBeChecked()
  await expect(balance(page, within)).toHaveValue('2450.005')

  await balance(page, within).fill('2450.00')
  await atTheEndOf(page, within).fill(later)
  await register(page)

  await expect(within.getByText('Choose today or an earlier date.')).toBeVisible()
  await expect(account(page, "Alex's current account")).toHaveCount(0)
  await expect(atTheEndOf(page, within)).toHaveValue(later)
})

// --- Layout ------------------------------------------------------------------------

/**
 * docs/design/components.md, Toggle group: the options are segments of equal width, in
 * a row or stacked, whatever their labels. Each radio covers its option. Before, each
 * was as wide as its label, about 96px apart here.
 */
test('gives every answer of "Start tracking" the same width', async ({ page }) => {
  await page.goto('/')
  const radios = startTracking(page, registerForm(page)).getByRole('radio')
  await expect(radios).toHaveCount(3)

  const widths: number[] = []
  for (const radio of await radios.all()) {
    const box = await radio.boundingBox()
    expect(box).not.toBeNull()
    widths.push(box!.width)
  }

  // Joined segments share their borders by overlapping 1px, plus rounding.
  expect(Math.max(...widths) - Math.min(...widths)).toBeLessThan(2)
})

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
  await fromABalance(page, '2450.00', '2026-09-30')
  await submit(page)
  await expect(dialog(page)).toBeHidden()

  await expectNoOverflow(page)
})
