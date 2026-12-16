// S-005: recording money in (ADR-0059, ADR-0060, ADR-0061). One form, "Record a flow",
// in a section of its own on the page until the app shell exists (OQ-049); S-005
// builds it with money in only, without the toggle S-006 adds. It offers the accounts
// with a starting point and every counterparty, with a way to register a new one.
// After a save the form stays: every field goes back to its default (today, the
// account used last, the rest empty), focus goes to the first field, and a status line
// in room reserved for it says what was saved until the next save. A failed save
// clears nothing. The account used last is remembered in the browser. The instance
// runs on the real clock, so the tests take today from the session. Each test sets up
// its own household (ADR-0047): Alex and Sam, ACME GmbH, Example Bank, the joint
// current account and Alex's cash wallet, registered through the API.
import type { APIRequestContext, Page } from '@playwright/test'
import { addDays, dateLabel } from './dates.ts'
import { create, expect, setUpHousehold, test } from './instance.ts'

const joint = 'Joint current account'
const wallet = "Alex's cash wallet"

/** The IDs the API gave the accounts, for recording starting points through it. */
let accountIds: { joint: string; wallet: string }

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
    starting_point: 'existing_account',
    date: '2026-09-30',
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

function from(page: Page) {
  return form(page).getByRole('combobox', { name: 'From' })
}

function dateField(page: Page) {
  return form(page).getByRole('textbox', { name: 'Date' })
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

/** The status line: always there, empty until something is saved (ADR-0059). */
function statusLine(page: Page) {
  return section(page).getByRole('status')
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
 * 2026-10-28, then one transaction is stored with two flows …". The status line names
 * what was saved (ADR-0059, decision 3).
 */
test('records income and says what was saved', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

  await enterSalary(page)
  const answer = await submit(page)

  expect(answer.status()).toBe(201)
  const transaction = (await answer.json()) as {
    flows: { account: { kind: string; name?: string }; amount: { amount: string } }[]
    note: string | null
  }
  expect(transaction.flows.map((flow) => flow.amount.amount)).toEqual(['3800.00', '-3800.00'])
  expect(transaction.flows[0]!.account).toMatchObject({ kind: 'registered', name: joint })
  expect(transaction.flows[1]!.account).toMatchObject({ kind: 'implicit' })
  expect(transaction.note).toBe('October salary, includes bonus')
  await expect(statusLine(page)).toHaveText(salaryStatus)
})

/** ADR-0061: money in, the amount without a sign or separators, the date read. */
test('sends money in as the API takes it', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

  await enterSalary(page)
  const answer = await submit(page)

  expect(answer.request().postDataJSON()).toMatchObject({
    recording: 'money_in',
    account: accountIds.joint,
    date: '2026-10-28',
    amount: { amount: '3800.00', unit: 'EUR' },
    note: 'October salary, includes bonus',
  })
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
  await expect(statusLine(page)).toHaveText(salaryStatus)
})

/** S-005 criterion 1 entered by keyboard alone: Enter saves (patterns.md, Entering data). */
test('records with Enter', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

  await enterSalary(page)
  await amount(page).press('Enter')

  await expect(statusLine(page)).toHaveText(salaryStatus)
})

// --- After a save (ADR-0059) --------------------------------------------------------

/**
 * ADR-0059, decisions 1, 2 and 4: the form stays, every field goes back to its
 * default (today, the account used last, the rest empty), and focus goes to the first
 * field.
 */
test('resets to its defaults after a save, ready for the next entry', async ({ page, request }) => {
  await trackJoint(request)
  const now = await today(request)
  await page.goto('/')

  await enterSalary(page)
  await submit(page)

  await expect(statusLine(page)).toHaveText(salaryStatus)
  await expect(form(page)).toBeVisible()
  await expect(account(page)).toHaveValue(joint)
  await expect(from(page)).toHaveValue('')
  await expect(dateField(page)).toHaveValue(dateLabel(now))
  await expect(amount(page)).toHaveValue('')
  await expect(note(page)).toHaveValue('')
  await expect(account(page)).toBeFocused()
})

/** ADR-0059, decision 3: the status line stays until the next save replaces it. */
test('keeps the status line until the next save replaces it', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterSalary(page)
  await submit(page)

  await choose(page, from(page), 'Example Bank')
  await amount(page).fill('1.20')
  await expect(statusLine(page)).toHaveText(salaryStatus)
  await dateField(page).fill('31.10.2026')
  await submit(page)

  await expect(statusLine(page)).toHaveText(
    'Recorded EUR 1.20 from Example Bank into Joint current account, Sat 31 Oct 2026',
  )
})

/** Where `button` sits in the page, not the window: clicking it may scroll the page. */
async function placeInPage(button: ReturnType<typeof recordButton>) {
  return button.evaluate((element) => {
    const box = element.getBoundingClientRect()
    return { x: box.left + window.scrollX, y: box.top + window.scrollY }
  })
}

/**
 * docs/design/patterns.md, Entering data: nothing moves while entering. The status
 * line's room is reserved, so the save button stays where it was when it appears.
 */
test('keeps the save button still as the status line appears', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')
  await enterSalary(page)
  const before = await placeInPage(recordButton(page))

  await submit(page)
  await expect(statusLine(page)).toHaveText(salaryStatus)

  // Within a tenth of a pixel: Firefox places fractional positions with float noise.
  const after = await placeInPage(recordButton(page))
  expect(after.x).toBeCloseTo(before.x, 1)
  expect(after.y).toBeCloseTo(before.y, 1)
})

/** Before any save, the status line is there and says nothing. */
test('says nothing in the status line before the first save', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

  await expect(statusLine(page)).toHaveCount(1)
  await expect(statusLine(page)).toHaveText('')
})

/** ADR-0059, decision 5: a failed save clears nothing and shows no status line. */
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
  await expect(statusLine(page)).toHaveText('')
})

// --- The account used last ----------------------------------------------------------

/** ADR-0059, decision 2: before any flow is recorded, no account is chosen. */
test('chooses no account before any flow is recorded', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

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

  await expect(account(page)).toHaveValue(joint)
  await expect(statusLine(page)).toHaveText('')
})

// --- What it offers -----------------------------------------------------------------

/**
 * S-005: "Given an account without an opening balance, when I record a flow on it, then
 * it is rejected (ADR-0015)." The form offers only accounts with a starting point.
 */
test('offers only the accounts with a starting point', async ({ page, request }) => {
  await trackJoint(request)
  await page.goto('/')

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

  await from(page).click()
  await expect(options(page)).toHaveText(['ACME GmbH', 'Example Bank', 'New counterparty…'])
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
    form(page).getByText('Choose a date after 30 Sep 2026, the account’s opening balance.'),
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
test('fits the form and its status line in the window at phone width', async ({
  page,
  request,
}) => {
  await trackJoint(request)
  await page.setViewportSize({ width: 360, height: 740 })
  await page.goto('/')
  await enterSalary(page)
  await submit(page)
  await expect(statusLine(page)).toHaveText(salaryStatus)

  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  )
  expect(overflow).toBe(0)
})
