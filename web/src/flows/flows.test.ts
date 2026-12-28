// Recording a flow against a mocked API (S-005 to S-007, ADR-0059, ADR-0060, ADR-0072).
// The rules are the backend's; this only turns the form into flows, the answers into
// what the form shows at its fields, and the recorded transaction into the status line.
// The form resets to its defaults after a save: today, the account used last, the
// rest empty (ADR-0059). The account used last is remembered in the browser, per
// device: it is a preference, not a fact.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { setupServer } from 'msw/node'
import { createApiClient, type CounterpartyKindName, type Problem } from '../api/client'
import type { AccountRow } from '../accounts/accounts'
import {
  exampleBank,
  householdAccounts,
  householdCounterparties,
  householdMembers,
  moneyInAnswer,
  recordTransactionHandler,
  transactionAnswer,
  recordTransactionProblemHandler,
  recordTransactionUnreachableHandler,
  recordedTransactionsHandler,
  recordedTransactionsUnreachableHandler,
} from '../mocks/handlers'
import type { CounterpartyRow } from '../counterparties/counterparties'
import {
  chargedByOptions,
  endpointOf,
  endpointValue,
  fromOptions,
  initialEntry,
  kindHint,
  lastRecorded,
  prefilledChargedBy,
  recordFlow,
  recordMoneyIn,
  rememberAccount,
  rememberedAccount,
  recentEntry,
  statusText,
  switchKind,
  toOptions,
  trackedAccounts,
  type FlowEntry,
  type FlowKind,
} from './flows'

const baseUrl = 'http://iasion.test'
const server = setupServer()
const client = createApiClient(baseUrl)
/** What the household counts in (S-017). */
const euro = { code: 'EUR', decimals: 2 }

beforeAll(() => server.listen({ onUnhandledFrame: 'error' }))
afterEach(() => server.resetHandlers())
afterAll(() => server.close())

/** Today in the household's time zone in these tests (the mocked session's). */
const today = '2026-11-29'

/** The joint current account, tracked from the end of 2026-09-30. */
const joint = householdAccounts[0]!.id
/** Alex's cash wallet, without a starting point. */
const wallet = householdAccounts[1]!.id
const acme = householdCounterparties[0]!.id

const accountRows: AccountRow[] = [
  {
    id: joint,
    name: 'Joint current account',
    institution: 'Example Bank',
    institutionId: exampleBank.id,
    owners: [],
    openingBalance: {
      id: '019acb3e-0000-7000-b000-000000000001',
      version: 1,
      date: '2026-09-30',
      firstDay: '2026-10-01',
      amount: '2450.00',
      unit: 'EUR',
      canVoid: true,
    },
  },
  {
    id: wallet,
    name: "Alex's cash wallet",
    institution: null,
    institutionId: null,
    owners: [],
    openingBalance: null,
  },
]

/** The counterparties as the form lists them: ACME GmbH, Grocery merchants, Example Bank. */
const counterpartyRows: CounterpartyRow[] = [...householdCounterparties, exampleBank].map(
  ({ id, name, party_kind }) => ({ id, name, kind: party_kind as CounterpartyKindName }),
)

/** S-005's salary as entered: EUR 3,800.00 from ACME GmbH into the joint account. */
const salary: FlowEntry = {
  account: joint,
  other: { counterparty: acme },
  date: '28.10',
  amount: '3,800.00',
  note: 'October salary, includes bonus',
  fee: '',
  chargedBy: null,
}

async function sentFor(entry: FlowEntry): Promise<unknown[]> {
  const received: unknown[] = []
  server.use(recordTransactionHandler(baseUrl, (body) => received.push(body)))
  await recordMoneyIn(client, entry, today, euro)
  return received
}

function refusing(problem: Problem & Record<string, unknown>) {
  server.use(recordTransactionProblemHandler(baseUrl, problem))
}

/** A storage like the browser's local storage, in memory. */
function memoryStorage(): Pick<Storage, 'getItem' | 'setItem'> {
  const items = new Map<string, string>()
  return {
    getItem: (key) => items.get(key) ?? null,
    setItem: (key, value) => void items.set(key, value),
  }
}

describe('trackedAccounts', () => {
  /**
   * S-005: "Given an account without an opening balance, when I record a flow on it,
   * then it is rejected (ADR-0015)." The form offers only accounts it would take; the
   * backend still decides.
   */
  it('offers only the accounts with a starting point, in the order listed', () => {
    expect(trackedAccounts(accountRows).map(({ id }) => id)).toEqual([joint])
  })

  it('offers none when no account has a starting point', () => {
    expect(trackedAccounts([accountRows[1]!])).toEqual([])
  })
})

describe('initialEntry', () => {
  /**
   * ADR-0059, decision 2: the defaults are today and the account used last; the rest is
   * empty. ADR-0057, decision 9: today is shown as the field shows a date.
   */
  it('starts with today and the account used last, the rest empty', () => {
    expect(initialEntry(today, trackedAccounts(accountRows), joint)).toEqual({
      account: joint,
      other: null,
      date: 'Sun 29 Nov 2026',
      amount: '',
      note: '',
      fee: '',
      chargedBy: null,
    })
  })

  /** Before any flow is recorded, no account is chosen. */
  it('chooses no account when none was used yet', () => {
    expect(initialEntry(today, trackedAccounts(accountRows), null).account).toBeNull()
  })

  /** An account used last that the form no longer offers is not chosen. */
  it('chooses no account when the one used last is not offered', () => {
    expect(initialEntry(today, trackedAccounts(accountRows), wallet).account).toBeNull()
    expect(
      initialEntry(today, trackedAccounts(accountRows), '019acb3e-0000-7000-a000-0000000000ff')
        .account,
    ).toBeNull()
  })
})

