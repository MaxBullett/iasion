// S-003: registering accounts, with their owners, shares and institution, and creating
// members, counterparties and institutions from the pickers (ADR-0019, ADR-0023,
// ADR-0027, ADR-0055). Owners are all members or all counterparties, so the form asks
// whose account it is first. Each test sets up its own household (ADR-0047).
import type { APIRequestContext, Page } from '@playwright/test'
import { create, expect, setUpHousehold, test } from './instance.ts'

test.beforeEach(async ({ request }) => {
  await setUpHousehold(request, { memberName: 'Alex', timeZone: 'Asia/Tokyo' })
})

async function addSam(request: APIRequestContext) {
  await create(request, '/api/members', { name: 'Sam' })
}

async function addBank(request: APIRequestContext) {
  await create(request, '/api/counterparties', { name: 'Example Bank', party_kind: 'institution' })
}

function form(page: Page) {
  return page.getByRole('form', { name: 'Register an account' })
}

function accounts(page: Page) {
  return page.getByRole('list', { name: 'Accounts' }).getByRole('listitem')
}

function owner(page: Page, name: string) {
  return form(page).getByRole('group', { name: 'Owners' }).getByRole('checkbox', { name })
}

function institution(page: Page) {
  return form(page).getByRole('combobox', { name: 'Institution' })
}

function share(page: Page, name: string) {
  return form(page).getByRole('textbox', { name: `Share of ${name}` })
}

function dialog(page: Page, name: string) {
  return page.getByRole('dialog', { name })
}

/** Registers and waits for the answer, which resets the form after a success. */
async function submit(page: Page, button = 'Register') {
  const answered = page.waitForResponse(
    (response) =>
      response.url().endsWith('/api/accounts') && response.request().method() === 'POST',
  )
  await form(page).getByRole('button', { name: button, exact: true }).click()
  await answered
  await expect(
    form(page)
      .getByRole('button', { name: /^Register/ })
      .first(),
  ).toBeEnabled()
}

async function registerJoint(page: Page) {
  await form(page).getByRole('textbox', { name: 'Name' }).fill('Joint current account')
  await owner(page, 'Alex').check()
  await owner(page, 'Sam').check()
  await institution(page).selectOption({ label: 'Example Bank' })
  await submit(page)
}

async function expectNoOverflow(page: Page) {
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  )
  expect(overflow).toBe(0)
}

// --- Registering ------------------------------------------------------------------

test('says that there are no accounts yet', async ({ page }) => {
  await page.goto('/')

  await expect(page.getByText('No accounts yet.')).toBeVisible()
  await expect(accounts(page)).toHaveCount(0)
})

test('starts with a household account, no owner chosen, split equally, at no institution', async ({
  page,
  request,
}) => {
  await addSam(request)
  await page.goto('/')
  const whose = form(page).getByRole('radiogroup', { name: 'Whose account?' })

  await expect(whose.getByRole('radio', { name: 'Household' })).toBeChecked()
  await expect(whose.getByRole('radio', { name: 'Counterparty' })).not.toBeChecked()
  await expect(owner(page, 'Alex')).not.toBeChecked()
  await expect(owner(page, 'Sam')).not.toBeChecked()
  await expect(
    form(page).getByRole('radiogroup', { name: 'Shares' }).getByRole('radio', {
      name: 'Split equally',
    }),
  ).toBeChecked()
  await expect(institution(page)).toHaveValue('')
  await expect(institution(page).locator('option:checked')).toHaveText('None')
})

test('registers a joint current account at a bank, half each', async ({ page, request }) => {
  await addSam(request)
  await addBank(request)
  await page.goto('/')

  await registerJoint(page)

  await expect(accounts(page)).toHaveText([
    /^Joint current account\s*Example Bank\s*Alex 50% · Sam 50%$/,
  ])
  await expect(form(page).getByRole('textbox', { name: 'Name' })).toHaveValue('')
  await expect(owner(page, 'Alex')).not.toBeChecked()
  await expect(owner(page, 'Sam')).not.toBeChecked()
  await expect(institution(page)).toHaveValue('')
})

