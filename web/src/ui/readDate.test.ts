// The date field's grammar (ADR-0057; docs/design/components.md, Date field): typed text
// and the field's latest date in, a date, an interval of dates or the reason it cannot be
// read out. Day before month, English names, a missing year read as the most recent
// occurrence on or before the latest date, and nothing guessed. The properties run over
// every day of a range rather than a random sample: the grammar is small and fast, so
// all of them is cheap, and JavaScript's Date in UTC is the independent oracle.
import { describe, expect, it } from 'vitest'
import {
  dateLabel,
  intervalLabel,
  intervalLength,
  intervalStep,
  readDate,
  readingText,
  type DateReading,
} from './readDate'

/** Tuesday 15 December 2026: the latest date in the examples, as today. */
const latest = '2026-12-15'

const date = (value: string): DateReading => ({ kind: 'date', date: value })
const interval = (start: string, end: string): DateReading => ({ kind: 'interval', start, end })
const rejected = (reason: string, suggestions: { label: string; text: string }[] = []) => ({
  kind: 'rejected',
  reason,
  suggestions,
})
const unreadable = (text: string) => rejected(`Can't read “${text}” as a date. Try 30.9 or 30 Sep.`)

/** Reads in a date field with the latest date above. */
const read = (text: string) => readDate(text, latest)
/** Reads in an interval field with the latest date above. */
const readInterval = (text: string) => readDate(text, latest, 'interval')

// --- Oracle -------------------------------------------------------------------------

const DAY = 24 * 60 * 60 * 1000
const toTime = (value: string) => Date.parse(`${value}T00:00:00Z`)
const fromTime = (time: number) => new Date(time).toISOString().slice(0, 10)
const addDays = (value: string, days: number) => fromTime(toTime(value) + days * DAY)
const weekday = (value: string) => new Date(toTime(value)).getUTCDay()
const parts = (value: string) => value.split('-').map(Number) as [number, number, number]
const exists = (year: number, month: number, day: number) => {
  const time = Date.UTC(year, month - 1, day)
  const back = new Date(time)
  return (
    back.getUTCFullYear() === year && back.getUTCMonth() === month - 1 && back.getUTCDate() === day
  )
}
const iso = (year: number, month: number, day: number) =>
  `${String(year).padStart(4, '0')}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`

/** Every day from `first` to `last`, both `YYYY-MM-DD`, every `step` days. */
function* days(first: string, last: string, step = 1) {
  for (let time = toTime(first); time <= toTime(last); time += step * DAY) yield fromTime(time)
}

// --- Labels -------------------------------------------------------------------------

describe('labels', () => {
  /** docs/design/README.md, Voice and copy: "Tue 20 Oct 2026" in controls. */
  it('shows a date with its weekday, day, month and year', () => {
    expect(dateLabel('2026-12-15')).toBe('Tue 15 Dec 2026')
    expect(dateLabel('2026-09-30')).toBe('Wed 30 Sep 2026')
    expect(dateLabel('1999-01-01')).toBe('Fri 1 Jan 1999')
  })

  it('shows an interval with the year once when both ends share it', () => {
    expect(intervalLabel('2026-10-01', '2026-10-31')).toBe('Thu 1 Oct – Sat 31 Oct 2026')
    expect(intervalLabel('2025-12-01', '2026-01-15')).toBe('Mon 1 Dec 2025 – Thu 15 Jan 2026')
  })

  it('shows an interval of one day as that day', () => {
    expect(intervalLabel('2026-10-14', '2026-10-14')).toBe('Wed 14 Oct 2026')
  })

  /** S-006: from 1 to 31 October includes the 31st, so both ends count. */
  it('counts both ends in the length of an interval', () => {
    expect(intervalLength('2026-10-01', '2026-10-31')).toBe('31 days')
    expect(intervalLength('2026-10-14', '2026-10-14')).toBe('1 day')
    expect(intervalLength('2025-01-01', '2025-12-31')).toBe('365 days')
  })

  /** components.md, Date field: the reading below the field while typing. */
  it('reads back a reading as the line below the field', () => {
    expect(readingText(date('2026-09-30'))).toBe('Wed 30 Sep 2026')
    expect(readingText(interval('2026-10-01', '2026-10-31'))).toBe(
      'Thu 1 Oct – Sat 31 Oct 2026 · 31 days',
    )
    expect(readingText({ kind: 'empty' })).toBeNull()
    expect(readingText(unreadable('xyz') as DateReading)).toBeNull()
  })
})

