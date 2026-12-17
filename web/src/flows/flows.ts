// Recording what the flow form records (S-005 to S-007, ADR-0059, ADR-0060, ADR-0061,
// ADR-0064, ADR-0065, ADR-0071): money in, money out and transfers, on a date or over a
// period. The rules are the backend's. This turns what was entered into the request,
// the refusals into messages at the fields they are about, and the recorded transaction
// into the status line. The
// account used last is a preference of this browser, not a fact, so it is kept in the
// browser's storage, never in the database (ADR-0028).
import { amountText, dateText, type AccountRow } from '../accounts/accounts'
import type { ApiClient, NewTransaction, Transaction } from '../api/client'
import { dateLabel, intervalLabel, readDate } from '../ui/readDate'

/** What the form records, as the toggle chooses it (ADR-0060, decision 1). */
export type FlowKind = 'money_in' | 'money_out' | 'transfer'

/**
 * A flow as entered: the chosen IDs, the date or period and the amounts as typed. A
 * transfer's From is `account`, its To is `to`; its fee and who charged it are `fee`
 * and `feeCounterparty` (ADR-0071, decision 8). Each kind reads only its own fields.
 */
export type FlowEntry = {
  account: string | null
  counterparty: string | null
  date: string
  amount: string
  note: string
  to: string | null
  fee: string
  feeCounterparty: string | null
}

/** The fields a message can be about; `kind` is the toggle (ADR-0060). */
export type FlowField =
  'kind' | 'account' | 'counterparty' | 'date' | 'amount' | 'to' | 'fee' | 'feeCounterparty'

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
): FlowEntry {
  return {
    account: tracked.some(({ id }) => id === lastAccount) ? lastAccount : null,
    counterparty: null,
    date: dateLabel(today),
    amount: '',
    note: '',
    to: null,
    fee: '',
    feeCounterparty: null,
  }
}

/**
 * Who "Charged by" starts with: the institution of the account the transfer comes
 * from, or nobody for an account at none, such as a cash wallet (ADR-0071, decision 8).
 */
export function chargedBy(from: string | null, rows: readonly AccountRow[]): string | null {
  return rows.find(({ id }) => id === from)?.institutionId ?? null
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
  if (!isAmount(text)) return { message: 'Enter the amount as a number, like 3800.00.' }
  return text.replaceAll(',', '')
}

/** The fee, read as the amount is (ADR-0071, decision 3). */
function readFee(typed: string): string | { message: string } {
  const text = typed.trim()
  if (/^[-+−]/.test(text)) return { message: 'Enter the fee without a sign.' }
  if (!isAmount(text)) return { message: 'Enter the fee as a number, like 2.00.' }
  return text.replaceAll(',', '')
}

function isAmount(text: string): boolean {
  return /^(\d{1,3}(,\d{3})+|\d+)(\.\d+)?$/.test(text)
}

/** What a refusal names, as far as the form needs it (ADR-0069, ADR-0071, decision 7). */
type Refusal = {
  type?: string
  opening_balance_date?: string | null
  first_day?: string | null
  accounts?: string[] | null
  pointer?: string | null
}

/**
 * A refusal pointed at the field it is about, or `null` for one about no field. A
 * transfer's refusal about an account is said at the field holding the account it
 * names, and one about the fee's amount at the fee (ADR-0071, decision 7).
 */