describe('rememberAccount', () => {
  it('remembers the account used last, and nothing before any', () => {
    const storage = memoryStorage()
    expect(rememberedAccount(storage)).toBeNull()

    rememberAccount(storage, joint)
    expect(rememberedAccount(storage)).toBe(joint)

    rememberAccount(storage, wallet)
    expect(rememberedAccount(storage)).toBe(wallet)
  })

  /** A browser that refuses storage (private mode, a full quota) loses only the default. */
  it('forgets quietly when the browser refuses storage', () => {
    const blocked: Pick<Storage, 'getItem' | 'setItem'> = {
      getItem: () => {
        throw new Error('SecurityError')
      },
      setItem: () => {
        throw new Error('QuotaExceededError')
      },
    }
    expect(() => rememberAccount(blocked, joint)).not.toThrow()
    expect(rememberedAccount(blocked)).toBeNull()
  })
})

/** When a request is for: a date or an interval (ADR-0065). */
type When = { date: string } | { interval: { first: string; last: string } }

/** A request of money in from `counterparty` into the joint account. */
function moneyIn(counterparty: string, amount: string, when: When) {
  return {
    ...when,
    flows: [
      {
        from: { counterparty },
        to: { account: joint },
        amount: { amount, unit: 'EUR' as const },
      },
    ],
    note: null,
  }
}

/** A request of money out of the joint account to `to`, with a fee charged by `fee`. */
function moneyOut(
  to: { account: string } | { counterparty: string },
  amount: string,
  when: When,
  fee?: { amount: string; chargedBy: string },
) {
  return {
    ...when,
    flows: [
      { from: { account: joint }, to, amount: { amount, unit: 'EUR' as const } },
      ...(fee
        ? [
            {
              from: { account: joint },
              to: { counterparty: fee.chargedBy },
              amount: { amount: fee.amount, unit: 'EUR' as const },
            },
          ]
        : []),
    ],
    note: null,
  }
}

describe('kindHint', () => {
  /**
   * ADR-0072, decision 8: each option says what it means once chosen
   * (components.md, Toggle group); nothing is said before a choice.
   */
  it('says what money in and money out mean, and nothing before a choice', () => {
    expect(kindHint('money_in')).toBe('Arriving from a counterparty.')
    expect(kindHint('money_out')).toBe(
      'Leaving one of your accounts, to a counterparty or to another of your accounts.',
    )
    expect(kindHint(null)).toBeNull()
  })
})

describe('the other side', () => {
  /** ADR-0072, decision 9: money in comes from counterparties only. */
  it('offers counterparties as money in’s From, in the order listed', () => {
    expect(fromOptions(counterpartyRows)).toEqual(
      counterpartyRows.map(({ id, name }) => ({
        value: endpointValue({ counterparty: id }),
        label: name,
      })),
    )
  })

  /**
   * ADR-0072, decision 9: money out goes to counterparties, then to the tracked
   * accounts, in two groups. The account it leaves is offered too: the backend says
   * `same-account`, and an account missing from a list reads as a fault.
   */
  it('offers counterparties, then tracked accounts, as money out’s To', () => {
    expect(toOptions(counterpartyRows, trackedAccounts(accountRows))).toEqual([
      ...counterpartyRows.map(({ id, name }) => ({
        value: endpointValue({ counterparty: id }),
        label: name,
        group: 'Counterparties',
      })),
      {
        value: endpointValue({ account: joint }),
        label: 'Joint current account',
        group: 'Your accounts',
      },
    ])
  })

  /** An account and a counterparty never share a value, whatever their IDs. */
  it('tells an account from a counterparty in the value it chooses', () => {
    for (const endpoint of [{ account: joint }, { counterparty: acme }]) {
      expect(endpointOf(endpointValue(endpoint))).toEqual(endpoint)
    }
    expect(endpointValue({ account: joint })).not.toBe(endpointValue({ counterparty: joint }))
    expect(endpointOf(null)).toBeNull()
    expect(endpointValue(null)).toBeNull()
  })

  /**
   * ADR-0060, decision 2: fields both kinds share keep their values when the choice
   * changes. An account in To cannot be money in's From, so it is cleared then.
   */
  it('keeps what both kinds share when the choice changes, but no account as From', () => {
    const toAccount: FlowEntry = { ...salary, other: { account: wallet }, fee: '2.00' }
    expect(switchKind(toAccount, 'money_in')).toEqual({ ...toAccount, other: null })
    expect(switchKind(salary, 'money_out')).toEqual(salary)
    expect(switchKind(toAccount, 'money_out')).toEqual(toAccount)
  })
})

describe('Charged by', () => {
  /** ADR-0072, decision 10: the form offers institutions only. */
  it('offers institutions only', () => {
    expect(chargedByOptions(counterpartyRows)).toEqual([
      { value: exampleBank.id, label: 'Example Bank' },
    ])
  })

  /** ADR-0072, decision 9: prefilled with the institution of the account it leaves. */
  it('prefills the institution of the account', () => {
    expect(prefilledChargedBy(joint, accountRows)).toBe(exampleBank.id)
  })

  it('prefills nobody for an account at no institution, or none chosen', () => {
    expect(prefilledChargedBy(wallet, accountRows)).toBeNull()
    expect(prefilledChargedBy(null, accountRows)).toBeNull()
    expect(prefilledChargedBy('019acb3e-0000-7000-a000-0000000000ff', accountRows)).toBeNull()
  })
})

