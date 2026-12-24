// Recording what the flow form records (S-005 to S-007, ADR-0059, ADR-0060, ADR-0061,
// ADR-0064, ADR-0065, ADR-0072, ADR-0074): money in from a counterparty, money out to a
// counterparty or to another of the household's accounts, with a fee, on a date or over
// a period. The rules are the backend's. This turns what was entered into movements, the
// refusals into messages at the fields they point at, and the recorded transaction into
// its recent entry and what is said of it. The account used last is a preference of this
// browser, not a fact, so it is kept in the browser's storage, never in the database
// (ADR-0028).
import { amountText, dateText, type AccountRow } from '../accounts/accounts'
import type { ApiClient, NewTransaction, Transaction } from '../api/client'
import type { CounterpartyRow } from '../counterparties/counterparties'
import { dateLabel, intervalLabel, readDate } from '../ui/readDate'
import type { RecentEntry } from '../ui/recentEntries'

/** What the form records, as the toggle chooses it (ADR-0072, decision 8). */
export type FlowKind = 'money_in' | 'money_out'

/** A side of a movement: an account or a counterparty (ADR-0072, decision 2). */
export type Endpoint = { account: string } | { counterparty: string }

/**
 * A flow as entered: the chosen IDs, the date or period and the amounts as typed.
 * `other` is money in's From or money out's To; the fee and who charged it are money
 * out's (ADR-0072, decision 9).
 */
export type FlowEntry = {
  account: string | null
  other: Endpoint | null
  date: string
  amount: string
  note: string
  fee: string
  chargedBy: string | null
}

/** The fields a message can be about; `kind` is the toggle (ADR-0060). */
export type FlowField = 'kind' | 'account' | 'other' | 'date' | 'amount' | 'fee' | 'chargedBy'

export type RecordMoneyInResult =
  | { kind: 'recorded'; transaction: Transaction }
  | { kind: 'invalid'; field: FlowField; message: string }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

const kindHints: Record<FlowKind, string> = {
  money_in: 'Arriving from a counterparty.',
  money_out: 'Leaving one of your accounts, to a counterparty or to another of your accounts.',
}

/** What the chosen option means, under the toggle (ADR-0072, decision 8). */
export function kindHint(kind: FlowKind | null): string | null {
  return kind === null ? null : kindHints[kind]
}

/** An option of a combobox; `group` heads the options of one kind (components.md). */
export type EndpointOption = { value: string; label: string; group?: string }

/**
 * The combobox value of a side. An account and a counterparty never share one, whatever
 * their IDs.
 */
export function endpointValue(endpoint: Endpoint | null): string | null {
  if (endpoint === null) return null
  return 'account' in endpoint
    ? `account:${endpoint.account}`
    : `counterparty:${endpoint.counterparty}`
}

/** The side a combobox value stands for, or `null`. */
export function endpointOf(value: string | null): Endpoint | null {
  if (value === null) return null
  const [kind, id] = [value.slice(0, value.indexOf(':')), value.slice(value.indexOf(':') + 1)]
  if (kind === 'account') return { account: id }
  if (kind === 'counterparty') return { counterparty: id }
  return null
}

/** Money in's From: counterparties only, in the order listed (ADR-0072, decision 9). */
export function fromOptions(counterparties: readonly CounterpartyRow[]): EndpointOption[] {
  return counterparties.map(({ id, name }) => ({
    value: endpointValue({ counterparty: id })!,
    label: name,
  }))
}

/**
 * Money out's To: the counterparties, then the tracked accounts, in two groups
 * (ADR-0072, decision 9). The account it leaves is offered too: the backend says
 * `same-account`.
 */
export function toOptions(
  counterparties: readonly CounterpartyRow[],
  tracked: readonly AccountRow[],
): EndpointOption[] {
  return [
    ...counterparties.map(({ id, name }) => ({
      value: endpointValue({ counterparty: id })!,
      label: name,
      group: 'Counterparties',
    })),
    ...tracked.map(({ id, name }) => ({
      value: endpointValue({ account: id })!,
      label: name,
      group: 'Your accounts',
    })),
  ]
}