// --- Dates --------------------------------------------------------------------------

describe('readDate, empty', () => {
  it('reads nothing typed as empty, not as a mistake', () => {
    expect(read('')).toEqual({ kind: 'empty' })
    expect(read('   ')).toEqual({ kind: 'empty' })
    expect(readInterval('')).toEqual({ kind: 'empty' })
  })
})

describe('readDate, numbers', () => {
  /** ADR-0057 decision 3: day before month, whatever the separator. */
  it('reads day before month with any separator and no leading zeros', () => {
    for (const text of ['30.9', '30/9', '30-9', '30 9', '30.09', ' 30.9 ']) {
      expect(read(text), text).toEqual(date('2026-09-30'))
    }
    expect(read('01.09')).toEqual(date('2026-09-01'))
    expect(read('1.9')).toEqual(date('2026-09-01'))
  })

  it('reads a year after the month, in two or four digits', () => {
    expect(read('30.9.25')).toEqual(date('2025-09-30'))
    expect(read('30.9.2025')).toEqual(date('2025-09-30'))
    expect(read('30/09/2025')).toEqual(date('2025-09-30'))
  })

  /** ADR-0057 decision 3: a four-digit year in front is ISO. */
  it('reads a four-digit year in front as year, month, day', () => {
    expect(read('2026-09-30')).toEqual(date('2026-09-30'))
    expect(read('2026-9-30')).toEqual(date('2026-09-30'))
    expect(read('2026/09/30')).toEqual(date('2026-09-30'))
  })

  /**
   * ADR-0057 decision 4: a missing year is the most recent occurrence on or before the
   * latest date. Today is today; tomorrow's day and month are last year's.
   */
  it('reads a date without a year as its most recent occurrence', () => {
    expect(read('15.12')).toEqual(date('2026-12-15'))
    expect(read('16.12')).toEqual(date('2025-12-16'))
    expect(read('30.12')).toEqual(date('2025-12-30'))
    expect(read('1.1')).toEqual(date('2026-01-01'))
  })

  /** The same rule finds the most recent 29 February. */
  it('reads 29 February without a year as the most recent leap day', () => {
    expect(read('29.2')).toEqual(date('2024-02-29'))
    expect(read('29.2.24')).toEqual(date('2024-02-29'))
  })

  /**
   * ADR-0057 decision 4: a two-digit year is the most recent year ending in those digits
   * whose date is on or before the latest date, so a date just after today with this
   * year's digits is a century back. The reading shows it before anything is saved.
   */
  it('reads a two-digit year as the most recent year it can be', () => {
    expect(read('15.12.26')).toEqual(date('2026-12-15'))
    expect(read('16.12.26')).toEqual(date('1926-12-16'))
    expect(read('1.1.99')).toEqual(date('1999-01-01'))
    expect(read('1.1.00')).toEqual(date('2000-01-01'))
  })

  /**
   * ADR-0057 decision 10: a full date after the latest date is read as typed; that it is
   * after today is the API's answer, not the field's.
   */
  it('reads a full date after the latest date as typed', () => {
    expect(read('30.9.2027')).toEqual(date('2027-09-30'))
  })
})

