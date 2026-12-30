// S-017: the household's currency on the page. Every amount shown or entered says it, with
// the decimals ISO 4217 gives it: two for the US dollar, none for the yen, three for the
// Kuwaiti dinar. A pencil beside it changes it while no amount counts. Choosing it at first
// setup is in setup.spec.ts. The rules are the backend's (crates/household/SPEC.md); these
// tests drive the page against it. Each test sets up its own household (ADR-0047): Alex,
// Example Bank, Corner Grocer and the joint current account, not tracked yet.
import type { APIRequestContext, Locator, Page } from '@playwright/test'
import { command, create, expect, setUpHousehold, test } from './instance.ts'

const joint = 'Joint current account'

let ids: { alex: string; joint: string; grocer: string }

async function household(request: APIRequestContext, currency: string) {
  await setUpHousehold(request, { memberName: 'Alex', timeZone: 'Asia/Tokyo', currency })
  const session = (await (await request.get('/api/session')).json()) as { member: { id: string } }
  const alex = session.member.id
  const bank = await create(request, '/api/counterparties', {
    name: 'Example Bank',
    party_kind: 'institution',
  })
  const grocer = await create(request, '/api/counterparties', {
    name: 'Corner Grocer',
    party_kind: 'legal_entity',
  })
  const account = await create(request, '/api/accounts', {
    name: joint,
    owners: [{ party: alex, share: { numerator: 1, denominator: 1 } }],
    institution: bank.id,
  })
  ids = { alex, joint: account.id, grocer: grocer.id }
}

// --- Through the API ------------------------------------------------------------------

/** Tracks the joint account from 1 Oct 2026, starting at `amount`. */
async function track(request: APIRequestContext, unit: string, amount: string) {
  await create(request, `/api/accounts/${ids.joint}/opening-balance`, {
    first_day: '2026-10-01',
    balance: { amount, unit },
  })
}

/** Another tab's change of the currency. */
async function changeElsewhere(request: APIRequestContext, currency: string) {
  const response = await command(request, '/api/household/currency', { currency, version: 1 })
  expect(response.status(), await response.text()).toBe(200)
}

async function recorded(request: APIRequestContext) {
  const response = await request.get(`/api/transactions?recorded_by=${ids.alex}&limit=50`)
  return (
    (await response.json()) as {
      transactions: { flows: { amount: { amount: string; unit: string } }[] }[]
    }
  ).transactions
}

// --- On the page ------------------------------------------------------------------------

function account(page: Page) {
  return page
    .getByRole('list', { name: 'Accounts' })
    .getByRole('listitem')
    .filter({ hasText: joint })
}

function pencil(page: Page, from: string) {
  return page.getByRole('button', { name: `Change currency from ${from}`, exact: true })
}

function change(page: Page) {
  return page.getByRole('dialog', { name: 'Change currency' })
}

function save(page: Page) {
  return change(page).getByRole('button', { name: 'Change currency', exact: true })
}

function currency(within: Locator) {
  return within.getByRole('combobox', { name: 'Currency' })
}

async function choose(page: Page, combobox: Locator, name: string) {
  await combobox.fill(name)
  await page.getByRole('listbox').getByRole('option', { name, exact: true }).click()
}

function flowForm(page: Page) {
  return page.getByRole('form', { name: 'Record a flow' })
}

function rows(page: Page) {
  return page.getByRole('list', { name: 'Last recorded' }).getByRole('listitem')
}

function announced(page: Page) {
  return page.getByRole('region', { name: 'Record a flow' }).getByRole('status')
}

/** Records groceries of `amount` on the page, from the joint account at 14 Oct. */
async function recordGroceries(page: Page, amount: string) {
  const form = flowForm(page)
  await form.getByRole('radio', { name: 'Money out' }).check()
  await choose(page, form.getByRole('combobox', { name: 'Account' }), joint)
  await choose(page, form.getByRole('combobox', { name: 'To' }), 'Corner Grocer')
  await form.getByRole('textbox', { name: 'When' }).fill('14.10.2026')
  await form.getByRole('textbox', { name: 'Amount' }).fill(amount)
  await form.getByRole('button', { name: 'Record', exact: true }).click()
}

