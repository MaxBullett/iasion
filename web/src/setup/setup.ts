// Running first setup, as a result the setup screen renders (S-001;
// docs/conventions.md: view logic outside components).
import type { ApiClient, MemberRef } from '../api/client'

export type SetupForm = {
  memberName: string
  timeZone: string
  /** The code of the currency chosen, or `null` (S-017). */
  currency: string | null
}

export type SetupResult =
  | { kind: 'done'; member: MemberRef }
  /** The backend rejected a field; the screen shows the message at it. */
  | { kind: 'invalid'; field: 'member_name' | 'time_zone' | 'currency'; message: string }
  /** Someone set the household up meanwhile; the screen loads the session again. */
  | { kind: 'household-exists' }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

export const EMPTY_NAME_MESSAGE = 'Enter a name.'
export const UNKNOWN_TIME_ZONE_MESSAGE = 'Choose a time zone from the list, e.g. Asia/Tokyo.'
export const NO_CURRENCY_MESSAGE = 'Choose a currency.'
export const UNKNOWN_CURRENCY_MESSAGE = 'Choose a currency from the list.'

/**
 * Sends the form as entered: trimming and checking are the backend's rules. Without a
 * currency nothing is sent (S-017).
 */
export async function runFirstSetup(client: ApiClient, form: SetupForm): Promise<SetupResult> {
  if (form.currency === null) {
    return { kind: 'invalid', field: 'currency', message: NO_CURRENCY_MESSAGE }
  }
  try {
    const { data, error, response } = await client.POST('/api/household', {
      body: { member_name: form.memberName, time_zone: form.timeZone, currency: form.currency },
    })
    if (data) return { kind: 'done', member: data.member }
    switch (error?.type) {
      case '/problems/empty-name':
        return { kind: 'invalid', field: 'member_name', message: EMPTY_NAME_MESSAGE }
      case '/problems/unknown-time-zone':
        return { kind: 'invalid', field: 'time_zone', message: UNKNOWN_TIME_ZONE_MESSAGE }
      case '/problems/unknown-currency':
        return { kind: 'invalid', field: 'currency', message: UNKNOWN_CURRENCY_MESSAGE }
      case '/problems/household-exists':
        return { kind: 'household-exists' }
      default:
        return {
          kind: 'refused',
          status: response.status,
          title: error?.title ?? `The server answered ${response.status}`,
        }
    }
  } catch {
    return { kind: 'unreachable' }
  }
}