describe('readDate, names', () => {
  /** ADR-0057 decision 3: English month names, three letters or more, any case. */
  it('reads a day and a month name in either order', () => {
    for (const text of ['30 sep', 'sep 30', '30 Sep', '30 SEPT', '30 september', '30sep']) {
      expect(read(text), text).toEqual(date('2026-09-30'))
    }
  })

  it('reads a year after a month name', () => {
    expect(read('30 september 2025')).toEqual(date('2025-09-30'))
    expect(read('30 sep 25')).toEqual(date('2025-09-30'))
    expect(read('Sep 30, 2025')).toEqual(date('2025-09-30'))
  })

  /** components.md: beside a month name, one or two digits are the day. */
  it('reads one or two digits beside a month name as the day', () => {
    expect(read('sep 25')).toEqual(date('2026-09-25'))
  })

  it('tells March from May and June from July by their third letter', () => {
    expect(read('mar 1')).toEqual(date('2026-03-01'))
    expect(read('may 1')).toEqual(date('2026-05-01'))
    expect(read('jun 1')).toEqual(date('2026-06-01'))
    expect(read('jul 1')).toEqual(date('2026-07-01'))
  })

  it('does not read fewer than three letters, or letters no name starts with', () => {
    expect(read('ma 1')).toEqual(unreadable('ma 1'))
    expect(read('se 30')).toEqual(unreadable('se 30'))
    expect(read('sepx 30')).toEqual(unreadable('sepx 30'))
  })
})

describe('readDate, words', () => {
  it('reads today, yesterday and tomorrow, in any case', () => {
    expect(read('today')).toEqual(date('2026-12-15'))
    expect(read('Yesterday')).toEqual(date('2026-12-14'))
    expect(read('TOMORROW')).toEqual(date('2026-12-16'))
  })

  /** ADR-0057 decision 4: a weekday is its most recent occurrence, today included. */
  it('reads a weekday as its most recent occurrence', () => {
    for (const text of ['fri', 'friday', 'Fri', 'FRIDAY']) {
      expect(read(text), text).toEqual(date('2026-12-11'))
    }
    expect(read('tue')).toEqual(date('2026-12-15'))
    expect(read('mon')).toEqual(date('2026-12-14'))
    expect(read('wed')).toEqual(date('2026-12-09'))
    expect(read('thurs')).toEqual(date('2026-12-10'))
  })

  /** ADR-0057 decision 5: "last Friday" means two things in everyday English. */
  it('asks for the weekday alone instead of reading "last"', () => {
    expect(read('last fri')).toEqual(rejected('Type just the weekday: fri.'))
    expect(read('Last Friday')).toEqual(rejected('Type just the weekday: friday.'))
  })

  it('does not read relative words beyond today, yesterday and tomorrow', () => {
    for (const text of ['this month', 'last month', '3 days ago', 'we']) {
      expect(read(text), text).toEqual(unreadable(text))
    }
  })

  /**
   * The field's own text after leaving it starts with the weekday, so a weekday before a
   * date is read and checked against it, never used to pick another date.
   */
  it('checks a weekday given with a date', () => {
    expect(read('Tue 15 Dec 2026')).toEqual(date('2026-12-15'))
    expect(read('tuesday 15.12.2026')).toEqual(date('2026-12-15'))
    expect(read('fri 11.12')).toEqual(date('2026-12-11'))
    expect(read('Mon 15 Dec 2026')).toEqual(rejected('15 Dec 2026 is a Tuesday.'))
    expect(read('thu 11.12')).toEqual(rejected('11 Dec 2026 is a Friday.'))
  })
})

describe('readDate, rejections', () => {
  it('says what it cannot read, and what to type instead', () => {
    expect(read('xyz')).toEqual(unreadable('xyz'))
    expect(read('15')).toEqual(unreadable('15'))
    expect(read('30.9.2025.1')).toEqual(unreadable('30.9.2025.1'))
  })

  /** ADR-0057 decision 5: a date that does not exist is rejected, not rolled over. */
  it('rejects a day the month does not have instead of rolling over', () => {
    expect(read('31.9')).toEqual(rejected('September has 30 days.'))
    expect(read('31 jun')).toEqual(rejected('June has 30 days.'))
    expect(read('31.9.2025')).toEqual(rejected('September has 30 days.'))
    expect(read('29.2.25')).toEqual(rejected('February 2025 has 28 days.'))
    expect(read('30.2.2024')).toEqual(rejected('February 2024 has 29 days.'))
    expect(read('30.2')).toEqual(rejected('February has 28 or 29 days.'))
  })

  it('rejects days and months that no calendar has', () => {
    expect(read('32.1')).toEqual(rejected('No month has 32 days.'))
    expect(read('0.1')).toEqual(rejected('Days start at 1.'))
    expect(read('30.13')).toEqual(rejected('There are only 12 months.'))
    expect(read('30.0')).toEqual(rejected('Months start at 1.'))
  })

  /** components.md: a month without a day in a date field. */
  it('asks for a day when a date field is given a month or a year', () => {
    expect(read('sep')).toEqual(rejected('Add a day, e.g. 15 Sep.'))
    expect(read('oct 2025')).toEqual(rejected('Add a day, e.g. 15 Oct 2025.'))
    expect(read('2025')).toEqual(rejected('Add a day and month, e.g. 30 Sep 2025.'))
  })

  it('asks for one date when a date field is given two', () => {
    expect(read('1.10 to 15.10')).toEqual(rejected('Enter one date, not two.'))
  })
})

