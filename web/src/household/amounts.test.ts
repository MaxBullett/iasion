// Amounts in the household's currency (S-017): sent and shown with its code, and with its
// decimals: none for the yen, three for the Kuwaiti dinar. How many an amount may have is
// the backend's rule (ADR-0019); its refusal is explained at the field.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { setupServer } from 'msw/node'
import {
  enteredStartingPoint,
  openingBalanceText,
  recordOpeningBalance,
  registerAccount,
  startingPointChanged,
  type AccountRow,
} from '../accounts/accounts'
import {
  createApiClient,
  type Currency,
  type NewAccount,
  type NewTransaction,
  type Problem,
} from '../api/client'
import {
  correctFlow,
  enteredFlow,
  flowChanged,
  flowName,
  recentEntry,
  recordFlow,
  statusText,
  type FlowEntry,
} from '../flows/flows'
import {
  correctTransactionHandler,
  exampleBank,
  householdAccounts,
  householdCounterparties,
  householdMembers,
  recordOpeningBalanceHandler,
  recordOpeningBalanceProblemHandler,
  recordTransactionHandler,
  recordTransactionProblemHandler,
  registerAccountHandler,
  registerAccountProblemHandler,
  transactionAnswer,
} from '../mocks/handlers'

const baseUrl = 'http://iasion.test'
const server = setupServer()
const client = createApiClient(baseUrl)

beforeAll(() => server.listen({ onUnhandledFrame: 'error' }))
afterEach(() => server.resetHandlers())
afterAll(() => server.close())

const euro: Currency = { code: 'EUR', decimals: 2 }
const dollar: Currency = { code: 'USD', decimals: 2 }
const yen: Currency = { code: 'JPY', decimals: 0 }
const dinar: Currency = { code: 'KWD', decimals: 3 }

const today = '2026-11-29'
const joint = householdAccounts[0]!.id
const grocer = householdCounterparties[1]!.id
const bank = exampleBank.id

/** Groceries from the joint account, with a fee to Example Bank. */
const groceries = (amount: string, fee = ''): FlowEntry => ({
  account: joint,
  other: { counterparty: grocer },
  date: '14.10.2026',
  amount,
  note: '',
  fee,
  chargedBy: fee === '' ? null : bank,
})

/** The groceries as recorded, `amount` and `fee` as the API writes them. */
const recorded = (unit: string, amount: string, fee: string) =>
  transactionAnswer({
    date: '2026-10-14',
    flows: [
      { from: { account: joint }, to: { counterparty: grocer }, amount: { amount, unit } },
      { from: { account: joint }, to: { counterparty: bank }, amount: { amount: fee, unit } },
    ],
  })

const tracked = (unit: string, amount: string): AccountRow => ({
  id: joint,
  name: 'Joint current account',
  institution: 'Example Bank',
  institutionId: bank,
  owners: [],
  openingBalance: {
    id: '019acb3e-0000-7000-b000-000000000001',
    version: 1,
    date: '2026-09-30',
    firstDay: '2026-10-01',
    amount,
    unit,
    canVoid: true,
  },
})

describe('what is sent', () => {
  /** S-017: "when I record an opening balance or a flow, then it is stored in USD". */
  it("is in the household's currency, for the flow and its fee", async () => {
    const received: NewTransaction[] = []
    server.use(recordTransactionHandler(baseUrl, (body) => received.push(body)))

    await recordFlow(client, 'money_out', groceries('54.20', '2.00'), today, dollar)

    expect(received[0]!.flows.map(({ amount }) => amount)).toEqual([
      { amount: '54.20', unit: 'USD' },
      { amount: '2.00', unit: 'USD' },
    ])
  })

  it("is in the household's currency, for a correction", async () => {
    const transaction = recorded('JPY', '1200', '110')
    const received: unknown[] = []
    server.use(correctTransactionHandler(baseUrl, transaction, (_, body) => received.push(body)))

    await correctFlow(client, transaction, 'money_out', groceries('1,300'), today, yen)

    expect(received).toMatchObject([{ flows: [{ amount: { amount: '1300', unit: 'JPY' } }] }])
  })

  it("is in the household's currency, for a starting point", async () => {
    const received: unknown[] = []
    server.use(recordOpeningBalanceHandler(baseUrl, (body) => received.push(body)))
    const form = { firstDay: '2026-10-01', balance: '245,000' }

    await recordOpeningBalance(client, joint, form, yen)

    expect(received).toEqual([
      { first_day: '2026-10-01', balance: { amount: '245000', unit: 'JPY' } },
    ])
  })

  it("is in the household's currency, for an account registered with one", async () => {
    const received: NewAccount[] = []
    server.use(registerAccountHandler(baseUrl, (body) => received.push(body)))

    await registerAccount(client, account('2450.000'), dinar)

    expect(received[0]!.opening_balance?.balance).toEqual({ amount: '2450.000', unit: 'KWD' })
  })
})

