// Loading and registering accounts, and recording their opening balances, as results
// the accounts section renders (S-003, S-004, ADR-0015, ADR-0019, ADR-0023, ADR-0027,
// ADR-0030, ADR-0055, ADR-0056; docs/conventions.md: view logic outside components).
// When to start tracking an account is asked when registering it, or later; the
// starting point is sent the same way both times.
// The rules are the backend's; this only turns the form into a request and the answers
// into what the section shows.
import type {
  Account,
  ApiClient,
  Currency,
  FactVersion,
  NewOpeningBalance,
  Problem,
} from '../api/client'
import { currencyChangedText, decimalsText, wholeAmount } from '../household/currency'
import { equalShares, parseShare, percentText, type Fraction } from './shares'
import { dateLabel, readDate } from '../ui/readDate'

export type AccountOwnerRow = { id: string; name: string; share: Fraction }

export type AccountRow = {
  id: string
  name: string
  /** The institution's name, or `null` for an account at none, such as cash. */
  institution: string | null
  /** The institution's party ID, or `null` (ADR-0027; ADR-0071, decision 8). */
  institutionId: string | null
  owners: AccountOwnerRow[]
  /**
   * The balance at the end of `date` (`YYYY-MM-DD`), an exact decimal string, so
   * at the start of `firstDay`, the day after, from which it is tracked (ADR-0069); or
   * `null` without a starting point: unknown, never zero (S-004).
   */
  openingBalance: AccountOpeningBalance | null
}

export type AccountOpeningBalance = {
  /** Its own ID and version number, which a correction and a void name (ADR-0075). */
  id: string
  version: number
  date: string
  firstDay: string
  amount: string
  /** The currency's code (S-017). */
  unit: string
  /** Whether it can be voided: while the account has no flow (ADR-0015, decision 6). */
  canVoid: boolean
}

export type AccountsResult =
  | { kind: 'loaded'; accounts: AccountRow[] }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

export type RegisterAccountForm = {
  name: string
  /** In the order they are shown. `share` is the text entered, used when custom. */
  owners: { party: string; share: string }[]
  split: 'equal' | 'custom'
  /** A party of kind institution, or `null` for none. */
  institution: string | null
  despiteSameName: boolean
  /** When to start tracking it (S-004): a starting point, later, or not answered yet. */
  startTracking: OpeningBalanceForm | 'later' | null | StartingPointRefusal
}

/** The fields of a starting point that a refusal can point at. */
export type StartingPointField = 'firstDay' | 'balance'

/** The answers to "Start tracking" (S-004, ADR-0069). */
export type StartTrackingAnswer = 'from-day' | 'later'

/** "Start tracking" as entered: the answer, the first day and the balance at its start. */
export type StartTrackingEntry = {
  answer: StartTrackingAnswer | null
  /** As typed into the date field. */
  firstDay: string
  /** As typed: the balance at the start of the first day. */
  balance: string
}

/** A date of the starting point that cannot be read, at its field. */
export type StartingPointRefusal = { kind: 'invalid'; field: StartingPointField; message: string }

/**
 * What was entered as the form sends it: the first day read (ADR-0057) with the balance
 * as typed, later, no answer yet, or the first day that cannot be read. `today` is the
 * household's, `YYYY-MM-DD`, and the first day reads up to it: tracking starts today at
 * the latest (ADR-0069, decision 4).
 */
export function startTracking(
  entry: StartTrackingEntry,
  today: string,
): OpeningBalanceForm | 'later' | null | StartingPointRefusal {
  switch (entry.answer) {
    case 'from-day': {
      const firstDay = readDateField(entry.firstDay, today, today)
      if (typeof firstDay !== 'string') {
        return { kind: 'invalid', field: 'firstDay', message: firstDay.message }
      }
      return { firstDay, balance: entry.balance }
    }
    case 'later':
      return 'later'
    case null:
      return null
  }
}

/** A date field's text as `YYYY-MM-DD`, or what to say at the field. */
export function readDateField(
  text: string,
  latest: string,
  today: string,
): string | { message: string } {
  const reading = readDate(text, latest, 'date', today)
  switch (reading.kind) {
    case 'date':
      return reading.date
    case 'empty':
      return { message: 'Enter a date.' }
    case 'rejected':
      return { message: reading.reason }
    case 'interval':
      return { message: 'Enter one date, not two.' }
  }
}

export type RegisterAccountResult =
  | { kind: 'registered'; account: AccountRow }
  /** An account has this name already: a warning the member can override (ADR-0055). */
  | { kind: 'same-name'; message: string }
  | {
      kind: 'invalid'
      field: 'name' | 'owners' | 'shares' | 'startTracking' | StartingPointField
      message: string
    }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

const unreadableShares = 'Enter each share as a percentage, like 50, or a fraction, like 1/3.'