// --- Using it ---------------------------------------------------------------------------

/**
 * S-017: "Given a household in USD, when I record an opening balance or a flow, then it is
 * stored in USD, and every amount I see or enter says USD."
 */
test('says USD wherever a household in USD sees or enters an amount', async ({ page, request }) => {
  await household(request, 'USD')
  await page.goto('/')
  await expect(page.getByText('Currency: US dollar (USD)')).toBeVisible()

  await page.getByRole('button', { name: `Record starting point for ${joint}` }).click()
  const dialog = page.getByRole('dialog', { name: 'Starting point' })
  await expect(dialog.getByText('USD', { exact: true })).toBeVisible()
  await dialog.getByRole('textbox', { name: 'First day' }).fill('2026-10-01')
  await dialog.getByRole('textbox', { name: 'Balance at its start' }).fill('2,450.00')
  await dialog.getByRole('button', { name: 'Record', exact: true }).click()
  await expect(
    account(page).getByText('Tracked from Thu 1 Oct 2026, starting at USD 2,450.00'),
  ).toBeVisible()

  await recordGroceries(page, '54.20')
  // The amount and the fee.
  await expect(flowForm(page).getByText('USD', { exact: true })).toHaveCount(2)
  await expect(rows(page).first()).toContainText('−54.20 USD')
  await expect(announced(page)).toHaveText(
    'Recorded USD 54.20 to Corner Grocer from Joint current account, Wed 14 Oct 2026',
  )
  await expect(page.locator('main')).not.toContainText('EUR')
  expect((await recorded(request))[0]!.flows[0]!.amount).toEqual({ amount: '54.20', unit: 'USD' })
})

/**
 * S-017: "Given a household in JPY, when I record a flow of JPY 1,200, then it is stored and
 * shown without decimals, and JPY 1,200.50 is rejected".
 */
test('records and shows yen without decimals', async ({ page, request }) => {
  await household(request, 'JPY')
  await track(request, 'JPY', '245000')
  await page.goto('/')
  await expect(
    account(page).getByText('Tracked from Thu 1 Oct 2026, starting at JPY 245,000'),
  ).toBeVisible()

  await recordGroceries(page, '1,200.50')
  await expect(
    flowForm(page).getByText('Enter the amount without decimals, like 3800.'),
  ).toBeVisible()
  expect(await recorded(request)).toEqual([])

  await flowForm(page).getByRole('textbox', { name: 'Amount' }).fill('1,200')
  await flowForm(page).getByRole('button', { name: 'Record', exact: true }).click()
  await expect(rows(page).first()).toContainText('−1,200 JPY')
  expect((await recorded(request))[0]!.flows[0]!.amount).toEqual({ amount: '1200', unit: 'JPY' })

  await rows(page)
    .getByRole('button', { name: 'Correct JPY 1,200 to Corner Grocer, Wed 14 Oct 2026' })
    .click()
  await expect(
    page
      .getByRole('dialog', { name: 'Correct transaction' })
      .getByRole('textbox', { name: 'Amount' }),
  ).toHaveValue('1,200')
})

/**
 * S-017: "Given a household in KWD, when I record a flow of KWD 1.250, then it is stored and
 * shown with three decimals, and KWD 1.2505 is rejected."
 */
test('records and shows dinar with three decimals', async ({ page, request }) => {
  await household(request, 'KWD')
  await track(request, 'KWD', '2450.500')
  await page.goto('/')
  await expect(account(page).getByText(/starting at KWD 2,450\.500$/)).toBeVisible()

  await recordGroceries(page, '1.2505')
  await expect(
    flowForm(page).getByText('Enter the amount with three decimals at most, like 3800.000.'),
  ).toBeVisible()

  await flowForm(page).getByRole('textbox', { name: 'Amount' }).fill('1.25')
  await flowForm(page).getByRole('button', { name: 'Record', exact: true }).click()
  await expect(rows(page).first()).toContainText('−1.250 KWD')
})

