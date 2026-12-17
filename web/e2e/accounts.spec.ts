// S-003: registering accounts, with their owners, shares and institution, and creating
// members and institutions from the pickers (ADR-0019, ADR-0023, ADR-0027, ADR-0055,
// ADR-0056). A registered account is owned by members only (ADR-0056), so the form does
// not ask whose account it is: the owner picker offers members only. Owners and the
// institution are chosen in comboboxes, whose last option creates a new member or a new
// institution. Each test sets up its own household (ADR-0047).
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

/**
 * The accounts as listed. A newly registered account has no opening balance, so each row
 * ends with "No starting point" and the button that records one (S-004).
 */
function accounts(page: Page) {
  return page.getByRole('list', { name: 'Accounts' }).getByRole('listitem')
}

function owners(page: Page) {
  return form(page).getByRole('combobox', { name: 'Owners' })
}

function institution(page: Page) {
  return form(page).getByRole('combobox', { name: 'Institution' })
}

/** The options a combobox shows. */
function options(page: Page) {
  return page.getByRole('listbox').getByRole('option')
}

/** Chooses an owner by typing part of the name and picking the option. */
async function addOwner(page: Page, name: string) {
  await owners(page).fill(name.slice(0, 2))
  await options(page)
    .filter({ hasText: new RegExp(`^${name}$`) })
    .click()
}

/** An owner chosen so far, shown with its button to remove it. */
function chosen(page: Page, name: string) {
  return form(page).getByRole('button', { name: `Remove ${name}` })
}

async function chooseInstitution(page: Page, name: string) {
  await institution(page).fill(name.slice(0, 2))
  await options(page)
    .filter({ hasText: new RegExp(`^${name}$`) })
    .click()
}

function share(page: Page, name: string) {
  return form(page).getByRole('textbox', { name: `Share of ${name}` })
}

function sharesQuestion(page: Page) {
  return form(page).getByRole('radiogroup', { name: 'Shares' })
}

/**
 * The form does not ask for shares: with no owner or one, there is nothing to split
 * (docs/design/patterns.md, Entering data: ask only what applies).
 */
async function expectNoShares(page: Page) {
  await expect(sharesQuestion(page)).toHaveCount(0)
  await expect(form(page).getByRole('textbox', { name: /^Share of / })).toHaveCount(0)
  await expect(form(page).getByText(/% (allocated|left|too much)$/)).toHaveCount(0)
}

function dialog(page: Page, name: string) {
  return page.getByRole('dialog', { name })
}

/**
 * Registers and waits for the answer, which resets the form after a success. The form
 * asks when to start tracking the account, with no answer chosen (S-004); these tests
 * are about registering, so "Register" starts tracking later, which leaves the account
 * without a starting point. "Register anyway" keeps the answer already chosen.
 */