const account = (balance: string) => ({
  name: "Alex's current account",
  owners: [{ party: householdMembers[0]!.id, share: '' }],
  split: 'equal' as const,
  institution: null,
  despiteSameName: false,
  startTracking: { firstDay: '2026-10-01', balance },
})

describe('what is shown', () => {
  /** S-017: "every amount I see or enter says USD". */
  it("names the amount's own currency", () => {
    const transaction = recorded('USD', '3800.00', '2.00')

    expect(statusText(transaction)).toBe(
      'Recorded USD 3,800.00 to Grocery merchants from Joint current account, fee USD 2.00 to Example Bank, Wed 14 Oct 2026',
    )
    expect(flowName(transaction)).toBe('USD 3,800.00 to Grocery merchants, Wed 14 Oct 2026')
    expect(recentEntry(transaction)).toMatchObject({ amount: '−3,800.00', unit: 'USD' })
    expect(openingBalanceText(tracked('USD', '2450.00'))).toBe(
      'Tracked from Thu 1 Oct 2026, starting at USD 2,450.00',
    )
  })

  /** S-017: "stored and shown without decimals". */
  it('has no decimals in yen', () => {
    const transaction = recorded('JPY', '1200', '110')

    expect(flowName(transaction)).toBe('JPY 1,200 to Grocery merchants, Wed 14 Oct 2026')
    expect(recentEntry(transaction)).toMatchObject({ amount: '−1,200', unit: 'JPY' })
    expect(recentEntry(transaction).detail).toContain('fee 110 to Example Bank')
    expect(openingBalanceText(tracked('JPY', '-245000'))).toBe(
      'Tracked from Thu 1 Oct 2026, starting at JPY -245,000',
    )
    expect(enteredFlow(transaction)?.entry).toMatchObject({ amount: '1,200', fee: '110' })
    expect(enteredStartingPoint(tracked('JPY', '245000').openingBalance!).balance).toBe('245,000')
  })

  /** S-017: "stored and shown with three decimals". */
  it('has three decimals in dinar', () => {
    const transaction = recorded('KWD', '1.250', '0.100')

    expect(flowName(transaction)).toBe('KWD 1.250 to Grocery merchants, Wed 14 Oct 2026')
    expect(recentEntry(transaction)).toMatchObject({ amount: '−1.250', unit: 'KWD' })
    expect(openingBalanceText(tracked('KWD', '2450.500'))).toBe(
      'Tracked from Thu 1 Oct 2026, starting at KWD 2,450.500',
    )
  })
})

/** A correction can be saved once a value differs, not once it is written differently. */
describe('what has changed', () => {
  it('compares yen as values', () => {
    const transaction = recorded('JPY', '1200', '110')
    const shown = enteredFlow(transaction)!.entry
    const changed = (amount: string) =>
      flowChanged(transaction, 'money_out', { ...shown, amount }, today)

    expect(changed('1200')).toBe(false)
    expect(changed('1200.0')).toBe(false)
    expect(changed('120')).toBe(true)
    expect(changed('12000')).toBe(true)
  })

  it('compares a starting point in yen as values', () => {
    const opening = tracked('JPY', '245000').openingBalance!
    const changed = (balance: string) =>
      startingPointChanged(opening, { ...enteredStartingPoint(opening), balance }, today)

    expect(changed('245000')).toBe(false)
    expect(changed('2450')).toBe(true)
  })
})

