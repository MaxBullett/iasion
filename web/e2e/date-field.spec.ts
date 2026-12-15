// ADR-0057; docs/design/components.md, Date field: a date is typed into a text field
// that reads it, shows its reading below and, on leaving the field, turns the text into
// that reading. A calendar opened from a button beside it covers the dates near today.
// The grammar itself is unit-tested (web/src/ui/readDate.test.ts); these tests check the
// field in the browser, through the first form that has one: S-004's "Record starting
// point" dialog, inside which the calendar also shows that it is not a dialog of its own
// that closes the one around it. Each test sets up its own household (ADR-0047). The
// instance runs on the real clock, so the tests take today from the session; dates
// typed with a year do not depend on it.
import type { APIRequestContext, Page } from '@playwright/test'
import { addDays, dateLabel, monthTitle, previousMonth, sameMonth } from './dates.ts'
import { create, expect, setUpHousehold, test } from './instance.ts'

const wallet = "Alex's cash wallet"

test.beforeEach(async ({ request }) => {
  await setUpHousehold(request, { memberName: 'Alex', timeZone: 'Asia/Tokyo' })
  const alex = await member(request)
  await create(request, '/api/accounts', {
    name: wallet,
    owners: [{ party: alex, share: { numerator: 1, denominator: 1 } }],
  })
})

async function member(request: APIRequestContext): Promise<string> {
  const response = await request.get('/api/session')
  return ((await response.json()) as { member: { id: string } }).member.id
}

/** Today in the household's time zone (ADR-0030), `YYYY-MM-DD`. */
async function today(request: APIRequestContext): Promise<string> {
  const response = await request.get('/api/session')
  return ((await response.json()) as { household: { today: string } }).household.today
}

function dialog(page: Page) {
  return page.getByRole('dialog', { name: 'Starting point' })
}

function form(page: Page) {
  return dialog(page).getByRole('form', { name: 'Record starting point' })
}

/** Opens the dialog for the wallet and starts tracking it from a balance. */
async function fromABalance(page: Page) {
  await page.goto('/')
  await page.getByRole('button', { name: `Record starting point for ${wallet}` }).click()
  await form(page).getByRole('radio', { name: 'From a balance' }).check()
}

/** Opens the dialog for the wallet and starts tracking it from its opening day. */
async function fromItsOpeningDay(page: Page) {
  await page.goto('/')
  await page.getByRole('button', { name: `Record starting point for ${wallet}` }).click()
  await form(page).getByRole('radio', { name: 'From its opening day' }).check()
}

function atTheEndOf(page: Page) {
  return form(page).getByRole('textbox', { name: 'At the end of' })
}

function openedOn(page: Page) {
  return form(page).getByRole('textbox', { name: 'Opened on' })
}

function chooseDate(page: Page) {
  return form(page).getByRole('button', { name: 'Choose date' })
}

/**
 * The calendar: a dialog named by its month and year, holding a grid of days. Found by
 * its name, since the "Starting point" dialog around it holds the grid as well.
 */
function calendar(page: Page) {
  return page.getByRole('dialog', { name: /^[A-Z][a-z]+ \d{4}$/ })
}

function day(page: Page, date: string) {
  return calendar(page).getByRole('gridcell', { name: dateLabel(date) })
}

// --- Typing --------------------------------------------------------------------------

/**
 * ADR-0057 decision 2: the reading shows below while typing; on leaving the field the
 * text becomes the reading, and the date read is the one recorded.
 */
test('reads a typed date, shows the reading, and records that date', async ({ page }) => {
  await fromABalance(page)
  await form(page).getByRole('textbox', { name: 'Balance' }).fill('2450.00')

  await atTheEndOf(page).fill('30.9.2025')

  await expect(form(page).getByText('Tue 30 Sep 2025', { exact: true })).toBeVisible()

  await atTheEndOf(page).press('Tab')

  await expect(atTheEndOf(page)).toHaveValue('Tue 30 Sep 2025')
  await expect(form(page).getByText('Tue 30 Sep 2025', { exact: true })).toHaveCount(0)

  await form(page).getByRole('button', { name: 'Record', exact: true }).click()

  await expect(dialog(page)).toHaveCount(0)
  await expect(
    page.getByText('Opening balance EUR 2,450.00 at the end of 30 Sep 2025', { exact: true }),
  ).toBeVisible()
})

/**
 * docs/design/patterns.md, Entering data: nothing moves as the reading appears and goes.
 * The field keeps the line for it, so a press on Record right after typing lands.
 */