// --- Intervals ----------------------------------------------------------------------

describe('readDate, intervals', () => {
  /** ADR-0057 decision 6: one date is one day. */
  it('reads one date as an interval of that day', () => {
    expect(readInterval('14.10')).toEqual(interval('2026-10-14', '2026-10-14'))
    expect(readInterval('30-9')).toEqual(interval('2026-09-30', '2026-09-30'))
  })

  /** A month is the whole month; without a year, the most recent one that has ended. */
  it('reads a month as the whole month', () => {
    expect(readInterval('oct')).toEqual(interval('2026-10-01', '2026-10-31'))
    expect(readInterval('nov')).toEqual(interval('2026-11-01', '2026-11-30'))
    expect(readInterval('jan')).toEqual(interval('2026-01-01', '2026-01-31'))
    expect(readInterval('october 2025')).toEqual(interval('2025-10-01', '2025-10-31'))
    expect(readInterval('feb 2024')).toEqual(interval('2024-02-01', '2024-02-29'))
  })

  /** GOV.UK Design System, Dates: approximate dates such as "December 2017". */
  it('reads a year alone as the whole year', () => {
    expect(readInterval('2025')).toEqual(interval('2025-01-01', '2025-12-31'))
  })

  it('reads two dates joined by "to", a dash, or a hyphen with spaces', () => {
    for (const text of [
      '1.10 to 15.10',
      '1.10 – 15.10',
      '1.10–15.10',
      '1.10 - 15.10',
      '1.10 — 15.10',
    ]) {
      expect(readInterval(text), text).toEqual(interval('2026-10-01', '2026-10-15'))
    }
    expect(readInterval('2026-10-01 - 2026-10-15')).toEqual(interval('2026-10-01', '2026-10-15'))
  })

  it('takes what one end leaves out from the other', () => {
    expect(readInterval('1 to 15 oct')).toEqual(interval('2026-10-01', '2026-10-15'))
    expect(readInterval('1.10 to 15')).toEqual(interval('2026-10-01', '2026-10-15'))
    expect(readInterval('1 oct to 15 oct 2025')).toEqual(interval('2025-10-01', '2025-10-15'))
  })

  /**
   * A start without a year takes the end's year, like any other part it leaves out. An
   * interval across the new year needs the start's year typed; without it, it ends
   * before it starts, as a start typed after its end does. Reading it across the year
   * instead would read "15.10 to 1.10" as 352 days without a word.
   */
  it("reads a start without a year in the end's year", () => {
    expect(readInterval('1.12.25 to 15.1')).toEqual(interval('2025-12-01', '2026-01-15'))
    expect(readInterval('1.12 to 15.1')).toEqual(rejected('It ends before it starts.'))
    expect(readInterval('mon to fri')).toEqual(interval('2026-12-07', '2026-12-11'))
    expect(readInterval('yesterday to today')).toEqual(interval('2026-12-14', '2026-12-15'))
  })

  /** A month as the start is its first day and as the end its last. */
  it('reads months as ends from the first day of one to the last of the other', () => {
    expect(readInterval('sep to nov')).toEqual(interval('2026-09-01', '2026-11-30'))
  })

  it('reads its own text back', () => {
    expect(readInterval('Thu 1 Oct – Sat 31 Oct 2026')).toEqual(
      interval('2026-10-01', '2026-10-31'),
    )
    expect(readInterval('Mon 1 Dec 2025 – Thu 15 Jan 2026')).toEqual(
      interval('2025-12-01', '2026-01-15'),
    )
  })

  it('rejects an interval that ends before it starts', () => {
    expect(readInterval('15.10 to 1.10')).toEqual(rejected('It ends before it starts.'))
  })

  it('says which end it cannot read', () => {
    expect(readInterval('1.10 to xyz')).toEqual(unreadable('xyz'))
  })

  /**
   * ADR-0057 decision 6: the month still running is ambiguous as a whole month. Both
   * readings are offered, each as the text it fills the field with.
   */
  it('offers this month so far or last year’s for the month still running', () => {
    expect(readInterval('dec')).toEqual(
      rejected("December isn't over yet: 1 Dec to 15 Dec, or Dec 2025?", [
        { label: '1 Dec to 15 Dec', text: 'Tue 1 Dec – Tue 15 Dec 2026' },
        { label: 'Dec 2025', text: 'Mon 1 Dec – Wed 31 Dec 2025' },
      ]),
    )
  })

  it('offers this month so far alone when the year was typed', () => {
    expect(readInterval('dec 2026')).toEqual(
      rejected("December 2026 isn't over yet: 1 Dec to 15 Dec?", [
        { label: '1 Dec to 15 Dec', text: 'Tue 1 Dec – Tue 15 Dec 2026' },
      ]),
    )
  })

  it('offers the year so far for the year still running', () => {
    expect(readInterval('2026')).toEqual(
      rejected("2026 isn't over yet: 1 Jan to 15 Dec?", [
        { label: '1 Jan to 15 Dec', text: 'Thu 1 Jan – Tue 15 Dec 2026' },
      ]),
    )
  })

  it('offers the first day alone on the first day of the month', () => {
    expect(readDate('dec', '2026-12-01', 'interval')).toEqual(
      rejected("December isn't over yet: 1 Dec, or Dec 2025?", [
        { label: '1 Dec', text: 'Tue 1 Dec 2026' },
        { label: 'Dec 2025', text: 'Mon 1 Dec – Wed 31 Dec 2025' },
      ]),
    )
  })
})

