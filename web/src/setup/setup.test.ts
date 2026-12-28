// runFirstSetup against a mocked API (S-001, ADR-0036). The rules are the backend's;
// this only turns its answers into what the setup screen shows.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { setupServer } from 'msw/node'
import { createApiClient } from '../api/client'
import {
  firstSetupHandler,
  firstSetupProblemHandler,
  firstSetupUnreachableHandler,
} from '../mocks/handlers'
import { runFirstSetup } from './setup'

const baseUrl = 'http://iasion.test'
const server = setupServer()
const client = createApiClient(baseUrl)

beforeAll(() => server.listen({ onUnhandledFrame: 'error' }))
afterEach(() => server.resetHandlers())
afterAll(() => server.close())

const form = { memberName: 'Alex', timeZone: 'Asia/Tokyo' }

describe('runFirstSetup', () => {
  it('sends the name and the time zone as they were entered', async () => {
    const received: unknown[] = []
    server.use(firstSetupHandler(baseUrl, (body) => received.push(body)))

    await runFirstSetup(client, { memberName: ' Alex ', timeZone: 'Asia/Tokyo' })

    expect(received).toEqual([{ member_name: ' Alex ', time_zone: 'Asia/Tokyo', currency: 'EUR' }])
  })

  it('returns the first member', async () => {
    server.use(firstSetupHandler(baseUrl))

    expect(await runFirstSetup(client, form)).toEqual({
      kind: 'done',
      member: { id: '019acb3e-0000-7000-8000-000000000001', name: 'Alex' },
    })
  })

  it('points an empty name at the name field', async () => {
    server.use(
      firstSetupProblemHandler(baseUrl, {
        type: '/problems/empty-name',
        title: 'A name must not be empty',
        status: 422,
      }),
    )

    expect(await runFirstSetup(client, { ...form, memberName: '  ' })).toEqual({
      kind: 'invalid',
      field: 'member_name',
      message: 'Enter a name.',
    })
  })

  it('points an unknown time zone at the time zone field', async () => {
    server.use(
      firstSetupProblemHandler(baseUrl, {
        type: '/problems/unknown-time-zone',
        title: 'This is not a known IANA time zone',
        status: 422,
      }),
    )

    expect(await runFirstSetup(client, { ...form, timeZone: 'Mars/Olympus_Mons' })).toEqual({
      kind: 'invalid',
      field: 'time_zone',
      message: 'Choose a time zone from the list, e.g. Asia/Tokyo.',
    })
  })

  it('says when a household exists already', async () => {
    server.use(
      firstSetupProblemHandler(baseUrl, {
        type: '/problems/household-exists',
        title: 'A household exists already',
        status: 409,
      }),
    )

    expect(await runFirstSetup(client, form)).toEqual({ kind: 'household-exists' })
  })

  it('returns the title of any other problem', async () => {
    server.use(
      firstSetupProblemHandler(baseUrl, {
        type: '/problems/access-denied',
        title: 'This sign-in may not use Iasion',
        status: 403,
      }),
    )

    expect(await runFirstSetup(client, form)).toEqual({
      kind: 'refused',
      status: 403,
      title: 'This sign-in may not use Iasion',
    })
  })

  it('reports an unreachable API', async () => {
    server.use(firstSetupUnreachableHandler(baseUrl))

    expect(await runFirstSetup(client, form)).toEqual({ kind: 'unreachable' })
  })
})