/**
 * The entry once the toggle changes (ADR-0060, decision 2): what both kinds share is
 * kept, but an account in To cannot be money in's From, so it is cleared then.
 */
export function switchKind(entry: FlowEntry, kind: FlowKind): FlowEntry {
  if (kind === 'money_in' && entry.other !== null && 'account' in entry.other) {
    return { ...entry, other: null }
  }
  return entry
}

/** Charged by: institutions only (ADR-0072, decision 10). */
export function chargedByOptions(
  counterparties: readonly CounterpartyRow[],
): { value: string; label: string }[] {
  return counterparties
    .filter(({ kind }) => kind === 'institution')
    .map(({ id, name }) => ({ value: id, label: name }))
}

/**
 * Who Charged by starts with: the institution of the account the money leaves, or
 * nobody for an account at none, such as a cash wallet (ADR-0072, decision 9).
 */
export function prefilledChargedBy(
  account: string | null,
  rows: readonly AccountRow[],
): string | null {
  return rows.find(({ id }) => id === account)?.institutionId ?? null
}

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
    other: null,
    date: dateLabel(today),
    amount: '',
    note: '',
    fee: '',
    chargedBy: null,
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
  if (!isAmount(text)) return { message: 'Enter the amount as a number, like 3800.00.' }
  return text.replaceAll(',', '')
}

/** The fee, read as the amount is (ADR-0072, decision 9). */
function readFee(typed: string): string | { message: string } {
  const text = typed.trim()
  if (/^[-+−]/.test(text)) return { message: 'Enter the fee without a sign.' }
  if (!isAmount(text)) return { message: 'Enter the fee as a number, like 2.00.' }
  return text.replaceAll(',', '')
}

function isAmount(text: string): boolean {
  return /^(\d{1,3}(,\d{3})+|\d+)(\.\d+)?$/.test(text)
}

/** What a refusal names, as far as the form needs it (ADR-0069, ADR-0072, decision 7). */
type Refusal = {
  type?: string
  opening_balance_date?: string | null
  first_day?: string | null
  pointer?: string | null
}

/**
 * The field a pointer into the request is about (ADR-0072, decision 7). Money in is one
 * movement from From into the account; money out is one from the account to To, and
 * its fee one from the account to who charged it (decision 9).
 */
function pointedField(pointer: string | null | undefined, kind: FlowKind): FlowField | null {
  switch (pointer) {
    case '/movements/0/amount':
      return 'amount'
    case '/movements/1/amount':
      return 'fee'
    case '/movements/0/from':
      return kind === 'money_in' ? 'other' : 'account'
    case '/movements/0/to':
      return kind === 'money_in' ? 'account' : 'other'
    case '/movements/1/from':
      return 'account'
    case '/movements/1/to':
      return 'chargedBy'
  }
  return null
}

/**
 * A refusal at the field it points at, or `null` for one about no field the form can
 * say it at.
 */
