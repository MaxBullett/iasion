// The walking skeleton's round trip, browser to database and back, behind the Access
// check (S-014, ADR-0037, ADR-0043). Each test has an instance of its own, with no
// household (ADR-0047).
import { devToken } from '../devToken.ts'
import { collectErrors, expect, test } from './instance.ts'

test('shows who is signed in and the schema version from the database', async ({ page }) => {
  const errors = collectErrors(page)

  await page.goto('/')

  await expect(page.getByRole('heading', { level: 1, name: 'Iasion' })).toBeVisible()
  await expect(page.getByText('Signed in as first.member@example.com')).toBeVisible()
  await expect(page.getByRole('heading', { level: 2, name: 'Set up the household' })).toBeVisible()
  await expect(page.getByRole('definition')).toHaveText(/^\d{14}$/)
  // A local build; the image shows the commit (Dockerfile, IASION_REVISION).
  await expect(page.getByText('Version dev')).toBeVisible()
  expect(errors).toEqual([])
})

test('shows why another email is refused before first setup', async ({ page }) => {
  await page.setExtraHTTPHeaders({
    'cf-access-jwt-assertion': devToken('alex@example.com'),
  })

  await page.goto('/')

  await expect(page.getByRole('alert')).toHaveText('This sign-in may not use Iasion')
  await expect(page.getByText(/Signed in as/)).toHaveCount(0)
})

test('fits the width of the window', async ({ page }) => {
  await page.goto('/')
  await expect(page.getByText(/Signed in as/)).toBeVisible()

  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  )
  expect(overflow).toBe(0)
})

test('an unknown address shows that the page does not exist', async ({ page }) => {
  const errors = collectErrors(page)

  await page.goto('/accounts')

  await expect(page.getByRole('heading', { level: 1, name: 'Page not found' })).toBeVisible()
  await page.getByRole('link', { name: 'Back to the start' }).click()
  await expect(page).toHaveURL('/')
  await expect(page.getByText('Signed in as first.member@example.com')).toBeVisible()
  expect(errors).toEqual([])
})