describe('recordMoneyIn', () => {
  /**
   * S-005: "when I record income of EUR 3,800.00 from ACME GmbH into the account at
   * 2026-10-28" (ADR-0013: one flow from the counterparty to the
   * account, the amount without a sign as a decimal string, the date as YYYY-MM-DD, the
   * note as typed).
   */
  it('sends money in as one flow from the counterparty to the account', async () => {
    expect(await sentFor(salary)).toEqual([
      {
        date: '2026-10-28',
        flows: [
          {
            from: { counterparty: acme },
            to: { account: joint },
            amount: { amount: '3800.00', unit: 'EUR' },
          },
        ],
        note: 'October salary, includes bonus',
      },
    ])
  })

  /** ADR-0072, decision 9: money in has no fee; one typed before switching is not sent. */
  it('sends no fee with money in', async () => {
    const [sent] = (await sentFor({ ...salary, fee: '2.00', chargedBy: exampleBank.id })) as {
      flows: unknown[]
    }[]
    expect(sent!.flows).toHaveLength(1)
  })
  /** S-005: "A note is optional." An empty note is sent as none; trimming is the API's. */
  it('sends no note when none was typed, and a typed one as typed', async () => {
    const [none] = (await sentFor({ ...salary, note: '' })) as { note: unknown }[]
    expect(none!.note).toBeNull()
    const [spaced] = (await sentFor({ ...salary, note: '  October salary ' })) as {
      note: unknown
    }[]
    expect(spaced!.note).toBe('  October salary ')
  })

  it('reads the date as the date field does, up to today', async () => {
    const date = async (typed: string) =>
      ((await sentFor({ ...salary, date: typed }))[0] as { date: string } | undefined)?.date
    expect(await date('Wed 28 Oct 2026')).toBe('2026-10-28')
    expect(await date('2026-10-28')).toBe('2026-10-28')
    expect(await date('today')).toBe('2026-11-29')
    expect(await date('yesterday')).toBe('2026-11-28')
    // A missing year means the most recent: 30 Dec is 2025's (ADR-0057, decision 4).
    expect(await date('30.12')).toBe('2025-12-30')
  })

  it('removes thousands separators and spaces around the amount before sending it', async () => {
    const amount = async (typed: string) =>
      (
        (await sentFor({ ...salary, amount: typed }))[0] as
          { flows: { amount: unknown }[] } | undefined
      )?.flows[0]?.amount
    expect(await amount('3800')).toEqual({ amount: '3800', unit: 'EUR' })
    expect(await amount(' 3,800.00 ')).toEqual({ amount: '3800.00', unit: 'EUR' })
    expect(await amount('1,234,567.89')).toEqual({ amount: '1234567.89', unit: 'EUR' })
    // Zero and fractions of a cent are the backend's to refuse (ADR-0019, ADR-0030).
    expect(await amount('0')).toEqual({ amount: '0', unit: 'EUR' })
    expect(await amount('0.001')).toEqual({ amount: '0.001', unit: 'EUR' })
  })

  /**
   * ADR-0060, decision 3: the amount is entered without a sign; the direction comes
   * from what is recorded. A sign is said at the field, and nothing is sent.
   */
  it('asks for the amount without a sign, without asking the API', async () => {
    for (const amount of ['-3800.00', '+3800.00', '- 3800', '−3800']) {
      expect(await sentFor({ ...salary, amount })).toEqual([])
      expect(await recordMoneyIn(client, { ...salary, amount }, today, euro)).toEqual({
        kind: 'invalid',
        field: 'amount',
        message: 'Enter the amount without a sign.',
      })
    }
  })

  /**
   * As for an opening balance: a plain decimal, "." as the decimal point, "," only
   * between groups of three. "12,50" must not become 1250.
   */
  it('asks for an amount it can read, without asking the API', async () => {
    for (const amount of ['', '   ', 'abc', '12,50', '3.800,00', '1,2345.00', '3 800', '1e3']) {
      expect(await sentFor({ ...salary, amount })).toEqual([])
      expect(await recordMoneyIn(client, { ...salary, amount }, today, euro)).toEqual({
        kind: 'invalid',
        field: 'amount',
        message: 'Enter the amount as a number, like 3800.00.',
      })
    }
  })

  it('asks for an account and a counterparty before sending', async () => {
    expect(await recordMoneyIn(client, { ...salary, account: null }, today, euro)).toEqual({
      kind: 'invalid',
      field: 'account',
      message: 'Choose an account.',
    })
    expect(await recordMoneyIn(client, { ...salary, other: null }, today, euro)).toEqual({
      kind: 'invalid',
      field: 'other',
      message: 'Choose who it is from.',
    })
    expect(await sentFor({ ...salary, account: null })).toEqual([])
  })

  /** The date field's own refusals, at the field (ADR-0057). */
  it('says at the date what it cannot read, without asking the API', async () => {
    expect(await recordMoneyIn(client, { ...salary, date: '' }, today, euro)).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'Enter a date.',
    })
    expect(await recordMoneyIn(client, { ...salary, date: '31.9' }, today, euro)).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'September has 30 days.',
    })
    expect(await sentFor({ ...salary, date: '' })).toEqual([])
  })

  /** S-005 criterion 1: the recorded transaction comes back, for the status line. */
  it('returns the transaction recorded', async () => {
    server.use(recordTransactionHandler(baseUrl))

    const result = await recordMoneyIn(client, salary, today, euro)

    expect(result).toEqual({
      kind: 'recorded',
      transaction: moneyInAnswer({
        date: '2026-10-28',
        flows: [
          {
            from: { counterparty: acme },
            to: { account: joint },
            amount: { amount: '3800.00', unit: 'EUR' },
          },
        ],
        note: 'October salary, includes bonus',
      }),
    })
  })

  /**
   * S-005: "Given an account with an opening balance at 2026-09-30, … dated 2026-09-30 or
   * earlier". ADR-0069 decision 6: said as the first day tracked, which the API names.
   */
  it('says at the date which day tracking starts', async () => {
    refusing({
      type: '/problems/before-opening-balance',
      title: 'The date is not after the account’s opening balance',
      status: 422,
      opening_balance_date: '2026-09-30',
      first_day: '2026-10-01',
    })

    expect(await recordMoneyIn(client, { ...salary, date: '30.9' }, today, euro)).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'Choose 1 Oct 2026 or later, when tracking starts.',
    })
  })

  /** S-005: "… when I record a flow dated 2026-10-29, then it is rejected" (ADR-0030). */
  it('says at the date that it is after today', async () => {
    refusing({
      type: '/problems/after-today',
      title: 'The date is after today',
      status: 422,
      today: '2026-11-29',
    })

    expect(await recordMoneyIn(client, salary, today, euro)).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'Choose today or an earlier date.',
    })
  })

  /**
   * S-005: "Given an account without an opening balance … rejected" (ADR-0015). Said at
   * the field the problem points at: money in's account is its flow's `to`.
   */
  it('says at the account that it has no starting point', async () => {
    refusing({
      type: '/problems/not-tracked',
      title: 'The account has no opening balance',
      status: 422,
      accounts: [wallet],
      pointer: '/flows/0/to',
    })

    expect(await recordMoneyIn(client, { ...salary, account: wallet }, today, euro)).toEqual({
      kind: 'invalid',
      field: 'account',
      message: 'Record a starting point for this account first.',
    })
  })

  /** S-005: "when I record a flow of EUR 0.00, then it is rejected" (ADR-0030). */
  it('says at the amount that it is zero', async () => {
    refusing({
      type: '/problems/zero-amount',
      title: 'The amount is zero',
      status: 422,
      pointer: '/flows/0/amount',
    })

    expect(await recordMoneyIn(client, { ...salary, amount: '0.00' }, today, euro)).toEqual({
      kind: 'invalid',
      field: 'amount',
      message: 'Enter an amount more than zero.',
    })
  })

  it('says at the amount that it has too many decimals, or is too large', async () => {
    refusing({
      type: '/problems/not-whole-minor-units',
      title: 'The amount has more decimals than its currency',
      status: 422,
      pointer: '/flows/0/amount',
    })
    expect(await recordMoneyIn(client, { ...salary, amount: '0.001' }, today, euro)).toEqual({
      kind: 'invalid',
      field: 'amount',
      message: 'Enter the amount with two decimals at most, like 3800.00.',
    })

    refusing({
      type: '/problems/amount-out-of-range',
      title: 'The amount is too large',
      status: 422,
      pointer: '/flows/0/amount',
    })
    expect(await recordMoneyIn(client, salary, today, euro)).toEqual({
      kind: 'invalid',
      field: 'amount',
      message: 'The amount is too large.',
    })
  })

  /** A member or a system party is not a counterparty. */
  it('says at From that a member is not a counterparty', async () => {
    refusing({
      type: '/problems/not-a-counterparty',
      title: 'The party is not a counterparty',
      status: 422,
      parties: [householdMembers[1]!.id],
      pointer: '/flows/0/from',
    })

    expect(await recordMoneyIn(client, salary, today, euro)).toEqual({
      kind: 'invalid',
      field: 'other',
      message: 'Choose a counterparty, not a member.',
    })
  })

  /** An account or party gone since the form loaded, or anything else: the title. */
  it('passes on any other refusal with its title', async () => {
    refusing({
      type: '/problems/unknown-account',
      title: 'No account has this ID',
      status: 422,
      accounts: [joint],
      pointer: '/flows/0/to',
    })

    expect(await recordMoneyIn(client, salary, today, euro)).toEqual({
      kind: 'refused',
      status: 422,
      title: 'No account has this ID',
    })
  })

  it('says the server could not be reached', async () => {
    server.use(recordTransactionUnreachableHandler(baseUrl))

    expect(await recordMoneyIn(client, salary, today, euro)).toEqual({ kind: 'unreachable' })
  })
})

