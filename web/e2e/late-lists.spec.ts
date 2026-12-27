// A list that arrives after something was added to it (S-001 to S-003): what was added
// stays. The server answers the page's first read before the addition is stored, and the
// answer reaches the page after it. Each test sets up its own household (ADR-0047).
import type { Page } from '@playwright/test'
import { create, expect, setUpHousehold, test } from './instance.ts'

test.beforeEach(async ({ request }) => {
  await setUpHousehold(request, { memberName: 'Alex', timeZone: 'Asia/Tokyo' })
  await create(request, '/api/counterparties', { name: 'ACME GmbH', party_kind: 'legal_entity' })
})

/**
 * Opens the page with the answer to its first read of `path` held back until the
 * returned function is called; it was read before the function `open` returned.
 */
async function openWithLate(page: Page, path: string): Promise<() => Promise<void>> {
  let release = () => {}
  const released = new Promise<void>((resolve) => (release = resolve))
  let answered = () => {}
  const read = new Promise<void>((resolve) => (answered = resolve))
  await page.route(`**${path}`, async (route) => {
    if (route.request().method() !== 'GET') return route.fallback()
    const response = await route.fetch()
    answered()
    await released
    await route.fulfill({ response })
  })
  await page.goto('/')
  await read
  return async () => {
    const arrived = page.waitForResponse(
      (response) => response.url().endsWith(path) && response.request().method() === 'GET',
    )
    release()
    await (await arrived).finished()
  }
}

function list(page: Page, name: string) {
  return page.getByRole('list', { name, exact: true }).getByRole('listitem')
}

test('keeps a counterparty registered before the list arrived', async ({ page }) => {
  const arrive = await openWithLate(page, '/api/counterparties')
  const form = page.getByRole('form', { name: 'Register a counterparty' })
  await form.getByRole('textbox', { name: 'Name' }).fill('Corner Grocer')
  await form.getByRole('radio', { name: 'Legal entity' }).check()
  await form.getByRole('button', { name: 'Register', exact: true }).click()
  await expect(list(page, 'Counterparties')).toHaveText([/^Corner Grocer/])

  await arrive()

  await expect(list(page, 'Counterparties')).toHaveText([/^ACME GmbH/, /^Corner Grocer/])
})

test('keeps a member added before the list arrived', async ({ page }) => {
  const arrive = await openWithLate(page, '/api/members')
  const form = page.getByRole('form', { name: 'Add a member' })
  await form.getByRole('textbox', { name: 'Name' }).fill('Sam')
  await form.getByRole('button', { name: 'Add member' }).click()
  await expect(list(page, 'Members')).toHaveText(['Sam'])

  await arrive()

  await expect(list(page, 'Members')).toHaveText(['Alex', 'Sam'])
})

test('keeps an account registered before the list arrived', async ({ page, request }) => {
  const { member } = (await (await request.get('/api/session')).json()) as {
    member: { id: string }
  }
  await create(request, '/api/accounts', {
    name: "Alex's current account",
    owners: [{ party: member.id, share: { numerator: 1, denominator: 1 } }],
  })
  const arrive = await openWithLate(page, '/api/accounts')
  const accounts = page.getByRole('region', { name: 'Accounts' })
  const form = page.getByRole('form', { name: 'Register an account' })
  await form.getByRole('textbox', { name: 'Name' }).fill("Alex's cash wallet")
  await form.getByRole('combobox', { name: 'Owners' }).click()
  await page.getByRole('option', { name: 'Alex' }).click()
  await form.getByRole('radio', { name: 'Later' }).check()
  await form.getByRole('button', { name: /^Register/ }).click()
  await expect(accounts.getByText("Alex's cash wallet", { exact: true })).toBeVisible()

  await arrive()

  await expect(accounts.getByText("Alex's current account", { exact: true })).toBeVisible()
  await expect(accounts.getByText("Alex's cash wallet", { exact: true })).toBeVisible()
})
