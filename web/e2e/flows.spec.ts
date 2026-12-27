// S-005 to S-007: recording money in and money out, to a counterparty or to another of
// the household's accounts (ADR-0059, ADR-0060, ADR-0064, ADR-0065, ADR-0072, ADR-0073,
// ADR-0074). One form, "Record a flow", in a section of its own on the page until the
// app shell exists (OQ-049), with a toggle at its top, "Recording": Money in or Money
// out, each with help text once chosen. Nothing is chosen at first nor after a save, and
// before a choice the form has only the toggle and Record; choosing shows that kind's
// fields (ADR-0073). The other side is "From" for money in (counterparties only) and
// "To" for money out (counterparties, then the tracked accounts, in two groups). Money
// out asks for a fee, with "Charged by" once a fee is entered: institutions only,
// prefilled with the account's institution. The request is a list of flows
// (ADR-0013). The date field, "When", takes a date or a period, picked in two steps,
// start then end. It offers the accounts with a starting point, with a way to register a
// new counterparty. After a save the form stays: every field goes back to its default
// (today, the account used last, the rest empty), it folds back to the toggle with focus
// on it. Record says what its request is doing, and what was saved shows as a row in
// "Last recorded" under the form, latest first, and is said to screen readers
// (ADR-0074). The list is read from the API: what the signed-in member recorded, three
// rows at first and ten more on request, so it is there again after a reload. A failed
// save clears nothing. The account used last is remembered in the
// browser. The instance runs on the real clock, so the tests take today from the
// session. Each test sets up its own household (ADR-0047): Alex and Sam, ACME GmbH,
// Example Bank, Corner Grocer, the joint current account and Alex's cash wallet,
// registered through the API.
import type { APIRequestContext, Page } from '@playwright/test'
import { addDays, dateLabel } from './dates.ts'
import { create, expect, setUpHousehold, test } from './instance.ts'

const joint = 'Joint current account'
const wallet = "Alex's cash wallet"

/** The IDs the API gave the accounts, for recording starting points through it. */
let accountIds: { joint: string; wallet: string }
/** Corner Grocer's party ID, for recording through the API. */
let grocerId: string

test.beforeEach(async ({ request }) => {
  await setUpHousehold(request, { memberName: 'Alex', timeZone: 'Asia/Tokyo' })
  accountIds = await registerHousehold(request)
})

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

async function registerHousehold(request: APIRequestContext) {
  const { member: alex } = await session(request)
  const sam = await create(request, '/api/members', { name: 'Sam' })
  await create(request, '/api/counterparties', { name: 'ACME GmbH', party_kind: 'legal_entity' })
  const bank = await create(request, '/api/counterparties', {
    name: 'Example Bank',
    party_kind: 'institution',
  })
  const grocer = await create(request, '/api/counterparties', {
    name: 'Corner Grocer',
    party_kind: 'legal_entity',
  })
  grocerId = grocer.id
  const jointAccount = await create(request, '/api/accounts', {
    name: joint,
    owners: [
      { party: alex, share: { numerator: 1, denominator: 2 } },
      { party: sam.id, share: { numerator: 1, denominator: 2 } },
    ],
    institution: bank.id,
  })
  const walletAccount = await create(request, '/api/accounts', {
    name: wallet,
    owners: [{ party: alex, share: { numerator: 1, denominator: 1 } }],
  })
  return { joint: jointAccount.id, wallet: walletAccount.id }
}

/** S-005's precondition: the joint account's opening balance at the end of 2026-09-30. */
async function trackJoint(request: APIRequestContext) {
  await create(request, `/api/accounts/${accountIds.joint}/opening-balance`, {
    first_day: '2026-10-01',
    balance: { amount: '2450.00', unit: 'EUR' },
  })
}

function section(page: Page) {
  return page.getByRole('region', { name: 'Record a flow' })
}

function form(page: Page) {
  return section(page).getByRole('form', { name: 'Record a flow' })
}

function account(page: Page) {
  return form(page).getByRole('combobox', { name: 'Account' })
}

/** The toggle at the form's top (ADR-0060, decision 1). */
function recording(page: Page) {
  return form(page).getByRole('radiogroup', { name: 'Recording' })
}

function moneyIn(page: Page) {
  return recording(page).getByRole('radio', { name: 'Money in' })
}

function moneyOut(page: Page) {
  return recording(page).getByRole('radio', { name: 'Money out' })
}

function from(page: Page) {
  return form(page).getByRole('combobox', { name: 'From' })
}

function to(page: Page) {
  return form(page).getByRole('combobox', { name: 'To' })
}

/** The counterparty before anything is chosen. */
function counterparty(page: Page) {
  return form(page).getByRole('combobox', { name: 'Counterparty' })
}

/** The date field, an interval field (ADR-0064, decision 1). */
function dateField(page: Page) {
  return form(page).getByRole('textbox', { name: 'When' })
}

function amount(page: Page) {
  return form(page).getByRole('textbox', { name: 'Amount' })
}

function note(page: Page) {
  return form(page).getByRole('textbox', { name: 'Note' })
}

function recordButton(page: Page) {
  return form(page).getByRole('button', { name: 'Record', exact: true })
}

/**
 * What a save says to screen readers: a status region, visually hidden, empty until
 * something is saved (ADR-0074, decision 4).
 */
function announced(page: Page) {
  return section(page).getByRole('status')
}

/** The form's recent entries, "Last recorded", latest first (ADR-0074, decision 2). */
function recent(page: Page) {
  return section(page).getByRole('list', { name: 'Last recorded' })
}

function showMore(page: Page) {
  return section(page).getByRole('button', { name: 'Show more', exact: true })
}

/** Records S-006's groceries through the API, EUR `amount` from the joint account. */
async function recordThroughApi(request: APIRequestContext, amount: string, note?: string) {
  await create(request, '/api/transactions', {
    date: '2026-10-14',
    flows: [
      {
        from: { account: accountIds.joint },
        to: { counterparty: grocerId },
        amount: { amount, unit: 'EUR' },
      },
    ],
    note: note ?? null,
  })
}

/** Whether a request is for the list of recorded transactions (ADR-0074, decision 8). */
function listsRecorded(url: string, method: string) {
  return new URL(url).pathname === '/api/transactions' && method === 'GET'
}

/** The skeleton rows standing in while the list or more of it loads (ADR-0074, decision 2). */
function skeletons(page: Page) {
  return section(page).locator('.skeleton')
}

/**
 * Holds the requests for the list for which `held` is true until the returned function
 * is called; the others go through.
 */
async function holdListing(page: Page, held: (url: URL) => boolean) {
  let release!: () => void
  const released = new Promise<void>((resolve) => (release = resolve))
  await page.route(
    (url) => url.pathname === '/api/transactions',
    async (route) => {
      const request = route.request()
      if (request.method() === 'GET' && held(new URL(request.url()))) await released
      await route.fallback()
    },
  )
  return release
}

function rows(page: Page) {
  return recent(page).getByRole('listitem')
}

/** Record while its request runs, and just after it succeeded (ADR-0074, decision 1). */
function recordingButton(page: Page) {
  return form(page).getByRole('button', { name: 'Recording…', exact: true })
}

function recordedButton(page: Page) {
  return form(page).getByRole('button', { name: 'Recorded', exact: true })
}

/** The options a combobox shows. */
function options(page: Page) {
  return page.getByRole('listbox').getByRole('option')
}

async function choose(page: Page, combobox: ReturnType<typeof account>, name: string) {
  await combobox.fill(name.slice(0, 2))
  await options(page)
    .filter({ hasText: new RegExp(`^${name.replace(/[.*+?^${}()|[\]\\']/g, '\\$&')}$`) })
    .click()
}

