// ADR-0062: every control that can carry a message keeps one line for it, always, and
// controls in a form are `space-2` apart, on the page and in dialogs alike. So the
// controls of a form are evenly spaced whatever each one says, and a message appearing
// at one control moves nothing below it. Controls of the same height are measured from
// label to label: the step from one label to the next is the label, the control, the
// kept line and the gaps, the same for every control. Each test sets up its own
// household (ADR-0047).
import type { Locator, Page } from '@playwright/test'
import { create, expect, setUpHousehold, test } from './instance.ts'

test.beforeEach(async ({ request }) => {
  await setUpHousehold(request, { memberName: 'Alex', timeZone: 'Asia/Tokyo' })
  const session = (await (await request.get('/api/session')).json()) as {
    member: { id: string }
  }
  await create(request, '/api/counterparties', { name: 'ACME GmbH', party_kind: 'legal_entity' })
  const joint = await create(request, '/api/accounts', {
    name: 'Joint current account',
    owners: [{ party: session.member.id, share: { numerator: 1, denominator: 1 } }],
  })
  await create(request, `/api/accounts/${joint.id}/opening-balance`, {
    first_day: '2026-10-01',
    balance: { amount: '2450.00', unit: 'EUR' },
  })
})

function flowForm(page: Page) {
  return page.getByRole('form', { name: 'Record a flow' })
}

function accountForm(page: Page) {
  return page.getByRole('form', { name: 'Register an account' })
}

/**
 * Opens the page once everything on it has loaded: the lists above the forms push them
 * down as they arrive.
 */
async function open(page: Page) {
  await page.goto('/')
  const lists = page.getByRole('main')
  await expect(lists.getByText('Joint current account').first()).toBeVisible()
  await expect(lists.getByText('ACME GmbH').first()).toBeVisible()
  await expect(flowForm(page)).toBeVisible()
}

/** Shows money in's fields: before a choice there are none (ADR-0073). */
async function chooseMoneyIn(page: Page) {
  await flowForm(page).getByRole('radio', { name: 'Money in' }).check()
}

/** Where each control's label sits in the page, measured at one moment. */
async function labelTops(form: Locator, labels: string[]): Promise<number[]> {
  return form.evaluate((element, wanted) => {
    const leaves = Array.from(element.querySelectorAll('*')).filter(
      (node) => node.children.length === 0,
    )
    return wanted.map((label) => {
      const found = leaves.find((node) => node.textContent?.trim() === label)
      if (!found) throw new Error(`no label ${label}`)
      return found.getBoundingClientRect().top + window.scrollY
    })
  }, labels)
}

async function labelTop(form: Locator, label: string): Promise<number> {
  return (await labelTops(form, [label]))[0]!
}

/** The steps from each label to the next, rounded to whole pixels. */
async function steps(form: Locator, labels: string[]): Promise<number[]> {
  const tops = await labelTops(form, labels)
  return tops.slice(1).map((top, index) => Math.round(top - tops[index]!))
}

/**
 * ADR-0062, decisions 1 and 4: the date field is spaced like every other control. From
 * Account on: the toggle above it stacks its options at phone width, so the step from
 * it is taller by its control, not its spacing. The fields show once a kind is chosen
 * (ADR-0073).
 */
test('spaces the controls of the flow form evenly', async ({ page }) => {
  await open(page)
  await chooseMoneyIn(page)

  const between = await steps(flowForm(page), ['Account', 'From', 'When', 'Amount', 'Note'])

  expect(new Set(between).size, `steps ${between.join(', ')}`).toBe(1)
})

/** ADR-0062, decision 1: a toggle group keeps its line like a field. */
test('spaces the controls of the account form evenly', async ({ page }) => {
  await open(page)

  const between = await steps(accountForm(page), [
    'Name',
    'Owners',
    'Institution',
    'Start tracking',
  ])

  expect(new Set(between).size, `steps ${between.join(', ')}`).toBe(1)
})

/** ADR-0062, decision 4: the same spacing in a dialog as on the page. */
test('spaces the controls of a dialog as on the page', async ({ page }) => {
  await open(page)
  await chooseMoneyIn(page)
  const [onPage] = await steps(flowForm(page), ['Account', 'From'])

  await flowForm(page).getByRole('combobox', { name: 'From' }).click()
  await page.getByRole('option', { name: 'New counterparty…' }).click()
  const dialog = page.getByRole('dialog', { name: 'New counterparty' })
  const [inDialog] = await steps(dialog, ['Name', 'Kind'])

  expect(inDialog).toBe(onPage)
})

/** ADR-0062, decision 1: a refusal fills the line kept for it and moves nothing. */
test('moves nothing below a field when a refusal appears at it', async ({ page }) => {
  await open(page)
  const form = flowForm(page)
  // Money in, and nothing else chosen: refused at Account.
  await chooseMoneyIn(page)
  const before = await labelTop(form, 'Note')

  await form.getByRole('button', { name: 'Record', exact: true }).click()

  await expect(form.getByText('Choose an account.')).toBeVisible()
  // Within a tenth of a pixel: Firefox places fractional positions with float noise.
  expect(await labelTop(form, 'Note')).toBeCloseTo(before, 1)
})

