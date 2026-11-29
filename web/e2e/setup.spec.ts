// S-001: first setup in the browser. Each test starts with no household (ADR-0047).
import { devToken } from '../devToken.ts'
import { collectErrors, expect, test } from './instance.ts'

// A time zone far from the runner's, so that the prefill is visibly the browser's.
test.use({ timezoneId: 'Pacific/Auckland' })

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
  await page.getByRole('button', { name: 'Set up the household' }).click()

  await expect(page.getByText('Signed in as Alex (first.member@example.com)')).toBeVisible()
  await expect(page.getByRole('list', { name: 'Members' }).getByRole('listitem')).toHaveText([
    'Alex',
  ])
  await expect(page.getByText('Time zone: Pacific/Auckland')).toBeVisible()
  expect(errors).toEqual([])
})

test('first setup is not offered again once the household exists', async ({ page }) => {
  await page.goto('/')
  await page.getByRole('textbox', { name: 'Your name' }).fill('Alex')
  await page.getByRole('button', { name: 'Set up the household' }).click()
  await expect(page.getByText(/Signed in as Alex/)).toBeVisible()

  await page.reload()

  await expect(page.getByText(/Signed in as Alex/)).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Set up the household' })).toHaveCount(0)
})

test('rejects an empty name and keeps what was entered', async ({ page }) => {
  await page.goto('/')

  await page.getByRole('textbox', { name: 'Your name' }).fill('   ')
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