/** Enters S-005's salary: EUR 3,800.00 from ACME GmbH into the joint account at 28 Oct. */
async function enterSalary(page: Page) {
  await moneyIn(page).check()
  await choose(page, account(page), joint)
  await choose(page, from(page), 'ACME GmbH')
  await dateField(page).fill('28.10.2026')
  await amount(page).fill('3,800.00')
  await note(page).fill('October salary, includes bonus')
}

/** Records and waits for the answer. */
async function submit(page: Page) {
  const answered = page.waitForResponse(
    (response) =>
      response.url().endsWith('/api/transactions') && response.request().method() === 'POST',
  )
  await recordButton(page).click()
  return answered
}

const salaryStatus =
  'Recorded EUR 3,800.00 from ACME GmbH into Joint current account, Wed 28 Oct 2026'

// --- Recording ----------------------------------------------------------------------

/**
 * S-005: "Given an account with an opening balance at 2026-09-30 and employer party
 * "ACME GmbH", when I record income of EUR 3,800.00 from ACME GmbH into the account at
 * 2026-10-28, then one transaction is stored with one flow …". What was saved is said
 * to screen readers, and shows as a recent entry (ADR-0074, decisions 2 and 4).
 */
test('records income and says what was saved', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

  await enterSalary(page)
  const answer = await submit(page)

  expect(answer.status()).toBe(201)
  const transaction = (await answer.json()) as {
    flows: unknown[]
    note: string | null
  }
  expect(transaction.flows).toHaveLength(1)
  expect(transaction.flows[0]).toMatchObject({
    from: { kind: 'implicit', party: { name: 'ACME GmbH' } },
    to: { kind: 'registered', name: joint },
    amount: { amount: '3800.00', unit: 'EUR' },
  })
  expect(transaction.note).toBe('October salary, includes bonus')
  await expect(announced(page)).toHaveText(salaryStatus)
  await expect(rows(page)).toHaveCount(1)
  await expect(rows(page).first()).toContainText('ACME GmbH → Joint current account')
})

/**
 * ADR-0072, decision 9: money in is one flow from the counterparty to the
 * account, the amount without a sign or separators, the date read.
 */
test('sends money in as the API takes it', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

  await enterSalary(page)
  const answer = await submit(page)

  const body = answer.request().postDataJSON() as {
    flows: { from: { counterparty?: string }; to: unknown; amount: unknown }[]
  }
  expect(body).toMatchObject({
    date: '2026-10-28',
    note: 'October salary, includes bonus',
  })
  expect(body.flows).toHaveLength(1)
  expect(body.flows[0]).toMatchObject({
    to: { account: accountIds.joint },
    amount: { amount: '3800.00', unit: 'EUR' },
  })
  expect(body.flows[0]!.from.counterparty).toEqual(expect.any(String))
})

/** S-005: "A note is optional." */
test('records without a note', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

  await enterSalary(page)
  await note(page).fill('')
  const answer = await submit(page)

  expect(answer.status()).toBe(201)
  expect(((await answer.json()) as { note: unknown }).note).toBeNull()
  await expect(announced(page)).toHaveText(salaryStatus)
})

/** S-005 criterion 1 entered by keyboard alone: Enter saves (patterns.md, Entering data). */
test('records with Enter', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

  await enterSalary(page)
  await amount(page).press('Enter')

  await expect(announced(page)).toHaveText(salaryStatus)
})

// --- After a save (ADR-0059) --------------------------------------------------------

/**
 * ADR-0059, decisions 1, 2 and 4: the form stays, every field goes back to its
 * default (today, the account used last, the rest empty). ADR-0060, decision 4: nothing
 * is chosen after a save, and focus goes to the toggle. ADR-0073, decision 3: the form
 * folds back to the toggle, and the defaults show once a kind is chosen.
 */
test('resets to its defaults after a save, ready for the next entry', async ({ page, request }) => {
  await trackJoint(request)
  const now = await today(request)
  await page.goto('/')

  await enterSalary(page)
  await submit(page)

  await expect(announced(page)).toHaveText(salaryStatus)
  await expect(form(page)).toBeVisible()
  await expect(moneyIn(page)).not.toBeChecked()
  await expect(moneyOut(page)).not.toBeChecked()
  await expect(moneyIn(page)).toBeFocused()
  await expect(account(page)).toHaveCount(0)
  await expect(amount(page)).toHaveCount(0)

  await moneyIn(page).check()
  await expect(account(page)).toHaveValue(joint)
  await expect(from(page)).toHaveValue('')
  await expect(dateField(page)).toHaveValue(dateLabel(now))
  await expect(amount(page)).toHaveValue('')
  await expect(note(page)).toHaveValue('')
})

/** Where `button` sits in the page, not the window: clicking it may scroll the page. */
async function placeInPage(button: ReturnType<typeof recordButton>) {
  return button.evaluate((element) => {
    const box = element.getBoundingClientRect()
    return { x: box.left + window.scrollX, y: box.top + window.scrollY, width: box.width }
  })
}

/** Holds the next request to record a flow until the returned function lets it go. */
async function holdRecording(page: Page) {
  let release = () => {}
  const released = new Promise<void>((resolve) => (release = resolve))
  let sent = 0
  await page.route('**/api/transactions', async (route) => {
    sent += 1
    await released
    await route.continue()
  })
  return { release, sent: () => sent }
}

/**
 * ADR-0074, decision 1: while the request runs Record says so and cannot be pressed
 * again; once saved it says Recorded, then turns back. It keeps its place and its width
 * throughout, and after a save it sits where it does before a choice (ADR-0073).
 */
test('says on Record what its request is doing, without moving', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  // The lists above the form push it down as they arrive: measure once they have.
  const lists = page.getByRole('main')
  await expect(lists.getByText('Corner Grocer').first()).toBeVisible()
  await expect(lists.getByText(wallet).first()).toBeVisible()
  const before = await placeInPage(recordButton(page))
  await enterSalary(page)
  const held = await holdRecording(page)

  await recordButton(page).click()
  await expect(recordingButton(page)).toBeDisabled()
  const busy = await placeInPage(recordingButton(page))
  await recordingButton(page).click({ force: true })
  await page.keyboard.press('Enter')
  held.release()

  await expect(recordedButton(page)).toBeVisible()
  await expect(announced(page)).toHaveText(salaryStatus)
  expect(held.sent()).toBe(1)
  const done = await placeInPage(recordedButton(page))
  await expect(recordButton(page)).toBeVisible({ timeout: 4000 })
  const after = await placeInPage(recordButton(page))

  // Within a tenth of a pixel: Firefox places fractional positions with float noise.
  for (const state of [done, after]) {
    expect(state.x).toBeCloseTo(before.x, 1)
    expect(state.y).toBeCloseTo(before.y, 1)
  }
  for (const state of [busy, done, after]) expect(state.width).toBeCloseTo(before.width, 1)
})

/** Recorded turns back to Record as soon as the next entry starts. */
test('turns Recorded back to Record once the next entry starts', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterSalary(page)
  await submit(page)
  await expect(recordedButton(page)).toBeVisible()

  await moneyOut(page).check()

  await expect(recordButton(page)).toBeVisible()
  await expect(recordButton(page)).toBeEnabled()
})

/**
 * ADR-0074, decision 2: each save adds a row at the top; the status region says the
 * latest.
 */
