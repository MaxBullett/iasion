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

const form = { memberName: 'Alex', timeZone: 'Asia/Tokyo', currency: 'EUR' }

describe('runFirstSetup', () => {
  it('sends the name, the time zone and the currency as they were entered', async () => {
    const received: unknown[] = []
    server.use(firstSetupHandler(baseUrl, (body) => received.push(body)))

    await runFirstSetup(client, { memberName: ' Alex ', timeZone: 'Asia/Tokyo', currency: 'JPY' })

    expect(received).toEqual([{ member_name: ' Alex ', time_zone: 'Asia/Tokyo', currency: 'JPY' }])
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

  /** S-017: "it asks for the currency … and cannot be completed without one". */
  it('asks for a currency without sending anything', async () => {
    const received: unknown[] = []
    server.use(firstSetupHandler(baseUrl, (body) => received.push(body)))

    expect(await runFirstSetup(client, { ...form, currency: null })).toEqual({
      kind: 'invalid',
      field: 'currency',
      message: 'Choose a currency.',
    })
    expect(received).toEqual([])
  })

  /** S-017: a currency that is not one of ISO 4217's is rejected with a typed error. */
  it('points an unknown currency at the currency field', async () => {
    server.use(
      firstSetupProblemHandler(baseUrl, {
        type: '/problems/unknown-currency',
        title: 'This is not a national currency of ISO 4217',
        status: 422,
      }),
    )

    expect(await runFirstSetup(client, { ...form, currency: 'XAU' })).toEqual({
      kind: 'invalid',
      field: 'currency',
      message: 'Choose a currency from the list.',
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
