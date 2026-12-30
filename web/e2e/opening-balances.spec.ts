// S-004: recording an account's starting point, its opening balance (ADR-0014,
// ADR-0015, ADR-0030, ADR-0069). Tracking starts from a day: the first day whose flows
// are recorded, with the balance at its start, EUR 0.00 for a new account; it is stored
// as an opening balance at the end of the day before. Registering an account asks when
// to start tracking it, from a day or later, with no answer chosen in advance. An
// account without a starting point shows that, not zero, with a button that asks for
// it in a dialog. Amounts are EUR in whole cents (ADR-0019); tracking starts today at
// the latest in the household's time zone (ADR-0030, ADR-0069). The instance runs on
// the real clock, so the tests take today from the session. Each test sets up its own
// household (ADR-0047), with the joint current account and Alex's cash wallet
// registered through the API, without a starting point.
import type { APIRequestContext, Locator, Page } from '@playwright/test'
import { addDays, dateLabel } from './dates.ts'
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

type Answer = 'From a day' | 'Later'

/** The question "Start tracking" in `within`, the registration form. */
function startTracking(page: Page, within: Locator) {
  return within.getByRole('radiogroup', { name: 'Start tracking' })
}

function answer(page: Page, name: Answer, within: Locator) {
  return startTracking(page, within).getByRole('radio', { name })
}

function balance(page: Page, within: Locator = form(page)) {
  return within.getByRole('textbox', { name: 'Balance at its start' })
}

function firstDay(page: Page, within: Locator = form(page)) {
  return within.getByRole('textbox', { name: 'First day' })
}

/** What each answer means, shown once it is chosen; the dialog says the first. */
const hints = {
  'From a day':
    'Starts at its balance at the start of the first day. Earlier transactions are left out.',
  Later: 'It shows no starting point until you record one.',
} as const satisfies Record<Answer, string>

/**
 * Starts tracking from `day` with `amount` at its start: in the dialog, or, given the
 * registration form as `within`, choosing "From a day" first.
 */