test('adds each save at the top of the recent entries', async ({ page, request }) => {
  await trackJoint(request)
  const listed: string[] = []
  page.on('request', (sent) => {
    if (listsRecorded(sent.url(), sent.method())) listed.push(sent.url())
  })
  await page.goto('/')
  await enterSalary(page)
  await submit(page)

  await moneyIn(page).check()
  await choose(page, from(page), 'Example Bank')
  await amount(page).fill('1.20')
  await dateField(page).fill('31.10.2026')
  await submit(page)

  await expect(announced(page)).toHaveText(
    'Recorded EUR 1.20 from Example Bank into Joint current account, Sat 31 Oct 2026',
  )
  await expect(rows(page)).toHaveCount(2)
  await expect(rows(page).nth(0)).toContainText('Example Bank → Joint current account')
  await expect(rows(page).nth(1)).toContainText('ACME GmbH → Joint current account')
  // Decision 2: a save adds its row from the answer, without reading the list again.
  expect(listed).toHaveLength(1)
})

/**
 * ADR-0074, decision 2: a row names from and to, the date, the note in full when there is
 * one, and the amount with its unit, signed for the household, with an icon for the
 * direction named for screen readers (components.md, Recent entries). Direction is never
 * told by colour: the amount is in the title's colour. Its only actions correct and void
 * it (ADR-0075).
 */
test('names in a row what was saved', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterSalary(page)
  await submit(page)

  const row = rows(page).first()
  await expect(row).toContainText('ACME GmbH → Joint current account')
  await expect(row).toContainText('Wed 28 Oct 2026')
  await expect(row).not.toContainText('Money in')
  await expect(row.getByText('October salary, includes bonus', { exact: true })).toBeVisible()
  await expect(row.getByRole('img', { name: 'Money in' })).toBeVisible()
  const signed = row.getByText('+3,800.00', { exact: true })
  await expect(signed).toBeVisible()
  await expect(row).toContainText('EUR')
  const colour = (locator: typeof signed) =>
    locator.evaluate((element) => getComputedStyle(element).color)
  expect(await colour(signed)).toBe(
    await colour(row.getByText('ACME GmbH → Joint current account', { exact: true })),
  )
  await expect(row.getByRole('button')).toHaveCount(2)
})

/** Decision 2: a row without a note has no line for it. */
test('leaves out the note line when there is none', async ({ page, request }) => {
  await trackJoint(request)
  await recordThroughApi(request, '54.20')
  await page.goto('/')

  const row = rows(page).first()
  await expect(row).toContainText('Joint current account → Corner Grocer')
  await expect(row.locator('.note')).toHaveCount(0)
  // Money out: a real minus, and its icon.
  await expect(row.getByText('−54.20', { exact: true })).toBeVisible()
  await expect(row.getByRole('img', { name: 'Money out' })).toBeVisible()
})

/**
 * ADR-0074, decision 2: the last three at first; "Show more" fetches ten more, latest
 * first, and goes once there are no more.
 */
test('shows the last three and ten more on request', async ({ page, request }) => {
  await trackJoint(request)
  const amounts = Array.from(
    { length: 14 },
    (_, index) => `1.${String(index + 1).padStart(2, '0')}`,
  )
  for (const each of amounts) await recordThroughApi(request, each)
  const latestFirst = [...amounts].reverse()
  await page.goto('/')

  await expect(rows(page)).toHaveCount(3)
  await expect(rows(page).first()).toContainText(latestFirst[0]!)
  await showMore(page).click()
  await expect(rows(page)).toHaveCount(13)
  await expect(rows(page).nth(12)).toContainText(latestFirst[12]!)
  await showMore(page).click()

  await expect(rows(page)).toHaveCount(14)
  await expect(rows(page).last()).toContainText(latestFirst[13]!)
  await expect(showMore(page)).toHaveCount(0)
})

/** Decision 2: with three or fewer, there is nothing more to show. */
test('offers no more when all are shown', async ({ page, request }) => {
  await trackJoint(request)
  for (const each of ['1.01', '1.02', '1.03']) await recordThroughApi(request, each)
  await page.goto('/')

  await expect(rows(page)).toHaveCount(3)
  await expect(showMore(page)).toHaveCount(0)
})

/**
 * Decision 2: the list is read from the ledger, so what was recorded is there after a
 * reload, and the place in a statement is kept.
 */
test('shows what was recorded after a reload', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterSalary(page)
  await submit(page)

  await page.reload()

  await expect(rows(page)).toHaveCount(1)
  await expect(rows(page).first()).toContainText('ACME GmbH → Joint current account')
  await expect(announced(page)).toHaveText('')
})

/**
 * Decision 2: while the list loads, its heading and three skeleton rows stand in, the
 * list busy; they pulse (components.md, States).
 */
test('stands in skeleton rows while the list loads', async ({ page, request }) => {
  await trackJoint(request)
  await recordThroughApi(request, '54.20')
  const release = await holdListing(page, () => true)
  await page.goto('/')

  await expect(recent(page)).toHaveAttribute('aria-busy', 'true')
  await expect(skeletons(page)).toHaveCount(3)
  await expect(rows(page)).toHaveCount(0)
  const pulsing = await skeletons(page)
    .first()
    .evaluate((element) => element.getAnimations().length)
  expect(pulsing).toBeGreaterThan(0)
  release()

  await expect(rows(page)).toHaveCount(1)
  await expect(skeletons(page)).toHaveCount(0)
  await expect(recent(page)).not.toHaveAttribute('aria-busy', 'true')
})

/** The skeleton stops pulsing under reduced motion (patterns.md, Empty, loading and error). */
test('keeps the skeleton still under reduced motion', async ({ page, request }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await trackJoint(request)
  await holdListing(page, () => true)
  await page.goto('/')

  await expect(skeletons(page)).toHaveCount(3)
  const pulsing = await skeletons(page)
    .first()
    .evaluate((element) => element.getAnimations().length)
  expect(pulsing).toBe(0)
})

/** Decision 2: while "Show more" fetches, three skeleton rows take its place. */
test('stands in skeleton rows while more load', async ({ page, request }) => {
  await trackJoint(request)
  for (const each of ['1.01', '1.02', '1.03', '1.04', '1.05']) await recordThroughApi(request, each)
  const release = await holdListing(page, (url) => url.searchParams.has('after'))
  await page.goto('/')
  await expect(rows(page)).toHaveCount(3)

  await showMore(page).click()

  await expect(skeletons(page)).toHaveCount(3)
  await expect(showMore(page)).toHaveCount(0)
  await expect(rows(page)).toHaveCount(3)
  release()
  await expect(rows(page)).toHaveCount(5)
  await expect(skeletons(page)).toHaveCount(0)
})

/** Decision 2: if more cannot be read, the rows shown stay and the error box goes under them. */
test('keeps the rows when more cannot be read, and tries again', async ({ page, request }) => {
  await trackJoint(request)
  for (const each of ['1.01', '1.02', '1.03', '1.04', '1.05']) await recordThroughApi(request, each)
  let refuse = true
  await page.route(
    (url) => url.pathname === '/api/transactions' && url.searchParams.has('after'),
    (route) => (refuse ? route.abort() : route.fallback()),
  )
  await page.goto('/')
  await expect(rows(page)).toHaveCount(3)

  await showMore(page).click()

  const failed = section(page).getByText('The server cannot be reached.')
  await expect(failed).toBeVisible()
  await expect(rows(page)).toHaveCount(3)
  const lastRow = await rows(page).last().boundingBox()
  const box = await failed.boundingBox()
  expect(box!.y).toBeGreaterThan(lastRow!.y)
  refuse = false
  await section(page).getByRole('button', { name: 'Try again', exact: true }).click()

  await expect(rows(page)).toHaveCount(5)
  await expect(failed).toHaveCount(0)
})

