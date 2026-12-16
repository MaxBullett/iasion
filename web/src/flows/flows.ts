// Recording what the flow form records (S-005, ADR-0059, ADR-0060, ADR-0061): money in
// for now; money out comes with S-006 and transfers with S-007. The rules are the
// backend's. This turns what was entered into the request, the refusals into messages
// at the fields they are about, and the recorded transaction into the status line. The
// account used last is a preference of this browser, not a fact, so it is kept in the
// browser's storage, never in the database (ADR-0028).
import { amountText, dateText, readDateField, type AccountRow } from '../accounts/accounts'
import type { ApiClient, NewTransaction, Transaction } from '../api/client'
import { dateLabel } from '../ui/readDate'

/** Money in as entered: the chosen IDs, the date and amount as typed. */
export type MoneyInEntry = {
  account: string | null
  counterparty: string | null
  date: string
  amount: string
  note: string
}

export type FlowField = 'account' | 'counterparty' | 'date' | 'amount'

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
  error: { type?: string; opening_balance_date?: string | null } | undefined,
): { kind: 'invalid'; field: FlowField; message: string } | null {
  const at = (field: FlowField, message: string) => ({ kind: 'invalid' as const, field, message })
  switch (error?.type) {
    case '/problems/before-opening-balance':
      return error.opening_balance_date
        ? at(
            'date',
            `Choose a date after ${dateText(error.opening_balance_date)}, the account’s opening balance.`,
          )
        : at('date', 'Choose a later date.')
    case '/problems/after-today':
      return at('date', 'Choose today or an earlier date.')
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

/**
 * Records money in (ADR-0061). What the form can tell before asking (a choice missing,
 * a date or amount it cannot read) is said at the field without a request.
 */
export async function recordMoneyIn(
  client: ApiClient,
  entry: MoneyInEntry,
  today: string,
): Promise<RecordMoneyInResult> {
  if (entry.account === null) {
    return { kind: 'invalid', field: 'account', message: 'Choose an account.' }
  }
  if (entry.counterparty === null) {
    return { kind: 'invalid', field: 'counterparty', message: 'Choose who it is from.' }
  }
  const date = readDateField(entry.date, today, today)
  if (typeof date !== 'string') return { kind: 'invalid', field: 'date', message: date.message }
  const amount = readAmount(entry.amount)
  if (typeof amount !== 'string') {
    return { kind: 'invalid', field: 'amount', message: amount.message }
  }
  const body: NewTransaction = {
    recording: 'money_in',
    account: entry.account,
    counterparty: entry.counterparty,
    date,
    amount: { amount, unit: 'EUR' },
    note: entry.note === '' ? null : entry.note,
  }
  try {
    const { data, error, response } = await client.POST('/api/transactions', { body })
    if (data) return { kind: 'recorded', transaction: data }
    const refusal = fieldRefusal(error)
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

/**
 * The status line after a save (ADR-0059, decision 3): "Recorded EUR 3,800.00 from
 * ACME GmbH into Joint current account, Wed 28 Oct 2026".
 */
export function statusText(transaction: Transaction): string {
  const [into, from] = transaction.flows
  const account = into?.account.kind === 'registered' ? into.account.name : ''
  const party = from?.account.kind === 'implicit' ? (from.account.party.name ?? '') : ''
  return `Recorded EUR ${amountText(into?.amount.amount ?? '0')} from ${party} into ${account}, ${dateLabel(transaction.valid_time.date)}`
}