test('keeps the form still as the reading appears and goes', async ({ page }) => {
  await fromABalance(page)
  const record = form(page).getByRole('button', { name: 'Record', exact: true })
  const before = (await record.boundingBox())!.y

  await atTheEndOf(page).fill('30.9.2025')
  await expect(form(page).getByText('Tue 30 Sep 2025', { exact: true })).toBeVisible()
  expect((await record.boundingBox())!.y).toBe(before)

  await atTheEndOf(page).press('Tab')
  await expect(atTheEndOf(page)).toHaveValue('Tue 30 Sep 2025')
  expect((await record.boundingBox())!.y).toBe(before)
})

/** ADR-0057 decision 9: a date field starts on today, shown as "Today". */
test('starts on today and says so', async ({ page, request }) => {
  const now = await today(request)
  await fromABalance(page)

  await expect(atTheEndOf(page)).toHaveValue(dateLabel(now))
  await expect(form(page).getByText('Today', { exact: true })).toBeVisible()
})

test('reads "yesterday" and says so', async ({ page, request }) => {
  const now = await today(request)
  await fromABalance(page)

  await atTheEndOf(page).fill('yesterday')
  await atTheEndOf(page).press('Tab')

  await expect(atTheEndOf(page)).toHaveValue(dateLabel(addDays(now, -1)))
  await expect(form(page).getByText('Yesterday', { exact: true })).toBeVisible()
  await expect(form(page).getByText('Today', { exact: true })).toHaveCount(0)
})

/**
 * components.md, Date field and Field: what it cannot read is rejected at the field,
 * with what to type instead, and kept as typed; nothing is sent.
 */
test('rejects what it cannot read, keeps it, and sends nothing', async ({ page }) => {
  const sent: string[] = []
  page.on('request', (request) => {
    if (request.url().endsWith('/opening-balance')) sent.push(request.url())
  })
  await fromABalance(page)
  await form(page).getByRole('textbox', { name: 'Balance' }).fill('2450.00')

  await atTheEndOf(page).fill('xyz')
  await atTheEndOf(page).press('Tab')

  const message = "Can't read “xyz” as a date. Try 30.9 or 30 Sep."
  await expect(form(page).getByText(message)).toBeVisible()
  await expect(atTheEndOf(page)).toHaveValue('xyz')
  await expect(atTheEndOf(page)).toHaveAttribute('aria-invalid', 'true')

  await form(page).getByRole('button', { name: 'Record', exact: true }).click()

  await expect(form(page).getByText(message)).toBeVisible()
  await expect(dialog(page)).toBeVisible()
  expect(sent).toEqual([])
})

/** ADR-0057 decision 5: a date that does not exist is rejected, not rolled over. */
test('rejects a day the month does not have', async ({ page }) => {
  await fromABalance(page)

  await atTheEndOf(page).fill('31.9.2025')
  await atTheEndOf(page).press('Tab')

  await expect(form(page).getByText('September has 30 days.')).toBeVisible()
  await expect(atTheEndOf(page)).toHaveValue('31.9.2025')
})

/** ADR-0057 decision 8: no steppers; the arrow keys do not change the date. */
test('does not step the date with the arrow keys', async ({ page }) => {
  await fromABalance(page)
  await atTheEndOf(page).fill('Tue 30 Sep 2025')

  await atTheEndOf(page).press('ArrowUp')
  await atTheEndOf(page).press('ArrowDown')

  await expect(atTheEndOf(page)).toHaveValue('Tue 30 Sep 2025')
})

// --- Calendar ------------------------------------------------------------------------

/** ADR-0057 decision 7: the calendar opens from its button, never on focus. */
test('opens the calendar from its button, not on focus', async ({ page }) => {
  await fromABalance(page)

  await atTheEndOf(page).focus()
  await expect(calendar(page)).toHaveCount(0)

  await chooseDate(page).click()
  await expect(calendar(page)).toBeVisible()
})

/**
 * components.md, Date field: the calendar opens on the field's month, titled with it,
 * weeks from Monday, today and the chosen date marked, later days shown but disabled.
 */
test("opens on today's month, weeks from Monday, with today marked and later days disabled", async ({
  page,
  request,
}) => {
  const now = await today(request)
  const tomorrow = addDays(now, 1)
  await fromABalance(page)

  await chooseDate(page).click()

  await expect(calendar(page)).toHaveAccessibleName(monthTitle(now))
  await expect(calendar(page).getByRole('columnheader').first()).toContainText('Mon')
  await expect(day(page, now)).toHaveAttribute('aria-current', 'date')
  await expect(day(page, now)).toHaveAttribute('aria-selected', 'true')
  if (sameMonth(now, tomorrow)) {
    await expect(day(page, tomorrow)).toHaveAttribute('aria-disabled', 'true')
  } else {
    await expect(calendar(page).getByRole('button', { name: 'Next month' })).toBeDisabled()
  }
  // No year control: years back are typed.
  await expect(calendar(page).getByRole('combobox')).toHaveCount(0)
  await expect(calendar(page).getByRole('spinbutton')).toHaveCount(0)
})