describe('statusText', () => {
  /** ADR-0059, decision 3: the amount, the counterparty, the account and the date. */
  it('names what was saved: amount, counterparty, account and date', () => {
    const transaction = moneyInAnswer(moneyIn(acme, '3800.00', { date: '2026-10-28' }))

    expect(statusText(transaction)).toBe(
      'Recorded EUR 3,800.00 from ACME GmbH into Joint current account, Wed 28 Oct 2026',
    )
  })

  /** The amount as the account received it, never through a floating-point number. */
  it('shows the amount exactly, with grouped thousands', () => {
    const transaction = moneyInAnswer(
      moneyIn(householdCounterparties[1]!.id, '1234567.89', { date: '2026-11-29' }),
    )

    expect(statusText(transaction)).toBe(
      'Recorded EUR 1,234,567.89 from Grocery merchants into Joint current account, Sun 29 Nov 2026',
    )
  })
})

// --- S-006: money out, and intervals for both -----------------------------------------

const merchants = householdCounterparties[1]!.id

/** S-006's aggregate flow as entered: EUR 640.00 to Grocery merchants for October. */
const aMonthOfGroceries: FlowEntry = {
  account: joint,
  other: { counterparty: merchants },
  date: 'oct',
  amount: '640.00',
  note: '',
  fee: '',
  chargedBy: null,
}