/** Decision 2: if the list cannot be read, an error box with "Try again" stands in. */
test('says when the recent entries cannot be read, and tries again', async ({ page, request }) => {
  await trackJoint(request)
  await recordThroughApi(request, '54.20')
  let refuse = true
  await page.route(
    (url) => url.pathname === '/api/transactions',
    (route) => (refuse && route.request().method() === 'GET' ? route.abort() : route.fallback()),
  )
  await page.goto('/')

  await expect(section(page).getByText('The server cannot be reached.')).toBeVisible()
  await expect(recent(page)).toHaveCount(0)
  refuse = false
  await section(page).getByRole('button', { name: 'Try again', exact: true }).click()

  await expect(rows(page)).toHaveCount(1)
  await expect(section(page).getByText('The server cannot be reached.')).toHaveCount(0)
})

/** The background of the newest row, and how many animations run on it. */
async function newestRow(page: Page) {
  return rows(page)
    .first()
    .evaluate((element) => ({
      background: getComputedStyle(element).backgroundColor,
      animations: element.getAnimations().length,
    }))
}

const noFill = 'rgba(0, 0, 0, 0)'

/**
 * ADR-0074, decision 2: the list keeps the room of its skeleton, so a page scrolled down
 * to the form does not jump when fewer rows arrive than the skeleton had, or none.
 */
for (const entries of [0, 1]) {
  test(`leaves the form where it is when the list arrives with ${entries} rows`, async ({
    page,
    request,
  }) => {
    await trackJoint(request)
    for (let n = 0; n < entries; n++) await recordThroughApi(request, '54.20')
    const release = await holdListing(page, () => true)
    await page.goto('/')
    await expect(skeletons(page)).toHaveCount(3)
    await expect(page.getByRole('list', { name: 'Members', exact: true })).toBeVisible()
    await expect(page.getByRole('list', { name: 'Counterparties', exact: true })).toBeVisible()
    await page.evaluate(() => scrollTo(0, document.documentElement.scrollHeight))
    const top = () => moneyIn(page).evaluate((radio) => radio.getBoundingClientRect().top)
    const before = await top()

    release()
    await expect(skeletons(page)).toHaveCount(0)

    expect(await top()).toBeCloseTo(before, 0)
  })
}

/** docs/design/README.md, Motion: what declares no transition has none, not a short one. */
test('starts no transition of its own under reduced motion', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.goto('/')
  const member = page.getByRole('list', { name: 'Members', exact: true }).getByRole('listitem')

  const animations = await member.first().evaluate((element) => {
    // Read once, so that the change below is one from a style the browser has settled.
    void getComputedStyle(element).backgroundColor
    element.style.background = 'rgb(1, 2, 3)'
    return element.getAnimations().length
  })

  expect(animations).toBe(0)
})

/** Decision 3: rows read with the page are not new; none of them flashes. */
test('flashes no row read with the page', async ({ page, request }) => {
  await trackJoint(request)
  await recordThroughApi(request, '54.20')
  await page.goto('/')
  await expect(rows(page)).toHaveCount(1)

  expect(await newestRow(page)).toEqual({ background: noFill, animations: 0 })
})

/** ADR-0074, decision 3: the new row arrives marked, and the mark fades out, once. */
test('flashes the new row once', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterSalary(page)
  await submit(page)

  const arriving = await newestRow(page)
  expect(arriving.animations).toBeGreaterThan(0)
  await expect
    .poll(() => newestRow(page), { timeout: 4000 })
    .toEqual({
      background: noFill,
      animations: 0,
    })
})

/** ADR-0074, decision 3: under reduced motion the mark holds, then goes without fading. */
test('marks the new row without fading under reduced motion', async ({ page, request }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await trackJoint(request)
  await page.goto('/')
  await enterSalary(page)
  await submit(page)

  const arriving = await newestRow(page)
  expect(arriving.animations).toBe(0)
  expect(arriving.background).not.toBe(noFill)
  await expect
    .poll(() => newestRow(page), { timeout: 4000 })
    .toEqual({
      background: noFill,
      animations: 0,
    })
})

/**
 * ADR-0074, decision 4: the status region is there for screen readers only; the list is
 * not live.
 */
test('says each save to screen readers only, from one place', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterSalary(page)
  await submit(page)

  await expect(announced(page)).toHaveCount(1)
  const box = await announced(page).boundingBox()
  expect(box!.width).toBeLessThanOrEqual(1)
  expect(box!.height).toBeLessThanOrEqual(1)
  await expect(recent(page)).not.toHaveAttribute('aria-live')
})

/**
 * Before any save: the status region is there and says nothing; there is no list. The
 * opening balance is a transaction too, but recorded in the accounts section, so it is
 * not listed (decision 2).
 */
test('shows no recent entries before the first save', async ({ page, request }) => {
  await trackJoint(request)
  const listed = page.waitForResponse((response) =>
    listsRecorded(response.url(), response.request().method()),
  )
  await page.goto('/')
  await listed

  await expect(announced(page)).toHaveCount(1)
  await expect(announced(page)).toHaveText('')
  await expect(recent(page)).toHaveCount(0)
  await expect(section(page).getByText('Last recorded')).toHaveCount(0)
})

/** ADR-0059, decision 5; ADR-0074, decision 5: a failed save clears nothing, adds nothing. */
test('keeps everything entered when a save is refused', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterSalary(page)
  await amount(page).fill('0.00')

  await submit(page)

  await expect(amount(page)).toHaveValue('0.00')
  await expect(account(page)).toHaveValue(joint)
  await expect(from(page)).toHaveValue('ACME GmbH')
  await expect(dateField(page)).toHaveValue('Wed 28 Oct 2026')
  await expect(note(page)).toHaveValue('October salary, includes bonus')
  await expect(announced(page)).toHaveText('')
  await expect(recent(page)).toHaveCount(0)
  await expect(recordButton(page)).toBeEnabled()
})

// --- The account used last ----------------------------------------------------------

/** ADR-0059, decision 2: before any flow is recorded, no account is chosen. */
test('chooses no account before any flow is recorded', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await moneyIn(page).check()

  await expect(account(page)).toHaveValue('')
  await expect(dateField(page)).toHaveValue(dateLabel(await today(request)))
})

/** The account used last is remembered in the browser, across a reload. */
test('remembers the account used last across a reload', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterSalary(page)
  await submit(page)

  await page.reload()
  await moneyIn(page).check()

  await expect(account(page)).toHaveValue(joint)
})

// --- What it offers -----------------------------------------------------------------

/**
 * S-005: "Given an account without an opening balance, when I record a flow on it, then
 * it is rejected (ADR-0015)." The form offers only accounts with a starting point.
 */
test('offers only the accounts with a starting point', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await moneyIn(page).check()

  await account(page).click()

  await expect(options(page)).toHaveText([joint])
})

/** Without any account to take a flow, the section says what to do first. */
test('asks for a starting point first when no account has one', async ({ page }) => {
  await page.goto('/')

  await expect(
    section(page).getByText('No account has a starting point yet. Record one to record its flows.'),
  ).toBeVisible()
  await expect(form(page)).toHaveCount(0)
})

/**
 * The counterparty picker offers counterparties, not members (ADR-0013), and registers
 * a new one in a dialog, which is then chosen (components.md, Dialog).
 */
test('registers a new counterparty from the picker and chooses it', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

  await moneyIn(page).check()
  await from(page).click()
  await expect(options(page)).toHaveText([
    'ACME GmbH',
    'Example Bank',
    'Corner Grocer',
    'New counterparty…',
  ])
  await options(page).filter({ hasText: 'New counterparty…' }).click()
  const dialog = page.getByRole('dialog', { name: 'New counterparty' })
  await dialog.getByRole('textbox', { name: 'Name' }).fill('Tax office')
  await dialog.getByRole('radio', { name: 'Public body' }).check()
  await dialog.getByRole('button', { name: 'Register', exact: true }).click()

  await expect(dialog).toBeHidden()
  await expect(from(page)).toHaveValue('Tax office')
})

// --- Refusals at the fields ---------------------------------------------------------

