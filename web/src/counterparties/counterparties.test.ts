// Loading and registering counterparties against a mocked API (S-002, ADR-0036,
// ADR-0048). The rules are the backend's; this only turns its answers into what the
// counterparties section shows.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { setupServer } from 'msw/node'
import { createApiClient } from '../api/client'
import {
  counterpartiesHandler,
  counterpartiesProblemHandler,
  householdCounterparties,
  householdMembers,
  registerCounterpartyHandler,
  registerCounterpartyProblemHandler,
  registerCounterpartyUnreachableHandler,
} from '../mocks/handlers'
import {
  counterpartyKinds,
  kindHint,
  kindLabel,
  loadCounterparties,
  registerCounterparty,
} from './counterparties'

const baseUrl = 'http://iasion.test'
const server = setupServer()
const client = createApiClient(baseUrl)

beforeAll(() => server.listen({ onUnhandledFrame: 'error' }))
afterEach(() => server.resetHandlers())
afterAll(() => server.close())

const acme = { name: 'ACME GmbH', kind: 'legal_entity', despiteSameName: false } as const

describe('counterpartyKinds', () => {
  it('offers every kind but system, in the order of the glossary', () => {
    expect(counterpartyKinds.map((kind) => [kind, kindLabel(kind)])).toEqual([
      ['natural_person', 'Natural person'],
      ['legal_entity', 'Legal entity'],
      ['institution', 'Institution'],
      ['public_body', 'Public body'],
      ['aggregate', 'Aggregate'],
    ])
  })
})

describe('kindHint', () => {
  /**
   * ADR-0072, decision 11: each kind says what it means once chosen (components.md,
   * Toggle group). A bank is also a legal entity, so Legal entity says where the line
   * is; nothing is said before a choice.
   */
  it('says what each kind means, and nothing before a choice', () => {
    expect(counterpartyKinds.map((kind) => [kind, kindHint(kind)])).toEqual([
      ['natural_person', 'A person, such as a friend or a landlord.'],
      [
        'legal_entity',
        'A company or association that is not a bank, such as a shop or an employer.',
      ],
      ['institution', 'A bank or other provider that holds accounts or handles payments.'],
      ['public_body', 'A government office or authority, such as the tax office.'],
      ['aggregate', 'Stands in for many small counterparties, such as grocery merchants.'],
    ])
    expect(kindHint(null)).toBeNull()
  })
})

describe('loadCounterparties', () => {
  it('returns the counterparties in the order the API lists them, with their kinds', async () => {
    server.use(counterpartiesHandler(baseUrl))

    expect(await loadCounterparties(client)).toEqual({
      kind: 'loaded',
      counterparties: [
        { id: householdCounterparties[0]!.id, name: 'ACME GmbH', kind: 'legal_entity' },
        { id: householdCounterparties[1]!.id, name: 'Grocery merchants', kind: 'aggregate' },
      ],
    })
  })

  it('returns an empty list as loaded, not as a failure', async () => {
    server.use(counterpartiesHandler(baseUrl, []))

    expect(await loadCounterparties(client)).toEqual({ kind: 'loaded', counterparties: [] })
  })

  it('passes on a refusal with its title', async () => {
    server.use(
      counterpartiesProblemHandler(baseUrl, {
        type: '/problems/database-unavailable',
        title: 'The database is not available',
        status: 503,
      }),
    )

    expect(await loadCounterparties(client)).toEqual({
      kind: 'refused',
      status: 503,
      title: 'The database is not available',
    })
  })
})

describe('registerCounterparty', () => {
  it('sends the name as entered and the kind, without overriding a warning', async () => {
    const received: unknown[] = []
    server.use(registerCounterpartyHandler(baseUrl, (body) => received.push(body)))

    await registerCounterparty(client, { ...acme, name: ' ACME GmbH ' })

    expect(received).toEqual([
      { name: ' ACME GmbH ', party_kind: 'legal_entity', despite_same_name: false },
    ])
  })

  it('returns the registered counterparty', async () => {
    server.use(registerCounterpartyHandler(baseUrl))

    expect(await registerCounterparty(client, acme)).toEqual({
      kind: 'registered',
      counterparty: { id: householdCounterparties[0]!.id, name: 'ACME GmbH', kind: 'legal_entity' },
    })
  })

  it('asks for a kind without asking the API when none is chosen', async () => {
    const received: unknown[] = []
    server.use(registerCounterpartyHandler(baseUrl, (body) => received.push(body)))

    expect(await registerCounterparty(client, { ...acme, kind: null })).toEqual({
      kind: 'invalid',
      field: 'kind',
      message: 'Choose a kind.',
    })
    expect(received).toEqual([])
  })

  it('asks to confirm a name that exists, naming it as entered', async () => {
    server.use(
      registerCounterpartyProblemHandler(baseUrl, {
        type: '/problems/same-name',
        title: 'A party with this name exists',
        status: 409,
        parties: [householdCounterparties[0]!.id, householdMembers[0]!.id],
      }),
    )

    expect(await registerCounterparty(client, { ...acme, name: ' acme gmbh' })).toEqual({
      kind: 'same-name',
      message: 'A party named “acme gmbh” exists already. Register another one anyway?',
    })
  })

  it('points an empty name at the name field', async () => {
    server.use(
      registerCounterpartyProblemHandler(baseUrl, {
        type: '/problems/empty-name',
        title: 'A name must not be empty',
        status: 422,
      }),
    )

    expect(await registerCounterparty(client, { ...acme, name: '  ' })).toEqual({
      kind: 'invalid',
      field: 'name',
      message: 'Enter a name.',
    })
  })

  it('passes on any other refusal with its title', async () => {
    server.use(
      registerCounterpartyProblemHandler(baseUrl, {
        type: '/problems/first-setup-pending',
        title: 'No household exists yet; only first setup is served',
        status: 409,
      }),
    )

    expect(await registerCounterparty(client, acme)).toEqual({
      kind: 'refused',
      status: 409,
      title: 'No household exists yet; only first setup is served',
    })
  })

  it('reports a server that cannot be reached', async () => {
    server.use(registerCounterpartyUnreachableHandler(baseUrl))

    expect(await registerCounterparty(client, acme)).toEqual({ kind: 'unreachable' })
  })
})