async function sentForFlow(kind: FlowKind, entry: FlowEntry) {
  const received: unknown[] = []
  server.use(recordTransactionHandler(baseUrl, (body) => received.push(body)))
  await recordFlow(client, kind, entry, today, euro)
  return received
}

describe('recordFlow', () => {
  /**
   * S-006: "when I record spending of EUR 54.20 at Corner Grocer at 2026-10-14"
   * (ADR-0072, decision 9: one flow from the account to To).
   */
  it('sends money out as one flow from the account to To', async () => {
    const entry = { ...aMonthOfGroceries, date: '14.10', amount: '54.20' }
    expect(await sentForFlow('money_out', entry)).toEqual([
      moneyOut({ counterparty: merchants }, '54.20', { date: '2026-10-14' }),
    ])
  })

  /** Money in is recorded the same way: `recordMoneyIn` is money in. */
  it('sends money in as recordMoneyIn does', async () => {
    expect(await sentForFlow('money_in', salary)).toEqual(await sentFor(salary))
  })

  /**
   * S-006: "when I record an aggregate flow of EUR 640.00 for 2026-10-01 to 2026-10-31"
   * (ADR-0064, decision 1; ADR-0065, decisions 2 and 3): what the field reads as an
   * interval is sent as `interval`, with its first and last day, and no date.
   */
  it('sends an interval as its first and last day', async () => {
    for (const typed of ['oct', '1.10 to 31.10', 'Thu 1 Oct – Sat 31 Oct 2026']) {
      expect(await sentForFlow('money_out', { ...aMonthOfGroceries, date: typed })).toEqual([
        moneyOut({ counterparty: merchants }, '640.00', {
          interval: { first: '2026-10-01', last: '2026-10-31' },
        }),
      ])
    }
  })
  /** S-006: "an aggregate flow of money in … for 2026-10-01 to 2026-10-31". */
  it('sends an interval for money in too', async () => {
    const [sent] = (await sentForFlow('money_in', { ...salary, date: 'oct' })) as {
      interval?: unknown
      date?: unknown
    }[]
    expect(sent!.interval).toEqual({ first: '2026-10-01', last: '2026-10-31' })
    expect(sent).not.toHaveProperty('date')
  })

  /**
   * ADR-0064, decisions 1 and 4; ADR-0065, decision 4: one day is a date, whether typed
   * as a date, as an interval of one day, or as a start the end was left out of.
   */
  it('sends one day as a date', async () => {
    for (const typed of ['14.10', '14.10 to 14.10', 'Wed 14 Oct 2026 to ']) {
      const [sent] = (await sentForFlow('money_out', { ...aMonthOfGroceries, date: typed })) as {
        interval?: unknown
        date?: unknown
      }[]
      expect(sent!.date, typed).toBe('2026-10-14')
      expect(sent, typed).not.toHaveProperty('interval')
    }
  })

  /** The field's own refusal of an interval, at the field, without asking the API. */
  it('says at the date that an interval ends before it starts, without asking the API', async () => {
    const entry = { ...aMonthOfGroceries, date: '31.10 to 1.10' }
    expect(await recordFlow(client, 'money_out', entry, today, euro)).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'It ends before it starts.',
    })
    expect(await sentForFlow('money_out', entry)).toEqual([])
  })

  /** ADR-0065, decision 6: the API's refusal says the same, at the date. */
  it('says at the date what the API says of the interval', async () => {
    refusing({
      type: '/problems/ends-before-it-starts',
      title: 'The interval ends before it starts',
      status: 422,
    })
    expect(await recordFlow(client, 'money_out', aMonthOfGroceries, today, euro)).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'It ends before it starts.',
    })
  })

  /**
   * S-005: "An aggregate flow whose interval ends after today is rejected the same way"
   * (ADR-0065, decision 6): said of the period's end.
   */
  it('says at the date that a period ends after today', async () => {
    refusing({
      type: '/problems/after-today',
      title: 'The date is after today',
      status: 422,
      today: '2026-11-29',
    })
    expect(
      await recordFlow(
        client,
        'money_out',
        { ...aMonthOfGroceries, date: '1.11 to 29.11' },
        today,
        euro,
      ),
    ).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'End the period today or earlier.',
    })
  })

  /** ADR-0065, decision 6; ADR-0069, decision 6: the whole period is tracked. */
  it('says at the date which day a period can start on', async () => {
    refusing({
      type: '/problems/before-opening-balance',
      title: 'The date is not after the account’s opening balance',
      status: 422,
      opening_balance_date: '2026-09-30',
      first_day: '2026-10-01',
    })
    expect(
      await recordFlow(
        client,
        'money_out',
        { ...aMonthOfGroceries, date: 'sep to oct' },
        today,
        euro,
      ),
    ).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'Start the period on 1 Oct 2026 or later, when tracking starts.',
    })
  })

  /** Money out's To is where it goes, a counterparty or an account (ADR-0072, decision 9). */
  it('asks where money out goes', async () => {
    expect(
      await recordFlow(client, 'money_out', { ...aMonthOfGroceries, other: null }, today, euro),
    ).toEqual({ kind: 'invalid', field: 'other', message: 'Choose where it goes.' })
  })
})

