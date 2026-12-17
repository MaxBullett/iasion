// Recording money in against a mocked API (S-005, ADR-0059, ADR-0060, ADR-0061). The
// rules are the backend's; this only turns the form into a request, the answers into
// what the form shows at its fields, and the recorded transaction into the status line.
// The form resets to its defaults after a save: today, the account used last, the
// rest empty (ADR-0059). The account used last is remembered in the browser, per
// device: it is a preference, not a fact.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { setupServer } from 'msw/node'
import { createApiClient, type Problem } from '../api/client'
import type { AccountRow } from '../accounts/accounts'
import {
  householdAccounts,
  householdCounterparties,
  moneyInAnswer,
  recordTransactionHandler,
  transactionAnswer,
  recordTransactionProblemHandler,
  recordTransactionUnreachableHandler,
} from '../mocks/handlers'
import {
  initialEntry,
  recordFlow,
  recordMoneyIn,
  rememberAccount,
  rememberedAccount,
  statusText,
  trackedAccounts,
  type MoneyInEntry,
} from './flows'

const baseUrl = 'http://iasion.test'
const server = setupServer()
const client = createApiClient(baseUrl)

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
    owners: [],
    openingBalance: { date: '2026-09-30', firstDay: '2026-10-01', amount: '2450.00' },
  },
  {
    id: wallet,
    name: "Alex's cash wallet",
    institution: null,
    owners: [],
    openingBalance: null,
  },
]

/** S-005's salary as entered: EUR 3,800.00 from ACME GmbH into the joint account. */
const salary: MoneyInEntry = {
  account: joint,
  counterparty: acme,
  date: '28.10',
  amount: '3,800.00',
  note: 'October salary, includes bonus',
}

