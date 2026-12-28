// The currency the household counts in (S-017): the ones to choose from, what they are
// called, and changing it. Which currencies there are and when one may change are the
// backend's rules; the names are the browser's.
import type { ApiClient, Currency, FactVersion } from '../api/client'

/** The household as the page needs it, with the number of the version a change replaces. */
export type HouseholdState = {
  timeZone: string
  today: string
  currency: Currency
  version: number
}

export type CurrenciesResult =
  | { kind: 'loaded'; currencies: Currency[] }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

export type ChangeCurrencyResult =
  | { kind: 'changed'; household: HouseholdState }
  /** Someone changed it meanwhile: the household now, and who recorded that, when. */
  | { kind: 'not-current'; household: HouseholdState; version: FactVersion }
  /** An amount was recorded meanwhile, so it cannot change any more. */
  | { kind: 'in-use'; message: string }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

function notBuilt(...given: unknown[]): Error {
  return new Error(`not built yet (S-017), given ${given.length}`)
}

/** "Japanese yen (JPY)"; the code alone for one the browser has no name for. */
export function currencyText(code: string): string {
  throw notBuilt(code)
}

/** The currencies as the picker offers them, by name. */
export function currencyOptions(
  currencies: readonly Currency[],
): { value: string; label: string }[] {
  throw notBuilt(currencies)
}

export async function loadCurrencies(client: ApiClient): Promise<CurrenciesResult> {
  throw notBuilt(client)
}

/** Changes the currency of `replaced`, in the version shown, to the one with `code`. */
export async function changeCurrency(
  client: ApiClient,
  replaced: HouseholdState,
  code: string,
): Promise<ChangeCurrencyResult> {
  throw notBuilt(client, replaced, code)
}