test('shows the equal split as it is chosen', async ({ page, request }) => {
  await addSam(request)
  await page.goto('/')

  await owner(page, 'Alex').check()
  await expect(form(page).getByText('100% allocated')).toBeVisible()

  await owner(page, 'Sam').check()
  await expect(form(page).getByText('100% allocated')).toBeVisible()
  await expect(share(page, 'Alex')).toHaveCount(0)
})

test('registers custom shares of a third and two thirds', async ({ page, request }) => {
  await addSam(request)
  await page.goto('/')

  await form(page).getByRole('textbox', { name: 'Name' }).fill('Joint savings')
  await owner(page, 'Alex').check()
  await owner(page, 'Sam').check()
  await form(page).getByRole('radio', { name: 'Custom' }).check()
  await share(page, 'Alex').fill('1/3')
  await share(page, 'Sam').fill('2/3')
  await expect(form(page).getByText('100% allocated')).toBeVisible()
  await submit(page)

  await expect(accounts(page)).toHaveText([/^Joint savings\s*Alex 33\.3% · Sam 66\.7%$/])
})

test('shows what is left, and names the sum when the shares do not add up', async ({
  page,
  request,
}) => {
  await addSam(request)
  await page.goto('/')

  await form(page).getByRole('textbox', { name: 'Name' }).fill('Joint savings')
  await owner(page, 'Alex').check()
  await owner(page, 'Sam').check()
  await form(page).getByRole('radio', { name: 'Custom' }).check()
  await share(page, 'Alex').fill('50')
  await share(page, 'Sam').fill('33.3')
  await expect(form(page).getByText('16.7% left')).toBeVisible()
  await submit(page)

  await expect(form(page).getByText('The shares add up to 83.3%, not 100%.')).toBeVisible()
  await expect(accounts(page)).toHaveCount(0)
  await expect(share(page, 'Sam')).toHaveValue('33.3')
})