async function submit(page: Page, button = 'Register') {
  if (button === 'Register') {
    await form(page)
      .getByRole('radiogroup', { name: 'Start tracking' })
      .getByRole('radio', { name: 'Later' })
      .check()
  }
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
  await addOwner(page, 'Alex')
  await addOwner(page, 'Sam')
  await chooseInstitution(page, 'Example Bank')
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

test('starts with no owner chosen, at no institution, and asks neither whose account nor for shares', async ({
  page,
  request,
}) => {
  await addSam(request)
  await page.goto('/')

  // ADR-0056: every registered account is a household account.
  await expect(form(page).getByRole('radiogroup', { name: 'Whose account?' })).toHaveCount(0)
  await expect(form(page).getByRole('radio', { name: 'Counterparty' })).toHaveCount(0)
  await expect(owners(page)).toHaveValue('')
  await expect(form(page).getByRole('button', { name: /^Remove / })).toHaveCount(0)
  await expectNoShares(page)
  await expect(institution(page)).toHaveValue('')
})

test('offers the members as owners, filtered by what is typed, and a new member last', async ({
  page,
  request,
}) => {
  await addSam(request)
  await page.goto('/')

  await owners(page).click()
  await expect(options(page)).toHaveText(['Alex', 'Sam', 'New member…'])

  await owners(page).fill('sa')
  await expect(options(page)).toHaveText(['Sam', 'New member…'])

  await options(page).first().click()
  await expect(chosen(page, 'Sam')).toBeVisible()
  await owners(page).click()
  await expect(options(page)).toHaveText(['Alex', 'New member…'])
})

test('chooses owners with the keyboard and removes the last with Backspace', async ({
  page,
  request,
}) => {
  await addSam(request)
  await page.goto('/')

  await owners(page).focus()
  await page.keyboard.press('ArrowDown')
  await expect(owners(page)).toHaveAttribute('aria-expanded', 'true')
  // The members arrive after the page: until they do, the only option is "New member…".
  await expect(options(page)).toHaveText(['Alex', 'Sam', 'New member…'])
  await page.keyboard.press('Enter')
  await expect(chosen(page, 'Alex')).toBeVisible()
  await page.keyboard.type('sa')
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await expect(chosen(page, 'Sam')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(owners(page)).toHaveAttribute('aria-expanded', 'false')

  await page.keyboard.press('Backspace')

  await expect(chosen(page, 'Sam')).toHaveCount(0)
  await expect(chosen(page, 'Alex')).toBeVisible()
})

test('registers a joint current account at a bank, half each', async ({ page, request }) => {
  await addSam(request)
  await addBank(request)
  await page.goto('/')

  await registerJoint(page)

  await expect(accounts(page)).toHaveText([
    /^Joint current account\s*Example Bank\s*Alex 50% · Sam 50%\s*No starting point\s*Record starting point\s*$/,
  ])
  await expect(form(page).getByRole('textbox', { name: 'Name' })).toHaveValue('')
  await expect(form(page).getByRole('button', { name: /^Remove / })).toHaveCount(0)
  await expect(institution(page)).toHaveValue('')
})

/**
 * S-003: "Given an account with one owner, then I am not asked for shares … Given two
 * or more, I am asked, split equally unless I enter them." The question goes again
 * when the second owner does.
 */
test('asks for shares once there are two owners, split equally', async ({ page, request }) => {
  await addSam(request)
  await page.goto('/')

  await addOwner(page, 'Alex')
  await expectNoShares(page)

  await addOwner(page, 'Sam')
  await expect(sharesQuestion(page).getByRole('radio', { name: 'Split equally' })).toBeChecked()
  await expect(form(page).getByText('100% allocated')).toBeVisible()
  await expect(share(page, 'Alex')).toHaveCount(0)

  await chosen(page, 'Sam').click()
  await expectNoShares(page)
})

/**
 * S-003: with one owner, the owner owns the whole account, even if custom shares were
 * entered while there were two (ADR-0019).
 */
test('registers a sole owner as owning the whole account, whatever shares were entered', async ({
  page,
  request,
}) => {
  await addSam(request)
  await page.goto('/')
  await form(page).getByRole('textbox', { name: 'Name' }).fill("Alex's cash wallet")
  await addOwner(page, 'Alex')
  await addOwner(page, 'Sam')
  await sharesQuestion(page).getByRole('radio', { name: 'Custom' }).check()
  await share(page, 'Alex').fill('30')
  await share(page, 'Sam').fill('70')

  await chosen(page, 'Sam').click()
  await expectNoShares(page)
  await submit(page)

  await expect(accounts(page)).toHaveText([
    /^Alex's cash wallet\s*Alex 100%\s*No starting point\s*Record starting point\s*$/,
  ])
})

test('registers custom shares of a third and two thirds', async ({ page, request }) => {
  await addSam(request)
  await page.goto('/')

  await form(page).getByRole('textbox', { name: 'Name' }).fill('Joint savings')
  await addOwner(page, 'Alex')
  await addOwner(page, 'Sam')
  await form(page).getByRole('radio', { name: 'Custom' }).check()
  await share(page, 'Alex').fill('1/3')
  await share(page, 'Sam').fill('2/3')
  await expect(form(page).getByText('100% allocated')).toBeVisible()
  await submit(page)

  await expect(accounts(page)).toHaveText([
    /^Joint savings\s*Alex 33\.3% · Sam 66\.7%\s*No starting point\s*Record starting point\s*$/,
  ])
})

test('shows what is left, and names the sum when the shares do not add up', async ({
  page,
  request,
}) => {
  await addSam(request)
  await page.goto('/')

  await form(page).getByRole('textbox', { name: 'Name' }).fill('Joint savings')
  await addOwner(page, 'Alex')
  await addOwner(page, 'Sam')
  await form(page).getByRole('radio', { name: 'Custom' }).check()
  await share(page, 'Alex').fill('50')
  await share(page, 'Sam').fill('33.3')
  await expect(form(page).getByText('16.7% left')).toBeVisible()
  await submit(page)

  await expect(form(page).getByText('The shares add up to 83.3%, not 100%.')).toBeVisible()
  await expect(accounts(page)).toHaveCount(0)
  await expect(share(page, 'Sam')).toHaveValue('33.3')
})

test('names a remainder or an excess too small for one decimal', async ({ page, request }) => {
  await addSam(request)
  await page.goto('/')

  await addOwner(page, 'Alex')
  await addOwner(page, 'Sam')
  await form(page).getByRole('radio', { name: 'Custom' }).check()
  await share(page, 'Alex').fill('50')
  await share(page, 'Sam').fill('49.96')
  await expect(form(page).getByText('0.04% left')).toBeVisible()

  await share(page, 'Sam').fill('50.0001')
  await expect(form(page).getByText('0.0001% too much')).toBeVisible()
})

test('registers a cash wallet with no institution and one owner', async ({ page }) => {
  await page.goto('/')

  await form(page).getByRole('textbox', { name: 'Name' }).fill("Alex's cash wallet")
  await addOwner(page, 'Alex')
  await submit(page)

  await expect(accounts(page)).toHaveText([
    /^Alex's cash wallet\s*Alex 100%\s*No starting point\s*Record starting point\s*$/,
  ])
})

test('keeps the accounts after a reload', async ({ page, request }) => {
  await addSam(request)
  await addBank(request)
  await page.goto('/')
  await registerJoint(page)

  await page.reload()

  await expect(accounts(page)).toHaveText([
    /^Joint current account\s*Example Bank\s*Alex 50% · Sam 50%\s*No starting point\s*Record starting point\s*$/,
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
  await addOwner(page, 'Alex')
  await submit(page)

  await expect(form(page).getByText('Enter a name.')).toBeVisible()
  await expect(chosen(page, 'Alex')).toBeVisible()
  await expect(accounts(page)).toHaveCount(0)
})

test('warns about a name that exists, and registers it anyway when asked', async ({
  page,
  request,
}) => {
  await addSam(request)
  await page.goto('/')
  await form(page).getByRole('textbox', { name: 'Name' }).fill('Current account')
  await addOwner(page, 'Alex')
  await submit(page)

  await form(page).getByRole('textbox', { name: 'Name' }).fill(' current account')
  await addOwner(page, 'Sam')
  await submit(page)

  await expect(
    form(page).getByText(
      'An account named “current account” exists already. Register another one anyway?',
    ),
  ).toBeVisible()
  await expect(accounts(page)).toHaveCount(1)

  await submit(page, 'Register anyway')

  await expect(accounts(page)).toHaveText([
    /^Current account\s*Alex 100%\s*No starting point\s*Record starting point\s*$/,
    /^current account\s*Sam 100%\s*No starting point\s*Record starting point\s*$/,
  ])
})

// --- Owners are members, the institution is an institution -----------------------

// ADR-0056: a mortgage is a household account owned by the borrowing members, held at
// the bank as its institution.
test('registers a mortgage held at a bank, owned by both members', async ({ page, request }) => {
  await addSam(request)
  await addBank(request)
  await page.goto('/')

  await form(page).getByRole('textbox', { name: 'Name' }).fill('Mortgage')
  await addOwner(page, 'Alex')
  await addOwner(page, 'Sam')
  await chooseInstitution(page, 'Example Bank')
  await submit(page)

  await expect(accounts(page)).toHaveText([
    /^Mortgage\s*Example Bank\s*Alex 50% · Sam 50%\s*No starting point\s*Record starting point\s*$/,
  ])
})

// ADR-0056: the owner picker offers members only, never counterparties.
test('offers members only as owners, never counterparties', async ({ page, request }) => {
  await addBank(request)
  await create(request, '/api/counterparties', { name: 'ACME GmbH', party_kind: 'legal_entity' })
  await addSam(request)
  await page.goto('/')

  await owners(page).click()
  await expect(options(page)).toHaveText(['Alex', 'Sam', 'New member…'])

  await owners(page).fill('Example')
  await expect(options(page)).toHaveText(['New member…'])
  await owners(page).fill('ACME')
  await expect(options(page)).toHaveText(['New member…'])
})

test('removes an owner', async ({ page }) => {
  await page.goto('/')

  await addOwner(page, 'Alex')
  await chosen(page, 'Alex').click()

  await expect(chosen(page, 'Alex')).toHaveCount(0)
  await expectNoShares(page)
})

test('offers only institutions as the institution, and none to clear it', async ({
  page,
  request,
}) => {
  await addBank(request)
  await create(request, '/api/counterparties', { name: 'ACME GmbH', party_kind: 'legal_entity' })
  await page.goto('/')

  await institution(page).click()
  await expect(options(page)).toHaveText(['Example Bank', 'New institution…'])

  await chooseInstitution(page, 'Example Bank')
  await expect(institution(page)).toHaveValue('Example Bank')
  await form(page).getByRole('button', { name: 'Clear institution' }).click()
  await expect(institution(page)).toHaveValue('')
})

// --- Creating parties from the pickers --------------------------------------------

test('registers a new institution from the picker and chooses it', async ({ page }) => {
  await page.goto('/')
  await form(page).getByRole('textbox', { name: 'Name' }).fill("Alex's current account")
  await addOwner(page, 'Alex')

  await institution(page).fill('Example Bank')
  await options(page).filter({ hasText: 'New institution…' }).click()
  const bank = dialog(page, 'New institution')
  await expect(bank.getByRole('textbox', { name: 'Name' })).toHaveValue('Example Bank')
  await bank.getByRole('button', { name: 'Register', exact: true }).click()

  await expect(bank).toBeHidden()
  await expect(institution(page)).toHaveValue('Example Bank')
  await expect(form(page).getByRole('textbox', { name: 'Name' })).toHaveValue(
    "Alex's current account",
  )
  await expect(chosen(page, 'Alex')).toBeVisible()
  await expect(page.getByRole('list', { name: 'Counterparties' }).getByRole('listitem')).toHaveText(
    [/^Example Bank\s*Institution$/],
  )

  await submit(page)
  await expect(accounts(page)).toHaveText([
    /^Alex's current account\s*Example Bank\s*Alex 100%\s*No starting point\s*Record starting point\s*$/,
  ])
})

test('adds a new member from the owner picker and makes them an owner', async ({ page }) => {
  await page.goto('/')
  await form(page).getByRole('textbox', { name: 'Name' }).fill('Joint current account')
  await addOwner(page, 'Alex')

  await owners(page).fill('Sam')
  await expect(options(page)).toHaveText(['New member…'])
  await options(page).first().click()
  const sam = dialog(page, 'New member')
  await expect(sam.getByRole('textbox', { name: 'Name' })).toHaveValue('Sam')
  await sam.getByRole('button', { name: 'Add', exact: true }).click()

  await expect(sam).toBeHidden()
  await expect(chosen(page, 'Alex')).toBeVisible()
  await expect(chosen(page, 'Sam')).toBeVisible()
  await expect(page.getByRole('list', { name: 'Members' }).getByRole('listitem')).toHaveText([
    'Alex',
    'Sam',
  ])

  await submit(page)
  await expect(accounts(page)).toHaveText([
    /^Joint current account\s*Alex 50% · Sam 50%\s*No starting point\s*Record starting point\s*$/,
  ])
})

test('warns in the dialog about a name that exists, as the forms do', async ({ page, request }) => {
  await addBank(request)
  await page.goto('/')

  await institution(page).fill('example bank')
  await options(page).filter({ hasText: 'New institution…' }).click()
  const bank = dialog(page, 'New institution')
  await bank.getByRole('button', { name: 'Register', exact: true }).click()

  await expect(
    bank.getByText('A party named “example bank” exists already. Register another one anyway?'),
  ).toBeVisible()
})

test('cancelling a dialog keeps the account as entered', async ({ page, request }) => {
  await addBank(request)
  await page.goto('/')
  await form(page).getByRole('textbox', { name: 'Name' }).fill("Alex's current account")
  await addOwner(page, 'Alex')
  await chooseInstitution(page, 'Example Bank')

  for (const close of ['Cancel', 'Escape'] as const) {
    await institution(page).click()
    await options(page).filter({ hasText: 'New institution…' }).click()
    const bank = dialog(page, 'New institution')
    await bank.getByRole('textbox', { name: 'Name' }).fill('Another bank')
    if (close === 'Cancel') await bank.getByRole('button', { name: 'Cancel' }).click()
    else await page.keyboard.press('Escape')

    await expect(bank).toBeHidden()
    await expect(form(page).getByRole('textbox', { name: 'Name' })).toHaveValue(
      "Alex's current account",
    )
    await expect(chosen(page, 'Alex')).toBeVisible()
    await expect(institution(page)).toHaveValue('Example Bank')
  }
  await institution(page).click()
  await expect(options(page)).toHaveText(['Example Bank', 'New institution…'])
})

test('returns focus to the combobox that opened the dialog', async ({ page }) => {
  await page.goto('/')

  await institution(page).click()
  await options(page).filter({ hasText: 'New institution…' }).click()
  await expect(dialog(page, 'New institution').getByRole('textbox', { name: 'Name' })).toBeFocused()
  await page.keyboard.press('Escape')

  await expect(institution(page)).toBeFocused()
})

// --- Layout -----------------------------------------------------------------------

test('fits the width of the window with the accounts and the form', async ({ page, request }) => {
  await addSam(request)
  await addBank(request)
  await page.goto('/')
  await registerJoint(page)
  await addOwner(page, 'Alex')
  await addOwner(page, 'Sam')
  await form(page).getByRole('radio', { name: 'Custom' }).check()

  await expectNoOverflow(page)
})

test('fits a dialog in the window at phone width', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 740 })
  await page.goto('/')

  await owners(page).click()
  await options(page).filter({ hasText: 'New member…' }).click()
  const box = await dialog(page, 'New member').boundingBox()

  expect(box).not.toBeNull()
  expect(box!.x).toBeGreaterThanOrEqual(0)
  expect(box!.x + box!.width).toBeLessThanOrEqual(360)
  await expectNoOverflow(page)
})
