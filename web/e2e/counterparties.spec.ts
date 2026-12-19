// S-002: registering counterparties once the household exists (ADR-0029 and ADR-0048
// for the warning). The kind is a toggle group: radios in a radio group
// (docs/design/components.md). Each test sets up its own household first (ADR-0047).
import type { Page } from '@playwright/test'
import { expect, setUpHousehold, test } from './instance.ts'

test.beforeEach(async ({ request }) => {
  await setUpHousehold(request, { memberName: 'Alex', timeZone: 'Asia/Tokyo' })
})

function form(page: Page) {
  return page.getByRole('form', { name: 'Register a counterparty' })
}

function counterparties(page: Page) {
  return page.getByRole('list', { name: 'Counterparties' }).getByRole('listitem')
}

/** Registers and waits for the answer, which resets the form after a success. */
async function register(page: Page, name: string, kind: string) {
  await form(page).getByRole('textbox', { name: 'Name' }).fill(name)
  await form(page).getByRole('radio', { name: kind }).check()
  const answered = page.waitForResponse(
    (response) =>
      response.url().endsWith('/api/counterparties') && response.request().method() === 'POST',
  )
  await form(page).getByRole('button', { name: 'Register', exact: true }).click()
  await answered
  await expect(
    form(page)
      .getByRole('button', { name: /^Register/ })
      .first(),
  ).toBeEnabled()
}

test('says that there are no counterparties yet', async ({ page }) => {
  await page.goto('/')

  await expect(page.getByText('No counterparties yet.')).toBeVisible()
  await expect(counterparties(page)).toHaveCount(0)
})

test('offers every kind but system, none of them chosen', async ({ page }) => {
  await page.goto('/')
  const kinds = form(page).getByRole('radiogroup', { name: 'Kind' }).getByRole('radio')

  const names = ['Natural person', 'Legal entity', 'Institution', 'Public body', 'Aggregate']

  await expect(kinds).toHaveCount(names.length)
  for (const [i, name] of names.entries()) {
    await expect(kinds.nth(i)).toHaveAccessibleName(name)
    await expect(kinds.nth(i)).not.toBeChecked()
  }
})

/**
 * ADR-0072, decision 11: each kind says what it means once chosen (components.md, Toggle
 * group), so a bank is not registered as a legal entity; before a choice, nothing.
 */
test('says what each kind means once chosen', async ({ page }) => {
  await page.goto('/')
  const kinds = form(page).getByRole('radiogroup', { name: 'Kind' })
  const hints: [string, string][] = [
    ['Natural person', 'A person, such as a friend or a landlord.'],
    ['Legal entity', 'A company or association that is not a bank, such as a shop or an employer.'],
    ['Institution', 'A bank or other provider that holds accounts or handles payments.'],
    ['Public body', 'A government office or authority, such as the tax office.'],
    ['Aggregate', 'Stands in for many small counterparties, such as grocery merchants.'],
  ]
  for (const [, hint] of hints) await expect(form(page).getByText(hint)).toHaveCount(0)

  for (const [name, hint] of hints) {
    await kinds.getByRole('radio', { name }).check()
    await expect(form(page).getByText(hint)).toBeVisible()
    await expect(kinds).toHaveAccessibleDescription(hint)
  }
})

test('registers ACME GmbH as a legal entity, outside the household', async ({ page }) => {
  await page.goto('/')

  await register(page, 'ACME GmbH', 'Legal entity')

  await expect(counterparties(page)).toHaveText([/^ACME GmbH\s*Legal entity$/])
  await expect(page.getByRole('list', { name: 'Members' }).getByRole('listitem')).toHaveText([
    'Alex',
  ])
  await expect(form(page).getByRole('textbox', { name: 'Name' })).toHaveValue('')
  await expect(form(page).getByRole('radio', { name: 'Legal entity' })).not.toBeChecked()
})

test('registers an aggregate party like any other', async ({ page }) => {
  await page.goto('/')

  await register(page, 'ACME GmbH', 'Legal entity')
  await register(page, 'Grocery merchants', 'Aggregate')

  await expect(counterparties(page)).toHaveText([
    /^ACME GmbH\s*Legal entity$/,
    /^Grocery merchants\s*Aggregate$/,
  ])
})

test('keeps the counterparties after a reload', async ({ page }) => {
  await page.goto('/')
  await register(page, 'Example Bank', 'Institution')
  await expect(counterparties(page)).toHaveCount(1)

  await page.reload()

  await expect(counterparties(page)).toHaveText([/^Example Bank\s*Institution$/])
})

