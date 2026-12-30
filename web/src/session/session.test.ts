// loadSession against a mocked API (ADR-0036, ADR-0043; S-014 for the refusals).
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { setupServer } from 'msw/node'
import { createApiClient } from '../api/client'
import {
  memberSession,
  problemHandler,
  sessionHandler,
  setupSession,
  unreachableHandler,
} from '../mocks/handlers'
import { loadSession } from './session'

const baseUrl = 'http://iasion.test'
const server = setupServer()
const client = createApiClient(baseUrl)

beforeAll(() => server.listen({ onUnhandledFrame: 'error' }))
afterEach(() => server.resetHandlers())
afterAll(() => server.close())

describe('loadSession', () => {
  it('returns the signed-in session before first setup', async () => {
    server.use(sessionHandler(baseUrl))

    expect(await loadSession(client)).toEqual({
      kind: 'signed-in',
      email: setupSession.email,
      firstSetupPending: true,
      member: null,
      household: null,
      schemaVersion: 20261126000004,
      revision: '0123456789abcdef0123456789abcdef01234567',
    })
  })

  // S-001, S-014: once a household exists, the session is a member's.
  it("returns the member's session after first setup", async () => {
    server.use(sessionHandler(baseUrl, memberSession))

    expect(await loadSession(client)).toMatchObject({
      kind: 'signed-in',
      firstSetupPending: false,
      member: { id: memberSession.member!.id, name: 'Alex' },
      household: {
        timeZone: 'Asia/Tokyo',
        today: '2026-11-29',
        // S-017: what amounts are in, and the version a change of it replaces.
        currency: { code: 'EUR', decimals: 2 },
        version: 1,
      },
    })
  })

  it('keeps an unknown schema version unknown', async () => {
    server.use(sessionHandler(baseUrl, { ...setupSession, schema_version: null }))

    expect(await loadSession(client)).toMatchObject({ kind: 'signed-in', schemaVersion: null })
  })

  it('returns the problem title when the API refuses', async () => {
    server.use(
      problemHandler(baseUrl, {
        type: '/problems/access-denied',
        title: 'This sign-in may not use Iasion',
        status: 403,
      }),
    )

    expect(await loadSession(client)).toEqual({
      kind: 'refused',
      status: 403,
      title: 'This sign-in may not use Iasion',
    })
  })

  it('reports an unreachable API', async () => {
    server.use(unreachableHandler(baseUrl))

    expect(await loadSession(client)).toEqual({ kind: 'unreachable' })
  })
})