test("opens on the month of the field's date, and writes the day chosen into it", async ({
  page,
}) => {
  await fromABalance(page)
  await atTheEndOf(page).fill('30.9.2025')

  await chooseDate(page).click()

  await expect(calendar(page)).toHaveAccessibleName('September 2025')
  await expect(day(page, '2025-09-30')).toHaveAttribute('aria-selected', 'true')

  await day(page, '2025-09-15').click()

  await expect(calendar(page)).toHaveCount(0)
  await expect(atTheEndOf(page)).toHaveValue('Mon 15 Sep 2025')
  await expect(dialog(page)).toBeVisible()
})

test('pages by month with its buttons', async ({ page }) => {
  await fromABalance(page)
  await atTheEndOf(page).fill('30.9.2025')
  await chooseDate(page).click()

  await calendar(page).getByRole('button', { name: 'Previous month' }).click()
  await expect(calendar(page)).toHaveAccessibleName('August 2025')

  await calendar(page).getByRole('button', { name: 'Next month' }).click()
  await calendar(page).getByRole('button', { name: 'Next month' }).click()
  await expect(calendar(page)).toHaveAccessibleName('October 2025')
})

/**
 * WAI-ARIA Authoring Practices, date picker dialog: focus starts on the chosen day, the
 * arrow keys move it, Enter chooses, and focus goes back to the button.
 */
test('chooses a day with the keyboard', async ({ page, request }) => {
  const now = await today(request)
  await fromABalance(page)

  await chooseDate(page).focus()
  await page.keyboard.press('Enter')

  await expect(day(page, now)).toBeFocused()

  await page.keyboard.press('ArrowLeft')
  await expect(day(page, addDays(now, -1))).toBeFocused()

  await page.keyboard.press('ArrowUp')
  await expect(day(page, addDays(now, -8))).toBeFocused()

  await page.keyboard.press('Enter')

  await expect(calendar(page)).toHaveCount(0)
  await expect(atTheEndOf(page)).toHaveValue(dateLabel(addDays(now, -8)))
  await expect(chooseDate(page)).toBeFocused()
})

test('pages by month with Page Up, and closes with Escape inside the dialog', async ({ page }) => {
  await fromABalance(page)
  await atTheEndOf(page).fill('15.9.2025')
  await chooseDate(page).click()

  await page.keyboard.press('PageUp')

  await expect(calendar(page)).toHaveAccessibleName(monthTitle(previousMonth('2025-09-15')))
  await expect(day(page, '2025-08-15')).toBeFocused()

  await page.keyboard.press('Escape')

  // Escape closes the calendar only; the dialog around it stays, and the date is the one
  // typed, as read when the field was left for the button.
  await expect(calendar(page)).toHaveCount(0)
  await expect(dialog(page)).toBeVisible()
  await expect(chooseDate(page)).toBeFocused()
  await expect(atTheEndOf(page)).toHaveValue('Mon 15 Sep 2025')
})

/**
 * ADR-0057 decision 4 with ADR-0015: "Opened on" may be tomorrow, so the calendar
 * allows tomorrow there.
 */
test('allows tomorrow in the calendar of "Opened on"', async ({ page, request }) => {
  const now = await today(request)
  const tomorrow = addDays(now, 1)
  await fromItsOpeningDay(page)

  await form(page).getByRole('button', { name: 'Choose date' }).click()
  if (!sameMonth(now, tomorrow)) {
    await calendar(page).getByRole('button', { name: 'Next month' }).click()
  }

  await expect(day(page, tomorrow)).not.toHaveAttribute('aria-disabled', 'true')
  await day(page, tomorrow).click()

  await expect(openedOn(page)).toHaveValue(dateLabel(tomorrow))
})

/** ADR-0008, components.md: on phone the calendar is the field's width, in the window. */
test('fits the calendar under the field at phone width', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 740 })
  await fromABalance(page)

  await chooseDate(page).click()

  const field = await atTheEndOf(page).boundingBox()
  const box = await calendar(page).boundingBox()
  expect(field).not.toBeNull()
  expect(box).not.toBeNull()
  expect(box!.x).toBeGreaterThanOrEqual(0)
  expect(box!.x + box!.width).toBeLessThanOrEqual(360)
  expect(Math.abs(box!.x - field!.x)).toBeLessThan(2)
  expect(box!.y).toBeGreaterThan(field!.y)
})
