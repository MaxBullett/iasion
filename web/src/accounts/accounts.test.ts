// Loading and registering accounts against a mocked API (S-003, ADR-0019, ADR-0023,
// ADR-0027, ADR-0055). The rules are the backend's; this only turns the form into a
// request and the answers into what the accounts section shows.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { setupServer } from 'msw/node'
import { createApiClient } from '../api/client'
import {
  accountsHandler,
  accountsProblemHandler,
  exampleBank,
  householdAccounts,
  householdMembers,
  registerAccountHandler,
  registerAccountProblemHandler,
  registerAccountUnreachableHandler,
} from '../mocks/handlers'
import { loadAccounts, ownersText, registerAccount, type RegisterAccountForm } from './accounts'

const baseUrl = 'http://iasion.test'
const server = setupServer()
const client = createApiClient(baseUrl)

beforeAll(() => server.listen({ onUnhandledFrame: 'error' }))
afterEach(() => server.resetHandlers())
afterAll(() => server.close())

const alex = householdMembers[0]!.id
const sam = householdMembers[1]!.id

/** The joint current account at Example Bank, split equally. */
const joint: RegisterAccountForm = {
  name: 'Joint current account',
  owners: [
    { party: alex, share: '' },
    { party: sam, share: '' },
  ],
  split: 'equal',
  institution: exampleBank.id,
  despiteSameName: false,
}

async function sent(form: RegisterAccountForm): Promise<unknown[]> {
  const received: unknown[] = []
  server.use(registerAccountHandler(baseUrl, (body) => received.push(body)))
  await registerAccount(client, form)
  return received
}

describe('loadAccounts', () => {
  it('returns the accounts in the order the API lists them', async () => {
    server.use(accountsHandler(baseUrl))

    expect(await loadAccounts(client)).toEqual({
      kind: 'loaded',
      accounts: [
        {
          id: householdAccounts[0]!.id,
          name: 'Joint current account',
          institution: 'Example Bank',
          owners: [
            { id: alex, name: 'Alex', share: { numerator: 1, denominator: 2 } },
            { id: sam, name: 'Sam', share: { numerator: 1, denominator: 2 } },
          ],
        },
        {
          id: householdAccounts[1]!.id,
          name: "Alex's cash wallet",
          institution: null,
          owners: [{ id: alex, name: 'Alex', share: { numerator: 1, denominator: 1 } }],
        },
      ],
    })
  })

  it('returns an empty list as loaded, not as a failure', async () => {
    server.use(accountsHandler(baseUrl, []))

    expect(await loadAccounts(client)).toEqual({ kind: 'loaded', accounts: [] })
  })

  it('passes on a refusal with its title', async () => {
    server.use(
      accountsProblemHandler(baseUrl, {
        type: '/problems/database-unavailable',
        title: 'The database is not available',
        status: 503,
      }),
    )

    expect(await loadAccounts(client)).toEqual({
      kind: 'refused',
      status: 503,
      title: 'The database is not available',
    })
  })
})

describe('ownersText', () => {
  it('names each owner with their share', async () => {
    server.use(accountsHandler(baseUrl))
    const loaded = await loadAccounts(client)
    if (loaded.kind !== 'loaded') throw new Error('not loaded')

    expect(loaded.accounts.map(ownersText)).toEqual(['Alex 50% · Sam 50%', 'Alex 100%'])
  })
})

