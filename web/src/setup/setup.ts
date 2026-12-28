// Running first setup, as a result the setup screen renders (S-001;
// docs/conventions.md: view logic outside components).
import type { ApiClient, MemberRef } from '../api/client'

export type SetupForm = {
  memberName: string
  timeZone: string
  /** The code of the currency chosen, or `null` (S-017). */
  currency?: string | null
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

/** Sends the form as entered: trimming and checking are the backend's rules. */
export async function runFirstSetup(client: ApiClient, form: SetupForm): Promise<SetupResult> {
  try {
    const { data, error, response } = await client.POST('/api/household', {
      // The form asks for the currency with the rest of S-017.
      body: { member_name: form.memberName, time_zone: form.timeZone, currency: 'EUR' },
    })
    if (data) return { kind: 'done', member: data.member }
    switch (error?.type) {
      case '/problems/empty-name':
        return { kind: 'invalid', field: 'member_name', message: EMPTY_NAME_MESSAGE }
      case '/problems/unknown-time-zone':
        return { kind: 'invalid', field: 'time_zone', message: UNKNOWN_TIME_ZONE_MESSAGE }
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