describe('statusText, money out and periods', () => {
  /** ADR-0059, decision 3: money out names where it went and where it came from. */
  it('names money out: amount, counterparty, account and date', () => {
    const transaction = transactionAnswer(
      moneyOut({ counterparty: merchants }, '54.20', { date: '2026-10-14' }),
    )

    expect(statusText(transaction)).toBe(
      'Recorded EUR 54.20 to Grocery merchants from Joint current account, Wed 14 Oct 2026',
    )
  })

  /** An aggregate flow names its period as the date field shows it. */
  it('names the period of an aggregate flow', () => {
    const transaction = transactionAnswer(
      moneyOut({ counterparty: merchants }, '640.00', {
        interval: { first: '2026-10-01', last: '2026-10-31' },
      }),
    )

    expect(statusText(transaction)).toBe(
      'Recorded EUR 640.00 to Grocery merchants from Joint current account, Thu 1 Oct – Sat 31 Oct 2026',
    )
  })

  /** Money in over a period. */
  it('names money in over a period', () => {
    const transaction = transactionAnswer(
      moneyIn(merchants, '120.00', { interval: { first: '2026-10-01', last: '2026-10-31' } }),
    )

    expect(statusText(transaction)).toBe(
      'Recorded EUR 120.00 from Grocery merchants into Joint current account, Thu 1 Oct – Sat 31 Oct 2026',
    )
  })
})

// --- S-007: money out to an account, and fees -----------------------------------------

/**
 * S-007's cash withdrawal with its fee as entered: money out of EUR 200.00 from the
 * joint current account to Alex's cash wallet at 2026-10-10, a fee of EUR 2.00 charged
 * by Example Bank (ADR-0072, decision 9).
 */
const withdrawal: FlowEntry = {
  account: joint,
  other: { account: wallet },
  date: '10.10',
  amount: '200.00',
  note: '',
  fee: '2.00',
  chargedBy: exampleBank.id,
}

describe('recordFlow, to an account and with a fee', () => {
  /**
   * S-007: "Given the same withdrawal with a EUR 2.00 fee, when I record it" (ADR-0072,
   * decisions 9 and 10): the flow to the wallet, then the fee from the same
   * account to who charged it.
   */
  it('sends the fee as a second flow from the same account', async () => {
    expect(await sentForFlow('money_out', withdrawal)).toEqual([
      moneyOut(
        { account: wallet },
        '200.00',
        { date: '2026-10-10' },
        {
          amount: '2.00',
          chargedBy: exampleBank.id,
        },
      ),
    ])
  })

  /** A fee on money out to a counterparty, such as a payment abroad (ADR-0072). */
  it('sends a fee with money out to a counterparty too', async () => {
    expect(
      await sentForFlow('money_out', { ...withdrawal, other: { counterparty: acme } }),
    ).toEqual([
      moneyOut(
        { counterparty: acme },
        '200.00',
        { date: '2026-10-10' },
        {
          amount: '2.00',
          chargedBy: exampleBank.id,
        },
      ),
    ])
  })

  /** S-007: a withdrawal without a fee. An empty fee is no fee, whoever is chosen. */
  it('sends no fee when none was entered', async () => {
    for (const chargedBy of [null, exampleBank.id]) {
      expect(await sentForFlow('money_out', { ...withdrawal, fee: '', chargedBy })).toEqual([
        moneyOut({ account: wallet }, '200.00', { date: '2026-10-10' }),
      ])
    }
  })

  /** The fee is read as the amount is. */
  it('reads the fee as an amount', async () => {
    const [sent] = (await sentForFlow('money_out', { ...withdrawal, fee: ' 1,000.50 ' })) as {
      flows: { amount: unknown }[]
    }[]
    expect(sent!.flows[1]!.amount).toEqual({ amount: '1000.50', unit: 'EUR' })
  })

  /** S-007: an aggregate withdrawal, with a fee, over October (ADR-0013, decision 2). */
  it('sends an aggregate withdrawal and its fee over the interval', async () => {
    expect(
      await sentForFlow('money_out', { ...withdrawal, date: 'oct', amount: '400.00', fee: '6.00' }),
    ).toEqual([
      moneyOut(
        { account: wallet },
        '400.00',
        { interval: { first: '2026-10-01', last: '2026-10-31' } },
        { amount: '6.00', chargedBy: exampleBank.id },
      ),
    ])
  })

  /** What the form can tell before asking is said at the field, without a request. */
  it('asks for a readable fee and who charged it before sending', async () => {
    const cases: [Partial<FlowEntry>, string, string][] = [
      [{ fee: '-2.00' }, 'fee', 'Enter the fee without a sign.'],
      [{ fee: '2,00' }, 'fee', 'Enter the fee as a number, like 2.00.'],
      [{ chargedBy: null }, 'chargedBy', 'Choose who charged the fee.'],
    ]
    for (const [change, field, message] of cases) {
      expect(await sentForFlow('money_out', { ...withdrawal, ...change })).toEqual([])
      expect(
        await recordFlow(client, 'money_out', { ...withdrawal, ...change }, today, euro),
      ).toEqual({
        kind: 'invalid',
        field,
        message,
      })
    }
  })

  /** S-007: "when I record a transfer from it to itself, then it is rejected" (ADR-0013, decision 1). */
  it('says at To that it is the account it leaves', async () => {
    refusing({
      type: '/problems/same-account',
      title: 'The flow goes to where it comes from',
      status: 422,
      pointer: '/flows/0/to',
    })

    expect(
      await recordFlow(
        client,
        'money_out',
        { ...withdrawal, other: { account: joint } },
        today,
        euro,
      ),
    ).toEqual({
      kind: 'invalid',
      field: 'other',
      message: 'Choose an account other than the one it leaves.',
    })
  })

  /**
   * S-007: "Given a transfer into a household account without an opening balance …
   * rejected" (ADR-0015). Said at the field the problem points at: To for
   * the first flow's `to`, the account for either flow's `from`.
   */
  it('says at the field the problem points at that the account has no starting point', async () => {
    for (const [pointer, account, field] of [
      ['/flows/0/to', wallet, 'other'],
      ['/flows/0/from', joint, 'account'],
      ['/flows/1/from', joint, 'account'],
    ] as const) {
      refusing({
        type: '/problems/not-tracked',
        title: 'The account has no opening balance',
        status: 422,
        accounts: [account],
        pointer,
      })

      expect(await recordFlow(client, 'money_out', withdrawal, today, euro)).toEqual({
        kind: 'invalid',
        field,
        message: 'Record a starting point for this account first.',
      })
    }
  })

  /** A date before either account's first day is said at the date. */
  it('says at the date which day tracking starts for the account named', async () => {
    refusing({
      type: '/problems/before-opening-balance',
      title: 'The date is not after the account’s opening balance',
      status: 422,
      accounts: [wallet],
      pointer: '/flows/0/to',
      opening_balance_date: '2026-10-14',
      first_day: '2026-10-15',
    })

    expect(await recordFlow(client, 'money_out', withdrawal, today, euro)).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'Choose 15 Oct 2026 or later, when tracking starts.',
    })
  })

  /** A problem pointing at the fee's amount is said at Fee. */
  it('says at the fee what is wrong with it', async () => {
    const cases: [Problem['type'], string, string][] = [
      ['/problems/zero-amount', 'The amount is zero', 'Enter a fee more than zero.'],
      [
        '/problems/not-whole-minor-units',
        'The amount has more decimals than its currency',
        'Enter the fee with two decimals at most, like 2.00.',
      ],
      ['/problems/amount-out-of-range', 'The amount is too large', 'The fee is too large.'],
    ]
    for (const [type, title, message] of cases) {
      refusing({ type, title, status: 422, pointer: '/flows/1/amount' })

      expect(await recordFlow(client, 'money_out', withdrawal, today, euro)).toEqual({
        kind: 'invalid',
        field: 'fee',
        message,
      })
    }
  })

  /** A problem pointing at the first flow's amount is said at the amount. */
  it('says at the amount what is wrong with it', async () => {
    refusing({
      type: '/problems/zero-amount',
      title: 'The amount is zero',
      status: 422,
      pointer: '/flows/0/amount',
    })

    expect(await recordFlow(client, 'money_out', withdrawal, today, euro)).toEqual({
      kind: 'invalid',
      field: 'amount',
      message: 'Enter an amount more than zero.',
    })
  })

  /** Who charged the fee is a counterparty, not a member. */
  it('says at Charged by that a member is not a counterparty', async () => {
    refusing({
      type: '/problems/not-a-counterparty',
      title: 'The party is not a counterparty',
      status: 422,
      parties: [householdMembers[1]!.id],
      pointer: '/flows/1/to',
    })

    expect(await recordFlow(client, 'money_out', withdrawal, today, euro)).toEqual({
      kind: 'invalid',
      field: 'chargedBy',
      message: 'Choose a counterparty, not a member.',
    })
  })
})

