// The date field's grammar (ADR-0057; docs/design/components.md, Date field). Typed
// text and the field's latest date in; a date, an interval of dates, or the reason it
// cannot be read out. Day before month whatever the locale, English month and weekday
// names, a missing year read as the most recent occurrence on or before the latest
// date, and nothing guessed. Dates are civil dates as `YYYY-MM-DD`, worked out with
// whole numbers of days, so no time zone or clock is involved.

/** A date or an interval of dates the field can hold, or why it cannot. */
export type DateReading =
  | { kind: 'empty' }
  | { kind: 'date'; date: string }
  | { kind: 'interval'; start: string; end: string }
  | { kind: 'rejected'; reason: string; suggestions: Suggestion[] }

/** A reading offered for an ambiguous text: a button labelled `label` that fills in `text`. */
export interface Suggestion {
  label: string
  text: string
}

// --- Civil dates ----------------------------------------------------------------------

interface Civil {
  year: number
  month: number
  day: number
}

const monthNames = [
  'january',
  'february',
  'march',
  'april',
  'may',
  'june',
  'july',
  'august',
  'september',
  'october',
  'november',
  'december',
]
const weekdayNames = ['monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'sunday']

const short = (name: string) => name[0]!.toUpperCase() + name.slice(1, 3)
const title = (name: string) => name[0]!.toUpperCase() + name.slice(1)

const isLeap = (year: number) => (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0

function daysIn(year: number, month: number): number {
  return month === 2 ? (isLeap(year) ? 29 : 28) : [4, 6, 9, 11].includes(month) ? 30 : 31
}

/** Days since 1970-01-01 (Howard Hinnant's days_from_civil). */
function dayNumber({ year, month, day }: Civil): number {
  const y = month <= 2 ? year - 1 : year
  const era = Math.floor(y / 400)
  const yearOfEra = y - era * 400
  const dayOfYear = Math.floor((153 * (month + (month > 2 ? -3 : 9)) + 2) / 5) + day - 1
  const dayOfEra =
    yearOfEra * 365 + Math.floor(yearOfEra / 4) - Math.floor(yearOfEra / 100) + dayOfYear
  return era * 146097 + dayOfEra - 719468
}

/** The civil date `days` days after 1970-01-01 (civil_from_days). */
function fromDayNumber(days: number): Civil {
  const z = days + 719468
  const era = Math.floor(z / 146097)
  const dayOfEra = z - era * 146097
  const yearOfEra = Math.floor(
    (dayOfEra -
      Math.floor(dayOfEra / 1460) +
      Math.floor(dayOfEra / 36524) -
      Math.floor(dayOfEra / 146096)) /
      365,
  )
  const dayOfYear =
    dayOfEra - (365 * yearOfEra + Math.floor(yearOfEra / 4) - Math.floor(yearOfEra / 100))
  const mp = Math.floor((5 * dayOfYear + 2) / 153)
  const day = dayOfYear - Math.floor((153 * mp + 2) / 5) + 1
  const month = mp < 10 ? mp + 3 : mp - 9
  return { year: yearOfEra + era * 400 + (month <= 2 ? 1 : 0), month, day }
}

/** 0 for Monday to 6 for Sunday. */
const weekdayOf = (date: Civil) => (((dayNumber(date) + 3) % 7) + 7) % 7

const toIso = ({ year, month, day }: Civil) =>
  `${String(year).padStart(4, '0')}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`

function fromIso(value: string): Civil {
  const [year, month, day] = value.split('-').map(Number)
  return { year: year!, month: month!, day: day! }
}

const addDays = (date: Civil, days: number) => fromDayNumber(dayNumber(date) + days)
const compare = (a: Civil, b: Civil) => dayNumber(a) - dayNumber(b)
const lastOf = (year: number, month: number): Civil => ({ year, month, day: daysIn(year, month) })

// --- Labels ---------------------------------------------------------------------------

const dayMonth = (date: Civil) => `${date.day} ${short(monthNames[date.month - 1]!)}`
const weekdayDayMonth = (date: Civil) =>
  `${short(weekdayNames[weekdayOf(date)]!)} ${dayMonth(date)}`

/** "Tue 15 Dec 2026", as the field shows a date (docs/design/README.md, Voice and copy). */
export function dateLabel(date: string): string {
  const civil = fromIso(date)
  return `${weekdayDayMonth(civil)} ${civil.year}`
}

/** "Thu 1 Oct – Sat 31 Oct 2026", with both years when they differ; one day as that day. */
export function intervalLabel(start: string, end: string): string {
  if (start === end) return dateLabel(start)
  const from = fromIso(start)
  const to = fromIso(end)
  const first = from.year === to.year ? weekdayDayMonth(from) : dateLabel(start)
  return `${first} – ${dateLabel(end)}`
}

/** The days an interval covers, both ends counted: "31 days", "1 day". */
export function intervalLength(start: string, end: string): string {
  const days = dayNumber(fromIso(end)) - dayNumber(fromIso(start)) + 1
  return days === 1 ? '1 day' : `${days} days`
}

/** The line shown below the field while typing, or `null` when there is nothing to show. */
export function readingText(reading: DateReading): string | null {
  switch (reading.kind) {
    case 'date':
      return dateLabel(reading.date)
    case 'interval':
      return `${intervalLabel(reading.start, reading.end)} · ${intervalLength(reading.start, reading.end)}`
    default:
      return null
  }
}

// --- Reading one date -----------------------------------------------------------------

/** A year as typed: two digits are resolved later, four are taken as written. */
interface TypedYear {
  value: number
  digits: 2 | 4
}

/** One end of what was typed, before a missing month or year is filled in. */
type Part =
  | { kind: 'day'; day: number; month?: number; year?: TypedYear; weekday?: number }
  | { kind: 'relative'; offset: number }
  | { kind: 'weekday'; weekday: number }
  | { kind: 'month'; month: number; year?: number }
  | { kind: 'year'; year: number }

/** Why a part cannot be read; the whole text's own reason unless it says otherwise. */
type Failure = { reason: string } | 'unreadable'

const relativeWords: Record<string, number> = { today: 0, yesterday: -1, tomorrow: 1 }

/** The index of the name `word` is a prefix of, three letters or more, or -1. */
function nameIndex(word: string, names: string[]): number {
  if (word.length < 3) return -1
  return names.findIndex((name) => name.startsWith(word))
}

function parsePart(text: string): Part | Failure {
  if (!/^[\p{L}\d\s.,/-]*$/u.test(text)) return 'unreadable'
  const tokens = text.toLowerCase().match(/\d+|\p{L}+/gu) ?? []
  if (tokens.length === 0) return 'unreadable'

  if (tokens[0] === 'last' && tokens.length === 2 && nameIndex(tokens[1]!, weekdayNames) >= 0) {
    return { reason: `Type just the weekday: ${tokens[1]}.` }
  }
  if (tokens.length === 1 && tokens[0]! in relativeWords) {
    return { kind: 'relative', offset: relativeWords[tokens[0]!]! }
  }

  let weekday: number | undefined
  const first = tokens[0]!
  if (/^\p{L}/u.test(first) && nameIndex(first, weekdayNames) >= 0) {
    weekday = nameIndex(first, weekdayNames)
    tokens.shift()
    if (tokens.length === 0) return { kind: 'weekday', weekday }
  }

  const words = tokens.filter((token) => /^\p{L}/u.test(token))
  const numbers = tokens.filter((token) => /^\d/.test(token))
  if (words.length > 1) return 'unreadable'

  if (words.length === 1) {
    const month = nameIndex(words[0]!, monthNames) + 1
    if (month === 0) return 'unreadable'
    if (numbers.length === 0) return weekday === undefined ? { kind: 'month', month } : 'unreadable'
    if (numbers.length === 1) {
      const [only] = numbers as [string]
      if (only.length === 4) {
        return weekday === undefined ? { kind: 'month', month, year: Number(only) } : 'unreadable'
      }
      if (only.length > 2) return 'unreadable'
      return { kind: 'day', day: Number(only), month, weekday }
    }
    if (numbers.length === 2) {
      const [day, year] = numbers as [string, string]
      if (day.length > 2 || (year.length !== 2 && year.length !== 4)) return 'unreadable'
      return { kind: 'day', day: Number(day), month, year: typedYear(year), weekday }
    }
    return 'unreadable'
  }

  if (numbers.length === 1) {
    const [only] = numbers as [string]
    if (only.length === 4 && weekday === undefined) return { kind: 'year', year: Number(only) }
    if (only.length > 2) return 'unreadable'
    return { kind: 'day', day: Number(only), weekday }
  }
  if (numbers.length === 2) {
    const [day, month] = numbers as [string, string]
    if (day.length > 2 || month.length > 2) return 'unreadable'
    return { kind: 'day', day: Number(day), month: Number(month), weekday }
  }
  if (numbers.length === 3) {
    const [a, b, c] = numbers as [string, string, string]
    if (a.length === 4) {
      if (b.length > 2 || c.length > 2) return 'unreadable'
      return {
        kind: 'day',
        day: Number(c),
        month: Number(b),
        year: { value: Number(a), digits: 4 },
        weekday,
      }
    }
    if (a.length > 2 || b.length > 2 || (c.length !== 2 && c.length !== 4)) return 'unreadable'
    return { kind: 'day', day: Number(a), month: Number(b), year: typedYear(c), weekday }
  }
  return 'unreadable'
}

const typedYear = (digits: string): TypedYear => ({
  value: Number(digits),
  digits: digits.length === 2 ? 2 : 4,
})

/**
 * Why day and month cannot be a date, or `null`. February's length depends on the year,
 * so with a year it is left to the caller, which names that year.
 */
function impossible(day: number, month: number, withYear: boolean): string | null {
  if (month === 0) return 'Months start at 1.'
  if (month > 12) return 'There are only 12 months.'
  if (day === 0) return 'Days start at 1.'
  if (day > 31) return `No month has ${day} days.`
  if (month === 2) return day > 29 && !withYear ? 'February has 28 or 29 days.' : null
  if (day > daysIn(2024, month))
    return `${title(monthNames[month - 1]!)} has ${daysIn(2024, month)} days.`
  return null
}

/** The latest date with this day and month on or before `latest`. */
function latestOccurrence(day: number, month: number, latest: Civil): Civil {
  let year = latest.year
  if (
    compare({ year, month, day: Math.min(day, daysIn(year, month)) }, latest) > 0 ||
    day > daysIn(year, month)
  ) {
    year--
  }
  while (day > daysIn(year, month)) year--
  return { year, month, day }
}

/** The most recent year ending in two digits whose `month`/`day` is on or before `latest`. */
function twoDigitYear(digits: number, month: number, day: number, latest: Civil): number {
  let year = latest.year - ((((latest.year - digits) % 100) + 100) % 100)
  if (month > latest.month || (month === latest.month && day > latest.day)) {
    if (year === latest.year) year -= 100
  }
  return year
}

/** A day part with its month known, as a date; `latest` decides a missing year. */
function dayPart(
  part: { day: number; month: number; year?: TypedYear; weekday?: number },
  latest: Civil,
): Civil | { reason: string } {
  const { day, month } = part
  const reason = impossible(day, month, part.year !== undefined)
  if (reason) return { reason }
  let date: Civil
  if (part.year === undefined) {
    date = latestOccurrence(day, month, latest)
  } else {
    const year =
      part.year.digits === 4 ? part.year.value : twoDigitYear(part.year.value, month, day, latest)
    if (day > daysIn(year, month)) {
      return { reason: `${title(monthNames[month - 1]!)} ${year} has ${daysIn(year, month)} days.` }
    }
    date = { year, month, day }
  }
  if (part.weekday !== undefined && weekdayOf(date) !== part.weekday) {
    return {
      reason: `${dayMonth(date)} ${date.year} is a ${title(weekdayNames[weekdayOf(date)]!)}.`,
    }
  }
  return date
}

/** The latest day with this weekday on or before `latest`. */
function latestWeekday(weekday: number, latest: Civil): Civil {
  return addDays(latest, -((weekdayOf(latest) - weekday + 7) % 7))
}

/** The year of the most recent month `month` that starts on or before `latest`. */
const monthYear = (month: number, latest: Civil) =>
  month <= latest.month ? latest.year : latest.year - 1

// --- Reading what was typed -----------------------------------------------------------

/** Two dates joined by "to", an en or em dash, or a hyphen with spaces around it. */
const joiner = /\s+(?:to|-|–|—)\s+|\s*[–—]\s*/i

/** A joining word with nothing after it: "1.10 to", "1.10 –" (ADR-0064, decision 3). */
const trailingJoiner = /(?:\s+(?:to|-)|\s*[–—])\s*$/i

/**
 * Which step of picking an interval the field is in (ADR-0064, decision 3): `end` when
 * it holds a start followed by a joining word and nothing after it, `start` otherwise.
 */
export function intervalStep(text: string): 'start' | 'end' {
  const typed = text.trim().replace(/\s+/g, ' ')
  const start = typed.replace(trailingJoiner, '')
  return start !== typed && start !== '' ? 'end' : 'start'
}

const unreadable = (text: string): DateReading => ({
  kind: 'rejected',
  reason: `Can't read “${text}” as a date. Try 30.9 or 30 Sep.`,
  suggestions: [],
})
const rejected = (reason: string, suggestions: Suggestion[] = []): DateReading => ({
  kind: 'rejected',
  reason,
  suggestions,
})

/**
 * Reads `text` as a date (`mode` "date") or an interval of dates ("interval"). `latest`
 * is the latest date the field allows and decides what a missing year means; `today`,
 * the same unless the field allows later, anchors "today", "yesterday" and "tomorrow".
 * All dates `YYYY-MM-DD`.
 */
export function readDate(
  text: string,
  latest: string,
  mode: 'date' | 'interval' = 'date',
  today: string = latest,
): DateReading {
  const typed = text.trim().replace(/\s+/g, ' ')
  if (typed === '') return { kind: 'empty' }
  if (mode === 'interval' && intervalStep(typed) === 'end') {
    // A start with nothing after its joining word is read alone (ADR-0064, decision 4).
    return readDate(typed.replace(trailingJoiner, ''), latest, mode, today)
  }
  const last = fromIso(latest)
  const now = fromIso(today)
  const pieces = typed.split(joiner)
  if (pieces.length > 2) return unreadable(typed)
  if (pieces.length === 2) {
    if (mode === 'date') return rejected('Enter one date, not two.')
    return readInterval(pieces[0]!.trim(), pieces[1]!.trim(), last, now)
  }

  const part = parsePart(typed)
  if (part === 'unreadable') return unreadable(typed)
  if ('reason' in part) return rejected(part.reason)

  if (mode === 'date') {
    switch (part.kind) {
      case 'month':
        return rejected(
          `Add a day, e.g. 15 ${short(monthNames[part.month - 1]!)}${part.year ? ` ${part.year}` : ''}.`,
        )
      case 'year':
        return rejected(`Add a day and month, e.g. 30 Sep ${part.year}.`)
      default: {
        const date = pointDate(part, last, now)
        if (date === 'unreadable') return unreadable(typed)
        if ('reason' in date) return rejected(date.reason)
        return { kind: 'date', date: toIso(date) }
      }
    }
  }

  switch (part.kind) {
    case 'month': {
      const year = part.year ?? monthYear(part.month, last)
      return whole(
        { year, month: part.month, day: 1 },
        lastOf(year, part.month),
        last,
        title(monthNames[part.month - 1]!) + (part.year ? ` ${part.year}` : ''),
        part.year === undefined
          ? {
              label: `${short(monthNames[part.month - 1]!)} ${year - 1}`,
              start: { year: year - 1, month: part.month, day: 1 },
              end: lastOf(year - 1, part.month),
            }
          : null,
      )
    }
    case 'year':
      return whole(
        { year: part.year, month: 1, day: 1 },
        lastOf(part.year, 12),
        last,
        `${part.year}`,
        null,
      )
    default: {
      const date = pointDate(part, last, now)
      if (date === 'unreadable') return unreadable(typed)
      if ('reason' in date) return rejected(date.reason)
      return { kind: 'interval', start: toIso(date), end: toIso(date) }
    }
  }
}

/** A part that names one day, as that day; a day without its month cannot be read alone. */
function pointDate(
  part: Exclude<Part, { kind: 'month' } | { kind: 'year' }>,
  latest: Civil,
  today: Civil,
): Civil | { reason: string } | 'unreadable' {
  switch (part.kind) {
    case 'relative':
      return addDays(today, part.offset)
    case 'weekday':
      return latestWeekday(part.weekday, latest)
    case 'day':
      if (part.month === undefined) return 'unreadable'
      return dayPart({ ...part, month: part.month }, latest)
  }
}

/**
 * A whole month or year from `start` to `end`. Still running on `latest`, it is
 * ambiguous: offered as the part so far, and as `before` (the same month a year earlier)
 * when its year was not typed.
 */
function whole(
  start: Civil,
  end: Civil,
  latest: Civil,
  name: string,
  before: { label: string; start: Civil; end: Civil } | null,
): DateReading {
  if (compare(start, latest) > 0 || compare(end, latest) <= 0) {
    return { kind: 'interval', start: toIso(start), end: toIso(end) }
  }
  const soFar: Suggestion = {
    label:
      compare(start, latest) === 0 ? dayMonth(start) : `${dayMonth(start)} to ${dayMonth(latest)}`,
    text: intervalLabel(toIso(start), toIso(latest)),
  }
  const suggestions = [soFar]
  if (before)
    suggestions.push({
      label: before.label,
      text: intervalLabel(toIso(before.start), toIso(before.end)),
    })
  return rejected(
    `${name} isn't over yet: ${suggestions.map((suggestion) => suggestion.label).join(', or ')}?`,
    suggestions,
  )
}

/** Two ends of an interval; each takes what it leaves out from the other. */
function readInterval(from: string, to: string, latest: Civil, today: Civil): DateReading {
  const startPart = parsePart(from)
  if (startPart === 'unreadable') return unreadable(from)
  if ('reason' in startPart) return rejected(startPart.reason)
  const endPart = parsePart(to)
  if (endPart === 'unreadable') return unreadable(to)
  if ('reason' in endPart) return rejected(endPart.reason)

  let start: Civil
  let end: Civil
  if (endPart.kind === 'day' && endPart.month === undefined) {
    // "1.10 to 15": the end takes its month and year from the start.
    const first = endOf(startPart, latest, today, 'start')
    if (first === 'unreadable') return unreadable(from)
    if ('reason' in first) return rejected(first.reason)
    start = first
    const second = dayPart(
      {
        day: endPart.day,
        month: start.month,
        year: { value: start.year, digits: 4 },
        weekday: endPart.weekday,
      },
      latest,
    )
    if ('reason' in second) return rejected(second.reason)
    end = second
  } else {
    const second = endOf(endPart, latest, today, 'end')
    if (second === 'unreadable') return unreadable(to)
    if ('reason' in second) return rejected(second.reason)
    end = second
    // The start takes a missing month from the end; a missing year is the end's.
    const startWithMonth =
      startPart.kind === 'day' && startPart.month === undefined
        ? { ...startPart, month: end.month }
        : startPart
    const first = endOf(startWithMonth, end, today, 'start', end.year)
    if (first === 'unreadable') return unreadable(from)
    if ('reason' in first) return rejected(first.reason)
    start = first
  }
  if (compare(end, start) < 0) return rejected('It ends before it starts.')
  return { kind: 'interval', start: toIso(start), end: toIso(end) }
}

/**
 * One end of an interval as a day: a month or a year is its first day as the start and
 * its last as the end. `latest` decides a missing year, unless `year` gives it.
 */
function endOf(
  part: Part,
  latest: Civil,
  today: Civil,
  side: 'start' | 'end',
  year?: number,
): Civil | { reason: string } | 'unreadable' {
  switch (part.kind) {
    case 'month': {
      const y = part.year ?? year ?? monthYear(part.month, latest)
      return side === 'start' ? { year: y, month: part.month, day: 1 } : lastOf(y, part.month)
    }
    case 'year':
      return side === 'start' ? { year: part.year, month: 1, day: 1 } : lastOf(part.year, 12)
    case 'day':
      if (part.month === undefined) return 'unreadable'
      if (part.year === undefined && year !== undefined) {
        return dayPart({ ...part, month: part.month, year: { value: year, digits: 4 } }, latest)
      }
      return dayPart({ ...part, month: part.month }, latest)
    default:
      return pointDate(part, latest, today)
  }
}