// --- Reading what is typed --------------------------------------------------------------

/**
 * S-017: "when I type an amount as "1.200" …, then it is EUR 1,200.00", and "when I leave its
 * field, then the field shows how it was read". What is recorded is what the field showed.
 */
test('shows how an amount was read once its field is left', async ({ page, request }) => {
  await household(request, 'EUR')
  await track(request, 'EUR', '2450.00')
  await page.goto('/')
  await flowForm(page).getByRole('radio', { name: 'Money out' }).check()
  const amount = flowForm(page).getByRole('textbox', { name: 'Amount' })
  const fee = flowForm(page).getByRole('textbox', { name: 'Fee' })

  for (const [typed, shown] of [
    ['12,50', '12.50'],
    ['1.200,50', '1,200.50'],
    ['0', '0.00'],
    // Cannot be read, or has too many decimals: as typed.
    ['1,2345.00', '1,2345.00'],
    ['0.500', '0.500'],
    ['', ''],
    ['1.200', '1,200.00'],
  ] as const) {
    await amount.fill(typed)
    await expect(amount).toHaveValue(typed)
    await amount.press('Tab')
    await expect(amount).toHaveValue(shown)
  }
  await fee.fill('2,5')
  await fee.press('Tab')
  await expect(fee).toHaveValue('2.50')
  await fee.fill('')

  await recordGroceries(page, '1.200')
  await expect(rows(page).first()).toContainText('−1,200.00 EUR')
  expect((await recorded(request))[0]!.flows[0]!.amount).toEqual({
    amount: '1200.00',
    unit: 'EUR',
  })
})

/** The same for a starting point, here overdrawn. */
test('shows how a starting balance was read once its field is left', async ({ page, request }) => {
  await household(request, 'EUR')
  await page.goto('/')
  await page.getByRole('button', { name: `Record starting point for ${joint}` }).click()
  const dialog = page.getByRole('dialog', { name: 'Starting point' })
  const balance = dialog.getByRole('textbox', { name: 'Balance at its start' })

  await balance.fill('-1.200')
  await balance.press('Tab')

  await expect(balance).toHaveValue('-1,200.00')
  await dialog.getByRole('button', { name: 'Record', exact: true }).click()
  await expect(account(page)).toContainText('starting at EUR -1,200.00')
})

/** With three decimals, "1.200" stays what it is, and "1,200" is thousands. */
test('reads dinar as amounts are shown', async ({ page, request }) => {
  await household(request, 'KWD')
  await track(request, 'KWD', '2450.500')
  await page.goto('/')
  await flowForm(page).getByRole('radio', { name: 'Money out' }).check()
  const amount = flowForm(page).getByRole('textbox', { name: 'Amount' })

  for (const [typed, shown] of [
    ['1.200', '1.200'],
    ['1,200', '1,200.000'],
    ['1,25', '1.250'],
  ] as const) {
    await amount.fill(typed)
    await amount.press('Tab')
    await expect(amount).toHaveValue(shown)
  }
})

/** Rewriting an amount is no change by the member: what was said about it stays. */
test('keeps a refusal when the refused amount is left', async ({ page, request }) => {
  await household(request, 'EUR')
  await track(request, 'EUR', '2450.00')
  await page.goto('/')
  await recordGroceries(page, '54.20')
  await expect(rows(page)).toHaveCount(1)

  const amount = flowForm(page).getByRole('textbox', { name: 'Amount' })
  await flowForm(page).getByRole('radio', { name: 'Money out' }).check()
  await choose(page, flowForm(page).getByRole('combobox', { name: 'Account' }), joint)
  await choose(page, flowForm(page).getByRole('combobox', { name: 'To' }), 'Corner Grocer')
  await amount.fill('0')
  await amount.press('Enter')
  const refusal = flowForm(page).getByText('Enter an amount more than zero.')
  await expect(refusal).toBeVisible()

  await amount.press('Tab')

  await expect(amount).toHaveValue('0.00')
  await expect(refusal).toBeVisible()
})