describe('statusText, to an account and with a fee', () => {
  /** ADR-0059, decision 3, between accounts: the amount, both accounts and the date. */
  it('names money out to an account: amount, both accounts and date', () => {
    const transaction = transactionAnswer(
      moneyOut({ account: wallet }, '200.00', { date: '2026-10-10' }),
    )

    expect(statusText(transaction)).toBe(
      "Recorded EUR 200.00 from Joint current account to Alex's cash wallet, Sat 10 Oct 2026",
    )
  })

  /** With a fee, the status line names it and who charged it. */
  it('names the fee and who charged it', () => {
    const transaction = transactionAnswer(
      moneyOut(
        { account: wallet },
        '1400.00',
        { interval: { first: '2026-10-01', last: '2026-10-31' } },
        { amount: '6.00', chargedBy: exampleBank.id },
      ),
    )

    expect(statusText(transaction)).toBe(
      "Recorded EUR 1,400.00 from Joint current account to Alex's cash wallet, fee EUR 6.00 to Example Bank, Thu 1 Oct – Sat 31 Oct 2026",
    )
  })

  /** A fee on money out to a counterparty is named the same way. */
  it('names a fee on money out to a counterparty', () => {
    const transaction = transactionAnswer(
      moneyOut(
        { counterparty: merchants },
        '54.20',
        { date: '2026-10-14' },
        {
          amount: '1.00',
          chargedBy: exampleBank.id,
        },
      ),
    )

    expect(statusText(transaction)).toBe(
      'Recorded EUR 54.20 to Grocery merchants from Joint current account, fee EUR 1.00 to Example Bank, Wed 14 Oct 2026',
    )
  })
})

// --- ADR-0074: recent entries ----------------------------------------------------------

