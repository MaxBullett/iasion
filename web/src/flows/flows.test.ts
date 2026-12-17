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
  exampleBank,
  householdAccounts,
  householdCounterparties,
  householdMembers,
  moneyInAnswer,
  recordTransactionHandler,
  transactionAnswer,
  recordTransactionProblemHandler,
  recordTransactionUnreachableHandler,
} from '../mocks/handlers'
import {
  chargedBy,
  initialEntry,
  recordFlow,
  recordMoneyIn,
  rememberAccount,
  rememberedAccount,
  statusText,
  trackedAccounts,
  type FlowEntry,
  type FlowKind,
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
    institutionId: exampleBank.id,
    owners: [],
    openingBalance: { date: '2026-09-30', firstDay: '2026-10-01', amount: '2450.00' },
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

/** S-005's salary as entered: EUR 3,800.00 from ACME GmbH into the joint account. */
const salary: FlowEntry = {
  account: joint,
  counterparty: acme,
  date: '28.10',
  amount: '3,800.00',
  note: 'October salary, includes bonus',
  to: null,
  fee: '',
  feeCounterparty: null,
}

async function sentFor(entry: FlowEntry): Promise<unknown[]> {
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
      to: null,
      fee: '',
      feeCounterparty: null,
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
const aMonthOfGroceries: FlowEntry = {
  account: joint,
  counterparty: merchants,
  date: 'oct',
  amount: '640.00',
  note: '',
  to: null,
  fee: '',
  feeCounterparty: null,
}

async function sentForFlow(kind: FlowKind, entry: FlowEntry) {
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

// --- S-007: transfers -----------------------------------------------------------------

/**
 * S-007's cash withdrawal with its fee as entered: EUR 200.00 from the joint current
 * account to Alex's cash wallet at 2026-10-10, a fee of EUR 2.00 charged by Example Bank
 * (ADR-0071, decision 8: From is the account field, To replaces the counterparty).
 */
const withdrawal: FlowEntry = {
  account: joint,
  counterparty: null,
  date: '10.10',
  amount: '200.00',
  note: '',
  to: wallet,
  fee: '2.00',
  feeCounterparty: exampleBank.id,
}

describe('recordFlow, transfers', () => {
  /**
   * S-007: "Given the same withdrawal with a EUR 2.00 fee, when I record it" (ADR-0071,
   * decision 1): `from`, `to`, the date, the amount that arrives and the fee with who
   * charges it.
   */
  it('sends a transfer with its fee', async () => {
    expect(await sentForFlow('transfer', withdrawal)).toEqual([
      {
        recording: 'transfer',
        from: joint,
        to: wallet,
        date: '2026-10-10',
        amount: { amount: '200.00', unit: 'EUR' },
        fee: { amount: { amount: '2.00', unit: 'EUR' }, counterparty: exampleBank.id },
        note: null,
      },
    ])
  })

  /** S-007: a withdrawal without a fee. An empty fee is no fee, whoever is chosen. */
  it('sends no fee when none was entered', async () => {
    for (const feeCounterparty of [null, exampleBank.id]) {
      expect(await sentForFlow('transfer', { ...withdrawal, fee: '', feeCounterparty })).toEqual([
        {
          recording: 'transfer',
          from: joint,
          to: wallet,
          date: '2026-10-10',
          amount: { amount: '200.00', unit: 'EUR' },
          note: null,
        },
      ])
    }
  })

  /** The fee is read as the amount is, and a counterparty is not sent with a transfer. */
  it('reads the fee as an amount, and sends no counterparty', async () => {
    const sent = await sentForFlow('transfer', {
      ...withdrawal,
      fee: ' 1,000.50 ',
      counterparty: acme,
    })
    expect(sent).toEqual([
      expect.objectContaining({
        fee: { amount: { amount: '1000.50', unit: 'EUR' }, counterparty: exampleBank.id },
      }),
    ])
    expect(sent[0]).not.toHaveProperty('counterparty')
    expect(sent[0]).not.toHaveProperty('account')
  })

  /** S-007: an aggregate transfer, with a fee, over October (ADR-0071, decision 4). */
  it('sends an aggregate transfer as its interval', async () => {
    expect(
      await sentForFlow('transfer', { ...withdrawal, date: 'oct', amount: '400.00', fee: '6.00' }),
    ).toEqual([
      expect.objectContaining({
        interval: { first: '2026-10-01', last: '2026-10-31' },
        amount: { amount: '400.00', unit: 'EUR' },
        fee: { amount: { amount: '6.00', unit: 'EUR' }, counterparty: exampleBank.id },
      }),
    ])
  })

  /** What the form can tell before asking is said at the field, without a request. */
  it('asks for both accounts, a readable fee and who charged it before sending', async () => {
    const cases: [Partial<FlowEntry>, string, string][] = [
      [{ account: null }, 'account', 'Choose where it comes from.'],
      [{ to: null }, 'to', 'Choose where it goes.'],
      [{ fee: '-2.00' }, 'fee', 'Enter the fee without a sign.'],
      [{ fee: '2,00' }, 'fee', 'Enter the fee as a number, like 2.00.'],
      [{ feeCounterparty: null }, 'feeCounterparty', 'Choose who charged the fee.'],
    ]
    for (const [change, field, message] of cases) {
      expect(await sentForFlow('transfer', { ...withdrawal, ...change })).toEqual([])
      expect(await recordFlow(client, 'transfer', { ...withdrawal, ...change }, today)).toEqual({
        kind: 'invalid',
        field,
        message,
      })
    }
  })

  /** S-007: "when I record a transfer from it to itself, then it is rejected" (ADR-0071, decision 6). */
  it('says at To that it is the account it comes from', async () => {
    refusing({
      type: '/problems/same-account',
      title: 'The transfer goes to the account it comes from',
      status: 422,
    })

    expect(await recordFlow(client, 'transfer', { ...withdrawal, to: joint }, today)).toEqual({
      kind: 'invalid',
      field: 'to',
      message: 'Choose an account other than the one it comes from.',
    })
  })

  /**
   * S-007: "Given a transfer into a household account without an opening balance …
   * rejected" (ADR-0015). Said at the field holding the account the problem names
   * (ADR-0071, decision 7).
   */
  it('says at the account the problem names that it has no starting point', async () => {
    for (const [account, field] of [
      [wallet, 'to'],
      [joint, 'account'],
    ] as const) {
      refusing({
        type: '/problems/not-tracked',
        title: 'The account has no opening balance',
        status: 422,
        accounts: [account],
      })

      expect(await recordFlow(client, 'transfer', withdrawal, today)).toEqual({
        kind: 'invalid',
        field,
        message: 'Record a starting point for this account first.',
      })
    }
  })

  /** ADR-0071, decision 5: a date before either account's first day is said at the date. */
  it('says at the date which day tracking starts for the account named', async () => {
    refusing({
      type: '/problems/before-opening-balance',
      title: 'The date is not after the account’s opening balance',
      status: 422,
      accounts: [wallet],
      opening_balance_date: '2026-10-14',
      first_day: '2026-10-15',
    })

    expect(await recordFlow(client, 'transfer', withdrawal, today)).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'Choose 15 Oct 2026 or later, when tracking starts.',
    })
  })

  /** ADR-0071, decision 7: a problem pointing at the fee's amount is said at the fee. */
  it('says at the fee what is wrong with it', async () => {
    const cases: [Problem['type'], string, string][] = [
      ['/problems/zero-amount', 'The amount is zero', 'Enter a fee more than zero.'],
      [
        '/problems/not-whole-minor-units',
        'The amount is not in whole cents',
        'Enter the fee in whole cents, like 2.00.',
      ],
      ['/problems/amount-out-of-range', 'The amount is too large', 'The fee is too large.'],
    ]
    for (const [type, title, message] of cases) {
      refusing({ type, title, status: 422, pointer: '/fee/amount' })

      expect(await recordFlow(client, 'transfer', withdrawal, today)).toEqual({
        kind: 'invalid',
        field: 'fee',
        message,
      })
    }
  })

  /** A problem pointing at the amount is said at the amount, for a transfer too. */
  it('says at the amount what is wrong with it', async () => {
    refusing({
      type: '/problems/zero-amount',
      title: 'The amount is zero',
      status: 422,
      pointer: '/amount',
    })

    expect(await recordFlow(client, 'transfer', withdrawal, today)).toEqual({
      kind: 'invalid',
      field: 'amount',
      message: 'Enter an amount more than zero.',
    })
  })

  /** ADR-0071, decision 3: who charged the fee is a counterparty, not a member. */
  it('says at Charged by that a member is not a counterparty', async () => {
    refusing({
      type: '/problems/not-a-counterparty',
      title: 'The party is not a counterparty',
      status: 422,
      parties: [householdMembers[1]!.id],
    })

    expect(await recordFlow(client, 'transfer', withdrawal, today)).toEqual({
      kind: 'invalid',
      field: 'feeCounterparty',
      message: 'Choose a counterparty, not a member.',
    })
  })
})

describe('chargedBy', () => {
  /** ADR-0071, decision 8: Charged by is prefilled with From's institution, if any. */
  it('prefills the institution of the account it comes from', () => {
    expect(chargedBy(joint, accountRows)).toBe(exampleBank.id)
  })

  it('prefills nobody for an account at no institution, or none chosen', () => {
    expect(chargedBy(wallet, accountRows)).toBeNull()
    expect(chargedBy(null, accountRows)).toBeNull()
    expect(chargedBy('019acb3e-0000-7000-a000-0000000000ff', accountRows)).toBeNull()
  })
})

describe('statusText, transfers', () => {
  /** ADR-0059, decision 3, for a transfer: the amount, both accounts and the date. */
  it('names a transfer: amount, from, to and date', () => {
    const transaction = transactionAnswer({
      recording: 'transfer',
      from: joint,
      to: wallet,
      date: '2026-10-10',
      amount: { amount: '200.00', unit: 'EUR' },
      note: null,
    })

    expect(statusText(transaction)).toBe(
      "Recorded EUR 200.00 from Joint current account to Alex's cash wallet, Sat 10 Oct 2026",
    )
  })

  /** With a fee, the status line names it and who charged it. */
  it('names the fee and who charged it', () => {
    const transaction = transactionAnswer({
      recording: 'transfer',
      from: joint,
      to: wallet,
      interval: { first: '2026-10-01', last: '2026-10-31' },
      amount: { amount: '1400.00', unit: 'EUR' },
      fee: { amount: { amount: '6.00', unit: 'EUR' }, counterparty: exampleBank.id },
      note: null,
    })

    expect(statusText(transaction)).toBe(
      "Recorded EUR 1,400.00 from Joint current account to Alex's cash wallet, fee EUR 6.00 to Example Bank, Thu 1 Oct – Sat 31 Oct 2026",
    )
  })
})
