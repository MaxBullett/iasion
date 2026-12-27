// What a dialog says when the fact it corrects or voids changed meanwhile (S-008,
// ADR-0031; ADR-0075, decision 9): who recorded the current version, when and what it is.
import type { FactVersion } from '../api/client'
import { dateLabel } from '../ui/readDate'

type Members = readonly { id: string; name: string }[]
type Household = { timeZone: string; today: string }

/**
 * Who recorded `version`, when: "Sam voided this transaction at 14:32.", with `act` being
 * "voided this transaction". The time is in the household's time zone, with the date
 * unless it is `today`.
 */
export function changedText(
  version: FactVersion,
  act: string,
  members: Members,
  household: Household,
): string {
  const parts = new Intl.DateTimeFormat('en-GB', {
    timeZone: household.timeZone,
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    hourCycle: 'h23',
  }).formatToParts(new Date(version.recorded_at))
  const part = (type: Intl.DateTimeFormatPartTypes) =>
    parts.find((each) => each.type === type)?.value ?? ''
  const day = `${part('year')}-${part('month')}-${part('day')}`
  const on = day === household.today ? '' : `on ${dateLabel(day)} `
  const who = members.find(({ id }) => id === version.recorded_by)?.name ?? 'Someone'
  return `${who} ${act} ${on}at ${part('hour')}:${part('minute')}.`
}

/** "Sam corrected this at 14:32. It is now EUR 45.20 to Corner Grocer …". */
export function conflictText(
  version: FactVersion,
  members: Members,
  household: Household,
  current: string,
): string {
  return `${changedText(version, 'corrected this', members, household)} It is now ${current}.`
}