function row(account: Account): AccountRow {
  return {
    id: account.id,
    name: account.name,
    institution: account.institution?.name ?? null,
    institutionId: account.institution?.party ?? null,
    owners: account.owners.map(({ party, name, share }) => ({ id: party, name, share })),
    openingBalance: account.opening_balance
      ? {
          id: account.opening_balance.id,
          version: account.opening_balance.version.number,
          date: account.opening_balance.date,
          firstDay: account.opening_balance.first_day,
          amount: account.opening_balance.balance.amount,
          unit: account.opening_balance.balance.unit,
          canVoid: account.opening_balance.can_void,
        }
      : null,
  }
}

const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']

/** A date given as `YYYY-MM-DD` as running text shows it: "30 Sep 2026". */
export function dateText(date: string): string {
  const [year, month, day] = date.split('-')
  return `${Number(day)} ${months[Number(month) - 1] ?? month} ${year}`
}

/**
 * An exact decimal string as the API writes it, with all of its currency's decimals
 * (S-017), with grouped thousands: "-2,450.00". Works on the text, never through a
 * floating-point number, so no amount is rounded (ADR-0019).
 */
export function amountText(amount: string): string {
  const negative = amount.startsWith('-')
  const [whole = '0', fraction] = (negative ? amount.slice(1) : amount).split('.')
  const grouped = whole.replace(/\B(?=(\d{3})+(?!\d))/g, ',')
  return `${negative ? '-' : ''}${grouped}${fraction === undefined ? '' : `.${fraction}`}`
}

/**
 * "Tracked from Thu 1 Oct 2026, starting at EUR 2,450.00" (ADR-0069, decision 6), or
 * `null` without a starting point.
 */
export function openingBalanceText(account: AccountRow): string | null {
  const opening = account.openingBalance
  if (!opening) return null
  return `Tracked from ${dateLabel(opening.firstDay)}, starting at ${opening.unit} ${amountText(opening.amount)}`
}

/** The same within a sentence: "tracked from Thu 1 Oct 2026, starting at …". */
export function startingPointInText(account: AccountRow): string {
  return openingBalanceText(account)?.replace(/^T/, 't') ?? 'without a starting point'
}

/** The owners with their shares: "Alex 50% · Sam 50%". */
export function ownersText(account: AccountRow): string {
  return account.owners.map((owner) => `${owner.name} ${percentText(owner.share)}`).join(' · ')
}

export async function loadAccounts(client: ApiClient): Promise<AccountsResult> {
  try {
    const { data, error, response } = await client.GET('/api/accounts')
    if (data) return { kind: 'loaded', accounts: data.map(row) }
    return {
      kind: 'refused',
      status: response.status,
      title: error?.title ?? `The server answered ${response.status}`,
    }
  } catch {
    return { kind: 'unreachable' }
  }
}

/**
 * The shares to send, or `null` if one entered cannot be read. A sole owner owns the
 * whole account, whatever was entered while there were more (S-003).
 */
function shares(form: RegisterAccountForm): Fraction[] | null {
  if (form.split === 'equal' || form.owners.length === 1) return equalShares(form.owners.length)
  const parsed = form.owners.map((owner) => parseShare(owner.share))
  return parsed.every((share) => share !== null) ? (parsed as Fraction[]) : null
}

/**
 * Sends the name as entered: trimming and comparing are the backend's rules. Without
 * an owner, or with a share that cannot be read, nothing is sent.
 */
export async function registerAccount(
  client: ApiClient,
  form: RegisterAccountForm,
  currency: Currency,
): Promise<RegisterAccountResult> {
  if (form.owners.length === 0) {
    return { kind: 'invalid', field: 'owners', message: 'Choose at least one owner.' }
  }
  const fractions = shares(form)
  if (fractions === null) return { kind: 'invalid', field: 'shares', message: unreadableShares }
  const startTracking = form.startTracking
  if (startTracking === null) {
    return { kind: 'invalid', field: 'startTracking', message: 'Choose when to start tracking.' }
  }
  let openingBalance: NewOpeningBalance | null = null
  if (startTracking !== 'later' && 'kind' in startTracking) return startTracking
  if (startTracking !== 'later') {
    openingBalance = openingBalanceBody(startTracking, currency)
    if (openingBalance === null) return unreadableBalance(currency)
  }
  try {
    const { data, error, response } = await client.POST('/api/accounts', {
      body: {
        name: form.name,
        owners: form.owners.map((owner, index) => ({
          party: owner.party,
          share: fractions[index]!,
        })),
        institution: form.institution,
        despite_same_name: form.despiteSameName,
        opening_balance: openingBalance,
      },
    })
    if (data) return { kind: 'registered', account: row(data) }
    switch (error?.type) {
      case '/problems/same-name':
        return {
          kind: 'same-name',
          message: `An account named “${form.name.trim()}” exists already. Register another one anyway?`,
        }
      case '/problems/empty-name':
        return { kind: 'invalid', field: 'name', message: 'Enter a name.' }
      case '/problems/shares-do-not-sum-to-one':
        if (error.sum) {
          return {
            kind: 'invalid',
            field: 'shares',
            message: `The shares add up to ${percentText(error.sum)}, not 100%.`,
          }
        }
        break
    }
    if (startTracking !== 'later') {
      const refusal = startingPointRefusal(error?.type, currency)
      if (refusal) return refusal
    }
    return {
      kind: 'refused',
      status: response.status,
      title: currencyChangedText(error) ?? error?.title ?? `The server answered ${response.status}`,
    }
  } catch {
    return { kind: 'unreachable' }
  }
}

