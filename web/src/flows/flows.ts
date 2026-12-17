// Recording what the flow form records (S-005, S-006, ADR-0059, ADR-0060, ADR-0061,
// ADR-0064, ADR-0065): money in and money out, on a date or over a period; transfers
// come with S-007. The rules are the backend's. This turns what was entered into the request, the refusals into messages
// at the fields they are about, and the recorded transaction into the status line. The
// account used last is a preference of this browser, not a fact, so it is kept in the
// browser's storage, never in the database (ADR-0028).
import { amountText, dateText, type AccountRow } from '../accounts/accounts'
import type { ApiClient, NewTransaction, Transaction } from '../api/client'
import { dateLabel, intervalLabel, readDate } from '../ui/readDate'

/** What the form records, as the toggle chooses it (ADR-0060, decision 1). */
export type FlowKind = 'money_in' | 'money_out'

/** A flow as entered: the chosen IDs, the date or period and the amount as typed. */
export type MoneyInEntry = {
  account: string | null
  counterparty: string | null
  date: string
  amount: string
  note: string
}

/** The fields a message can be about; `kind` is the toggle (ADR-0060). */
export type FlowField = 'kind' | 'account' | 'counterparty' | 'date' | 'amount'

export type RecordMoneyInResult =
  | { kind: 'recorded'; transaction: Transaction }
  | { kind: 'invalid'; field: FlowField; message: string }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

/** The accounts a flow can be recorded on: those with a starting point (ADR-0015). */
export function trackedAccounts(rows: readonly AccountRow[]): AccountRow[] {
  return rows.filter((row) => row.openingBalance !== null)
}

/**
 * What the form starts with, and goes back to after a save (ADR-0059, decision 2):
 * today, the account used last if the form offers it, the rest empty.
 */
export function initialEntry(
  today: string,
  tracked: readonly AccountRow[],
  lastAccount: string | null,
): MoneyInEntry {
  return {
    account: tracked.some(({ id }) => id === lastAccount) ? lastAccount : null,
    counterparty: null,
    date: dateLabel(today),
    amount: '',
    note: '',
  }
}

const lastAccountKey = 'iasion.flows.last-account'

/** Remembers the account used last; a browser that refuses storage just forgets it. */
export function rememberAccount(storage: Pick<Storage, 'setItem'>, account: string) {
  try {
    storage.setItem(lastAccountKey, account)
  } catch {
    // Private mode or a full quota: only the default is lost.
  }
}

/** The account used last in this browser, or `null`. */
export function rememberedAccount(storage: Pick<Storage, 'getItem'>): string | null {
  try {
    return storage.getItem(lastAccountKey)
  } catch {
    return null
  }
}

/**
 * The amount as the API takes it: no sign (ADR-0060, decision 3), digits with "," only
 * between groups of three, "." as the decimal point. Anything else could be misread,
 * e.g. a decimal comma.
 */
function readAmount(typed: string): string | { message: string } {
  const text = typed.trim()
  if (/^[-+−]/.test(text)) return { message: 'Enter the amount without a sign.' }
  if (!/^(\d{1,3}(,\d{3})+|\d+)(\.\d+)?$/.test(text)) {
    return { message: 'Enter the amount as a number, like 3800.00.' }
  }
  return text.replaceAll(',', '')
}

/** A refusal pointed at the field it is about, or `null` for one about no field. */
function fieldRefusal(
  error:
    { type?: string; opening_balance_date?: string | null; first_day?: string | null } | undefined,
  period: boolean,
): { kind: 'invalid'; field: FlowField; message: string } | null {
  const at = (field: FlowField, message: string) => ({ kind: 'invalid' as const, field, message })
  switch (error?.type) {
    case '/problems/before-opening-balance':
      // Said as the first day tracked, which the API names (ADR-0069, decision 6).
      if (!error.first_day) return at('date', 'Choose a later date.')
      return at(
        'date',
        period
          ? `Start the period on ${dateText(error.first_day)} or later, when tracking starts.`
          : `Choose ${dateText(error.first_day)} or later, when tracking starts.`,
      )
    case '/problems/after-today':
      return at(
        'date',
        period ? 'End the period today or earlier.' : 'Choose today or an earlier date.',
      )
    case '/problems/ends-before-it-starts':
      return at('date', 'It ends before it starts.')
    case '/problems/not-tracked':
      return at('account', 'Record a starting point for this account first.')
    case '/problems/zero-amount':
      return at('amount', 'Enter an amount more than zero.')
    case '/problems/not-whole-minor-units':
      return at('amount', 'Enter the amount in whole cents, like 3800.00.')
    case '/problems/amount-out-of-range':
      return at('amount', 'The amount is too large.')
    case '/problems/not-a-counterparty':
      return at('counterparty', 'Choose a counterparty, not a member.')
  }
  return null
}

