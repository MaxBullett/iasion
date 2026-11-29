// S-001: adding members once the household exists (ADR-0048 for the warning). Each
// test sets up its own household first (ADR-0047).
import { devToken } from '../devToken.ts'
import { expect, setUpHousehold, test } from './instance.ts'

test.beforeEach(async ({ request }) => {
  await setUpHousehold(request, { memberName: 'Alex', timeZone: 'Asia/Tokyo' })
})

test('adds a member', async ({ page }) => {
  await page.goto('/')
  const form = page.getByRole('form', { name: 'Add a member' })

  await form.getByRole('textbox', { name: 'Name' }).fill('Sam')
  await form.getByRole('button', { name: 'Add member' }).click()

  await expect(page.getByRole('list', { name: 'Members' }).getByRole('listitem')).toHaveText([
    'Alex',
    'Sam',
  ])
  await expect(form.getByRole('textbox', { name: 'Name' })).toHaveValue('')
})

test('warns about a name that exists, and adds it anyway when asked', async ({ page }) => {
  await page.goto('/')
  const form = page.getByRole('form', { name: 'Add a member' })

  await form.getByRole('textbox', { name: 'Name' }).fill(' alex')
  await form.getByRole('button', { name: 'Add member' }).click()

  await expect(page.getByRole('alert')).toHaveText(
    'A party named “alex” exists already. Add another one anyway?',
  )
  await expect(page.getByRole('list', { name: 'Members' }).getByRole('listitem')).toHaveText([
    'Alex',
  ])
  await expect(form.getByRole('button', { name: 'Add member' })).toHaveCount(0)

  await form.getByRole('button', { name: 'Add anyway' }).click()

  await expect(page.getByRole('list', { name: 'Members' }).getByRole('listitem')).toHaveText([
    'Alex',
    'alex',
  ])
})

test('cancelling the warning clears the name to enter another', async ({ page }) => {
  await page.goto('/')
  const form = page.getByRole('form', { name: 'Add a member' })
  const nameField = form.getByRole('textbox', { name: 'Name' })

  await nameField.fill('Alex')
  await form.getByRole('button', { name: 'Add member' }).click()
  await form.getByRole('button', { name: 'Cancel' }).click()

  await expect(page.getByRole('alert')).toHaveCount(0)
  await expect(nameField).toBeFocused()
  await expect(nameField).toHaveValue('')
  await expect(form.getByRole('button', { name: 'Add anyway' })).toHaveCount(0)
  await expect(page.getByRole('list', { name: 'Members' }).getByRole('listitem')).toHaveText([
    'Alex',
  ])
})

test('rejects an empty name', async ({ page }) => {
  await page.goto('/')
  const form = page.getByRole('form', { name: 'Add a member' })

  await form.getByRole('textbox', { name: 'Name' }).fill('  ')
  await form.getByRole('button', { name: 'Add member' }).click()

  await expect(page.getByRole('alert')).toHaveText('Enter a name.')
  await expect(page.getByRole('list', { name: 'Members' }).getByRole('listitem')).toHaveCount(1)
})

// S-014, ADR-0026: once the household exists, an email that is no login identity is
// denied, whoever it is.
test('an email that is no login identity is denied', async ({ page }) => {
  await page.setExtraHTTPHeaders({
    'cf-access-jwt-assertion': devToken('sam@example.com'),
  })

  await page.goto('/')

  await expect(page.getByRole('alert')).toHaveText('This sign-in may not use Iasion')
  await expect(page.getByRole('list', { name: 'Members' })).toHaveCount(0)
})

test('fits the width of the window with the members and the form', async ({ page }) => {
  await page.goto('/')
  await expect(page.getByRole('form', { name: 'Add a member' })).toBeVisible()

  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  )
  expect(overflow).toBe(0)
})