// --- Properties ---------------------------------------------------------------------

describe('readDate, properties', () => {
  /** components.md: what the field shows after leaving it reads back as the same date. */
  it('reads every date’s label back as that date', () => {
    for (const day of days('1950-01-01', '2030-12-31')) {
      expect(readDate(dateLabel(day), latest), day).toEqual(date(day))
    }
  })

  it('reads every interval’s label back as that interval', () => {
    for (const start of days('2024-01-01', '2026-12-31', 3)) {
      for (const length of [0, 1, 30, 59, 400]) {
        const end = addDays(start, length)
        expect(readDate(intervalLabel(start, end), latest, 'interval'), `${start} ${end}`).toEqual(
          interval(start, end),
        )
      }
    }
  })

  /**
   * ADR-0057 decision 4, for every day and month and many latest dates: on or before the
   * latest date, and the next occurrence after it is past the latest date.
   */
  it('reads every day and month as the most recent occurrence', () => {
    for (const last of ['2026-12-15', '2024-02-29', '2025-01-01', '2028-02-28']) {
      for (let month = 1; month <= 12; month++) {
        for (let day = 1; day <= 31; day++) {
          const reading = readDate(`${day}.${month}`, last)
          if (!exists(2024, month, day)) {
            expect(reading.kind, `${day}.${month}`).toBe('rejected')
            continue
          }
          expect(reading.kind, `${day}.${month} before ${last}`).toBe('date')
          const found = (reading as { date: string }).date
          const [year, foundMonth, foundDay] = parts(found)
          expect([foundMonth, foundDay]).toEqual([month, day])
          expect(found <= last, `${found} after ${last}`).toBe(true)
          let next = year + 1
          while (!exists(next, month, day)) next++
          expect(iso(next, month, day) > last, `${iso(next, month, day)} not after ${last}`).toBe(
            true,
          )
        }
      }
    }
  })

  it('reads every weekday as a day of the last week, today included', () => {
    const names = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat']
    for (const last of days('2024-01-01', '2026-12-31')) {
      for (const [index, name] of names.entries()) {
        const reading = readDate(name, last)
        expect(reading.kind, `${name} before ${last}`).toBe('date')
        const found = (reading as { date: string }).date
        expect(weekday(found)).toBe(index)
        expect(found <= last && found > addDays(last, -7), `${found} for ${last}`).toBe(true)
      }
    }
  })

  it('reads every two-digit year as the most recent year it can be', () => {
    for (const last of ['2026-12-15', '2000-01-01', '2099-12-31']) {
      for (let yy = 0; yy < 100; yy++) {
        const text = `1.1.${String(yy).padStart(2, '0')}`
        const reading = readDate(text, last)
        expect(reading.kind, text).toBe('date')
        const [year] = parts((reading as { date: string }).date)
        expect(year % 100).toBe(yy)
        expect(iso(year, 1, 1) <= last).toBe(true)
        expect(iso(year + 100, 1, 1) > last).toBe(true)
      }
    }
  })

  /** Each reading offered for the month still running fills the field with an interval. */
  it('offers only readings that read back as intervals ending by the latest date', () => {
    const months = [
      'jan',
      'feb',
      'mar',
      'apr',
      'may',
      'jun',
      'jul',
      'aug',
      'sep',
      'oct',
      'nov',
      'dec',
    ]
    for (const last of days('2025-01-01', '2026-12-31')) {
      const [year, month, day] = parts(last)
      const reading = readDate(months[month - 1]!, last, 'interval')
      // On its last day the month has ended: it is the whole month, nothing to ask.
      if (!exists(year, month, day + 1)) {
        expect(reading, last).toEqual(interval(iso(year, month, 1), last))
        continue
      }
      expect(reading.kind, last).toBe('rejected')
      const { suggestions } = reading as { suggestions: { text: string }[] }
      expect(suggestions.length).toBeGreaterThan(0)
      for (const suggestion of suggestions) {
        const back = readDate(suggestion.text, last, 'interval')
        expect(back.kind, suggestion.text).toBe('interval')
        expect((back as { end: string }).end <= last).toBe(true)
      }
    }
  })
})

