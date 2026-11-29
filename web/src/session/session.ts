// Loading the signed-in session, as a state the screen renders (docs/conventions.md:
// view logic outside components).
import type { ApiClient, MemberRef } from '../api/client'

export type SessionState =
  | { kind: 'loading' }
  | {
      kind: 'signed-in'
      email: string
      firstSetupPending: boolean
      /** The member the session is served for; `null` before first setup (S-014). */
      member: MemberRef | null
      household: { timeZone: string; today: string } | null
      schemaVersion: number | null
      revision: string
    }
  /** The API answered with a problem (RFC 9457): not signed in, denied, or unavailable. */
  | { kind: 'refused'; status: number; title: string }
  /** No answer from the API at all. */
  | { kind: 'unreachable' }

export async function loadSession(client: ApiClient): Promise<SessionState> {
  try {
    const { data, error, response } = await client.GET('/api/session')
    if (data) {
      return {
        kind: 'signed-in',
        email: data.email,
        firstSetupPending: data.first_setup_pending,
        member: data.member,
        household: data.household
          ? { timeZone: data.household.time_zone, today: data.household.today }
          : null,
        schemaVersion: data.schema_version,
        revision: data.revision,
      }
    }
    return {
      kind: 'refused',
      status: response.status,
      title: error?.title ?? `The server answered ${response.status}`,
    }
  } catch {
    return { kind: 'unreachable' }
  }
}