describe('registerAccount', () => {
  it('sends the name as entered, equal shares as exact fractions, and the institution', async () => {
    expect(await sent({ ...joint, name: ' Joint current account ' })).toEqual([
      {
        name: ' Joint current account ',
        owners: [
          { party: alex, share: { numerator: 1, denominator: 2 } },
          { party: sam, share: { numerator: 1, denominator: 2 } },
        ],
        institution: exampleBank.id,
        despite_same_name: false,
      },
    ])
  })

  it('sends custom shares as the exact fractions entered (ADR-0019)', async () => {
    const thirds: RegisterAccountForm = {
      ...joint,
      split: 'custom',
      owners: [
        { party: alex, share: '1/3' },
        { party: sam, share: '2/3' },
      ],
    }

    const [body] = await sent(thirds)

    expect((body as { owners: unknown }).owners).toEqual([
      { party: alex, share: { numerator: 1, denominator: 3 } },
      { party: sam, share: { numerator: 2, denominator: 3 } },
    ])
  })

  it('sends custom percentages as fractions, even when they do not sum to 100%', async () => {
    const [body] = await sent({
      ...joint,
      split: 'custom',
      owners: [
        { party: alex, share: '50' },
        { party: sam, share: '33,3' },
      ],
    })

    expect((body as { owners: unknown }).owners).toEqual([
      { party: alex, share: { numerator: 1, denominator: 2 } },
      { party: sam, share: { numerator: 333, denominator: 1000 } },
    ])
  })

  it('sends no institution for a cash wallet', async () => {
    const [body] = await sent({
      ...joint,
      name: "Alex's cash wallet",
      owners: [{ party: alex, share: '' }],
      institution: null,
    })

    expect(body).toMatchObject({
      owners: [{ party: alex, share: { numerator: 1, denominator: 1 } }],
      institution: null,
    })
  })

  it('returns the registered account', async () => {
    server.use(registerAccountHandler(baseUrl))

    expect(await registerAccount(client, joint)).toEqual({
      kind: 'registered',
      account: {
        id: householdAccounts[0]!.id,
        name: 'Joint current account',
        institution: 'Example Bank',
        owners: [
          { id: alex, name: 'Alex', share: { numerator: 1, denominator: 2 } },
          { id: sam, name: 'Sam', share: { numerator: 1, denominator: 2 } },
        ],
      },
    })
  })

  it('asks for an owner without asking the API when none is chosen', async () => {
    expect(await sent({ ...joint, owners: [] })).toEqual([])
    server.use(registerAccountHandler(baseUrl))
    expect(await registerAccount(client, { ...joint, owners: [] })).toEqual({
      kind: 'invalid',
      field: 'owners',
      message: 'Choose at least one owner.',
    })
  })

  it('asks for shares it can read without asking the API', async () => {
    const unreadable: RegisterAccountForm = {
      ...joint,
      split: 'custom',
      owners: [
        { party: alex, share: '50' },
        { party: sam, share: 'half' },
      ],
    }

    expect(await sent(unreadable)).toEqual([])
    expect(await registerAccount(client, unreadable)).toEqual({
      kind: 'invalid',
      field: 'shares',
      message: 'Enter each share as a percentage, like 50, or a fraction, like 1/3.',
    })
  })

  it('names the actual sum when the shares do not sum to 100%', async () => {
    server.use(
      registerAccountProblemHandler(baseUrl, {
        type: '/problems/shares-do-not-sum-to-one',
        title: 'The ownership shares do not sum to 1',
        status: 422,
        sum: { numerator: 5, denominator: 6 },
      }),
    )

    expect(await registerAccount(client, joint)).toEqual({
      kind: 'invalid',
      field: 'shares',
      message: 'The shares add up to 83.3%, not 100%.',
    })
  })

  it('asks to confirm a name that exists, naming it as entered', async () => {
    server.use(
      registerAccountProblemHandler(baseUrl, {
        type: '/problems/same-name',
        title: 'An account with this name exists',
        status: 409,
        accounts: [householdAccounts[0]!.id],
      }),
    )

    expect(await registerAccount(client, { ...joint, name: ' joint current account' })).toEqual({
      kind: 'same-name',
      message:
        'An account named “joint current account” exists already. Register another one anyway?',
    })
  })

  it('points an empty name at the name field', async () => {
    server.use(
      registerAccountProblemHandler(baseUrl, {
        type: '/problems/empty-name',
        title: 'A name must not be empty',
        status: 422,
      }),
    )

    expect(await registerAccount(client, { ...joint, name: '  ' })).toEqual({
      kind: 'invalid',
      field: 'name',
      message: 'Enter a name.',
    })
  })

  it('passes on any other refusal with its title', async () => {
    server.use(
      registerAccountProblemHandler(baseUrl, {
        type: '/problems/mixed-owners',
        title: 'The owners of an account are all members or all outside the household',
        status: 422,
      }),
    )

    expect(await registerAccount(client, joint)).toEqual({
      kind: 'refused',
      status: 422,
      title: 'The owners of an account are all members or all outside the household',
    })
  })

  it('reports a server that cannot be reached', async () => {
    server.use(registerAccountUnreachableHandler(baseUrl))

    expect(await registerAccount(client, joint)).toEqual({ kind: 'unreachable' })
  })
})