describe('recentEntry', () => {
  /**
   * ADR-0074, decision 2: one row per save, naming what identifies it: from and to, the
   * date, and the amount with its unit, signed for the household, with the direction
   * its icon shows (components.md, Recent entries).
   */
  it('names money in: from and to, date, a signed amount and its direction', () => {
    const transaction = moneyInAnswer(moneyIn(acme, '3800.00', { date: '2026-10-28' }))

    expect(recentEntry(transaction)).toEqual({
      id: transaction.id,
      title: 'ACME GmbH → Joint current account',
      detail: 'Wed 28 Oct 2026',
      note: null,
      direction: 'in',
      amount: '+3,800.00',
      unit: 'EUR',
    })
  })

  /** ADR-0074, decision 2: the note in full, for its third line. */
  it('carries the note', () => {
    const transaction = transactionAnswer({
      ...moneyIn(acme, '3800.00', { date: '2026-10-28' }),
      note: 'October salary, includes bonus',
    })

    expect(recentEntry(transaction).note).toBe('October salary, includes bonus')
  })

  /** Money out is signed with a real minus. */
  it('names money out to a counterparty', () => {
    const transaction = transactionAnswer(
      moneyOut({ counterparty: merchants }, '54.20', { date: '2026-10-14' }),
    )

    expect(recentEntry(transaction)).toMatchObject({
      title: 'Joint current account → Grocery merchants',
      detail: 'Wed 14 Oct 2026',
      direction: 'out',
      amount: '−54.20',
    })
  })

  /**
   * A move between the household's accounts is entered as money out (ADR-0072, decision
   * 8), but for the household it is neither in nor out (ADR-0012): a transfer, unsigned.
   */
  it('names money out to another account as a transfer, without a sign', () => {
    const transaction = transactionAnswer(
      moneyOut({ account: wallet }, '200.00', { date: '2026-10-10' }),
    )

    expect(recentEntry(transaction)).toMatchObject({
      title: "Joint current account → Alex's cash wallet",
      detail: 'Sat 10 Oct 2026 · Transfer',
      direction: 'transfer',
      amount: '200.00',
    })
  })

  /** A fee goes in the second line, with who charged it; the amount is what moved. */
  it('names a fee and who charged it in the second line', () => {
    const transaction = transactionAnswer(
      moneyOut(
        { account: wallet },
        '200.00',
        { date: '2026-10-10' },
        { amount: '2.00', chargedBy: exampleBank.id },
      ),
    )

    expect(recentEntry(transaction)).toMatchObject({
      title: "Joint current account → Alex's cash wallet",
      detail: 'Sat 10 Oct 2026 · Transfer · fee 2.00 to Example Bank',
      direction: 'transfer',
      amount: '200.00',
      unit: 'EUR',
    })
  })

  /** An aggregate flow names its period as the date field shows it. */
  it('names the period of an aggregate flow', () => {
    const transaction = transactionAnswer(
      moneyOut({ counterparty: merchants }, '640.00', {
        interval: { first: '2026-10-01', last: '2026-10-31' },
      }),
    )

    expect(recentEntry(transaction)).toMatchObject({
      detail: 'Thu 1 Oct – Sat 31 Oct 2026',
      amount: '−640.00',
    })
  })

  /** Money out with a fee: the amount is what went to the counterparty, signed. */
  it('names a fee on money out to a counterparty', () => {
    const transaction = transactionAnswer(
      moneyOut(
        { counterparty: merchants },
        '54.20',
        { date: '2026-10-14' },
        { amount: '1.00', chargedBy: exampleBank.id },
      ),
    )

    expect(recentEntry(transaction)).toMatchObject({
      detail: 'Wed 14 Oct 2026 · fee 1.00 to Example Bank',
      direction: 'out',
      amount: '−54.20',
    })
  })
})

describe('lastRecorded', () => {
  const member = householdMembers[0]!.id
  const salaryRecorded = moneyInAnswer(moneyIn(acme, '3800.00', { date: '2026-10-28' }))

  /**
   * ADR-0074, decisions 2 and 8: the member's last three, with the cursor for what
   * follows: the transactions themselves, which a correction needs (S-008), not only rows.
   */
  it("asks for the member's last three", async () => {
    const asked: URL[] = []
    server.use(
      recordedTransactionsHandler(
        baseUrl,
        { transactions: [salaryRecorded], next: 'cursor-1' },
        (url) => asked.push(url),
      ),
    )

    expect(await lastRecorded(client, member)).toEqual({
      kind: 'listed',
      transactions: [salaryRecorded],
      next: 'cursor-1',
    })
    expect(asked).toHaveLength(1)
    expect(asked[0]!.searchParams.get('recorded_by')).toBe(member)
    expect(asked[0]!.searchParams.get('limit')).toBe('3')
    expect(asked[0]!.searchParams.has('after')).toBe(false)
  })

  /** "Show more" asks for the next ten after the cursor; the last page has none. */
  it('asks for ten more after the cursor', async () => {
    const asked: URL[] = []
    server.use(
      recordedTransactionsHandler(baseUrl, { transactions: [salaryRecorded], next: null }, (url) =>
        asked.push(url),
      ),
    )

    expect(await lastRecorded(client, member, 'cursor-1')).toEqual({
      kind: 'listed',
      transactions: [salaryRecorded],
      next: null,
    })
    expect(asked[0]!.searchParams.get('limit')).toBe('10')
    expect(asked[0]!.searchParams.get('after')).toBe('cursor-1')
  })

  /** Decision 2: when the list cannot be read, the form says so in its place. */
  it('says when the server cannot be reached', async () => {
    server.use(recordedTransactionsUnreachableHandler(baseUrl))

    expect(await lastRecorded(client, member)).toEqual({ kind: 'unreachable' })
  })
})