async function sentFor(entry: MoneyInEntry): Promise<unknown[]> {
  const received: unknown[] = []
  server.use(recordTransactionHandler(baseUrl, (body) => received.push(body)))
  await recordMoneyIn(client, entry, today)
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
      counterparty: null,
      date: 'Sun 29 Nov 2026',
      amount: '',
      note: '',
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

describe('recordMoneyIn', () => {
  /**
   * S-005: "when I record income of EUR 3,800.00 from ACME GmbH into the account at
   * 2026-10-28" (ADR-0061: tagged `money_in`, the amount without a sign as a decimal
   * string, the date as YYYY-MM-DD, the note as typed).
   */
  it('sends money in with its account, counterparty, date, amount and note', async () => {
    expect(await sentFor(salary)).toEqual([
      {
        recording: 'money_in',
        account: joint,
        counterparty: acme,
        date: '2026-10-28',
        amount: { amount: '3800.00', unit: 'EUR' },
        note: 'October salary, includes bonus',
      },
    ])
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
      ((await sentFor({ ...salary, amount: typed }))[0] as { amount: unknown } | undefined)?.amount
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
      expect(await recordMoneyIn(client, { ...salary, amount }, today)).toEqual({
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
      expect(await recordMoneyIn(client, { ...salary, amount }, today)).toEqual({
        kind: 'invalid',
        field: 'amount',
        message: 'Enter the amount as a number, like 3800.00.',
      })
    }
  })

  it('asks for an account and a counterparty before sending', async () => {
    expect(await recordMoneyIn(client, { ...salary, account: null }, today)).toEqual({
      kind: 'invalid',
      field: 'account',
      message: 'Choose an account.',
    })
    expect(await recordMoneyIn(client, { ...salary, counterparty: null }, today)).toEqual({
      kind: 'invalid',
      field: 'counterparty',
      message: 'Choose who it is from.',
    })
    expect(await sentFor({ ...salary, account: null })).toEqual([])
  })

  /** The date field's own refusals, at the field (ADR-0057). */
  it('says at the date what it cannot read, without asking the API', async () => {
    expect(await recordMoneyIn(client, { ...salary, date: '' }, today)).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'Enter a date.',
    })
    expect(await recordMoneyIn(client, { ...salary, date: '31.9' }, today)).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'September has 30 days.',
    })
    expect(await sentFor({ ...salary, date: '' })).toEqual([])
  })

  /** S-005 criterion 1: the recorded transaction comes back, for the status line. */
  it('returns the transaction recorded', async () => {
    server.use(recordTransactionHandler(baseUrl))

    const result = await recordMoneyIn(client, salary, today)

    expect(result).toEqual({
      kind: 'recorded',
      transaction: moneyInAnswer({
        recording: 'money_in',
        account: joint,
        counterparty: acme,
        date: '2026-10-28',
        amount: { amount: '3800.00', unit: 'EUR' },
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

    expect(await recordMoneyIn(client, { ...salary, date: '30.9' }, today)).toEqual({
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

    expect(await recordMoneyIn(client, salary, today)).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'Choose today or an earlier date.',
    })
  })

  /** S-005: "Given an account without an opening balance … rejected" (ADR-0015). */
  it('says at the account that it has no starting point', async () => {
    refusing({
      type: '/problems/not-tracked',
      title: 'The account has no opening balance',
      status: 422,
    })

    expect(await recordMoneyIn(client, { ...salary, account: wallet }, today)).toEqual({
      kind: 'invalid',
      field: 'account',
      message: 'Record a starting point for this account first.',
    })
  })

  /** S-005: "when I record a flow of EUR 0.00, then it is rejected" (ADR-0030). */
  it('says at the amount that it is zero', async () => {
    refusing({ type: '/problems/zero-amount', title: 'The amount is zero', status: 422 })

    expect(await recordMoneyIn(client, { ...salary, amount: '0.00' }, today)).toEqual({
      kind: 'invalid',
      field: 'amount',
      message: 'Enter an amount more than zero.',
    })
  })

  it('says at the amount that it is not in whole cents, or too large', async () => {
    refusing({
      type: '/problems/not-whole-minor-units',
      title: 'The amount is not in whole cents',
      status: 422,
    })
    expect(await recordMoneyIn(client, { ...salary, amount: '0.001' }, today)).toEqual({
      kind: 'invalid',
      field: 'amount',
      message: 'Enter the amount in whole cents, like 3800.00.',
    })

    refusing({
      type: '/problems/amount-out-of-range',
      title: 'The amount is too large',
      status: 422,
    })
    expect(await recordMoneyIn(client, salary, today)).toEqual({
      kind: 'invalid',
      field: 'amount',
      message: 'The amount is too large.',
    })
  })

  /** ADR-0061, decision 2: a member or a system party is not a counterparty. */
  it('says at the counterparty that a member is not one', async () => {
    refusing({
      type: '/problems/not-a-counterparty',
      title: 'The party is not a counterparty',
      status: 422,
    })

    expect(await recordMoneyIn(client, salary, today)).toEqual({
      kind: 'invalid',
      field: 'counterparty',
      message: 'Choose a counterparty, not a member.',
    })
  })

  /** An account or party gone since the form loaded, or anything else: the title. */
  it('passes on any other refusal with its title', async () => {
    refusing({
      type: '/problems/unknown-account',
      title: 'No account has this ID',
      status: 422,
      account: joint,
    })

    expect(await recordMoneyIn(client, salary, today)).toEqual({
      kind: 'refused',
      status: 422,
      title: 'No account has this ID',
    })
  })

  it('says the server could not be reached', async () => {
    server.use(recordTransactionUnreachableHandler(baseUrl))

    expect(await recordMoneyIn(client, salary, today)).toEqual({ kind: 'unreachable' })
  })
})

describe('statusText', () => {
  /** ADR-0059, decision 3: the amount, the counterparty, the account and the date. */
  it('names what was saved: amount, counterparty, account and date', () => {
    const transaction = moneyInAnswer({
      recording: 'money_in',
      account: joint,
      counterparty: acme,
      date: '2026-10-28',
      amount: { amount: '3800.00', unit: 'EUR' },
      note: null,
    })

    expect(statusText(transaction)).toBe(
      'Recorded EUR 3,800.00 from ACME GmbH into Joint current account, Wed 28 Oct 2026',
    )
  })

  /** The amount as the account received it, never through a floating-point number. */
  it('shows the amount exactly, with grouped thousands', () => {
    const transaction = moneyInAnswer({
      recording: 'money_in',
      account: joint,
      counterparty: householdCounterparties[1]!.id,
      date: '2026-11-29',
      amount: { amount: '1234567.89', unit: 'EUR' },
      note: null,
    })

    expect(statusText(transaction)).toBe(
      'Recorded EUR 1,234,567.89 from Grocery merchants into Joint current account, Sun 29 Nov 2026',
    )
  })
})

// --- S-006: money out, and intervals for both -----------------------------------------

const merchants = householdCounterparties[1]!.id

/** S-006's aggregate flow as entered: EUR 640.00 to Grocery merchants for October. */
const aMonthOfGroceries: MoneyInEntry = {
  account: joint,
  counterparty: merchants,
  date: 'oct',
  amount: '640.00',
  note: '',
}

async function sentForFlow(kind: 'money_in' | 'money_out', entry: MoneyInEntry) {
  const received: unknown[] = []
  server.use(recordTransactionHandler(baseUrl, (body) => received.push(body)))
  await recordFlow(client, kind, entry, today)
  return received
}

describe('recordFlow', () => {
  /**
   * S-006: "when I record spending of EUR 54.20 at Corner Grocer at 2026-10-14"
   * (ADR-0065, decision 1: money out takes the fields of money in, tagged `money_out`).
   */
  it('sends money out with the fields of money in', async () => {
    const entry = { ...aMonthOfGroceries, date: '14.10', amount: '54.20' }
    expect(await sentForFlow('money_out', entry)).toEqual([
      {
        recording: 'money_out',
        account: joint,
        counterparty: merchants,
        date: '2026-10-14',
        amount: { amount: '54.20', unit: 'EUR' },
        note: null,
      },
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
        {
          recording: 'money_out',
          account: joint,
          counterparty: merchants,
          interval: { first: '2026-10-01', last: '2026-10-31' },
          amount: { amount: '640.00', unit: 'EUR' },
          note: null,
        },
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
    expect(await recordFlow(client, 'money_out', entry, today)).toEqual({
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
    expect(await recordFlow(client, 'money_out', aMonthOfGroceries, today)).toEqual({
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
      await recordFlow(client, 'money_out', { ...aMonthOfGroceries, date: '1.11 to 29.11' }, today),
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
      await recordFlow(client, 'money_out', { ...aMonthOfGroceries, date: 'sep to oct' }, today),
    ).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'Start the period on 1 Oct 2026 or later, when tracking starts.',
    })
  })

  /** The counterparty of money out is who it went to (ADR-0060, decision 2). */
  it('asks who money out went to', async () => {
    expect(
      await recordFlow(client, 'money_out', { ...aMonthOfGroceries, counterparty: null }, today),
    ).toEqual({ kind: 'invalid', field: 'counterparty', message: 'Choose who it is to.' })
  })
})

describe('statusText, money out and periods', () => {
  /** ADR-0059, decision 3: money out names where it went and where it came from. */
  it('names money out: amount, counterparty, account and date', () => {
    const transaction = transactionAnswer({
      recording: 'money_out',
      account: joint,
      counterparty: merchants,
      date: '2026-10-14',
      amount: { amount: '54.20', unit: 'EUR' },
      note: null,
    })

    expect(statusText(transaction)).toBe(
      'Recorded EUR 54.20 to Grocery merchants from Joint current account, Wed 14 Oct 2026',
    )
  })

  /** An aggregate flow names its period as the date field shows it. */
  it('names the period of an aggregate flow', () => {
    const transaction = transactionAnswer({
      recording: 'money_out',
      account: joint,
      counterparty: merchants,
      interval: { first: '2026-10-01', last: '2026-10-31' },
      amount: { amount: '640.00', unit: 'EUR' },
      note: null,
    })

    expect(statusText(transaction)).toBe(
      'Recorded EUR 640.00 to Grocery merchants from Joint current account, Thu 1 Oct – Sat 31 Oct 2026',
    )
  })

  /** Money in over a period. */
  it('names money in over a period', () => {
    const transaction = transactionAnswer({
      recording: 'money_in',
      account: joint,
      counterparty: merchants,
      interval: { first: '2026-10-01', last: '2026-10-31' },
      amount: { amount: '120.00', unit: 'EUR' },
      note: null,
    })

    expect(statusText(transaction)).toBe(
      'Recorded EUR 120.00 from Grocery merchants into Joint current account, Thu 1 Oct – Sat 31 Oct 2026',
    )
  })
})