/** A starting point (ADR-0015, decision 2), as the API names its two options. */
export type OpeningBalanceForm =
  /** "From a day": tracked from `firstDay` (`YYYY-MM-DD`), `balance` as typed at its start. */
  { firstDay: string; balance: string }

export type RecordOpeningBalanceResult =
  | { kind: 'recorded'; account: AccountRow }
  | { kind: 'invalid'; field: StartingPointField; message: string }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

/**
 * A balance as typed, as the decimal string the API takes: an optional leading minus,
 * digits with "," only between groups of three, and "." as the decimal point. Anything
 * else could be misread, e.g. a decimal comma, so it is `null`.
 */
function balanceAmount(typed: string): string | null {
  const text = typed.trim()
  if (!/^-?(\d{1,3}(,\d{3})+|\d+)(\.\d+)?$/.test(text)) return null
  return text.replaceAll(',', '')
}

function unreadableBalance(currency: Currency) {
  return {
    kind: 'invalid',
    field: 'balance',
    message: `Enter the balance as an amount, like ${wholeAmount('2450', currency)}.`,
  } as const
}

/** The starting point as the API takes it, or `null` if the balance cannot be read. */
function openingBalanceBody(
  form: OpeningBalanceForm,
  currency: Currency,
): NewOpeningBalance | null {
  const amount = balanceAmount(form.balance)
  if (amount === null) return null
  return { first_day: form.firstDay, balance: { amount, unit: currency.code } }
}

/**
 * A refusal of the starting point, pointed at the field the member entered: too many decimals
 * and the range at the balance, a first day after today at the first day (ADR-0019,
 * ADR-0030, ADR-0069). `null` for any other.
 */
function startingPointRefusal(
  type: string | undefined,
  currency: Currency,
): { kind: 'invalid'; field: StartingPointField; message: string } | null {
  switch (type) {
    case '/problems/not-whole-minor-units':
      return {
        kind: 'invalid',
        field: 'balance',
        message: `Enter the balance ${decimalsText(currency)}, like ${wholeAmount('2450', currency)}.`,
      }
    case '/problems/amount-out-of-range':
      return { kind: 'invalid', field: 'balance', message: 'The balance is too large.' }
    case '/problems/after-today':
      return { kind: 'invalid', field: 'firstDay', message: 'Choose today or an earlier day.' }
  }
  return null
}

/**
 * Records the account's starting point. How many decimals and the latest first day are the
 * backend's rules; their refusals are pointed at the field the member entered.
 */
export async function recordOpeningBalance(
  client: ApiClient,
  accountId: string,
  form: OpeningBalanceForm,
  currency: Currency,
): Promise<RecordOpeningBalanceResult> {
  const body = openingBalanceBody(form, currency)
  if (body === null) return unreadableBalance(currency)
  try {
    const { data, error, response } = await client.POST('/api/accounts/{id}/opening-balance', {
      params: { path: { id: accountId } },
      body,
    })
    if (data) return { kind: 'recorded', account: row(data) }
    const refusal = startingPointRefusal(error?.type, currency)
    if (refusal) return refusal
    return {
      kind: 'refused',
      status: response.status,
      title: currencyChangedText(error) ?? error?.title ?? `The server answered ${response.status}`,
    }
  } catch {
    return { kind: 'unreachable' }
  }
}

// --- Correcting and voiding a starting point (S-008, ADR-0075) --------------------------

/** What the form shows for a recorded starting point, to correct it. */
export function enteredStartingPoint(recorded: AccountOpeningBalance): StartTrackingEntry {
  return {
    answer: 'from-day',
    firstDay: dateLabel(recorded.firstDay),
    balance: amountText(recorded.amount),
  }
}

/**
 * Whether what was entered differs from `replaced`, so that there is something to save
 * (ADR-0075, decision 8). What cannot be read differs: saving says what is wrong.
 */
