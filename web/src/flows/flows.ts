// Recording what the flow form records (S-005 to S-007, ADR-0059, ADR-0060, ADR-0061,
// ADR-0064, ADR-0065, ADR-0072, ADR-0074): money in from a counterparty, money out to a
// counterparty or to another of the household's accounts, with a fee, on a date or over
// a period. The rules are the backend's. This turns what was entered into flows, the
// refusals into messages at the fields they point at, and the recorded transaction into
// its recent entry and what is said of it. The account used last is a preference of this
// browser, not a fact, so it is kept in the browser's storage, never in the database
// (ADR-0028).
import { amountText, dateText, type AccountRow } from '../accounts/accounts'
import type {
  ApiClient,
  Currency,
  FactVersion,
  NewTransaction,
  Problem,
  Transaction,
} from '../api/client'
import { currencyChangedText, currencyOf, decimalsText, wholeAmount } from '../household/currency'
import type { CounterpartyRow } from '../counterparties/counterparties'
import { dateLabel, intervalLabel, readDate } from '../ui/readDate'
import type { RecentEntry } from '../ui/recentEntries'

/** What the form records, as the toggle chooses it (ADR-0072, decision 8). */
export type FlowKind = 'money_in' | 'money_out'

/** A side of a flow: an account or a counterparty (ADR-0072, decision 2). */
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
function readAmount(typed: string, currency: Currency): string | { message: string } {
  const text = typed.trim()
  if (/^[-+−]/.test(text)) return { message: 'Enter the amount without a sign.' }
  if (!isAmount(text))
    return { message: `Enter the amount as a number, like ${wholeAmount('3800', currency)}.` }
  return text.replaceAll(',', '')
}