// --- Changing it ------------------------------------------------------------------------

/**
 * S-017: "Given a household in EUR with no recorded amount, when I change its currency to
 * JPY, then amounts are recorded in JPY from then on". The page follows without a reload,
 * the starting balance of 0 included, and focus goes back to the pencil, which now names
 * the yen.
 */
test('changes the currency while no amount is recorded', async ({ page, request }) => {
  await household(request, 'EUR')
  await page.goto('/')

  await pencil(page, 'Euro (EUR)').click()
  await expect(currency(change(page))).toHaveValue('Euro (EUR)')
  await expect(save(page)).toBeDisabled()
  await choose(page, currency(change(page)), 'Japanese yen (JPY)')
  await save(page).click()

  await expect(change(page)).toBeHidden()
  await expect(page.getByText('Currency: Japanese yen (JPY)')).toBeVisible()
  await expect(pencil(page, 'Japanese yen (JPY)')).toBeFocused()

  await page.getByRole('button', { name: `Record starting point for ${joint}` }).click()
  const dialog = page.getByRole('dialog', { name: 'Starting point' })
  await expect(dialog.getByRole('textbox', { name: 'Balance at its start' })).toHaveValue('0')
  await expect(dialog.getByText('0 for a new account')).toBeVisible()
  await expect(dialog.getByText('JPY', { exact: true })).toBeVisible()
  await page.keyboard.press('Escape')

  await page.reload()
  await expect(page.getByText('Currency: Japanese yen (JPY)')).toBeVisible()
})

/** The list is taller than the dialog: it reaches past the dialog's edge, not cut off. */
test('shows the whole list of currencies over the dialog', async ({ page, request }) => {
  await household(request, 'EUR')
  await page.goto('/')
  await pencil(page, 'Euro (EUR)').click()
  await currency(change(page)).fill('dollar')

  const list = page.getByRole('listbox')
  const bottomShown = await list.evaluate((element) => {
    const { left, bottom, width } = element.getBoundingClientRect()
    return element.contains(document.elementFromPoint(left + width / 2, bottom - 4))
  })
  expect(bottomShown).toBe(true)
})

/** Nothing to save: the currency it has, or none. */
test('changes nothing until another currency is chosen', async ({ page, request }) => {
  await household(request, 'EUR')
  await page.goto('/')

  await pencil(page, 'Euro (EUR)').click()
  await choose(page, currency(change(page)), 'US dollar (USD)')
  await expect(save(page)).toBeEnabled()
  await choose(page, currency(change(page)), 'Euro (EUR)')
  await expect(save(page)).toBeDisabled()
  await currency(change(page)).fill('')
  await expect(save(page)).toBeDisabled()
  // The first Escape closes the list, which covers the buttons.
  await page.keyboard.press('Escape')
  await expect(page.getByRole('listbox')).toHaveCount(0)
  await change(page).getByRole('button', { name: 'Cancel', exact: true }).click()

  await expect(change(page)).toBeHidden()
  await expect(page.getByText('Currency: Euro (EUR)')).toBeVisible()
  await expect(pencil(page, 'Euro (EUR)')).toBeFocused()
})

/**
 * S-017: "Given a household with an opening balance or a flow that is not void …, the page
 * does not offer it." It is offered again once the starting point is taken back: "nothing
 * that counts is in the old one". Both without a reload, and the line does not move.
 */
