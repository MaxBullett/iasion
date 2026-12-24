/* eslint-disable @typescript-eslint/no-unused-vars -- until S-008 is built */
// What a dialog says when the fact it corrects or voids changed meanwhile (S-008,
// ADR-0031; ADR-0075, decision 9): who recorded the current version, when and what it is.
// Not built yet.
import type { FactVersion } from '../api/client'

/**
 * "Sam corrected this at 14:32. It is now EUR 45.20 to Corner Grocer …": the time in the
 * household's time zone, with the date unless it is `today`.
 */
export function conflictText(
  _version: FactVersion,
  _members: readonly { id: string; name: string }[],
  _household: { timeZone: string; today: string },
  _current: string,
): string {
  throw new Error('S-008 is not built yet')
}