/** The date or period the field reads, as the API takes it (ADR-0065, decisions 2 and 4). */
function readWhen(
  typed: string,
  today: string,
): { date: string } | { interval: { first: string; last: string } } | { message: string } {
  const reading = readDate(typed, today, 'interval', today)
  switch (reading.kind) {
    case 'empty':
      return { message: 'Enter a date.' }
    case 'rejected':
      return { message: reading.reason }
    case 'date':
      return { date: reading.date }
    case 'interval':
      return reading.start === reading.end
        ? { date: reading.start }
        : { interval: { first: reading.start, last: reading.end } }
  }
}

/**
 * Records money in or money out (ADR-0061, ADR-0065). What the form can tell before
 * asking (a choice missing, a date, period or amount it cannot read) is said at the
 * field without a request.
 */
export async function recordFlow(
  client: ApiClient,
  kind: FlowKind,
  entry: MoneyInEntry,
  today: string,
): Promise<RecordMoneyInResult> {
  if (entry.account === null) {
    return { kind: 'invalid', field: 'account', message: 'Choose an account.' }
  }
  if (entry.counterparty === null) {
    const message = kind === 'money_in' ? 'Choose who it is from.' : 'Choose who it is to.'
    return { kind: 'invalid', field: 'counterparty', message }
  }
  const when = readWhen(entry.date, today)
  if ('message' in when) return { kind: 'invalid', field: 'date', message: when.message }
  const amount = readAmount(entry.amount)
  if (typeof amount !== 'string') {
    return { kind: 'invalid', field: 'amount', message: amount.message }
  }
  const body: NewTransaction = {
    recording: kind,
    account: entry.account,
    counterparty: entry.counterparty,
    ...when,
    amount: { amount, unit: 'EUR' },
    note: entry.note === '' ? null : entry.note,
  }
  try {
    const { data, error, response } = await client.POST('/api/transactions', { body })
    if (data) return { kind: 'recorded', transaction: data }
    const refusal = fieldRefusal(error, 'interval' in when)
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

/** Records money in (S-005): `recordFlow` for money in. */
export function recordMoneyIn(
  client: ApiClient,
  entry: MoneyInEntry,
  today: string,
): Promise<RecordMoneyInResult> {
  return recordFlow(client, 'money_in', entry, today)
}

/**
 * The status line after a save (ADR-0059, decision 3): "Recorded EUR 3,800.00 from
 * ACME GmbH into Joint current account, Wed 28 Oct 2026", or for money out "Recorded
 * EUR 54.20 to Corner Grocer from Joint current account, Wed 14 Oct 2026". A period is
 * named as the date field shows it.
 */
export function statusText(transaction: Transaction): string {
  const [own, theirs] = transaction.flows
  const account = own?.account.kind === 'registered' ? own.account.name : ''
  const party = theirs?.account.kind === 'implicit' ? (theirs.account.party.name ?? '') : ''
  const signed = own?.amount.amount ?? '0'
  const out = signed.startsWith('-')
  const amount = amountText(out ? signed.slice(1) : signed)
  const validTime = transaction.valid_time
  const when =
    'date' in validTime ? dateLabel(validTime.date) : intervalLabel(validTime.first, validTime.last)
  return out
    ? `Recorded EUR ${amount} to ${party} from ${account}, ${when}`
    : `Recorded EUR ${amount} from ${party} into ${account}, ${when}`
}
