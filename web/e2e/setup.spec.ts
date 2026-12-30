// S-001: first setup in the browser, which asks for the currency too (S-017). Each test starts with no household (ADR-0047).
import type { Page } from '@playwright/test'
import { devToken } from '../devToken.ts'
import { collectErrors, expect, test } from './instance.ts'

// A time zone far from the runner's, so that the prefill is visibly the browser's.
test.use({ timezoneId: 'Pacific/Auckland' })

function currency(page: Page) {
  return page.getByRole('combobox', { name: 'Currency' })
}

function options(page: Page) {
  return page.getByRole('listbox').getByRole('option')
}

async function chooseCurrency(page: Page, name: string) {
  await currency(page).fill(name)
  await options(page).filter({ hasText: name }).click()
}

test('asks for the first member and the time zone, prefilled from the browser', async ({
  page,
}) => {
  await page.goto('/')

  await expect(page.getByRole('heading', { level: 2, name: 'Set up the household' })).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Your name' })).toHaveValue('')
  await expect(page.getByRole('combobox', { name: 'Time zone' })).toHaveValue('Pacific/Auckland')
})

test('sets up the household with Alex as its first member', async ({ page }) => {
  const errors = collectErrors(page)
  await page.goto('/')

  await page.getByRole('textbox', { name: 'Your name' }).fill('Alex')
  await chooseCurrency(page, 'Euro (EUR)')
  await page.getByRole('button', { name: 'Set up the household' }).click()

  await expect(page.getByText('Signed in as Alex (first.member@example.com)')).toBeVisible()
  await expect(page.getByRole('list', { name: 'Members' }).getByRole('listitem')).toHaveText([
    'Alex',
  ])
  await expect(page.getByText('Time zone: Pacific/Auckland')).toBeVisible()
  await expect(page.getByText('Currency: Euro (EUR)')).toBeVisible()
  expect(errors).toEqual([])
})

/**
 * S-017: "it asks for the currency, with nothing chosen beforehand, and cannot be completed
 * without one". What was entered is kept.
 */
test('asks for the currency, with none chosen beforehand', async ({ page }) => {
  await page.goto('/')
  await expect(currency(page)).toHaveValue('')

  await page.getByRole('textbox', { name: 'Your name' }).fill('Alex')
  await page.getByRole('button', { name: 'Set up the household' }).click()

  await expect(page.getByRole('alert')).toHaveText('Choose a currency.')
  await expect(currency(page)).toHaveAccessibleDescription('Choose a currency.')
  await expect(page.getByRole('textbox', { name: 'Your name' })).toHaveValue('Alex')
  await page.reload()
  await expect(page.getByRole('heading', { name: 'Set up the household' })).toBeVisible()
})

/** S-017: 'when I search the currencies for "yen" or "JPY", then I find "Japanese yen (JPY)"'. */
test('finds a currency by its name or its code', async ({ page }) => {
  await page.goto('/')

  for (const search of ['yen', 'JPY']) {
    await currency(page).fill(search)
    await expect(options(page)).toHaveText(['Japanese yen (JPY)'])
  }
  await options(page).click()
  await expect(currency(page)).toHaveValue('Japanese yen (JPY)')

  await page.getByRole('textbox', { name: 'Your name' }).fill('Alex')
  await page.getByRole('button', { name: 'Set up the household' }).click()
  await expect(page.getByText('Currency: Japanese yen (JPY)')).toBeVisible()
})

/** S-017, Source: the 155 national currencies of ISO 4217, each with the browser's name. */
test('offers every national currency by name', async ({ page }) => {
  await page.goto('/')

  await currency(page).click()

  await expect(options(page)).toHaveCount(155)
  const labels = await options(page).allTextContents()
  expect(labels.filter((label) => !/^.+ \([A-Z]{3}\)$/.test(label.trim()))).toEqual([])
})

test('first setup is not offered again once the household exists', async ({ page }) => {
  await page.goto('/')
  await page.getByRole('textbox', { name: 'Your name' }).fill('Alex')
  await chooseCurrency(page, 'Euro (EUR)')
  await page.getByRole('button', { name: 'Set up the household' }).click()
  await expect(page.getByText(/Signed in as Alex/)).toBeVisible()

  await page.reload()

  await expect(page.getByText(/Signed in as Alex/)).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Set up the household' })).toHaveCount(0)
})

test('rejects an empty name and keeps what was entered', async ({ page }) => {
  await page.goto('/')

  await page.getByRole('textbox', { name: 'Your name' }).fill('   ')
  await chooseCurrency(page, 'Euro (EUR)')
  await page.getByRole('button', { name: 'Set up the household' }).click()

  await expect(page.getByRole('alert')).toHaveText('Enter a name.')
  await expect(page.getByRole('textbox', { name: 'Your name' })).toHaveAccessibleDescription(
    'Enter a name.',
  )
  await expect(page.getByRole('combobox', { name: 'Time zone' })).toHaveValue('Pacific/Auckland')
})

test('rejects a time zone it does not know', async ({ page }) => {
  await page.goto('/')

  await page.getByRole('textbox', { name: 'Your name' }).fill('Alex')
  await page.getByRole('combobox', { name: 'Time zone' }).fill('Mars/Olympus_Mons')
  await chooseCurrency(page, 'Euro (EUR)')
  await page.getByRole('button', { name: 'Set up the household' }).click()

  await expect(page.getByRole('alert')).toHaveText(
    'Choose a time zone from the list, e.g. Asia/Tokyo.',
  )
  await expect(page.getByText(/Signed in as Alex/)).toHaveCount(0)
})

test('another email cannot run first setup', async ({ page }) => {
  await page.setExtraHTTPHeaders({
    'cf-access-jwt-assertion': devToken('alex@example.com'),
  })

  await page.goto('/')

  await expect(page.getByRole('alert')).toHaveText('This sign-in may not use Iasion')
  await expect(page.getByRole('heading', { name: 'Set up the household' })).toHaveCount(0)
})
