// Loading and registering accounts, and recording their opening balances, as results
// the accounts section renders (S-003, S-004, ADR-0015, ADR-0019, ADR-0023, ADR-0027,
// ADR-0030, ADR-0055, ADR-0056; docs/conventions.md: view logic outside components).
// When to start tracking an account is asked when registering it, or later; the
// starting point is sent the same way both times.
// The rules are the backend's; this only turns the form into a request and the answers
// into what the section shows.
import type { Account, ApiClient, NewOpeningBalance } from '../api/client'
import { equalShares, parseShare, percentText, type Fraction } from './shares'
import { readDate } from '../ui/readDate'

export type AccountOwnerRow = { id: string; name: string; share: Fraction }

export type AccountRow = {
  id: string
  name: string
  /** The institution's name, or `null` for an account at none, such as cash. */
  institution: string | null
  owners: AccountOwnerRow[]
  /**
   * The balance at the end of `date` (`YYYY-MM-DD`), an exact decimal string in EUR, or
   * `null` without a starting point: unknown, never zero (S-004).
   */
  openingBalance: { date: string; amount: string } | null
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
export type StartingPointField = 'balance' | 'date' | 'openedOn'

/** The answers to "Start tracking" (S-004); "Later" only while registering. */
export type StartTrackingAnswer = 'opening-day' | 'balance' | 'later'

/** "Start tracking" as entered: the answer, and the fields of both starting points. */
export type StartTrackingEntry = {
  answer: StartTrackingAnswer | null
  /** As typed. */
  balance: string
  /** As typed into the date field: the day the balance holds at the end of. */
  date: string
  /** As typed into the date field. */
  openedOn: string
}

/** A date of the starting point that cannot be read, at its field. */
export type StartingPointRefusal = { kind: 'invalid'; field: StartingPointField; message: string }

/**
 * What was entered as the form sends it: a starting point with its dates read
 * (ADR-0057), later, no answer yet, or the date field that cannot be read. `today` is
 * the household's, `YYYY-MM-DD`; "Opened on" may be tomorrow (ADR-0015), so it reads
 * up to then.
 */
export function startTracking(
  entry: StartTrackingEntry,
  today: string,
): OpeningBalanceForm | 'later' | null | StartingPointRefusal {
  switch (entry.answer) {
    case 'balance': {
      const date = readDateField(entry.date, today, today)
      if (typeof date !== 'string') return { kind: 'invalid', field: 'date', message: date.message }
      return { startingPoint: 'existing', date, balance: entry.balance }
    }
    case 'opening-day': {
      const openedOn = readDateField(entry.openedOn, dayAfter(today), today)
      if (typeof openedOn !== 'string') {
        return { kind: 'invalid', field: 'openedOn', message: openedOn.message }
      }
      return { startingPoint: 'new', openedOn }
    }
    case 'later':
      return 'later'
    case null:
      return null
  }
}

/** A date field's text as `YYYY-MM-DD`, or what to say at the field. */
function readDateField(text: string, latest: string, today: string): string | { message: string } {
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
    owners: account.owners.map(({ party, name, share }) => ({ id: party, name, share })),
    openingBalance: account.opening_balance
      ? { date: account.opening_balance.date, amount: account.opening_balance.balance.amount }
      : null,
  }
}

const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']

/** A date given as `YYYY-MM-DD` as running text shows it: "30 Sep 2026". */
function dateText(date: string): string {
  const [year, month, day] = date.split('-')
  return `${Number(day)} ${months[Number(month) - 1] ?? month} ${year}`
}

/**
 * An exact decimal string with two decimals and grouped thousands: "-2,450.00". Works on
 * the text, never through a floating-point number, so no amount is rounded (ADR-0019).
 */
export function amountText(amount: string): string {
  const negative = amount.startsWith('-')
  const [whole = '0', fraction = ''] = (negative ? amount.slice(1) : amount).split('.')
  const grouped = whole.replace(/\B(?=(\d{3})+(?!\d))/g, ',')
  return `${negative ? '-' : ''}${grouped}.${fraction.padEnd(2, '0')}`
}