/**
 * S-005: "Given an account with an opening balance at 2026-09-30, when I record a flow
 * on it dated 2026-09-30 or earlier, then it is rejected." Said at the date.
 */
test('refuses a date on or before the opening balance at the date', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterSalary(page)
  await dateField(page).fill('30.9.2026')

  await submit(page)

  await expect(dateField(page)).toHaveAttribute('aria-invalid', 'true')
  await expect(
    form(page).getByText('Choose 1 Oct 2026 or later, when tracking starts.'),
  ).toBeVisible()
})

/** S-005, ADR-0030: no fact is dated after today in the household's time zone. */
test('refuses a date after today at the date', async ({ page, request }) => {
  await trackJoint(request)
  const tomorrow = addDays(await today(request), 1)
  await page.goto('/')
  await enterSalary(page)
  await dateField(page).fill(tomorrow)

  await submit(page)

  await expect(form(page).getByText('Choose today or an earlier date.')).toBeVisible()
})

/** S-005: "when I record a flow of EUR 0.00, then it is rejected" (ADR-0030). */
test('refuses a zero amount at the amount', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterSalary(page)
  await amount(page).fill('0.00')

  await submit(page)

  await expect(amount(page)).toHaveAttribute('aria-invalid', 'true')
  await expect(form(page).getByText('Enter an amount more than zero.')).toBeVisible()
})

/** ADR-0060, decision 3: the amount has no sign; nothing is sent. */
test('asks for the amount without a sign, without sending it', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterSalary(page)
  await amount(page).fill('-3800.00')
  let sent = false
  page.on('request', (request) => {
    if (request.url().endsWith('/api/transactions')) sent = true
  })

  await recordButton(page).click()

  await expect(form(page).getByText('Enter the amount without a sign.')).toBeVisible()
  expect(sent).toBe(false)
})

// --- Phone ----------------------------------------------------------------------------

/** ADR-0008, docs/design/README.md: layouts work from 360px wide up. */
test('fits the form and its recent entries in the window at phone width', async ({
  page,
  request,
}) => {
  await trackJoint(request)
  await page.setViewportSize({ width: 360, height: 740 })
  await page.goto('/')
  await enterSalary(page)
  await submit(page)
  await expect(announced(page)).toHaveText(salaryStatus)

  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  )
  expect(overflow).toBe(0)
})

// --- S-006: money out ---------------------------------------------------------------

/** Enters S-006's spending: EUR 54.20 to Corner Grocer from the joint account at 14 Oct. */
async function enterGroceries(page: Page) {
  await moneyOut(page).check()
  await choose(page, account(page), joint)
  await choose(page, to(page), 'Corner Grocer')
  await dateField(page).fill('14.10.2026')
  await amount(page).fill('54.20')
}

const groceriesStatus =
  'Recorded EUR 54.20 to Corner Grocer from Joint current account, Wed 14 Oct 2026'

/**
 * ADR-0060, decision 4; ADR-0072, decision 8: the toggle offers Money in and Money out,
 * nothing chosen at first. ADR-0073, decisions 1 and 2: before a choice the form shows
 * only the toggle and Record; choosing shows that kind's fields under their own labels.
 */
test('offers money in and money out, nothing chosen at first', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

  await expect(recording(page).getByRole('radio')).toHaveCount(2)
  await expect(moneyIn(page)).toBeVisible()
  await expect(moneyOut(page)).toBeVisible()
  await expect(moneyIn(page)).not.toBeChecked()
  await expect(moneyOut(page)).not.toBeChecked()
  await expect(recordButton(page)).toBeVisible()
  for (const field of [
    account(page),
    counterparty(page),
    dateField(page),
    amount(page),
    note(page),
  ]) {
    await expect(field).toHaveCount(0)
  }

  await moneyIn(page).check()
  for (const field of [account(page), from(page), dateField(page), amount(page), note(page)]) {
    await expect(field).toBeVisible()
  }
  await expect(counterparty(page)).toHaveCount(0)
})

/**
 * ADR-0072, decision 8: once chosen, each option says what it means, in the line kept
 * under the toggle (components.md, Toggle group); before a choice, nothing. Text of one
 * line moves nothing when switching; Money out's may wrap on a phone, which grows the
 * room after the choice (ADR-0062, decision 3).
 */
test('says what money in and money out mean once chosen', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  const moneyInHint = form(page).getByText('Arriving from a counterparty.')
  const moneyOutHint = form(page).getByText(
    'Leaving one of your accounts, to a counterparty or to another of your accounts.',
  )
  await expect(moneyInHint).toHaveCount(0)
  await expect(moneyOutHint).toHaveCount(0)

  await moneyIn(page).check()
  await expect(moneyInHint).toBeVisible()
  await expect(recording(page)).toHaveAccessibleDescription('Arriving from a counterparty.')
  // From the toggle to the account field: scrolling the form into view moves both.
  const below = async () =>
    (await account(page).boundingBox())!.y - (await recording(page).boundingBox())!.y
  const underMoneyIn = await below()
  const oneLine = (await moneyInHint.boundingBox())!.height

  await moneyOut(page).check()
  await expect(moneyOutHint).toBeVisible()
  await expect(moneyInHint).toHaveCount(0)
  // The help text sits in the line kept under the toggle: switching moves nothing,
  // unless Money out's wraps, as on a phone.
  if ((await moneyOutHint.boundingBox())!.height <= oneLine + 1) {
    expect(await below()).toBeCloseTo(underMoneyIn, 0)
  }
})

/**
 * ADR-0060, decision 4: nothing is recorded until a choice is made; said at the toggle.
 * ADR-0073, decision 1: Record is there before a choice.
 */
test('asks what is recorded before sending', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  let sent = false
  page.on('request', (request) => {
    if (request.url().endsWith('/api/transactions')) sent = true
  })

  await recordButton(page).click()

  await expect(form(page).getByText('Choose what you are recording.')).toBeVisible()
  expect(sent).toBe(false)
})

/**
 * ADR-0060, decision 2: the counterparty is who it is from for money in and who it is
 * to for money out, and changing the choice keeps what was entered.
 */
test('names the counterparty after the choice, keeping what was entered', async ({
  page,
  request,
}) => {
  await trackJoint(request)
  await page.goto('/')
  await enterGroceries(page)

  await moneyIn(page).check()

  await expect(from(page)).toHaveValue('Corner Grocer')
  await expect(to(page)).toHaveCount(0)
  await expect(account(page)).toHaveValue(joint)
  await expect(dateField(page)).toHaveValue('Wed 14 Oct 2026')
  await expect(amount(page)).toHaveValue('54.20')
})

/**
 * S-006: "Given an account and party "Corner Grocer", when I record spending of EUR
 * 54.20 at Corner Grocer at 2026-10-14, then one transaction is stored with one flow
 * of EUR 54.20 from the account to Corner Grocer". What was saved names where it went
 * (ADR-0074, decision 4).
 */
test('records spending and says what was saved', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterGroceries(page)

  const answer = await submit(page)

  expect(answer.status()).toBe(201)
  // ADR-0072, decision 9: one flow from the account to Corner Grocer.
  const body = answer.request().postDataJSON() as {
    date: string
    flows: { from: unknown; to: { counterparty?: string }; amount: unknown }[]
  }
  expect(body.date).toBe('2026-10-14')
  expect(body.flows).toHaveLength(1)
  expect(body.flows[0]).toMatchObject({
    from: { account: accountIds.joint },
    amount: { amount: '54.20', unit: 'EUR' },
  })
  expect(body.flows[0]!.to.counterparty).toEqual(expect.any(String))
  const transaction = (await answer.json()) as { flows: { amount: { amount: string } }[] }
  expect(transaction.flows.map((flow) => flow.amount.amount)).toEqual(['54.20'])
  await expect(announced(page)).toHaveText(groceriesStatus)
})