describe('readDate, an interval picked in two steps', () => {
  /**
   * ADR-0064, decision 4: in an interval field, a start followed by a joining word and
   * nothing after it is that one day, so stopping after the start records a date.
   */
  it('reads a start with nothing after its joining word as that day', () => {
    expect(readInterval('1.10 to')).toEqual(interval('2026-10-01', '2026-10-01'))
    expect(readInterval('1.10 to ')).toEqual(interval('2026-10-01', '2026-10-01'))
    expect(readInterval('Thu 1 Oct 2026 to ')).toEqual(interval('2026-10-01', '2026-10-01'))
    expect(readInterval('1.10 –')).toEqual(interval('2026-10-01', '2026-10-01'))
    expect(readInterval('1 oct TO')).toEqual(interval('2026-10-01', '2026-10-01'))
  })

  /** What the start cannot be is still said: the start is read as any date is. */
  it('rejects a start it cannot read, with or without its joining word', () => {
    expect(readInterval('31.9 to')).toEqual(rejected('September has 30 days.'))
    expect(readInterval('xyz to')).toEqual(unreadable('xyz'))
  })
})

describe('intervalStep', () => {
  /**
   * ADR-0064, decision 3: what the field holds decides the step. A start followed by a
   * joining word and nothing after it is the end step; anything else is the start step.
   */
  it('is the end step after a start and its joining word', () => {
    expect(intervalStep('Thu 1 Oct 2026 to ')).toBe('end')
    expect(intervalStep('Thu 1 Oct 2026 to')).toBe('end')
    expect(intervalStep('1.10 –')).toBe('end')
    expect(intervalStep('1.10 - ')).toBe('end')
  })

  it('is the start step for nothing, one date, an interval or a period', () => {
    expect(intervalStep('')).toBe('start')
    expect(intervalStep('Thu 1 Oct 2026')).toBe('start')
    expect(intervalStep('1.10 to 31.10')).toBe('start')
    expect(intervalStep('Thu 1 Oct – Sat 31 Oct 2026')).toBe('start')
    expect(intervalStep('oct')).toBe('start')
    // "to" alone is no start.
    expect(intervalStep('to')).toBe('start')
  })
})