/** The civil date after `date`, both `YYYY-MM-DD`: the latest day a new account may open. */
export function dayAfter(date: string): string {
  const day = new Date(`${date}T00:00:00Z`)
  day.setUTCDate(day.getUTCDate() + 1)
  return day.toISOString().slice(0, 10)
}

/** "Opening balance EUR 2,450.00 at the end of 30 Sep 2026", or `null` without one. */
export function openingBalanceText(account: AccountRow): string | null {
  const opening = account.openingBalance
  if (!opening) return null
  return `Opening balance EUR ${amountText(opening.amount)} at the end of ${dateText(opening.date)}`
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
    openingBalance = openingBalanceBody(startTracking)
    if (openingBalance === null) return unreadableBalance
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
      const refusal = startingPointRefusal(error?.type, startTracking)
      if (refusal) return refusal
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

/** A starting point (ADR-0015, decision 2), as the API names its two options. */
export type OpeningBalanceForm =
  /** "From a balance": `balance` as typed, at the end of `date` (`YYYY-MM-DD`). */
  | { startingPoint: 'existing'; date: string; balance: string }
  /** "From its opening day": opened on `openedOn` (`YYYY-MM-DD`). */
  | { startingPoint: 'new'; openedOn: string }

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

const unreadableBalance = {
  kind: 'invalid',
  field: 'balance',
  message: 'Enter the balance as an amount, like 2450.00.',
} as const

/** The starting point as the API takes it, or `null` if the balance cannot be read. */
function openingBalanceBody(form: OpeningBalanceForm): NewOpeningBalance | null {
  if (form.startingPoint === 'new')
    return { starting_point: 'new_account', opened_on: form.openedOn }
  const amount = balanceAmount(form.balance)
  if (amount === null) return null
  return {
    starting_point: 'existing_account',
    date: form.date,
    balance: { amount, unit: 'EUR' },
  }
}

/**
 * A refusal of the starting point, pointed at the field the member entered: whole cents
 * and the range at the balance, a date after today at the date, which for a new account
 * is the day before it opened (ADR-0015, ADR-0019, ADR-0030). `null` for any other.
 */
function startingPointRefusal(
  type: string | undefined,
  form: OpeningBalanceForm,
): { kind: 'invalid'; field: StartingPointField; message: string } | null {
  switch (type) {
    case '/problems/not-whole-minor-units':
      return {
        kind: 'invalid',
        field: 'balance',
        message: 'Enter the balance in whole cents, like 2450.00.',
      }
    case '/problems/amount-out-of-range':
      return { kind: 'invalid', field: 'balance', message: 'The balance is too large.' }
    case '/problems/after-today':
      return form.startingPoint === 'existing'
        ? { kind: 'invalid', field: 'date', message: 'Choose today or an earlier date.' }
        : { kind: 'invalid', field: 'openedOn', message: 'Choose tomorrow or an earlier date.' }
  }
  return null
}

/**
 * Records the account's starting point. Whole cents, today and the day before a new
 * account opened are the backend's rules; their refusals are pointed at the field the
 * member entered.
 */
export async function recordOpeningBalance(
  client: ApiClient,
  accountId: string,
  form: OpeningBalanceForm,
): Promise<RecordOpeningBalanceResult> {
  const body = openingBalanceBody(form)
  if (body === null) return unreadableBalance
  try {
    const { data, error, response } = await client.POST('/api/accounts/{id}/opening-balance', {
      params: { path: { id: accountId } },
      body,
    })
    if (data) return { kind: 'recorded', account: row(data) }
    const refusal = startingPointRefusal(error?.type, form)
    if (refusal) return refusal
    return {
      kind: 'refused',
      status: response.status,
      title: error?.title ?? `The server answered ${response.status}`,
    }
  } catch {
    return { kind: 'unreachable' }
  }
}
