// The household's currency against a mocked API (S-017): what the currencies are called,
// and changing the household's. Which there are, and when one may change, are the
// backend's rules (crates/household/SPEC.md, Changing the currency).
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { setupServer } from 'msw/node'
import { createApiClient, type Household, type Problem } from '../api/client'
import {
  changeCurrencyHandler,
  changeCurrencyProblemHandler,
  changeCurrencyUnreachableHandler,
  currenciesHandler,
  currenciesUnreachableHandler,
  householdMembers,
  memberSession,
} from '../mocks/handlers'
import {
  changeCurrency,
  currencyOptions,
  currencyText,
  loadCurrencies,
  type HouseholdState,
} from './currency'

const baseUrl = 'http://iasion.test'
const server = setupServer()
const client = createApiClient(baseUrl)

beforeAll(() => server.listen({ onUnhandledFrame: 'error' }))
afterEach(() => server.resetHandlers())
afterAll(() => server.close())

const euro = { code: 'EUR', decimals: 2 }
const yen = { code: 'JPY', decimals: 0 }
const dinar = { code: 'KWD', decimals: 3 }

/** The household as the page holds it, and as Sam changed it to USD in another tab. */
const shown: HouseholdState = {
  timeZone: 'Asia/Tokyo',
  today: '2026-11-29',
  currency: euro,
  version: 1,
}
const inYen: Household = {
  ...memberSession.household!,
  currency: yen,
  version: { ...memberSession.household!.version, number: 2 },
}
const inDollars: Household = {
  ...memberSession.household!,
  currency: { code: 'USD', decimals: 2 },
  version: {
    number: 2,
    recorded_at: '2026-11-29T05:32:00Z',
    recorded_by: householdMembers[1]!.id,
  },
}

describe('currencyText', () => {
  /** S-017: 'I find "Japanese yen (JPY)"'. */
  it('names a currency in words, with its code', () => {
    expect(currencyText('JPY')).toBe('Japanese yen (JPY)')
    expect(currencyText('EUR')).toBe('Euro (EUR)')
    expect(currencyText('USD')).toBe('US dollar (USD)')
    expect(currencyText('CHF')).toBe('Swiss franc (CHF)')
  })

  /** ISO 4217 is newer than some browsers: the code still says which one it is. */
  it('is the code alone where the browser has no name', () => {
    expect(currencyText('ABC')).toBe('ABC')
  })
})

describe('currencyOptions', () => {
  it('offers the currencies by name, each standing for its code', () => {
    expect(currencyOptions([euro, yen, dinar])).toEqual([
      { value: 'EUR', label: 'Euro (EUR)' },
      { value: 'JPY', label: 'Japanese yen (JPY)' },
      { value: 'KWD', label: 'Kuwaiti dinar (KWD)' },
    ])
    expect(
      currencyOptions([
        { code: 'AUD', decimals: 2 },
        { code: 'ALL', decimals: 2 },
      ]).map(({ value }) => value),
    ).toEqual(['ALL', 'AUD'])
  })
})

describe('loadCurrencies', () => {
  it('returns them with their decimals', async () => {
    server.use(currenciesHandler(baseUrl, [euro, yen, dinar]))

    expect(await loadCurrencies(client)).toEqual({
      kind: 'loaded',
      currencies: [euro, yen, dinar],
    })
  })

  it('reports an unreachable API', async () => {
    server.use(currenciesUnreachableHandler(baseUrl))

    expect(await loadCurrencies(client)).toEqual({ kind: 'unreachable' })
  })
})

describe('changeCurrency', () => {
  /** S-017: "when I change its currency to JPY, then amounts are recorded in JPY". */
  it('names the version it replaces and returns the household as it is now', async () => {
    const received: unknown[] = []
    server.use(changeCurrencyHandler(baseUrl, inYen, (body) => received.push(body)))

    expect(await changeCurrency(client, shown, 'JPY')).toEqual({
      kind: 'changed',
      household: { ...shown, currency: yen, version: 2 },
    })
    expect(received).toEqual([{ currency: 'JPY', version: 1 }])
  })

  const refusing = (body: Problem) => server.use(changeCurrencyProblemHandler(baseUrl, body))

  /** Changed in another tab meanwhile: what it is now, and who did it. */
  it('returns the current household when another version is current', async () => {
    refusing({
      type: '/problems/version-not-current',
      title: 'Another version is current',
      status: 409,
      current: inDollars,
    })

    expect(await changeCurrency(client, shown, 'JPY')).toEqual({
      kind: 'not-current',
      household: { ...shown, currency: { code: 'USD', decimals: 2 }, version: 2 },
      version: inDollars.version,
    })
  })

  /** S-017: not while an opening balance or a flow counts. */
  it('says that an amount was recorded meanwhile', async () => {
    refusing({
      type: '/problems/currency-in-use',
      title: 'The currency is in use',
      status: 409,
    })

    expect(await changeCurrency(client, shown, 'JPY')).toEqual({
      kind: 'in-use',
      message: 'An amount has been recorded, so the currency can no longer change.',
    })
  })

  it('returns the title of any other problem, and reports an unreachable API', async () => {
    refusing({ type: '/problems/database-unavailable', title: 'Try again later', status: 503 })
    expect(await changeCurrency(client, shown, 'JPY')).toEqual({
      kind: 'refused',
      status: 503,
      title: 'Try again later',
    })

    server.use(changeCurrencyUnreachableHandler(baseUrl))
    expect(await changeCurrency(client, shown, 'JPY')).toEqual({ kind: 'unreachable' })
  })
})