/** The space from the bottom of `control` to the top of `next`, rounded. */
async function spaceBelow(control: Locator, next: Locator): Promise<number> {
  const bottom = await control.evaluate((element) => element.getBoundingClientRect().bottom)
  const top = await next.evaluate((element) => element.getBoundingClientRect().top)
  return Math.round(top - bottom)
}

/**
 * ADR-0062, decision 2: a control that says nothing keeps the line too, as the date
 * field keeps its line for its reading. A form's buttons are another space-3 below it
 * (ADR-0075, decision 19).
 */
test('keeps the line under a control that says nothing', async ({ page }) => {
  await open(page)
  await chooseMoneyIn(page)
  const form = flowForm(page)

  const underDate = await spaceBelow(
    form.getByRole('textbox', { name: 'When' }),
    form.getByText('Amount', { exact: true }),
  )
  const underNote = await spaceBelow(
    form.getByRole('textbox', { name: 'Note' }),
    form.getByRole('button', { name: 'Record', exact: true }),
  )

  expect(underNote).toBe(underDate + 12)
})

/** ADR-0063: a message sits nearer its own control than the next control's label. */
test('puts a message nearer its own control than the next', async ({ page }) => {
  await open(page)
  const form = flowForm(page)

  await form.getByRole('radio', { name: 'Money in' }).check()
  await form.getByRole('button', { name: 'Record', exact: true }).click()
  const message = form.getByText('Choose an account.')
  await expect(message).toBeVisible()

  const above = await spaceBelow(form.getByRole('combobox', { name: 'Account' }), message)
  const below = await spaceBelow(message, form.getByText('From', { exact: true }))
  expect(above).toBeLessThan(below)
})

/**
 * ADR-0075, decision 21: every field that holds something has a button that empties it,
 * as a combobox has, and leaves the focus in it.
 */
test('empties a field with its button', async ({ page }) => {
  await open(page)
  await flowForm(page).getByRole('radio', { name: 'Money out' }).check()
  const form = flowForm(page)

  for (const [label, text] of [
    ['When', '15.10'],
    ['Amount', '54.20'],
    ['Fee', '1.50'],
    ['Note', 'Weekly shop'],
  ] as const) {
    const field = form.getByRole('textbox', { name: label })
    const clear = form.getByRole('button', { name: `Clear ${label.toLowerCase()}`, exact: true })
    await field.fill('')
    await expect(clear).toHaveCount(0)
    await field.fill(text)

    await clear.click()

    await expect(field).toHaveValue('')
    await expect(field).toBeFocused()
    await expect(clear).toHaveCount(0)
  }
})

/**
 * ADR-0075, decision 21: a date that cannot be read is emptied without being refused on
 * the way, and nothing moves, whether the button is there or not.
 */
test('empties a date it cannot read without refusing it', async ({ page }) => {
  await open(page)
  await chooseMoneyIn(page)
  const form = flowForm(page)
  const when = form.getByRole('textbox', { name: 'When' })
  // The page may scroll to reach the button: a size, and a distance within the form.
  const layout = async () => ({
    width: (await when.boundingBox())!.width,
    below: await spaceBelow(when, form.getByText('Amount', { exact: true })),
  })
  const before = await layout()

  await when.fill('xyz')
  await form.getByRole('button', { name: 'Clear when' }).click()

  await expect(when).toHaveValue('')
  await expect(form.getByRole('alert')).toHaveCount(0)
  expect(await layout()).toEqual(before)
})

/**
 * ADR-0075, decision 21: what a field holds ends before its button, also where the button
 * shows its round background under the pointer. An amount, right-aligned, ends right there.
 */
test('keeps what a field holds clear of the button that empties it', async ({ page }) => {
  await open(page)
  await flowForm(page).getByRole('radio', { name: 'Money out' }).check()
  const form = flowForm(page)

  for (const label of ['When', 'Amount', 'Fee', 'Note']) {
    const field = form.getByRole('textbox', { name: label })
    await field.fill('1')
    const textEnd = await field.evaluate((element) => {
      const style = getComputedStyle(element)
      const inset = parseFloat(style.borderRightWidth) + parseFloat(style.paddingRight)
      return element.getBoundingClientRect().right - inset
    })
    const button = await form
      .getByRole('button', { name: `Clear ${label.toLowerCase()}`, exact: true })
      .evaluate((element) => element.getBoundingClientRect().left)
    // Within a tenth of a pixel, for float noise.
    expect(button - textEnd, label).toBeGreaterThan(-0.1)
    if (label === 'Amount' || label === 'Fee') expect(button - textEnd, label).toBeCloseTo(8, 1)
  }
})

/** ADR-0075, decision 21: Tab goes from field to field, past the button. */
test('goes past the button that empties a field with Tab', async ({ page }) => {
  await open(page)
  await flowForm(page).getByRole('radio', { name: 'Money out' }).check()
  const amount = flowForm(page).getByRole('textbox', { name: 'Amount' })
  await amount.fill('54.20')

  await amount.press('Tab')

  await expect(flowForm(page).getByRole('textbox', { name: 'Fee' })).toBeFocused()
})