test('offers to change the currency only while no amount counts', async ({ page, request }) => {
  await household(request, 'EUR')
  await page.goto('/')
  // Measured from the line above it: the page scrolls meanwhile.
  const lineHeight = async () => {
    const above = (await page.getByText('Time zone: Asia/Tokyo').boundingBox())!
    const below = (await page.getByRole('heading', { level: 2, name: 'Members' }).boundingBox())!
    return below.y - above.y
  }
  await expect(pencil(page, 'Euro (EUR)')).toBeVisible()
  const before = await lineHeight()

  await page.getByRole('button', { name: `Record starting point for ${joint}` }).click()
  await page
    .getByRole('dialog', { name: 'Starting point' })
    .getByRole('button', { name: 'Record', exact: true })
    .click()
  await expect(account(page)).toContainText('starting at EUR 0.00')
  await expect(pencil(page, 'Euro (EUR)')).toHaveCount(0)
  expect(await lineHeight()).toBeCloseTo(before, 1)

  await account(page)
    .getByRole('button', { name: /^Correct starting point/ })
    .click()
  const correction = page.getByRole('dialog', { name: 'Correct starting point' })
  await correction.getByRole('radio', { name: 'Later' }).check()
  await correction.getByRole('button', { name: 'Save correction' }).click()
  await expect(pencil(page, 'Euro (EUR)')).toBeVisible()
})

/** Another tab changed it first: the dialog says to what, and starts again from there. */
test('shows the current currency when a change comes too late', async ({ page, request }) => {
  await household(request, 'EUR')
  await page.goto('/')
  await pencil(page, 'Euro (EUR)').click()
  await changeElsewhere(request, 'USD')

  await choose(page, currency(change(page)), 'Japanese yen (JPY)')
  await save(page).click()

  await expect(
    change(page).getByText(
      /^Alex changed the currency at \d\d:\d\d\. It is now US dollar \(USD\)\./,
    ),
  ).toBeVisible()
  await expect(save(page)).toBeDisabled()
  await expect(page.getByText('Currency: US dollar (USD)')).toBeVisible()

  await change(page).getByRole('button', { name: 'Use current version', exact: true }).click()
  await expect(currency(change(page))).toHaveValue('US dollar (USD)')
  await choose(page, currency(change(page)), 'Japanese yen (JPY)')
  await save(page).click()
  await expect(change(page)).toBeHidden()
  await expect(page.getByText('Currency: Japanese yen (JPY)')).toBeVisible()
})

/** Another tab recorded the first amount: it cannot change any more, and the pencil goes. */
test('says when an amount was recorded meanwhile', async ({ page, request }) => {
  await household(request, 'EUR')
  await page.goto('/')
  await pencil(page, 'Euro (EUR)').click()
  await track(request, 'EUR', '2450.00')

  await choose(page, currency(change(page)), 'Japanese yen (JPY)')
  await save(page).click()

  await expect(
    change(page).getByText('An amount has been recorded, so the currency can no longer change.'),
  ).toBeVisible()
  await expect(save(page)).toHaveCount(0)
  await change(page).getByRole('button', { name: 'Close', exact: true }).click()
  await expect(pencil(page, 'Euro (EUR)')).toHaveCount(0)
  await expect(account(page)).toContainText('starting at EUR 2,450.00')
})

/**
 * S-017: "when a request names an amount in EUR, then it is rejected … and nothing is
 * recorded", here from a page open since before the currency changed.
 */
test('records nothing in the old currency from a page left open', async ({ page, request }) => {
  await household(request, 'EUR')
  await page.goto('/')
  await page.getByRole('button', { name: `Record starting point for ${joint}` }).click()
  await changeElsewhere(request, 'JPY')

  const dialog = page.getByRole('dialog', { name: 'Starting point' })
  await dialog.getByRole('button', { name: 'Record', exact: true }).click()

  await expect(
    dialog.getByText('The household now counts in Japanese yen (JPY). Reload the page to go on.'),
  ).toBeVisible()
  await page.reload()
  await expect(account(page)).toContainText('No starting point')
})