describe('what is said at the field', () => {
  const tooPrecise = (pointer?: string): Problem => ({
    type: '/problems/not-whole-minor-units',
    title: 'The amount has more decimals than its currency',
    status: 422,
    ...(pointer ? { pointer } : {}),
  })

  /** S-017: "JPY 1,200.50 is rejected" and "KWD 1.2505 is rejected". */
  it('says how many decimals an amount may have', async () => {
    for (const [currency, amount, balance] of [
      [
        euro,
        'Enter the amount with two decimals at most, like 3800.00.',
        'Enter the balance with two decimals at most, like 2450.00.',
      ],
      [
        yen,
        'Enter the amount without decimals, like 3800.',
        'Enter the balance without decimals, like 2450.',
      ],
      [
        dinar,
        'Enter the amount with three decimals at most, like 3800.000.',
        'Enter the balance with three decimals at most, like 2450.000.',
      ],
    ] as const) {
      server.use(recordTransactionProblemHandler(baseUrl, tooPrecise('/flows/0/amount')))
      expect(
        await recordFlow(client, 'money_out', groceries('1.2505'), today, currency),
        currency.code,
      ).toEqual({ kind: 'invalid', field: 'amount', message: amount })

      server.use(recordOpeningBalanceProblemHandler(baseUrl, tooPrecise()))
      const form = { firstDay: '2026-10-01', balance: '1.2505' }
      expect(await recordOpeningBalance(client, joint, form, currency), currency.code).toEqual({
        kind: 'invalid',
        field: 'balance',
        message: balance,
      })
    }
  })

  it('says how many decimals a fee may have', async () => {
    server.use(recordTransactionProblemHandler(baseUrl, tooPrecise('/flows/1/amount')))

    expect(await recordFlow(client, 'money_out', groceries('1200', '110.5'), today, yen)).toEqual({
      kind: 'invalid',
      field: 'fee',
      message: 'Enter the fee without decimals, like 2.',
    })
  })

  /** The example of an amount that can be read is one the currency has. */
  it('gives an example in the currency when it cannot read an amount', async () => {
    expect(await recordFlow(client, 'money_out', groceries('12,50'), today, yen)).toEqual({
      kind: 'invalid',
      field: 'amount',
      message: 'Enter the amount as a number, like 3800.',
    })
    expect(
      await recordOpeningBalance(client, joint, { firstDay: '2026-10-01', balance: 'abc' }, dinar),
    ).toEqual({
      kind: 'invalid',
      field: 'balance',
      message: 'Enter the balance as an amount, like 2450.000.',
    })
  })

  /**
   * S-017: an amount in another currency than the household's is rejected. A form sends
   * one only when the currency was changed in another tab since the page loaded.
   */
  it('asks to reload the page when the currency changed meanwhile', async () => {
    const changed: Problem = {
      type: '/problems/not-the-household-currency',
      title: 'The household counts in another currency',
      status: 422,
      currency: 'JPY',
    }
    const answer = {
      kind: 'refused',
      status: 422,
      title: 'The household now counts in Japanese yen (JPY). Reload the page to go on.',
    }

    server.use(recordTransactionProblemHandler(baseUrl, { ...changed, pointer: '/flows/0/amount' }))
    expect(await recordFlow(client, 'money_out', groceries('54.20'), today, euro)).toEqual(answer)

    server.use(recordOpeningBalanceProblemHandler(baseUrl, changed))
    const form = { firstDay: '2026-10-01', balance: '2450.00' }
    expect(await recordOpeningBalance(client, joint, form, euro)).toEqual(answer)

    server.use(registerAccountProblemHandler(baseUrl, changed))
    expect(await registerAccount(client, account('2450.00'), euro)).toEqual(answer)
  })
})
