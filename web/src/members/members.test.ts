// Loading and adding members against a mocked API (S-001, ADR-0036, ADR-0048).
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { setupServer } from 'msw/node'
import { createApiClient } from '../api/client'
import {
  addMemberHandler,
  addMemberProblemHandler,
  householdMembers,
  membersHandler,
} from '../mocks/handlers'
import { addMember, loadMembers } from './members'

const baseUrl = 'http://iasion.test'
const server = setupServer()
const client = createApiClient(baseUrl)

beforeAll(() => server.listen({ onUnhandledFrame: 'error' }))
afterEach(() => server.resetHandlers())
afterAll(() => server.close())

describe('loadMembers', () => {
  it('returns the members in the order the API lists them', async () => {
    server.use(membersHandler(baseUrl))

    expect(await loadMembers(client)).toEqual({
      kind: 'loaded',
      members: [
        { id: householdMembers[0]!.id, name: 'Alex' },
        { id: householdMembers[1]!.id, name: 'Sam' },
      ],
    })
  })
})

describe('addMember', () => {
  it('sends the name as entered, without overriding a warning', async () => {
    const received: unknown[] = []
    server.use(addMemberHandler(baseUrl, (body) => received.push(body)))

    await addMember(client, { name: ' Sam ', despiteSameName: false })

    expect(received).toEqual([{ name: ' Sam ', despite_same_name: false }])
  })

  it('returns the added member', async () => {
    server.use(addMemberHandler(baseUrl))

    expect(await addMember(client, { name: 'Sam', despiteSameName: false })).toEqual({
      kind: 'added',
      member: { id: householdMembers[1]!.id, name: 'Sam' },
    })
  })

  it('asks to confirm a name that exists, naming it as entered', async () => {
    server.use(
      addMemberProblemHandler(baseUrl, {
        type: '/problems/same-name',
        title: 'A party with this name exists',
        status: 409,
        parties: [householdMembers[0]!.id],
      }),
    )

    expect(await addMember(client, { name: ' alex', despiteSameName: false })).toEqual({
      kind: 'same-name',
      message: 'A party named “alex” exists already. Add another one anyway?',
    })
  })

  it('points an empty name at the name field', async () => {
    server.use(
      addMemberProblemHandler(baseUrl, {
        type: '/problems/empty-name',
        title: 'A name must not be empty',
        status: 422,
      }),
    )

    expect(await addMember(client, { name: '', despiteSameName: false })).toEqual({
      kind: 'invalid',
      message: 'Enter a name.',
    })
  })
})