export function startingPointChanged(
  replaced: AccountOpeningBalance,
  entry: StartTrackingEntry,
  today: string,
): boolean {
  const form = startTracking(entry, today)
  if (form === null || form === 'later' || 'kind' in form) return true
  const balance = balanceAmount(form.balance)
  if (balance === null) return true
  // "02450" and "2,450.00" are one value: without leading and trailing zeros.
  const value = (amount: string) =>
    amount.replace(/^(-?)0+(?=\d)/, '$1').replace(/\.0*$|(\.\d*?)0+$/, '$1')
  return form.firstDay !== replaced.firstDay || value(balance) !== value(replaced.amount)
}

/** What a correction or a void meets when the starting point changed meanwhile. */
export type StartingPointConflict =
  /** The account as it is now, and who recorded that version, when (ADR-0031). */
  | { kind: 'not-current'; account: AccountRow; version: FactVersion }
  /** Who took it back, and when (ADR-0075, decision 10). */
  | { kind: 'void'; voided: FactVersion }

function startingPointConflict(error: Problem | undefined): StartingPointConflict | null {
  switch (error?.type) {
    case '/problems/version-not-current':
      return error.current && 'opening_balance' in error.current && error.current.opening_balance
        ? {
            kind: 'not-current',
            account: row(error.current),
            version: error.current.opening_balance.version,
          }
        : null
    case '/problems/already-void':
      return error.voided ? { kind: 'void', voided: error.voided } : null
  }
  return null
}

/**
 * The flows before a first day (ADR-0075, decision 16): "3 flows are before 15 Oct 2026,
 * the first on 2 Oct. Void them or choose an earlier day." The first one's year shows
 * only when it is another one.
 */
function flowsBeforeText(firstDay: string, dates: readonly string[]): string {
  const [first = firstDay] = dates
  const day = dateText(first)
  const on = first.slice(0, 4) === firstDay.slice(0, 4) ? day.replace(/ \d+$/, '') : day
  return dates.length === 1
    ? `1 flow is before ${dateText(firstDay)}, on ${on}. Void it or choose an earlier day.`
    : `${dates.length} flows are before ${dateText(firstDay)}, the first on ${on}. Void them or choose an earlier day.`
}

function refused(status: number, title: string | undefined) {
  return { kind: 'refused' as const, status, title: title ?? `The server answered ${status}` }
}

export type CorrectOpeningBalanceResult =
  | { kind: 'corrected'; account: AccountRow }
  /** Nothing was changed, so nothing was stored. */
  | { kind: 'unchanged' }
  | StartingPointConflict
  | StartingPointRefusal
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

/** Corrects the starting point `replaced`, in the version shown. */
export async function correctOpeningBalance(
  client: ApiClient,
  replaced: AccountOpeningBalance,
  form: OpeningBalanceForm,
  currency: Currency,
): Promise<CorrectOpeningBalanceResult> {
  const body = openingBalanceBody(form, currency)
  if (body === null) return unreadableBalance(currency)
  try {
    const { data, error, response } = await client.POST('/api/opening-balances/{id}/correction', {
      params: { path: { id: replaced.id } },
      body: { ...body, version: replaced.version },
    })
    if (data) {
      const account = row(data)
      return account.openingBalance?.version === replaced.version
        ? { kind: 'unchanged' }
        : { kind: 'corrected', account }
    }
    if (error?.type === '/problems/facts-before-first-day' && error.transactions?.length) {
      const dates = error.transactions.map(({ date }) => date)
      return {
        kind: 'invalid',
        field: 'firstDay',
        message: flowsBeforeText(form.firstDay, dates),
      }
    }
    return (
      startingPointConflict(error) ??
      startingPointRefusal(error?.type, currency) ??
      refused(response.status, currencyChangedText(error) ?? error?.title)
    )
  } catch {
    return { kind: 'unreachable' }
  }
}

export type VoidOpeningBalanceResult =
  | { kind: 'voided'; account: AccountRow }
  /** A flow recorded meanwhile needs it. */
  | { kind: 'invalid'; field: 'startTracking'; message: string }
  | StartingPointConflict
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

/**
 * Voids the starting point `replaced`, in the version shown: what "Later" does when
 * correcting it (ADR-0075, decision 4).
 */
export async function voidOpeningBalance(
  client: ApiClient,
  replaced: AccountOpeningBalance,
): Promise<VoidOpeningBalanceResult> {
  try {
    const { data, error, response } = await client.POST('/api/opening-balances/{id}/void', {
      params: { path: { id: replaced.id } },
      body: { version: replaced.version },
    })
    if (data) return { kind: 'voided', account: row(data) }
    if (error?.type === '/problems/opening-balance-in-use') {
      return {
        kind: 'invalid',
        field: 'startTracking',
        message: 'This account has flows now, so it needs its starting point.',
      }
    }
    return startingPointConflict(error) ?? refused(response.status, error?.title)
  } catch {
    return { kind: 'unreachable' }
  }
}