function fieldRefusal(
  error: Refusal | undefined,
  period: boolean,
  kind: FlowKind,
): { kind: 'invalid'; field: FlowField; message: string } | null {
  const at = (field: FlowField, message: string) => ({ kind: 'invalid' as const, field, message })
  const field = pointedField(error?.pointer, kind)
  const fee = field === 'fee'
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
      return at(field ?? 'account', 'Record a starting point for this account first.')
    case '/problems/same-account':
      return at(field ?? 'other', 'Choose an account other than the one it leaves.')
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
      return at(field ?? 'other', 'Choose a counterparty, not a member.')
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
 * Records money in or money out as movements (ADR-0061, ADR-0065, ADR-0072). What the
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
  if (entry.account === null) return invalid('account', 'Choose an account.')
  if (entry.other === null) {
    return invalid(
      'other',
      kind === 'money_in' ? 'Choose who it is from.' : 'Choose where it goes.',
    )
  }
  const when = readWhen(entry.date, today)
  if ('message' in when) return invalid('date', when.message)
  const amount = readAmount(entry.amount)
  if (typeof amount !== 'string') return invalid('amount', amount.message)
  const account = { account: entry.account }
  const movements: NewTransaction['movements'] =
    kind === 'money_in'
      ? [{ from: entry.other, to: account, amount: { amount, unit: 'EUR' } }]
      : [{ from: account, to: entry.other, amount: { amount, unit: 'EUR' } }]
  // Money out's fee is a movement of its own from the same account (ADR-0072,
  // decision 9). An empty fee is no fee, whoever is chosen to have charged it.
  if (kind === 'money_out' && entry.fee.trim() !== '') {
    const fee = readFee(entry.fee)
    if (typeof fee !== 'string') return invalid('fee', fee.message)
    if (entry.chargedBy === null) return invalid('chargedBy', 'Choose who charged the fee.')
    movements.push({
      from: account,
      to: { counterparty: entry.chargedBy },
      amount: { amount: fee, unit: 'EUR' },
    })
  }
  const body: NewTransaction = {
    ...when,
    movements,
    note: entry.note === '' ? null : entry.note,
  }
  try {
    const { data, error, response } = await client.POST('/api/transactions', { body })
    if (data) return { kind: 'recorded', transaction: data }
    const refusal = fieldRefusal(error, 'interval' in when, kind)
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
 * What a save says to screen readers (ADR-0074, decision 4), read from the flows, two per
 * movement (ADR-0072, decision 3): "Recorded EUR 3,800.00 from ACME GmbH into Joint
 * current account, Wed 28 Oct 2026"; for money out "Recorded EUR 54.20 to Corner Grocer
 * from Joint current account, Wed 14 Oct 2026"; to another account "Recorded EUR 200.00
 * from Joint current account to Alex's cash wallet, Sat 10 Oct 2026". A fee adds ", fee
 * EUR 2.00 to Example Bank" before the date. A period is named as the date field shows
 * it.
 */
export function statusText(transaction: Transaction): string {
  const validTime = transaction.valid_time
  const when =
    'date' in validTime ? dateLabel(validTime.date) : intervalLabel(validTime.first, validTime.last)
  type Flow = Transaction['flows'][number]
  const name = (flow: Flow | undefined) =>
    flow?.account.kind === 'registered'
      ? flow.account.name
      : flow?.account.kind === 'implicit'
        ? (flow.account.party.name ?? '')
        : ''
  const registered = (flow: Flow | undefined) => flow?.account.kind === 'registered'
  const [from, to, , charged] = transaction.flows
  const amount = amountText(to?.amount.amount ?? '0')
  const fee = charged ? `, fee EUR ${amountText(charged.amount.amount)} to ${name(charged)}` : ''
  if (!registered(from)) {
    return `Recorded EUR ${amount} from ${name(from)} into ${name(to)}${fee}, ${when}`
  }
  if (registered(to)) {
    return `Recorded EUR ${amount} from ${name(from)} to ${name(to)}${fee}, ${when}`
  }
  return `Recorded EUR ${amount} to ${name(to)} from ${name(from)}${fee}, ${when}`
}

/**
 * A recent entry for what was saved (ADR-0074, decision 2; components.md, Recent
 * entries), read from the flows as `statusText` reads them: from and to as the title;
 * the date or period, the kind and any fee with who charged it as the detail; the amount
 * that moved, with its unit. A move between the household's accounts is money out
 * (ADR-0072, decision 8).
 */
export function recentEntry(transaction: Transaction): RecentEntry {
  const validTime = transaction.valid_time
  const when =
    'date' in validTime ? dateLabel(validTime.date) : intervalLabel(validTime.first, validTime.last)
  type Flow = Transaction['flows'][number]
  const name = (flow: Flow | undefined) =>
    flow?.account.kind === 'registered'
      ? flow.account.name
      : flow?.account.kind === 'implicit'
        ? (flow.account.party.name ?? '')
        : ''
  const [from, to, , charged] = transaction.flows
  // The direction of the first movement, for the household (ADR-0012): from a
  // counterparty is in, between household accounts a transfer, otherwise out.
  const household = (flow: Flow | undefined) => flow?.account.kind === 'registered'
  const direction = !household(from) ? 'in' : household(to) ? 'transfer' : 'out'
  const sign = { in: '+', out: '−', transfer: '' }[direction]
  const moved = amountText((to?.amount.amount ?? '0').replace(/^-/, ''))
  const kind = direction === 'transfer' ? ' · Transfer' : ''
  const fee = charged ? ` · fee ${amountText(charged.amount.amount)} to ${name(charged)}` : ''
  return {
    id: transaction.id,
    title: `${name(from)} → ${name(to)}`,
    detail: `${when}${kind}${fee}`,
    note: transaction.note,
    direction,
    amount: `${sign}${moved}`,
    unit: to?.amount.unit ?? 'EUR',
  }
}

export type LastRecordedResult =
  | { kind: 'listed'; entries: RecentEntry[]; next: string | null }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

/** How many the list shows at first, and how many more "Show more" fetches (ADR-0074). */
const firstPage = 3
const nextPage = 10

/**
 * What `member` recorded, latest first, as rows (ADR-0074, decisions 2 and 8): the last
 * three, or after `after`, the next ten. `next` asks for the ones that follow.
 */
export async function lastRecorded(
  client: ApiClient,
  member: string,
  after?: string,
): Promise<LastRecordedResult> {
  const query =
    after === undefined
      ? { recorded_by: member, limit: firstPage }
      : { recorded_by: member, limit: nextPage, after }
  try {
    const { data, error, response } = await client.GET('/api/transactions', {
      params: { query },
    })
    if (data)
      return { kind: 'listed', entries: data.transactions.map(recentEntry), next: data.next }
    return {
      kind: 'refused',
      status: response.status,
      title: error?.title ?? `The server answered ${response.status}`,
    }
  } catch {
    return { kind: 'unreachable' }
  }
}

/* eslint-disable @typescript-eslint/no-unused-vars -- until S-008 is built */
// --- Correcting and voiding (S-008, ADR-0075). Not built yet. ---------------------------

/** A flow as a sentence names it: "EUR 54.20 to Corner Grocer from …, Wed 14 Oct 2026". */
export function flowText(_transaction: Transaction): string {
  throw new Error('S-008 is not built yet')
}

/**
 * What the form shows for a recorded transaction, to correct it, or `null` for one it
 * cannot hold: the form has one movement and money out's fee.
 */
export function enteredFlow(
  _transaction: Transaction,
): { kind: FlowKind; entry: FlowEntry } | null {
  throw new Error('S-008 is not built yet')
}

/** What a correction or a void meets when the fact changed meanwhile (ADR-0031). */
export type ChangedMeanwhile = { kind: 'not-current'; current: Transaction } | { kind: 'void' }

export type CorrectFlowResult =
  | { kind: 'corrected'; transaction: Transaction }
  /** Nothing was changed, so nothing was stored (ADR-0075, decision 8). */
  | { kind: 'unchanged' }
  | ChangedMeanwhile
  | { kind: 'invalid'; field: FlowField; message: string }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

/** Corrects `replaced` to what was entered; each flow continues by its role. */
export function correctFlow(
  _client: ApiClient,
  _replaced: Transaction,
  _kind: FlowKind,
  _entry: FlowEntry,
  _today: string,
): Promise<CorrectFlowResult> {
  throw new Error('S-008 is not built yet')
}

export type VoidFlowResult =
  | { kind: 'voided' }
  | ChangedMeanwhile
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

/** Voids `replaced`, in the version shown. */
export function voidFlow(_client: ApiClient, _replaced: Transaction): Promise<VoidFlowResult> {
  throw new Error('S-008 is not built yet')
}
