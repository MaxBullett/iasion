// Civil dates for the end-to-end tests, worked out independently of the app's own
// grammar module so that a test does not check the app against itself. Dates are
// `YYYY-MM-DD`, handled as UTC midnights, so no time zone shifts them.

const weekdays = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat']
const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']
const monthNames = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
]

const day = (date: string) => new Date(`${date}T00:00:00Z`)

/** The civil date `days` after `date`. */
export function addDays(date: string, days: number): string {
  const result = day(date)
  result.setUTCDate(result.getUTCDate() + days)
  return result.toISOString().slice(0, 10)
}

/** A date as a date field shows it: "Tue 15 Dec 2026" (docs/design/README.md). */
export function dateLabel(date: string): string {
  const value = day(date)
  return `${weekdays[value.getUTCDay()]} ${value.getUTCDate()} ${months[value.getUTCMonth()]} ${value.getUTCFullYear()}`
}

/** The calendar's title for the month of `date`: "December 2026". */
export function monthTitle(date: string): string {
  const value = day(date)
  return `${monthNames[value.getUTCMonth()]} ${value.getUTCFullYear()}`
}

/** The first day of the month before the month of `date`. */
export function previousMonth(date: string): string {
  const value = day(date)
  return new Date(Date.UTC(value.getUTCFullYear(), value.getUTCMonth() - 1, 1))
    .toISOString()
    .slice(0, 10)
}

/** Whether `a` and `b` are in the same month. */
export function sameMonth(a: string, b: string): boolean {
  return a.slice(0, 7) === b.slice(0, 7)
}
