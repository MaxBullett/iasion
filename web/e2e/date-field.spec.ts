// ADR-0057 and ADR-0058; docs/design/components.md, Date field: a date is typed into a
// text field that reads it, shows its reading below and, on leaving the field, turns the
// text into that reading. A calendar opened from a button beside it covers the dates
// near today, and its title chooses the month and the year. On touch devices the button
// opens the system's date picker instead.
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
 * The calendar: a dialog named by its title, holding a grid: "December 2026" over the
 * days, "2026" over the months, "2015 – 2026" over the years. Found by its name, since
 * the "Starting point" dialog around it holds the grid as well.
 */
function calendar(page: Page) {
  return page.getByRole('dialog', { name: /^(?:[A-Z][a-z]+ )?\d{4}(?: – \d{4})?$/ })
}

/** The calendar's title, a button that goes from the days to the months to the years. */
function title(page: Page) {
  return calendar(page).getByRole('button', { name: /choose (month and )?year$/ })
}

/** A month or year in the calendar, named "September 2025" or "2025". */
function cell(page: Page, name: string) {
  return calendar(page).getByRole('gridcell', { name, exact: true })
}

/** The twelve years shown with `year`: a block ending `latest`'s year or 12k before. */
function yearsShown(year: number, latest: number): string {
  const last = latest - 12 * Math.floor((latest - year) / 12)
  return `${last - 11} – ${last}`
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

/**
 * ADR-0057 decision 9 with ADR-0058 decision 1: a date field starts on today, and
 * nothing beside it says so: the date and its weekday do. (The closed calendar's Today,
 * ADR-0066, is not shown.)
 */
test('starts on today, with nothing beside it', async ({ page, request }) => {
  const now = await today(request)
  await fromABalance(page)

  await expect(atTheEndOf(page)).toHaveValue(dateLabel(now))
  await expect(
    form(page).getByText('Today', { exact: true }).filter({ visible: true }),
  ).toHaveCount(0)
})

/** ADR-0058 decision 1: no "Yesterday" either, and the input keeps its width. */
test('reads "yesterday" without naming it or moving', async ({ page, request }) => {
  const now = await today(request)
  await fromABalance(page)
  const before = (await atTheEndOf(page).boundingBox())!

  await atTheEndOf(page).fill('yesterday')
  await atTheEndOf(page).press('Tab')

  await expect(atTheEndOf(page)).toHaveValue(dateLabel(addDays(now, -1)))
  await expect(form(page).getByText('Yesterday', { exact: true })).toHaveCount(0)
  const after = (await atTheEndOf(page).boundingBox())!
  expect(after.width).toBe(before.width)
  expect(after.x).toBe(before.x)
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
  // Focus moves to the day once the calendar is open, a task after the click.
  await expect(day(page, '2025-09-15')).toBeFocused()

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
 * ADR-0058 decision 5: an account opens today at the latest, so the calendar of "Opened
 * on" stops at today like every other.
 */
test('stops the calendar of "Opened on" at today', async ({ page, request }) => {
  const now = await today(request)
  const tomorrow = addDays(now, 1)
  await fromItsOpeningDay(page)

  await chooseDate(page).click()

  await expect(day(page, now)).not.toHaveAttribute('aria-disabled', 'true')
  if (sameMonth(now, tomorrow)) {
    await expect(day(page, tomorrow)).toHaveAttribute('aria-disabled', 'true')
  } else {
    await expect(calendar(page).getByRole('button', { name: 'Next month' })).toBeDisabled()
  }
})

// --- Months and years ----------------------------------------------------------------

/**
 * ADR-0058 decision 2: the title goes from the days to the twelve months of the year,
 * and from the months to twelve years. Choosing a year shows its months, choosing a
 * month its days.
 */
test('chooses the year and the month from the title, then the day', async ({ page, request }) => {
  const latest = Number((await today(request)).slice(0, 4))
  await fromABalance(page)
  await atTheEndOf(page).fill('15.9.2025')
  await chooseDate(page).click()

  await expect(title(page)).toHaveText('September 2025')
  await title(page).click()

  await expect(calendar(page)).toHaveAccessibleName('2025')
  await expect(calendar(page).getByRole('gridcell')).toHaveCount(12)
  await expect(cell(page, 'January 2025')).toBeVisible()
  await expect(cell(page, 'December 2025')).toBeVisible()

  await title(page).click()

  await expect(calendar(page)).toHaveAccessibleName(yearsShown(2025, latest))
  await expect(calendar(page).getByRole('gridcell')).toHaveCount(12)

  await calendar(page).getByRole('button', { name: 'Previous years' }).click()
  await expect(calendar(page)).toHaveAccessibleName(yearsShown(2025 - 12, latest))
  await calendar(page).getByRole('button', { name: 'Next years' }).click()

  await cell(page, '2019').click()

  await expect(calendar(page)).toHaveAccessibleName('2019')
  await calendar(page).getByRole('button', { name: 'Previous year' }).click()
  await expect(calendar(page)).toHaveAccessibleName('2018')
  await calendar(page).getByRole('button', { name: 'Next year' }).click()

  await cell(page, 'March 2019').click()

  await expect(calendar(page)).toHaveAccessibleName('March 2019')
  await day(page, '2019-03-14').click()

  await expect(calendar(page)).toHaveCount(0)
  await expect(atTheEndOf(page)).toHaveValue('Thu 14 Mar 2019')
})

/**
 * ADR-0058 decision 2: months and years that start after the latest date are disabled,
 * and so is "Next" when what it would show starts after it.
 */
test('disables the months and years after today', async ({ page, request }) => {
  const now = await today(request)
  const year = now.slice(0, 4)
  const month = Number(now.slice(5, 7))
  await fromABalance(page)
  await chooseDate(page).click()

  await title(page).click()

  await expect(calendar(page)).toHaveAccessibleName(year)
  await expect(calendar(page).getByRole('button', { name: 'Next year' })).toBeDisabled()
  await expect(cell(page, monthTitle(now))).not.toHaveAttribute('aria-disabled', 'true')
  if (month < 12) {
    const next = monthTitle(`${year}-${String(month + 1).padStart(2, '0')}-01`)
    await expect(cell(page, next)).toHaveAttribute('aria-disabled', 'true')
  }

  await title(page).click()

  await expect(cell(page, year)).not.toHaveAttribute('aria-disabled', 'true')
  await expect(calendar(page).getByRole('button', { name: 'Next years' })).toBeDisabled()
})

/**
 * ADR-0058 decision 2 and components.md, Provide: in the months the arrow keys move
 * between them, three to a row, and Enter chooses; the day of the month is kept. Shift
 * with Page Up moves the days by a year (WAI-ARIA date picker).
 */
test('moves through the months with the keyboard and chooses with Enter', async ({ page }) => {
  await fromABalance(page)
  await atTheEndOf(page).fill('15.9.2025')
  await chooseDate(page).click()
  await title(page).click()

  await expect(cell(page, 'September 2025')).toBeFocused()

  await page.keyboard.press('ArrowLeft')
  await expect(cell(page, 'August 2025')).toBeFocused()

  await page.keyboard.press('ArrowUp')
  await expect(cell(page, 'May 2025')).toBeFocused()

  await page.keyboard.press('Enter')

  await expect(calendar(page)).toHaveAccessibleName('May 2025')
  await expect(day(page, '2025-05-15')).toBeFocused()

  await page.keyboard.press('Shift+PageUp')

  await expect(calendar(page)).toHaveAccessibleName('May 2024')
  await expect(day(page, '2024-05-15')).toBeFocused()
})

// --- Placement -----------------------------------------------------------------------

/**
 * ADR-0058 decision 3 and ADR-0008: the calendar opens below the field or above it,
 * whichever it fits, and stays in the window, on desktop and at phone width, for a field
 * high in the dialog and one low in it.
 */
test('keeps the calendar in the window, clear of the field', async ({ page }) => {
  const viewport = page.viewportSize()!

  for (const [open, field] of [
    [fromABalance, atTheEndOf],
    [fromItsOpeningDay, openedOn],
  ] as const) {
    await open(page)
    await chooseDate(page).click()
    await expect(calendar(page)).toBeVisible()

    const input = (await field(page).boundingBox())!
    const box = (await calendar(page).boundingBox())!
    expect(box.x).toBeGreaterThanOrEqual(0)
    expect(box.y).toBeGreaterThanOrEqual(0)
    expect(box.x + box.width).toBeLessThanOrEqual(viewport.width)
    expect(box.y + box.height).toBeLessThanOrEqual(viewport.height)
    const below = box.y >= input.y + input.height
    const above = box.y + box.height <= input.y
    expect(below || above).toBe(true)

    await page.keyboard.press('Escape')
  }
})

// --- Opening on what the field holds, and Today ------------------------------------

/**
 * ADR-0066, decision 5, with ADR-0068, decision 1: Today, in the top row of a date
 * field's calendar too, shows today's month and puts the focus on today, without
 * choosing it; it is disabled while that is already so.
 */
test("goes back to today's month with Today, without choosing it", async ({ page, request }) => {
  const now = await today(request)
  await fromABalance(page)
  await atTheEndOf(page).fill('30.9.2025')
  await chooseDate(page).click()
  const todayButton = calendar(page).getByRole('button', { name: 'Today' })
  await expect(todayButton).toBeEnabled()
  const link = (await todayButton.boundingBox())!
  expect(link.y + link.height).toBeLessThanOrEqual((await title(page).boundingBox())!.y)

  await todayButton.click()

  await expect(calendar(page)).toHaveAccessibleName(monthTitle(now))
  await expect(day(page, now)).toBeFocused()
  await expect(day(page, now)).not.toHaveAttribute('aria-selected', 'true')
  await expect(todayButton).toBeDisabled()
  await expect(atTheEndOf(page)).toHaveValue('Tue 30 Sep 2025')
})

// --- Touch ---------------------------------------------------------------------------

test.describe('with a coarse pointer', () => {
  test.use({ hasTouch: true })

  /** ADR-0066, decision 1: the same calendar opens on every device, and no system picker. */
  test('opens the same calendar, and no date input behind the button', async ({ page }) => {
    await fromABalance(page)
    await atTheEndOf(page).fill('30.9.2025')

    await chooseDate(page).click()

    await expect(calendar(page)).toHaveAccessibleName('September 2025')
    await expect(form(page).locator('input[type="date"]')).toHaveCount(0)
    await day(page, '2025-09-15').click()
    await expect(atTheEndOf(page)).toHaveValue('Mon 15 Sep 2025')
  })

  /**
   * ADR-0066, decision 1: with a coarse pointer the days are at least control-lg (44px)
   * tall and wide, and the calendar stays in the window.
   */
  test('gives every day a touch-sized target, within the window', async ({ page }) => {
    const viewport = page.viewportSize()!
    await fromABalance(page)
    await chooseDate(page).click()

    const box = (await calendar(page).boundingBox())!
    expect(box.x).toBeGreaterThanOrEqual(0)
    expect(box.x + box.width).toBeLessThanOrEqual(viewport.width)
    for (const cell of await calendar(page).getByRole('gridcell').filter({ hasText: /\d/ }).all()) {
      const target = (await cell.boundingBox())!
      expect(target.height).toBeGreaterThanOrEqual(44)
      expect(target.width).toBeGreaterThanOrEqual(44 - 0.5)
    }
  })
})