async function fromADay(page: Page, amount: string, day: string, within?: Locator) {
  if (within) await answer(page, 'From a day', within).check()
  await balance(page, within).fill(amount)
  await firstDay(page, within).fill(day)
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
  await expect(account(page, name).getByText(/^Tracked from/)).toHaveCount(0)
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
 * S-004: "Given an account holding EUR 2,450.00 at the start of 2026-10-01, when I start
 * tracking it from that day, then an opening balance of EUR 2,450.00 is recorded for
 * the end of 2026-09-30." The derived position is not shown in R1 (S-012); the account
 * shows the day it is tracked from and the balance it starts at (ADR-0069, decision 6).
 */
test('records the balance at the start of the first day', async ({ page }) => {
  await page.goto('/')

  await recordButton(page, joint).click()
  await fromADay(page, '2450.00', '2026-10-01')
  await submit(page)

  await expect(dialog(page)).toBeHidden()
  await expectOpeningBalance(page, joint, 'Tracked from Thu 1 Oct 2026, starting at EUR 2,450.00')
  await expectNoStartingPoint(page, wallet)
})

/**
 * S-004: "Given a new account opened on 2026-10-15, when I start tracking it from that
 * day with a balance of EUR 0.00 at its start, then an opening balance of EUR 0.00 is
 * recorded for the end of 2026-10-14." EUR 0.00 is the default balance.
 */
test('records a new account from the day it opened, at EUR 0.00 by default', async ({ page }) => {
  await page.goto('/')

  await recordButton(page, wallet).click()
  await firstDay(page).fill('2026-10-15')
  await submit(page)

  await expect(dialog(page)).toBeHidden()
  await expectOpeningBalance(page, wallet, 'Tracked from Thu 15 Oct 2026, starting at EUR 0.00')
  await expectNoStartingPoint(page, joint)
})

/** Contract: thousands separators "," are removed from the balance before it is sent. */
test('takes a balance typed with thousands separators', async ({ page }) => {
  await page.goto('/')

  await recordButton(page, joint).click()
  await fromADay(page, '2,450.00', '2026-10-01')
  await submit(page)

  await expect(dialog(page)).toBeHidden()
  await expectOpeningBalance(page, joint, 'Tracked from Thu 1 Oct 2026, starting at EUR 2,450.00')
})

/**
 * S-004, an opening balance is recorded: it is stored, so it is still there after a
 * reload (ADR-0015).
 */
test('keeps the opening balance after a reload', async ({ page }) => {
  await page.goto('/')
  await recordButton(page, joint).click()
  await fromADay(page, '2450.00', '2026-10-01')
  await submit(page)
  await expect(dialog(page)).toBeHidden()

  await page.reload()

  await expectOpeningBalance(page, joint, 'Tracked from Thu 1 Oct 2026, starting at EUR 2,450.00')
  await expectNoStartingPoint(page, wallet)
})

// --- The dialog --------------------------------------------------------------------

/**
 * ADR-0069, decision 2: the dialog asks for the first day, a date field on today, and
 * the balance at its start, an amount field (inputmode decimal, EUR suffix) on EUR 0.00
 * with the hint "0.00 for a new account". There is one way to start, so no question
 * "Start tracking": "Later" is closing the dialog. The dialog says what starting means.
 */
test('asks for the first day and the balance at its start, today and EUR 0.00 by default', async ({
  page,
  request,
}) => {
  const now = await today(request)
  await page.goto('/')

  await recordButton(page, joint).click()

  await expect(form(page)).toBeVisible()
  await expect(form(page).getByRole('radiogroup')).toHaveCount(0)
  await expect(form(page).getByText(hints['From a day'])).toBeVisible()
  await expect(firstDay(page)).toHaveAttribute('type', 'text')
  await expect(firstDay(page)).toHaveValue(dateLabel(now))
  await expect(balance(page)).toHaveValue('0.00')
  await expect(balance(page)).toHaveAttribute('inputmode', 'decimal')
  await expect(form(page).getByText('EUR', { exact: true })).toBeVisible()
  await expect(form(page).getByText('0.00 for a new account')).toBeVisible()
})

/**
 * ADR-0019, ADR-0033 decision 11: EUR amounts are in whole cents. docs/design/patterns.md,
 * Validation: the message shows at the field, and what was typed is kept.
 */
test('rejects a balance with more decimals than the euro has at the balance field', async ({
  page,
}) => {
  await page.goto('/')
  await recordButton(page, joint).click()

  await fromADay(page, '2450.005', '2026-10-01')
  await submit(page)

  await expect(
    form(page).getByText('Enter the balance with two decimals at most, like 2450.00.'),
  ).toBeVisible()
  await expect(dialog(page)).toBeVisible()
  await expect(balance(page)).toHaveValue('2450.005')
  await expect(firstDay(page)).toHaveValue(dateLabel('2026-10-01'))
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
 * ADR-0069 decision 4: tracking starts today at the latest, whatever the balance. The
 * day is a month ahead, so the test does not depend on the time of day it runs.
 */
test('rejects a first day after today at the first day field', async ({ page, request }) => {
  const later = addDays(await today(request), 30)
  await page.goto('/')
  await recordButton(page, joint).click()

  for (const [typed, shown] of [
    ['2450.00', '2,450.00'],
    ['0.00', '0.00'],
  ] as const) {
    await fromADay(page, typed, later)
    await submit(page)

    await expect(form(page).getByText('Choose today or an earlier day.')).toBeVisible()
    await expect(dialog(page)).toBeVisible()
    await expect(firstDay(page)).toHaveValue(dateLabel(later))
    await expect(balance(page)).toHaveValue(shown)
  }
})

/** docs/design/components.md, Dialog: closing it records nothing (Cancel or Escape). */
test('cancelling the dialog records nothing', async ({ page }) => {
  await page.goto('/')

  for (const close of ['Cancel', 'Escape'] as const) {
    await recordButton(page, joint).click()
    await fromADay(page, '2450.00', '2026-10-01')
    if (close === 'Cancel') await form(page).getByRole('button', { name: 'Cancel' }).click()
    else await page.keyboard.press('Escape')

    await expect(dialog(page)).toBeHidden()
    await expect(recordButton(page, joint)).toBeFocused()
    await expectNoStartingPoint(page, joint)
  }

  await page.reload()
  await expectNoStartingPoint(page, joint)
})

/** A dialog that opens afresh asks afresh: today and EUR 0.00. */
test('opens afresh after it was cancelled', async ({ page, request }) => {
  const now = await today(request)
  await page.goto('/')
  await recordButton(page, joint).click()
  await fromADay(page, '2450.00', '2026-10-01')
  await form(page).getByRole('button', { name: 'Cancel' }).click()

  await recordButton(page, wallet).click()

  await expect(balance(page)).toHaveValue('0.00')
  await expect(firstDay(page)).toHaveValue(dateLabel(now))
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
 * S-004: "Given I am registering an account, then I am asked when to start tracking it:
 * from a day or later, with no answer chosen for me (ADR-0069)." Each answer says what
 * it means once chosen; "From a day" asks for the first day and the balance at its
 * start.
 */
test('asks when to start tracking while registering, with no answer chosen', async ({
  page,
  request,
}) => {
  const now = await today(request)
  await page.goto('/')
  const within = registerForm(page)

  const radios = startTracking(page, within).getByRole('radio')
  await expect(radios).toHaveCount(2)
  await expect(radios.nth(0)).toHaveAccessibleName('From a day')
  await expect(radios.nth(1)).toHaveAccessibleName('Later')
  for (const name of ['From a day', 'Later'] as const) {
    await expect(answer(page, name, within)).not.toBeChecked()
  }
  await expect(balance(page, within)).toHaveCount(0)
  await expect(firstDay(page, within)).toHaveCount(0)

  await answer(page, 'From a day', within).check()

  await expect(within.getByText(hints['From a day'])).toBeVisible()
  await expect(firstDay(page, within)).toHaveValue(dateLabel(now))
  await expect(balance(page, within)).toHaveValue('0.00')

  await answer(page, 'Later', within).check()

  await expect(within.getByText(hints.Later)).toBeVisible()
  await expect(balance(page, within)).toHaveCount(0)
  await expect(firstDay(page, within)).toHaveCount(0)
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
 * S-004: "Given I register an account and start tracking it from a day, then the account
 * and its opening balance are recorded together." The form then starts afresh, with no
 * answer chosen.
 */
test('registers an account from a day', async ({ page }) => {
  await page.goto('/')
  await enterAlexsCurrentAccount(page)

  await fromADay(page, '2,450.00', '2026-10-01', registerForm(page))
  await register(page)

  const shown = 'Tracked from Thu 1 Oct 2026, starting at EUR 2,450.00'
  await expectOpeningBalance(page, "Alex's current account", shown)
  await expect(answer(page, 'From a day', registerForm(page))).not.toBeChecked()
  await expect(balance(page, registerForm(page))).toHaveCount(0)

  await page.reload()
  await expectOpeningBalance(page, "Alex's current account", shown)
})

/** S-004: a new account registered from the day it opened, at EUR 0.00 by default. */
test('registers a new account from the day it opened', async ({ page }) => {
  await page.goto('/')
  await enterAlexsCurrentAccount(page)

  await answer(page, 'From a day', registerForm(page)).check()
  await firstDay(page, registerForm(page)).fill('2026-10-15')
  await register(page)

  await expectOpeningBalance(
    page,
    "Alex's current account",
    'Tracked from Thu 15 Oct 2026, starting at EUR 0.00',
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

  await fromADay(page, '2450.005', '2026-10-01', within)
  await register(page)

  await expect(
    within.getByText('Enter the balance with two decimals at most, like 2450.00.'),
  ).toBeVisible()
  await expect(account(page, "Alex's current account")).toHaveCount(0)
  await expect(within.getByRole('textbox', { name: 'Name' })).toHaveValue("Alex's current account")
  await expect(answer(page, 'From a day', within)).toBeChecked()
  await expect(balance(page, within)).toHaveValue('2450.005')

  await balance(page, within).fill('2450.00')
  await firstDay(page, within).fill(later)
  await register(page)

  await expect(within.getByText('Choose today or an earlier day.')).toBeVisible()
  await expect(account(page, "Alex's current account")).toHaveCount(0)
  await expect(firstDay(page, within)).toHaveValue(dateLabel(later))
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
  await expect(radios).toHaveCount(2)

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
  await fromADay(page, '2450.00', '2026-10-01')
  await submit(page)
  await expect(dialog(page)).toBeHidden()

  await expectNoOverflow(page)
})