/** ADR-0060, decision 4: after a save of money out too, nothing is chosen. */
test('chooses nothing after recording spending', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterGroceries(page)

  await submit(page)

  await expect(announced(page)).toHaveText(groceriesStatus)
  await expect(moneyOut(page)).not.toBeChecked()
  await expect(moneyIn(page)).toBeFocused()
})

/**
 * S-006: "Given Alex's cash wallet with a derived position of EUR 20.00, when I record
 * spending of EUR 30.00 from it, then it is accepted" (ADR-0030).
 */
test('records spending of more than the account holds', async ({ page, request }) => {
  await create(request, `/api/accounts/${accountIds.wallet}/opening-balance`, {
    first_day: '2026-10-01',
    balance: { amount: '20.00', unit: 'EUR' },
  })
  await page.goto('/')
  await moneyOut(page).check()
  await choose(page, account(page), wallet)
  await choose(page, to(page), 'Corner Grocer')
  await dateField(page).fill('14.10.2026')
  await amount(page).fill('30.00')

  const answer = await submit(page)

  expect(answer.status()).toBe(201)
})

// --- S-006: periods ------------------------------------------------------------------

/** The button at the end of the date field, in the start step (ADR-0064, decision 3). */
function chooseDates(page: Page) {
  return form(page).getByRole('button', { name: 'Choose dates' })
}

/** The same button in the end step: a visible "End date". */
function chooseEndDate(page: Page) {
  return form(page).getByRole('button', { name: 'Choose the end date' })
}

/** The calendar: a dialog named by its title, such as "October 2026". */
function calendar(page: Page) {
  return page.getByRole('dialog', { name: /^(?:[A-Z][a-z]+ )?\d{4}(?: – \d{4})?$/ })
}

function day(page: Page, date: string) {
  return calendar(page).getByRole('gridcell', { name: dateLabel(date) })
}

const periodHint = 'A date, or a period like “oct”'

/**
 * S-006: "Given an account and aggregate party "Grocery merchants", when I record an
 * aggregate flow of EUR 640.00 for 2026-10-01 to 2026-10-31, then it is stored as one
 * transaction with that valid-time interval". ADR-0064, decision 1: the date field
 * takes a period; ADR-0065: it is sent as an interval.
 */
test('records spending over a period typed as a month', async ({ page, request }) => {
  await trackJoint(request)
  await create(request, '/api/counterparties', {
    name: 'Grocery merchants',
    party_kind: 'aggregate',
  })
  await page.goto('/')
  await moneyOut(page).check()
  await choose(page, account(page), joint)
  await choose(page, to(page), 'Grocery merchants')
  await dateField(page).fill('1.10.2026 to 31.10.2026')
  await amount(page).fill('640.00')

  const answer = await submit(page)

  expect(answer.status()).toBe(201)
  expect(answer.request().postDataJSON()).toMatchObject({
    interval: { first: '2026-10-01', last: '2026-10-31' },
    flows: [{ from: { account: accountIds.joint } }],
  })
  expect(answer.request().postDataJSON()).not.toHaveProperty('date')
  expect(((await answer.json()) as { valid_time: unknown }).valid_time).toEqual({
    first: '2026-10-01',
    last: '2026-10-31',
  })
  await expect(announced(page)).toHaveText(
    'Recorded EUR 640.00 to Grocery merchants from Joint current account, Thu 1 Oct – Sat 31 Oct 2026',
  )
})

/**
 * S-006: "an aggregate flow of money in of EUR 120.00 for 2026-10-01 to 2026-10-31":
 * money in takes a period too.
 */
test('records money in over a period', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterSalary(page)
  await dateField(page).fill('1.10.2026 to 31.10.2026')

  const answer = await submit(page)

  expect(answer.status()).toBe(201)
  expect(answer.request().postDataJSON()).toMatchObject({
    interval: { first: '2026-10-01', last: '2026-10-31' },
    flows: [{ to: { account: accountIds.joint } }],
  })
})

/** ADR-0064, decision 2: an interval field says that it takes a period. */
test('says that the date field takes a period', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await moneyIn(page).check()

  await expect(form(page).getByText(periodHint)).toBeVisible()
})

/**
 * S-006: "Given an interval whose end is before its start, when I record the flow, then
 * it is rejected." The field says so itself, and nothing is sent.
 */
test('refuses a period that ends before it starts at the date', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterGroceries(page)
  await dateField(page).fill('31.10.2026 to 1.10.2026')
  let sent = false
  page.on('request', (request) => {
    if (request.url().endsWith('/api/transactions')) sent = true
  })

  await recordButton(page).click()

  await expect(dateField(page)).toHaveAttribute('aria-invalid', 'true')
  await expect(form(page).getByText('It ends before it starts.')).toBeVisible()
  expect(sent).toBe(false)
})

/** S-005, ADR-0065: a period ending after today is refused, said of its end. */
test('refuses a period ending after today at the date', async ({ page, request }) => {
  await trackJoint(request)
  const now = await today(request)
  await page.goto('/')
  await enterGroceries(page)
  await dateField(page).fill(`${now} to ${addDays(now, 1)}`)

  await submit(page)

  await expect(form(page).getByText('End the period today or earlier.')).toBeVisible()
})

/**
 * ADR-0064, decisions 3 and 5, with a fine pointer: the calendar names the step, takes
 * the start, stays open for the end, and closes with the period in the field.
 */
test('picks a period in the calendar, start then end', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterGroceries(page)
  await dateField(page).fill('1.10.2026')

  await chooseDates(page).click()
  await expect(calendar(page).getByText('Choose the start date')).toBeVisible()
  await day(page, '2026-10-01').click()

  await expect(calendar(page)).toBeVisible()
  await expect(calendar(page).getByText('Choose the end date')).toBeVisible()
  await expect(dateField(page)).toHaveValue('Thu 1 Oct 2026 to ')
  await day(page, '2026-10-31').click()

  await expect(calendar(page)).toHaveCount(0)
  await expect(chooseDates(page)).toBeVisible()
  const answer = await submit(page)
  expect(answer.request().postDataJSON()).toMatchObject({
    interval: { first: '2026-10-01', last: '2026-10-31' },
  })
})

/**
 * ADR-0066, decision 2: closed after the start, the field is in the end step: the
 * button changes its icon and name only, keeps its size, and the line under the field
 * reads the start alone.
 */
test('shows the end step when the calendar closes after the start', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterGroceries(page)
  await dateField(page).fill('1.10.2026')
  const before = (await chooseDates(page).boundingBox())!
  await chooseDates(page).click()
  await day(page, '2026-10-01').click()

  await page.keyboard.press('Escape')

  await expect(calendar(page)).toHaveCount(0)
  await expect(chooseEndDate(page)).toBeVisible()
  await expect(chooseEndDate(page)).toHaveText('')
  const after = (await chooseEndDate(page).boundingBox())!
  expect(after.width).toBeCloseTo(before.width, 1)
  expect(after.x).toBeCloseTo(before.x, 1)
  await expect(form(page).getByText('Thu 1 Oct 2026', { exact: true })).toBeVisible()
})

/**
 * ADR-0068, decision 2: in the end step the step name says how to keep one day, and
 * choosing the start again closes the calendar with that one day.
 */
test('keeps the start alone when it is chosen again', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterGroceries(page)
  await dateField(page).fill('1.10.2026')
  await chooseDates(page).click()
  await day(page, '2026-10-01').click()
  await expect(
    calendar(page).getByText('Choose the end date, or 1 Oct again for one day'),
  ).toBeVisible()
  await expect(calendar(page).getByRole('button', { name: /^Only / })).toHaveCount(0)

  await day(page, '2026-10-01').click()

  await expect(calendar(page)).toHaveCount(0)
  await expect(dateField(page)).toHaveValue('Thu 1 Oct 2026')
  const answer = await submit(page)
  expect(answer.request().postDataJSON()).toMatchObject({ date: '2026-10-01' })
})