test('registers a cash wallet with no institution and one owner', async ({ page }) => {
  await page.goto('/')

  await form(page).getByRole('textbox', { name: 'Name' }).fill("Alex's cash wallet")
  await owner(page, 'Alex').check()
  await submit(page)

  await expect(accounts(page)).toHaveText([/^Alex's cash wallet\s*Alex 100%$/])
})

test('keeps the accounts after a reload', async ({ page, request }) => {
  await addSam(request)
  await addBank(request)
  await page.goto('/')
  await registerJoint(page)

  await page.reload()

  await expect(accounts(page)).toHaveText([
    /^Joint current account\s*Example Bank\s*Alex 50% · Sam 50%$/,
  ])
})

test('asks for an owner', async ({ page }) => {
  await page.goto('/')

  await form(page).getByRole('textbox', { name: 'Name' }).fill("Alex's cash wallet")
  await form(page).getByRole('button', { name: 'Register', exact: true }).click()

  await expect(form(page).getByText('Choose at least one owner.')).toBeVisible()
  await expect(form(page).getByRole('textbox', { name: 'Name' })).toHaveValue("Alex's cash wallet")
})

test('rejects an empty name and keeps the owners', async ({ page }) => {
  await page.goto('/')

  await form(page).getByRole('textbox', { name: 'Name' }).fill('   ')
  await owner(page, 'Alex').check()
  await submit(page)

  await expect(form(page).getByText('Enter a name.')).toBeVisible()
  await expect(owner(page, 'Alex')).toBeChecked()
  await expect(accounts(page)).toHaveCount(0)
})

test('warns about a name that exists, and registers it anyway when asked', async ({
  page,
  request,
}) => {
  await addSam(request)
  await page.goto('/')
  await form(page).getByRole('textbox', { name: 'Name' }).fill('Current account')
  await owner(page, 'Alex').check()
  await submit(page)

  await form(page).getByRole('textbox', { name: 'Name' }).fill(' current account')
  await owner(page, 'Sam').check()
  await submit(page)

  await expect(
    form(page).getByText(
      'An account named “current account” exists already. Register another one anyway?',
    ),
  ).toBeVisible()
  await expect(accounts(page)).toHaveCount(1)

  await submit(page, 'Register anyway')

  await expect(accounts(page)).toHaveText([
    /^Current account\s*Alex 100%$/,
    /^current account\s*Sam 100%$/,
  ])
})

// --- Owners outside the household -------------------------------------------------

test('registers an account owned by a counterparty', async ({ page, request }) => {
  await create(request, '/api/counterparties', { name: 'Robin', party_kind: 'natural_person' })
  await addBank(request)
  await page.goto('/')

  await form(page).getByRole('textbox', { name: 'Name' }).fill("Robin's rent account")
  await form(page).getByRole('radio', { name: 'Counterparty' }).check()
  await expect(form(page).getByRole('group', { name: 'Owners' })).toHaveCount(0)
  await form(page).getByRole('combobox', { name: 'Counterparty' }).selectOption({ label: 'Robin' })
  await form(page).getByRole('button', { name: 'Add owner' }).click()
  await institution(page).selectOption({ label: 'Example Bank' })
  await submit(page)

  await expect(accounts(page)).toHaveText([/^Robin's rent account\s*Example Bank\s*Robin 100%$/])
})

test('removes a counterparty from the owners', async ({ page, request }) => {
  await create(request, '/api/counterparties', { name: 'Robin', party_kind: 'natural_person' })
  await page.goto('/')

  await form(page).getByRole('radio', { name: 'Counterparty' }).check()
  await form(page).getByRole('combobox', { name: 'Counterparty' }).selectOption({ label: 'Robin' })
  await form(page).getByRole('button', { name: 'Add owner' }).click()
  await form(page).getByRole('button', { name: 'Remove Robin' }).click()

  await expect(form(page).getByRole('button', { name: 'Remove Robin' })).toHaveCount(0)
  await expect(form(page).getByText('100% left')).toBeVisible()
})

test('offers only institutions as the institution', async ({ page, request }) => {
  await addBank(request)
  await create(request, '/api/counterparties', { name: 'ACME GmbH', party_kind: 'legal_entity' })
  await page.goto('/')

  await expect(institution(page).locator('option')).toHaveText(['None', 'Example Bank'])
})

// --- Creating parties from the pickers --------------------------------------------

test('registers a new institution from the picker and chooses it', async ({ page }) => {
  await page.goto('/')
  await form(page).getByRole('textbox', { name: 'Name' }).fill("Alex's current account")
  await owner(page, 'Alex').check()

  await form(page).getByRole('button', { name: 'New institution' }).click()
  const bank = dialog(page, 'New institution')
  await bank.getByRole('textbox', { name: 'Name' }).fill('Example Bank')
  await bank.getByRole('button', { name: 'Register', exact: true }).click()

  await expect(bank).toBeHidden()
  await expect(institution(page).locator('option:checked')).toHaveText('Example Bank')
  await expect(form(page).getByRole('textbox', { name: 'Name' })).toHaveValue(
    "Alex's current account",
  )
  await expect(owner(page, 'Alex')).toBeChecked()
  await expect(page.getByRole('list', { name: 'Counterparties' }).getByRole('listitem')).toHaveText(
    [/^Example Bank\s*Institution$/],
  )

  await submit(page)
  await expect(accounts(page)).toHaveText([/^Alex's current account\s*Example Bank\s*Alex 100%$/])
})

test('registers a new counterparty from the owner picker and makes it an owner', async ({
  page,
}) => {
  await page.goto('/')
  await form(page).getByRole('textbox', { name: 'Name' }).fill("Robin's rent account")
  await form(page).getByRole('radio', { name: 'Counterparty' }).check()

  await form(page).getByRole('button', { name: 'New counterparty' }).click()
  const robin = dialog(page, 'New counterparty')
  await robin.getByRole('textbox', { name: 'Name' }).fill('Robin')
  await robin.getByRole('radio', { name: 'Natural person' }).check()
  await robin.getByRole('button', { name: 'Register', exact: true }).click()

  await expect(robin).toBeHidden()
  await expect(form(page).getByRole('button', { name: 'Remove Robin' })).toBeVisible()
  await expect(page.getByRole('list', { name: 'Counterparties' }).getByRole('listitem')).toHaveText(
    [/^Robin\s*Natural person$/],
  )

  await submit(page)
  await expect(accounts(page)).toHaveText([/^Robin's rent account\s*Robin 100%$/])
})

test('adds a new member from the owner picker and makes them an owner', async ({ page }) => {
  await page.goto('/')
  await form(page).getByRole('textbox', { name: 'Name' }).fill('Joint current account')
  await owner(page, 'Alex').check()

  await form(page).getByRole('button', { name: 'New member' }).click()
  const sam = dialog(page, 'New member')
  await sam.getByRole('textbox', { name: 'Name' }).fill('Sam')
  await sam.getByRole('button', { name: 'Add', exact: true }).click()

  await expect(sam).toBeHidden()
  await expect(owner(page, 'Sam')).toBeChecked()
  await expect(owner(page, 'Alex')).toBeChecked()
  await expect(page.getByRole('list', { name: 'Members' }).getByRole('listitem')).toHaveText([
    'Alex',
    'Sam',
  ])

  await submit(page)
  await expect(accounts(page)).toHaveText([/^Joint current account\s*Alex 50% · Sam 50%$/])
})

test('warns in the dialog about a name that exists, as the forms do', async ({ page, request }) => {
  await addBank(request)
  await page.goto('/')

  await form(page).getByRole('button', { name: 'New institution' }).click()
  const bank = dialog(page, 'New institution')
  await bank.getByRole('textbox', { name: 'Name' }).fill('example bank')
  await bank.getByRole('button', { name: 'Register', exact: true }).click()

  await expect(
    bank.getByText('A party named “example bank” exists already. Register another one anyway?'),
  ).toBeVisible()
})

test('cancelling a dialog keeps the account as entered', async ({ page, request }) => {
  await addBank(request)
  await page.goto('/')
  await form(page).getByRole('textbox', { name: 'Name' }).fill("Alex's current account")
  await owner(page, 'Alex').check()
  await institution(page).selectOption({ label: 'Example Bank' })

  for (const close of ['Cancel', 'Escape'] as const) {
    await form(page).getByRole('button', { name: 'New institution' }).click()
    const bank = dialog(page, 'New institution')
    await bank.getByRole('textbox', { name: 'Name' }).fill('Another bank')
    if (close === 'Cancel') await bank.getByRole('button', { name: 'Cancel' }).click()
    else await page.keyboard.press('Escape')

    await expect(bank).toBeHidden()
    await expect(form(page).getByRole('textbox', { name: 'Name' })).toHaveValue(
      "Alex's current account",
    )
    await expect(owner(page, 'Alex')).toBeChecked()
    await expect(institution(page).locator('option:checked')).toHaveText('Example Bank')
  }
  await expect(institution(page).locator('option')).toHaveText(['None', 'Example Bank'])
})

test('returns focus to the button that opened the dialog', async ({ page }) => {
  await page.goto('/')
  const opener = form(page).getByRole('button', { name: 'New institution' })

  await opener.click()
  await expect(dialog(page, 'New institution').getByRole('textbox', { name: 'Name' })).toBeFocused()
  await page.keyboard.press('Escape')

  await expect(opener).toBeFocused()
})

// --- Layout -----------------------------------------------------------------------

test('fits the width of the window with the accounts and the form', async ({ page, request }) => {
  await addSam(request)
  await addBank(request)
  await page.goto('/')
  await registerJoint(page)
  await form(page).getByRole('radio', { name: 'Custom' }).check()

  await expectNoOverflow(page)
})

test('fits a dialog in the window at phone width', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 740 })
  await page.goto('/')

  await form(page).getByRole('radio', { name: 'Counterparty' }).check()
  await form(page).getByRole('button', { name: 'New counterparty' }).click()
  const box = await dialog(page, 'New counterparty').boundingBox()

  expect(box).not.toBeNull()
  expect(box!.x).toBeGreaterThanOrEqual(0)
  expect(box!.x + box!.width).toBeLessThanOrEqual(360)
  await expectNoOverflow(page)
})