function fieldRefusal(
  error: Refusal | undefined,
  period: boolean,
  kind: FlowKind,
  entry: FlowEntry,
): { kind: 'invalid'; field: FlowField; message: string } | null {
  const at = (field: FlowField, message: string) => ({ kind: 'invalid' as const, field, message })
  const accountField: FlowField =
    kind === 'transfer' && error?.accounts?.[0] === entry.to && entry.to !== entry.account
      ? 'to'
      : 'account'
  const fee = error?.pointer === '/fee/amount'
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
      return at(accountField, 'Record a starting point for this account first.')
    case '/problems/same-account':
      return at('to', 'Choose an account other than the one it comes from.')
    case '/problems/zero-amount':
      return fee
        ? at('fee', 'Enter a fee more than zero.')
        : at('amount', 'Enter an amount more than zero.')
    case '/problems/not-whole-minor-units':
      return fee
        ? at('fee', 'Enter the fee in whole cents, like 2.00.')
        : at('amount', 'Enter the amount in whole cents, like 3800.00.')
    case '/problems/amount-out-of-range':
      return fee ? at('fee', 'The fee is too large.') : at('amount', 'The amount is too large.')
    case '/problems/not-a-counterparty':
      return at(
        kind === 'transfer' ? 'feeCounterparty' : 'counterparty',
        'Choose a counterparty, not a member.',
      )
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
 * Records money in, money out or a transfer (ADR-0061, ADR-0065, ADR-0071). What the
 * form can tell before asking (a choice missing, a date, period, amount or fee it
 * cannot read) is said at the field without a request.
 */
export async function recordFlow(
  client: ApiClient,
  kind: FlowKind,
  entry: FlowEntry,
  today: string,
): Promise<RecordMoneyInResult> {
  const invalid = (field: FlowField, message: string) => ({
    kind: 'invalid' as const,
    field,
    message,
  })
  if (entry.account === null) {
    return invalid(
      'account',
      kind === 'transfer' ? 'Choose where it comes from.' : 'Choose an account.',
    )
  }
  if (kind === 'transfer' && entry.to === null) return invalid('to', 'Choose where it goes.')
  if (kind !== 'transfer' && entry.counterparty === null) {
    return invalid(
      'counterparty',
      kind === 'money_in' ? 'Choose who it is from.' : 'Choose who it is to.',
    )
  }
  const when = readWhen(entry.date, today)
  if ('message' in when) return invalid('date', when.message)
  const amount = readAmount(entry.amount)
  if (typeof amount !== 'string') return invalid('amount', amount.message)
  const note = entry.note === '' ? null : entry.note
  let body: NewTransaction
  if (kind === 'transfer') {
    // An empty fee is no fee, whoever is chosen to have charged it (ADR-0071).
    let fee: { amount: { amount: string; unit: 'EUR' }; counterparty: string } | undefined
    if (entry.fee.trim() !== '') {
      const read = readFee(entry.fee)
      if (typeof read !== 'string') return invalid('fee', read.message)
      if (entry.feeCounterparty === null) {
        return invalid('feeCounterparty', 'Choose who charged the fee.')
      }
      fee = { amount: { amount: read, unit: 'EUR' }, counterparty: entry.feeCounterparty }
    }
    body = {
      recording: 'transfer',
      from: entry.account,
      to: entry.to!,
      ...when,
      amount: { amount, unit: 'EUR' },
      ...(fee ? { fee } : {}),
      note,
    }
  } else {
    body = {
      recording: kind,
      account: entry.account,
      counterparty: entry.counterparty!,
      ...when,
      amount: { amount, unit: 'EUR' },
      note,
    }
  }
  try {
    const { data, error, response } = await client.POST('/api/transactions', { body })
    if (data) return { kind: 'recorded', transaction: data }
    const refusal = fieldRefusal(error, 'interval' in when, kind, entry)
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
  entry: FlowEntry,
  today: string,
): Promise<RecordMoneyInResult> {
  return recordFlow(client, 'money_in', entry, today)
}

/**
 * The status line after a save (ADR-0059, decision 3): "Recorded EUR 3,800.00 from
 * ACME GmbH into Joint current account, Wed 28 Oct 2026", for money out "Recorded
 * EUR 54.20 to Corner Grocer from Joint current account, Wed 14 Oct 2026", and for a
 * transfer "Recorded EUR 200.00 from Joint current account to Alex's cash wallet, fee
 * EUR 2.00 to Example Bank, Sat 10 Oct 2026". A period is named as the date field shows
 * it.
 */
export function statusText(transaction: Transaction): string {
  const validTime = transaction.valid_time
  const when =
    'date' in validTime ? dateLabel(validTime.date) : intervalLabel(validTime.first, validTime.last)
  const registered = transaction.flows.filter(({ account }) => account.kind === 'registered')
  const name = (flow: Transaction['flows'][number] | undefined) =>
    flow?.account.kind === 'registered'
      ? flow.account.name
      : flow?.account.kind === 'implicit'
        ? (flow.account.party.name ?? '')
        : ''
  const unsigned = (signed: string) => amountText(signed.startsWith('-') ? signed.slice(1) : signed)
  if (registered.length === 2) {
    // A transfer: its flows are from, to and the fee, if any (ADR-0071, decision 2).
    const [from, to, fee] = transaction.flows
    const amount = unsigned(to?.amount.amount ?? '0')
    const charged = fee ? `, fee EUR ${unsigned(fee.amount.amount)} to ${name(fee)}` : ''
    return `Recorded EUR ${amount} from ${name(from)} to ${name(to)}${charged}, ${when}`
  }
  const [own, theirs] = transaction.flows
  const account = name(own)
  const party = name(theirs)
  const signed = own?.amount.amount ?? '0'
  const out = signed.startsWith('-')
  const amount = unsigned(signed)
  return out
    ? `Recorded EUR ${amount} to ${party} from ${account}, ${when}`
    : `Recorded EUR ${amount} from ${party} into ${account}, ${when}`
}