test('warns about a name that exists, and registers it anyway when asked', async ({ page }) => {
  await page.goto('/')
  await register(page, 'ACME GmbH', 'Legal entity')

  await register(page, ' acme gmbh', 'Legal entity')

  await expect(page.getByRole('alert')).toHaveText(
    'A party named “acme gmbh” exists already. Register another one anyway?',
  )
  await expect(counterparties(page)).toHaveCount(1)
  await expect(form(page).getByRole('button', { name: 'Register', exact: true })).toHaveCount(0)

  await form(page).getByRole('button', { name: 'Register anyway' }).click()

  await expect(counterparties(page)).toHaveText([
    /^ACME GmbH\s*Legal entity$/,
    /^acme gmbh\s*Legal entity$/,
  ])
})

test("warns about a member's name too", async ({ page }) => {
  await page.goto('/')

  await register(page, 'alex', 'Natural person')

  await expect(page.getByRole('alert')).toHaveText(
    'A party named “alex” exists already. Register another one anyway?',
  )
  await expect(counterparties(page)).toHaveCount(0)
})

test('cancelling the warning clears the name to enter another', async ({ page }) => {
  await page.goto('/')
  await register(page, 'ACME GmbH', 'Legal entity')
  const nameField = form(page).getByRole('textbox', { name: 'Name' })

  await register(page, 'ACME GmbH', 'Legal entity')
  await form(page).getByRole('button', { name: 'Cancel' }).click()

  await expect(page.getByRole('alert')).toHaveCount(0)
  await expect(nameField).toBeFocused()
  await expect(nameField).toHaveValue('')
  await expect(form(page).getByRole('button', { name: 'Register anyway' })).toHaveCount(0)
  await expect(counterparties(page)).toHaveCount(1)
})

test('rejects an empty name and keeps the chosen kind', async ({ page }) => {
  await page.goto('/')

  await register(page, '  ', 'Public body')

  await expect(page.getByRole('alert')).toHaveText('Enter a name.')
  await expect(form(page).getByRole('textbox', { name: 'Name' })).toHaveAttribute(
    'aria-invalid',
    'true',
  )
  await expect(form(page).getByRole('radio', { name: 'Public body' })).toBeChecked()
  await expect(counterparties(page)).toHaveCount(0)
})

test('asks for a kind and keeps the name', async ({ page }) => {
  await page.goto('/')
  const nameField = form(page).getByRole('textbox', { name: 'Name' })

  await nameField.fill('Tax office')
  await form(page).getByRole('button', { name: 'Register', exact: true }).click()

  await expect(page.getByRole('alert')).toHaveText('Choose a kind.')
  await expect(nameField).toHaveValue('Tax office')
  await expect(counterparties(page)).toHaveCount(0)

  await form(page).getByRole('radio', { name: 'Public body' }).check()
  await expect(page.getByRole('alert')).toHaveCount(0)
  await form(page).getByRole('button', { name: 'Register', exact: true }).click()

  await expect(counterparties(page)).toHaveText([/^Tax office\s*Public body$/])
})

test('chooses the kind with the keyboard', async ({ page }) => {
  await page.goto('/')
  await form(page).getByRole('textbox', { name: 'Name' }).fill('Robin')
  await form(page).getByRole('radio', { name: 'Natural person' }).focus()

  await page.keyboard.press('Space')
  await expect(form(page).getByRole('radio', { name: 'Natural person' })).toBeChecked()
  await page.keyboard.press('ArrowDown')
  await expect(form(page).getByRole('radio', { name: 'Legal entity' })).toBeChecked()
  await page.keyboard.press('ArrowUp')
  await expect(form(page).getByRole('radio', { name: 'Natural person' })).toBeChecked()
  await page.keyboard.press('Tab')
  await expect(form(page).getByRole('button', { name: 'Register', exact: true })).toBeFocused()
  await page.keyboard.press('Enter')

  await expect(counterparties(page)).toHaveText([/^Robin\s*Natural person$/])
})

test('fits the width of the window with the counterparties and the form', async ({ page }) => {
  await page.goto('/')
  await register(page, 'Grocery merchants', 'Aggregate')
  await expect(counterparties(page)).toHaveCount(1)

  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  )
  expect(overflow).toBe(0)
})

test('stacks the kinds at phone width', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 740 })
  await page.goto('/')
  // The radio input may be visually hidden; its label is what takes the space.
  const options = form(page).getByRole('radiogroup', { name: 'Kind' }).locator('label')
  await expect(options).toHaveCount(5)

  const boxes = []
  for (const option of await options.all()) {
    boxes.push(await option.boundingBox())
  }

  for (let i = 1; i < boxes.length; i++) {
    expect(boxes[i]!.y).toBeGreaterThanOrEqual(boxes[i - 1]!.y + boxes[i - 1]!.height)
    expect(boxes[i]!.x).toBe(boxes[0]!.x)
  }
})