/** ADR-0068, decision 1: the step name and Today share one row, and nothing moves between steps. */
test('keeps the calendar still between the steps', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterGroceries(page)
  await dateField(page).fill('1.10.2026')
  await chooseDates(page).click()
  const todayLink = calendar(page).getByRole('button', { name: 'Today' })
  const start = calendar(page).getByText('Choose the start date')
  expect((await start.boundingBox())!.y).toBeCloseTo((await todayLink.boundingBox())!.y, -1)
  const before = (await day(page, '2026-10-15').boundingBox())!

  await day(page, '2026-10-01').click()

  const after = (await day(page, '2026-10-15').boundingBox())!
  expect(after.y).toBeCloseTo(before.y, 1)
  const end = calendar(page).getByText('Choose the end date, or 1 Oct again for one day')
  const top = (await end.boundingBox())!
  expect(top.y + top.height).toBeLessThanOrEqual((await day(page, '2026-10-01').boundingBox())!.y)
})

/**
 * ADR-0066, decision 4: the calendar opens on the month of the period's first day, with
 * the period marked.
 */
test('opens the calendar on the period in the field', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterGroceries(page)
  await dateField(page).fill('5.9.2026 to 20.9.2026')
  await dateField(page).press('Tab')

  await chooseDates(page).click()

  await expect(calendar(page)).toHaveAccessibleName('September 2026')
  await expect(day(page, '2026-09-05')).toHaveAttribute('aria-selected', 'true')
  await expect(day(page, '2026-09-20')).toHaveAttribute('aria-selected', 'true')
  await expect(day(page, '2026-09-12')).toHaveClass(/in-range/)
  await expect(day(page, '2026-09-21')).not.toHaveClass(/in-range/)
})

/** ADR-0064, decision 4: leaving the end out records the start as one day. */
test('records the start alone when the end is left out', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterGroceries(page)
  await dateField(page).fill('Thu 1 Oct 2026 to ')

  const answer = await submit(page)

  expect(answer.request().postDataJSON()).toMatchObject({ date: '2026-10-01' })
  expect(answer.request().postDataJSON()).not.toHaveProperty('interval')
})

/** ADR-0064, decision 3: the field decides the step, typed or picked. */
test('follows what the field holds: typing a start puts it in the end step', async ({
  page,
  request,
}) => {
  await trackJoint(request)
  await page.goto('/')
  await enterGroceries(page)

  await dateField(page).fill('1.10.2026 to ')
  await expect(chooseEndDate(page)).toBeVisible()

  await dateField(page).fill('')
  await expect(chooseDates(page)).toBeVisible()
})

test.describe('periods with a coarse pointer', () => {
  test.use({ hasTouch: true })

  /**
   * ADR-0066, decision 1: on touch the same calendar picks a period, start then end,
   * staying open for the end.
   */
  test('picks a period in the calendar, start then end', async ({ page, request }) => {
    await trackJoint(request)
    await page.goto('/')
    await enterGroceries(page)
    await dateField(page).fill('1.10.2026')

    await chooseDates(page).click()
    await day(page, '2026-10-01').click()
    await expect(calendar(page).getByText('Choose the end date')).toBeVisible()
    await day(page, '2026-10-31').click()

    await expect(calendar(page)).toHaveCount(0)
    const answer = await submit(page)
    expect(answer.request().postDataJSON()).toMatchObject({
      interval: { first: '2026-10-01', last: '2026-10-31' },
    })
  })
})

// --- S-007: money out to an account, and fees ------------------------------------------

function fee(page: Page) {
  return form(page).getByRole('textbox', { name: 'Fee' })
}

function chargedBy(page: Page) {
  return form(page).getByRole('combobox', { name: 'Charged by' })
}

/** A group of options in the open list, by its heading (components.md, Combobox). */
function group(page: Page, name: string) {
  return page.getByRole('listbox').getByRole('group', { name })
}

/** Alex's cash wallet, tracked from 2026-10-01, starting at EUR 20.00. */
async function trackWallet(request: APIRequestContext) {
  await create(request, `/api/accounts/${accountIds.wallet}/opening-balance`, {
    first_day: '2026-10-01',
    balance: { amount: '20.00', unit: 'EUR' },
  })
}

/**
 * S-007's cash withdrawal as entered: money out of EUR 200.00 from the joint account to
 * Alex's cash wallet at 10 Oct, with a fee of EUR 2.00 (ADR-0072, decision 9).
 */
async function enterWithdrawal(page: Page) {
  await moneyOut(page).check()
  await choose(page, account(page), joint)
  await choose(page, to(page), wallet)
  await dateField(page).fill('10.10.2026')
  await amount(page).fill('200.00')
  await fee(page).fill('2.00')
}

const withdrawalStatus =
  "Recorded EUR 200.00 from Joint current account to Alex's cash wallet, fee EUR 2.00 to Example Bank, Sat 10 Oct 2026"

/** The request's flows, as the form sent them. */
type SentFlow = {
  from: { account?: string; counterparty?: string }
  to: { account?: string; counterparty?: string }
  amount: { amount: string; unit: string }
}

/**
 * ADR-0072, decision 9: money out's To offers the counterparties, then the tracked
 * accounts, in two groups; Fee is asked, and Charged by appears once a fee is entered.
 * Money in asks for no fee.
 */
test('offers counterparties and accounts as To, and asks money out for a fee', async ({
  page,
  request,
}) => {
  await trackJoint(request)
  await trackWallet(request)
  await page.goto('/')

  await moneyIn(page).check()
  await expect(fee(page)).toHaveCount(0)

  await moneyOut(page).check()
  await expect(fee(page)).toBeVisible()
  await expect(fee(page)).toHaveValue('')
  await expect(chargedBy(page)).toHaveCount(0)
  await to(page).click()
  // "New counterparty…" ends the group of what it creates, before the accounts.
  await expect(group(page, 'Counterparties').getByRole('option')).toHaveText([
    'ACME GmbH',
    'Example Bank',
    'Corner Grocer',
    'New counterparty…',
  ])
  await expect(group(page, 'Your accounts').getByRole('option')).toHaveText([joint, wallet])
  await expect(options(page)).toHaveText([
    'ACME GmbH',
    'Example Bank',
    'Corner Grocer',
    'New counterparty…',
    joint,
    wallet,
  ])
  await page.keyboard.press('Escape')

  await fee(page).fill('2.00')
  await expect(chargedBy(page)).toBeVisible()
})

/**
 * components.md, Combobox: the arrow keys follow the order shown, so "New
 * counterparty…" comes after the last counterparty. With no counterparty matching what
 * was typed, the group keeps only the option that creates one, named with it.
 */
test('keeps creating a counterparty in its group, by keyboard and when nothing matches', async ({
  page,
  request,
}) => {
  await trackJoint(request)
  await trackWallet(request)
  await page.goto('/')
  await moneyOut(page).check()

  await to(page).click()
  for (let i = 0; i < 4; i++) await page.keyboard.press('ArrowDown')
  await expect(page.getByRole('option', { name: 'New counterparty…' })).toHaveAttribute(
    'aria-selected',
    'true',
  )
  await page.keyboard.press('Escape')

  await to(page).fill('Tax office')
  await expect(group(page, 'Counterparties').getByRole('option')).toHaveText(['New counterparty…'])
  await expect(group(page, 'Your accounts')).toHaveCount(0)
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await expect(
    page.getByRole('dialog', { name: 'New counterparty' }).getByRole('textbox', { name: 'Name' }),
  ).toHaveValue('Tax office')
})

