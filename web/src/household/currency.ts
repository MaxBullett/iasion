// The currency the household counts in (S-017): the ones to choose from, what they are
// called, and changing it. Which currencies there are and when one may change are the
// backend's rules; the names are the browser's.
import type { ApiClient, Currency, FactVersion, Household, Problem } from '../api/client'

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

/** The household as the API answers it. */
export function householdState(household: Household): HouseholdState {
  return {
    timeZone: household.time_zone,
    today: household.today,
    currency: household.currency,
    version: household.version.number,
  }
}

/**
 * Names for the currencies Chromium has none for, as the Unicode CLDR has them, which is
 * where browsers take theirs from.
 */
const missingNames: Partial<Record<string, string>> = {
  SLE: 'Sierra Leonean leone',
  VED: 'Bolívar Soberano',
  XCG: 'Caribbean guilder',
  ZWG: 'Zimbabwean gold',
}

/** "Japanese yen (JPY)"; the code alone for one the browser has no name for. */
export function currencyText(code: string): string {
  // As within a sentence, "Japanese yen": `Intl.DisplayNames` writes "Japanese Yen".
  const named = new Intl.NumberFormat('en', {
    style: 'currency',
    currency: code,
    currencyDisplay: 'name',
    // "1 euro": "1.00" would be in the plural.
    maximumFractionDigits: 0,
  })
    .formatToParts(1)
    .find(({ type }) => type === 'currency')?.value
  const name = named === code ? missingNames[code] : named
  if (!name) return code
  return `${name.charAt(0).toUpperCase()}${name.slice(1)} (${code})`
}

/** The currencies as the picker offers them, by name. */
export function currencyOptions(
  currencies: readonly Currency[],
): { value: string; label: string }[] {
  return currencies
    .map(({ code }) => ({ value: code, label: currencyText(code) }))
    .sort((one, other) => one.label.localeCompare(other.label, 'en'))
}

/** The currency of an amount as the API writes it: with all of its currency's decimals. */
export function currencyOf(money: { amount: string; unit: string }): Currency {
  return { code: money.unit, decimals: money.amount.split('.')[1]?.length ?? 0 }
}

/** A whole amount with the currency's decimals: "3800.00", "3800" in yen. */
export function wholeAmount(whole: string, { decimals }: Currency): string {
  return decimals === 0 ? whole : `${whole}.${'0'.repeat(decimals)}`
}

/** How many decimals an amount may have: "with two decimals at most", "without decimals". */
export function decimalsText({ decimals }: Currency): string {
  if (decimals === 0) return 'without decimals'
  if (decimals === 1) return 'with one decimal at most'
  return `with ${{ 2: 'two', 3: 'three', 4: 'four' }[decimals] ?? decimals} decimals at most`
}

/**
 * What to say when an amount was refused for its currency: it was changed in another tab
 * since this page loaded. `null` for any other refusal.
 */
export function currencyChangedText(error: Problem | undefined): string | null {
  if (error?.type !== '/problems/not-the-household-currency' || !error.currency) return null
  return `The household now counts in ${currencyText(error.currency)}. Reload the page to go on.`
}

export async function loadCurrencies(client: ApiClient): Promise<CurrenciesResult> {
  try {
    const { data, response } = await client.GET('/api/currencies')
    if (data) return { kind: 'loaded', currencies: data }
    return {
      kind: 'refused',
      status: response.status,
      title: `The server answered ${response.status}`,
    }
  } catch {
    return { kind: 'unreachable' }
  }
}

/** Changes the currency of `replaced`, in the version shown, to the one with `code`. */
export async function changeCurrency(
  client: ApiClient,
  replaced: HouseholdState,
  code: string,
): Promise<ChangeCurrencyResult> {
  try {
    const { data, error, response } = await client.POST('/api/household/currency', {
      body: { currency: code, version: replaced.version },
    })
    if (data) return { kind: 'changed', household: householdState(data) }
    if (error?.type === '/problems/currency-in-use') {
      return {
        kind: 'in-use',
        message: 'An amount has been recorded, so the currency can no longer change.',
      }
    }
    if (
      error?.type === '/problems/version-not-current' &&
      error.current &&
      'time_zone' in error.current
    ) {
      return {
        kind: 'not-current',
        household: householdState(error.current),
        version: error.current.version,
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
