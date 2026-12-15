// docs/design/components.md, Date field, and ADR-0058 decisions 2 and 3: where the
// calendar sits, how wide it is, and which twelve years it shows.
import { describe, expect, it } from 'vitest'
import { calendarPlace, calendarWidth, yearsFrom } from './calendar'

const window = { width: 1280, height: 720 }
const gap = 4
const margin = 8

/** A field 40px tall whose top is at `top`, 320px wide from the left at 100. */
function field(top: number) {
  return { top, bottom: top + 40, left: 100, width: 320 }
}

describe('calendarPlace', () => {
  /** ADR-0058 decision 3: below the field if it fits there. */
  it('puts the calendar below the field where it fits', () => {
    expect(calendarPlace(field(100), { width: 320, height: 300 }, window, gap, margin)).toEqual({
      top: 144,
      left: 100,
    })
  })

  it('puts it below when it just fits, with the margin to spare', () => {
    // 368 + 4 + 340 = 712 = 720 - 8.
    expect(calendarPlace(field(328), { width: 320, height: 340 }, window, gap, margin).top).toBe(
      372,
    )
  })

  /** Above the field if it does not fit below. */
  it('puts it above the field where it does not fit below', () => {
    expect(calendarPlace(field(500), { width: 320, height: 300 }, window, gap, margin)).toEqual({
      top: 196,
      left: 100,
    })
  })

  /** Moved into the window if it fits neither below nor above. */
  it('moves it into the window where it fits neither', () => {
    expect(calendarPlace(field(200), { width: 320, height: 500 }, window, gap, margin).top).toBe(
      212,
    )
  })

  it('keeps its top in the window when it is taller than the window', () => {
    expect(calendarPlace(field(200), { width: 320, height: 800 }, window, gap, margin).top).toBe(
      margin,
    )
  })

  it('keeps it in the window sideways', () => {
    const phone = { width: 360, height: 740 }
    expect(
      calendarPlace(
        { top: 100, bottom: 140, left: 120, width: 200 },
        { width: 256, height: 300 },
        phone,
        gap,
        margin,
      ).left,
    ).toBe(96)
    expect(
      calendarPlace(
        { top: 100, bottom: 140, left: 2, width: 200 },
        { width: 256, height: 300 },
        phone,
        gap,
        margin,
      ).left,
    ).toBe(margin)
  })
})

describe('calendarWidth', () => {
  /** components.md: at least 16rem wide, the field's width if wider, within the window. */
  it("is the field's width, at least the minimum, at most the window less its margins", () => {
    expect(calendarWidth(200, 256, 1280, margin)).toBe(256)
    expect(calendarWidth(344, 256, 1280, margin)).toBe(344)
    expect(calendarWidth(344, 256, 300, margin)).toBe(284)
  })
})

describe('yearsFrom', () => {
  /**
   * ADR-0058 decision 2 and components.md: twelve years, ending with the latest date's
   * year when that is among them; paging by twelve keeps the same blocks.
   */
  it('gives the first of the twelve years shown for a year', () => {
    expect(yearsFrom(2026, 2026)).toBe(2015)
    expect(yearsFrom(2019, 2026)).toBe(2015)
    expect(yearsFrom(2015, 2026)).toBe(2015)
    expect(yearsFrom(2014, 2026)).toBe(2003)
    expect(yearsFrom(2003, 2026)).toBe(2003)
    expect(yearsFrom(1999, 2026)).toBe(1991)
  })

  it('always shows the year asked for, in a block that ends a multiple of twelve back', () => {
    for (let year = 1900; year <= 2026; year++) {
      const first = yearsFrom(year, 2026)
      expect(year).toBeGreaterThanOrEqual(first)
      expect(year).toBeLessThanOrEqual(first + 11)
      expect((2026 - (first + 11)) % 12).toBe(0)
    }
  })
})