/** The fee, read as the amount is (ADR-0072, decision 9). */
function readFee(typed: string, currency: Currency): string | { message: string } {
  const text = typed.trim()
  if (/^[-+−]/.test(text)) return { message: 'Enter the fee without a sign.' }
  if (!isAmount(text))
    return { message: `Enter the fee as a number, like ${wholeAmount('2', currency)}.` }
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
 * flow from From to the account; money out is one from the account to To, and
 * its fee one from the account to who charged it (decision 9).
 */
function pointedField(pointer: string | null | undefined, kind: FlowKind): FlowField | null {
  switch (pointer) {
    case '/flows/0/amount':
      return 'amount'
    case '/flows/1/amount':
      return 'fee'
    case '/flows/0/from':
      return kind === 'money_in' ? 'other' : 'account'
    case '/flows/0/to':
      return kind === 'money_in' ? 'account' : 'other'
    case '/flows/1/from':
      return 'account'
    case '/flows/1/to':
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
  currency: Currency,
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
        ? at('fee', `Enter the fee ${decimalsText(currency)}, like ${wholeAmount('2', currency)}.`)
        : at(
            'amount',
            `Enter the amount ${decimalsText(currency)}, like ${wholeAmount('3800', currency)}.`,
          )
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

type Invalid = { kind: 'invalid'; field: FlowField; message: string }

/** What the API takes for a flow as entered, or what to say at the field that is wrong. */
type FlowBody = Pick<NewTransaction, 'date' | 'interval' | 'flows'> & { note: string | null }

/**
 * What was entered as flows (ADR-0013, ADR-0065, ADR-0072). What the form can tell
 * before asking (a choice missing, a date, period, amount or fee it cannot read) is said
 * at the field without a request.
 */
function flowBody(
  kind: FlowKind,
  entry: FlowEntry,
  today: string,
  currency: Currency,
): FlowBody | Invalid {
  const invalid = (field: FlowField, message: string): Invalid => ({
    kind: 'invalid',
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
  const amount = readAmount(entry.amount, currency)
  if (typeof amount !== 'string') return invalid('amount', amount.message)
  const account = { account: entry.account }
  const flows: NewTransaction['flows'] =
    kind === 'money_in'
      ? [{ from: entry.other, to: account, amount: { amount, unit: currency.code } }]
      : [{ from: account, to: entry.other, amount: { amount, unit: currency.code } }]
  // Money out's fee is a flow of its own from the same account (ADR-0072,
  // decision 9). An empty fee is no fee, whoever is chosen to have charged it.
  if (kind === 'money_out' && entry.fee.trim() !== '') {
    const fee = readFee(entry.fee, currency)
    if (typeof fee !== 'string') return invalid('fee', fee.message)
    if (entry.chargedBy === null) return invalid('chargedBy', 'Choose who charged the fee.')
    flows.push({
      from: account,
      to: { counterparty: entry.chargedBy },
      amount: { amount: fee, unit: currency.code },
    })
  }
  return { ...when, flows, note: entry.note === '' ? null : entry.note }
}

/** A refusal about no field the form can say it at. */
function refused(status: number, title: string | undefined) {
  return { kind: 'refused' as const, status, title: title ?? `The server answered ${status}` }
}

/** Records money in or money out. */
export async function recordFlow(
  client: ApiClient,
  kind: FlowKind,
  entry: FlowEntry,
  today: string,
  currency: Currency,
): Promise<RecordMoneyInResult> {
  const body = flowBody(kind, entry, today, currency)
  if ('kind' in body) return body
  try {
    const { data, error, response } = await client.POST('/api/transactions', { body })
    if (data) return { kind: 'recorded', transaction: data }
    return (
      fieldRefusal(error, 'interval' in body, kind, currency) ??
      refused(response.status, currencyChangedText(error) ?? error?.title)
    )
  } catch {
    return { kind: 'unreachable' }
  }
}

/** Records money in (S-005): `recordFlow` for money in. */
export function recordMoneyIn(
  client: ApiClient,
  entry: FlowEntry,
  today: string,
  currency: Currency,
): Promise<RecordMoneyInResult> {
  return recordFlow(client, 'money_in', entry, today, currency)
}

type FlowSide = Transaction['flows'][number]['from']

/** The name of an account, or of the party for one outside the household. */
function sideName(side: FlowSide): string {
  return side.kind === 'registered' ? side.name : (side.party.name ?? '')
}

/** Whether a side of a flow is one of the household's accounts. */
function isAccount(side: FlowSide): boolean {
  return side.kind === 'registered'
}

/** A transaction's flow and the fee's, if it has one, as the form records them. */
function flowAndFee({ flows }: Transaction) {
  const [flow, fee] = flows
  // The API records and answers at least one.
  if (!flow) throw new Error('a transaction without flows')
  return { flow, fee }
}

/** "EUR 54.20", with the decimals of its currency (S-017). */
function moneyText({ amount, unit }: { amount: string; unit: string }): string {
  return `${unit} ${amountText(amount)}`
}

function whenText({ valid_time: validTime }: Transaction): string {
  return 'date' in validTime
    ? dateLabel(validTime.date)
    : intervalLabel(validTime.first, validTime.last)
}

/**
 * A flow as a sentence names it, read from its two sides: "EUR 3,800.00 from ACME GmbH into Joint current account, Wed 28 Oct 2026";
 * for money out "EUR 54.20 to Corner Grocer from Joint current account, Wed 14 Oct 2026";
 * to another account "EUR 200.00 from Joint current account to Alex's cash wallet, Sat 10
 * Oct 2026". A fee adds ", fee EUR 2.00 to Example Bank" before the date. A period is
 * named as the date field shows it.
 */
export function flowText(transaction: Transaction): string {
  const { flow, fee } = flowAndFee(transaction)
  const [from, to] = [sideName(flow.from), sideName(flow.to)]
  const amount = moneyText(flow.amount)
  const sides = !isAccount(flow.from)
    ? `from ${from} into ${to}`
    : isAccount(flow.to)
      ? `from ${from} to ${to}`
      : `to ${to} from ${from}`
  const charged = fee ? `, fee ${moneyText(fee.amount)} to ${sideName(fee.to)}` : ''
  return `${amount} ${sides}${charged}, ${whenText(transaction)}`
}

/**
 * Which flow a row's buttons are about (ADR-0075, decision 1): "EUR 54.20 to Corner
 * Grocer, Wed 14 Oct 2026", without the account and the fee.
 */
export function flowName(transaction: Transaction): string {
  const { flow } = flowAndFee(transaction)
  const side = isAccount(flow.from) ? `to ${sideName(flow.to)}` : `from ${sideName(flow.from)}`
  return `${moneyText(flow.amount)} ${side}, ${whenText(transaction)}`
}

/** What a save says to screen readers (ADR-0074, decision 4). */
export function statusText(transaction: Transaction): string {
  return `Recorded ${flowText(transaction)}`
}

/**
 * A recent entry for what was saved (ADR-0074, decision 2; components.md, Recent
 * entries), read from the flows as `statusText` reads them: from and to as the title;
 * the date or period, the kind and any fee with who charged it as the detail; the amount
 * that moved, with its unit. A move between the household's accounts is money out
 * (ADR-0072, decision 8).
 */
export function recentEntry(transaction: Transaction): RecentEntry {
  const { flow, fee } = flowAndFee(transaction)
  // The direction of the first flow, for the household (ADR-0013, decision 7): from a
  // counterparty is in, between household accounts a transfer, otherwise out.
  const direction = !isAccount(flow.from) ? 'in' : isAccount(flow.to) ? 'transfer' : 'out'
  const sign = { in: '+', out: '−', transfer: '' }[direction]
  const kind = direction === 'transfer' ? ' · Transfer' : ''
  const charged = fee ? ` · fee ${amountText(fee.amount.amount)} to ${sideName(fee.to)}` : ''
  return {
    id: transaction.id,
    title: `${sideName(flow.from)} → ${sideName(flow.to)}`,
    detail: `${whenText(transaction)}${kind}${charged}`,
    note: transaction.note,
    direction,
    amount: `${sign}${amountText(flow.amount.amount)}`,
    unit: flow.amount.unit,
  }
}

export type LastRecordedResult =
  | { kind: 'listed'; transactions: Transaction[]; next: string | null }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

/** How many the list shows at first, and how many more "Show more" fetches (ADR-0074). */
const firstPage = 3
const nextPage = 10

/**
 * What `member` recorded, latest first (ADR-0074, decisions 2 and 8): the last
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
    if (data) return { kind: 'listed', transactions: data.transactions, next: data.next }
    return {
      kind: 'refused',
      status: response.status,
      title: error?.title ?? `The server answered ${response.status}`,
    }
  } catch {
    return { kind: 'unreachable' }
  }
}

// --- Correcting and voiding (S-008, ADR-0075) -------------------------------------------

/**
 * What the form shows for a recorded transaction, to correct it, or `null` for one it
 * cannot hold: the form has one flow and money out's fee, to an account or a
 * counterparty.
 */
export function enteredFlow(transaction: Transaction): { kind: FlowKind; entry: FlowEntry } | null {
  const [flow, fee, ...others] = transaction.flows
  if (!flow || others.length > 0) return null
  const kind = isAccount(flow.from) ? 'money_out' : 'money_in'
  const [account, other] = kind === 'money_out' ? [flow.from, flow.to] : [flow.to, flow.from]
  if (!isAccount(account)) return null
  if (fee && (kind === 'money_in' || fee.from.id !== account.id || isAccount(fee.to))) return null
  return {
    kind,
    entry: {
      account: account.id,
      other: other.kind === 'registered' ? { account: other.id } : { counterparty: other.party.id },
      date: whenText(transaction),
      amount: amountText(flow.amount.amount),
      note: transaction.note ?? '',
      fee: fee ? amountText(fee.amount.amount) : '',
      chargedBy: fee?.to.kind === 'implicit' ? fee.to.party.id : null,
    },
  }
}

/** A flow's body with its amounts and note as values, to compare two (decision 8). */
function comparable(body: FlowBody): string {
  // "054.2" and "54.20" are one value: without leading and trailing zeros.
  const value = (amount: string) =>
    amount.replace(/^0+(?=\d)/, '').replace(/(\.\d*?)0*$/, (_, kept) => (kept === '.' ? '' : kept))
  const side = (endpoint: object) => Object.entries(endpoint)
  return JSON.stringify([
    body.date ?? null,
    body.interval ? [body.interval.first, body.interval.last] : null,
    body.flows.map(({ from, to, amount }) => [side(from), side(to), value(amount.amount)]),
    body.note?.trim() ?? '',
  ])
}

/**
 * Whether what was entered differs from `replaced`, so that there is something to save
 * (ADR-0075, decision 8). What cannot be read differs: saving says what is wrong.
 */
export function flowChanged(
  replaced: Transaction,
  kind: FlowKind,
  entry: FlowEntry,
  today: string,
): boolean {
  const recorded = enteredFlow(replaced)
  if (!recorded) return true
  const currency = currencyOf(replaced.flows[0]!.amount)
  const [before, after] = [
    flowBody(recorded.kind, recorded.entry, today, currency),
    flowBody(kind, entry, today, currency),
  ]
  if ('kind' in before || 'kind' in after) return true
  return comparable(before) !== comparable(after)
}

/** What a correction or a void meets when the fact changed meanwhile (ADR-0031). */
export type ChangedMeanwhile =
  | { kind: 'not-current'; current: Transaction }
  /** Who voided it, and when (ADR-0075, decision 10). */
  | { kind: 'void'; voided: FactVersion }

function changedMeanwhile(error: Problem | undefined): ChangedMeanwhile | null {
  switch (error?.type) {
    case '/problems/version-not-current':
      return error.current && 'flows' in error.current
        ? { kind: 'not-current', current: error.current }
        : null
    case '/problems/already-void':
      return error.voided ? { kind: 'void', voided: error.voided } : null
  }
  return null
}

export type CorrectFlowResult =
  | { kind: 'corrected'; transaction: Transaction }
  /** Nothing was changed, so nothing was stored (ADR-0075, decision 8). */
  | { kind: 'unchanged' }
  | ChangedMeanwhile
  | Invalid
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

/**
 * Corrects `replaced` to what was entered. Each flow continues by its role (ADR-0075,
 * decision 11): the flow the flow, whichever way it goes now, and the fee the fee.
 */
export async function correctFlow(
  client: ApiClient,
  replaced: Transaction,
  kind: FlowKind,
  entry: FlowEntry,
  today: string,
  currency: Currency,
): Promise<CorrectFlowResult> {
  const body = flowBody(kind, entry, today, currency)
  if ('kind' in body) return body
  const flows = body.flows.map((flow, index) => ({
    ...flow,
    continues: replaced.flows[index]?.id ?? null,
  }))
  try {
    const { data, error, response } = await client.POST('/api/transactions/{id}/correction', {
      params: { path: { id: replaced.id } },
      body: { ...body, flows, version: replaced.version.number },
    })
    if (data) {
      return data.version.number === replaced.version.number
        ? { kind: 'unchanged' }
        : { kind: 'corrected', transaction: data }
    }
    return (
      changedMeanwhile(error) ??
      fieldRefusal(error, 'interval' in body, kind, currency) ??
      refused(response.status, currencyChangedText(error) ?? error?.title)
    )
  } catch {
    return { kind: 'unreachable' }
  }
}

export type VoidFlowResult =
  | { kind: 'voided' }
  | ChangedMeanwhile
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

/** Voids `replaced`, in the version shown. */
export async function voidFlow(client: ApiClient, replaced: Transaction): Promise<VoidFlowResult> {
  try {
    const { error, response } = await client.POST('/api/transactions/{id}/void', {
      params: { path: { id: replaced.id } },
      body: { version: replaced.version.number },
    })
    if (response.ok) return { kind: 'voided' }
    return changedMeanwhile(error) ?? refused(response.status, error?.title)
  } catch {
    return { kind: 'unreachable' }
  }
}
