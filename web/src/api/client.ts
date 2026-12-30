// The typed API client (ADR-0036, decision 4), generated types in ./generated.
import createClient from 'openapi-fetch'
import type { components, paths } from './generated/schema'

export type ApiClient = ReturnType<typeof createClient<paths>>
export type Session = components['schemas']['Session']
export type Problem = components['schemas']['Problem']
export type FirstSetup = components['schemas']['FirstSetup']
export type FirstSetupDone = components['schemas']['FirstSetupDone']
export type Currency = components['schemas']['Currency']
export type CurrencyChange = components['schemas']['CurrencyChange']
export type Household = components['schemas']['Household']
export type Member = components['schemas']['Member']
export type MemberRef = components['schemas']['MemberRef']
export type NewMember = components['schemas']['NewMember']
export type Counterparty = components['schemas']['Counterparty']
export type CounterpartyKindName = components['schemas']['CounterpartyKindName']
export type NewCounterparty = components['schemas']['NewCounterparty']
export type PartyKindName = components['schemas']['PartyKindName']
export type Account = components['schemas']['Account']
export type NewAccount = components['schemas']['NewAccount']
export type NewOpeningBalance = components['schemas']['NewOpeningBalance']
export type NewTransaction = components['schemas']['NewTransaction']
export type TransactionCorrection = components['schemas']['TransactionCorrection']
export type OpeningBalanceCorrection = components['schemas']['OpeningBalanceCorrection']
export type FactVersion = components['schemas']['FactVersion']
export type Transaction = components['schemas']['Transaction']
export type TransactionPage = components['schemas']['RecordedPage']

/**
 * A client for the API at `baseUrl`, by default the page's own origin. It looks up
 * `fetch` on each request rather than once, so that a mock installed later (MSW)
 * still intercepts it.
 */
export function createApiClient(baseUrl: string = window.location.origin): ApiClient {
  return createClient<paths>({ baseUrl, fetch: (request) => globalThis.fetch(request) })
}