/**
 * S-007: "Given the same withdrawal with a EUR 2.00 fee, when I record it, then it is
 * one transaction with two flows: EUR 200.00 from the current account to the wallet and
 * EUR 2.00 from the current account to Example Bank." Charged by is prefilled with the
 * account's institution (ADR-0072, decisions 9 and 10).
 */
test('records a withdrawal with a fee charged by the bank', async ({ page, request }) => {
  await trackJoint(request)
  await trackWallet(request)
  await page.goto('/')

  await enterWithdrawal(page)
  await expect(chargedBy(page)).toHaveValue('Example Bank')
  const answer = await submit(page)

  expect(answer.status()).toBe(201)
  const body = answer.request().postDataJSON() as { date: string; flows: SentFlow[] }
  expect(body.date).toBe('2026-10-10')
  expect(body.flows).toHaveLength(2)
  expect(body.flows[0]).toEqual({
    from: { account: accountIds.joint },
    to: { account: accountIds.wallet },
    amount: { amount: '200.00', unit: 'EUR' },
  })
  expect(body.flows[1]).toMatchObject({
    from: { account: accountIds.joint },
    amount: { amount: '2.00', unit: 'EUR' },
  })
  const transaction = (await answer.json()) as {
    flows: { to: unknown; amount: { amount: string } }[]
  }
  expect(transaction.flows.map((flow) => flow.amount.amount)).toEqual(['200.00', '2.00'])
  expect(transaction.flows[1]!.to).toMatchObject({
    kind: 'implicit',
    party: { name: 'Example Bank' },
  })
  await expect(announced(page)).toHaveText(withdrawalStatus)
  // ADR-0074, decision 2: the fee goes in the row's second line. A move between the
  // household's accounts is a transfer, its amount without a sign (ADR-0012).
  const row = rows(page).first()
  await expect(row).toContainText("Joint current account → Alex's cash wallet")
  await expect(row).toContainText('Sat 10 Oct 2026 · Transfer · fee 2.00 to Example Bank')
  await expect(row.getByText('200.00', { exact: true })).toBeVisible()
  await expect(row.getByRole('img', { name: 'Transfer' })).toBeVisible()
})

/** S-007: a withdrawal without a fee is one flow, and Charged by is not asked. */
test('records a withdrawal without a fee', async ({ page, request }) => {
  await trackJoint(request)
  await trackWallet(request)
  await page.goto('/')

  await enterWithdrawal(page)
  await fee(page).fill('')
  await expect(chargedBy(page)).toHaveCount(0)
  const answer = await submit(page)

  expect(answer.status()).toBe(201)
  const body = answer.request().postDataJSON() as { flows: SentFlow[] }
  expect(body.flows).toHaveLength(1)
  await expect(announced(page)).toHaveText(
    "Recorded EUR 200.00 from Joint current account to Alex's cash wallet, Sat 10 Oct 2026",
  )
})

/** ADR-0072: a fee on money out to a counterparty, such as a payment abroad. */
test('records a fee on money out to a counterparty', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

  await enterGroceries(page)
  await fee(page).fill('1.00')
  await submit(page)

  await expect(announced(page)).toHaveText(
    'Recorded EUR 54.20 to Corner Grocer from Joint current account, fee EUR 1.00 to Example Bank, Wed 14 Oct 2026',
  )
})

/**
 * ADR-0072, decision 9: the account's institution is the prefill; an account at none,
 * such as a cash wallet, prefills nobody, and who charged the fee is asked.
 */
test('prefills nobody for a fee on an account at no institution', async ({ page, request }) => {
  await trackJoint(request)
  await trackWallet(request)
  await page.goto('/')

  await moneyOut(page).check()
  await choose(page, account(page), wallet)
  await choose(page, to(page), joint)
  await dateField(page).fill('10.10.2026')
  await amount(page).fill('50.00')
  await fee(page).fill('1.00')

  await expect(chargedBy(page)).toHaveValue('')
  // Said at the field, without a request.
  await recordButton(page).click()
  await expect(form(page).getByText('Choose who charged the fee.')).toBeVisible()
})

/**
 * ADR-0072, decisions 9 and 10: Charged by offers institutions only, and creates an
 * institution.
 */
test('offers only institutions as Charged by', async ({ page, request }) => {
  await trackJoint(request)
  await trackWallet(request)
  await page.goto('/')

  await enterWithdrawal(page)
  await chargedBy(page).fill('')
  await chargedBy(page).click()

  await expect(options(page)).toHaveText(['Example Bank', 'New institution…'])
})

/**
 * S-007: "Given Alex's current account, when I record a transfer from it to itself,
 * then it is rejected with a typed error (ADR-0072)." Said at To.
 */
test('refuses money out to the account it leaves at To', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

  await moneyOut(page).check()
  await choose(page, account(page), joint)
  await choose(page, to(page), joint)
  await dateField(page).fill('10.10.2026')
  await amount(page).fill('200.00')
  await submit(page)

  await expect(to(page)).toHaveAttribute('aria-invalid', 'true')
  await expect(
    form(page).getByText('Choose an account other than the one it leaves.'),
  ).toBeVisible()
})

/**
 * S-007: "Given a transfer into a household account without an opening balance, when I
 * record it, then it is rejected with a typed error (ADR-0015)." To lists only tracked
 * accounts, as the account field does; the API still refuses one that is not.
 */
test('offers only tracked accounts as To', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

  await moneyOut(page).check()
  await to(page).click()

  await expect(group(page, 'Your accounts').getByRole('option')).toHaveText([joint])
})

/**
 * S-007: "when I record them as one aggregate transfer of EUR 400.00 … for 2026-10-01 to
 * 2026-10-31, then it is accepted", here with the fees of the month
 * (ADR-0013, decision 2).
 */
test('records an aggregate withdrawal with a fee', async ({ page, request }) => {
  await trackJoint(request)
  await trackWallet(request)
  await page.goto('/')

  await enterWithdrawal(page)
  await dateField(page).fill('1.10.2026 to 31.10.2026')
  await amount(page).fill('400.00')
  await fee(page).fill('6.00')
  const answer = await submit(page)

  expect(answer.status()).toBe(201)
  const body = answer.request().postDataJSON() as {
    interval: unknown
    flows: SentFlow[]
  }
  expect(body.interval).toEqual({ first: '2026-10-01', last: '2026-10-31' })
  expect(body.flows.map(({ amount }) => amount.amount)).toEqual(['400.00', '6.00'])
})

/**
 * ADR-0060, decision 2; ADR-0072, decision 9: an account in To cannot be money in's
 * From, so switching to money in clears it; the rest is kept.
 */
test('clears an account in To when switching to money in', async ({ page, request }) => {
  await trackJoint(request)
  await trackWallet(request)
  await page.goto('/')

  await enterWithdrawal(page)
  await moneyIn(page).check()

  await expect(from(page)).toHaveValue('')
  await expect(account(page)).toHaveValue(joint)
  await expect(dateField(page)).toHaveValue('Sat 10 Oct 2026')
  await expect(amount(page)).toHaveValue('200.00')
})

/**
 * ADR-0059, ADR-0060, decision 4: after money out is saved, nothing is chosen, and To,
 * the fee and who charged it are empty again.
 */
test('resets To and the fee after a save', async ({ page, request }) => {
  await trackJoint(request)
  await trackWallet(request)
  await page.goto('/')

  await enterWithdrawal(page)
  await submit(page)
  await expect(announced(page)).toHaveText(withdrawalStatus)

  await expect(moneyOut(page)).not.toBeChecked()
  await moneyOut(page).check()
  await expect(to(page)).toHaveValue('')
  await expect(fee(page)).toHaveValue('')
  await expect(chargedBy(page)).toHaveCount(0)
})
