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
  recordTransactionProblemHandler,
  recordTransactionUnreachableHandler,
} from '../mocks/handlers'
import {
  initialEntry,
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
    openingBalance: { date: '2026-09-30', amount: '2450.00' },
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

  /** S-005: "Given an account with an opening balance at 2026-09-30, … dated 2026-09-30 or earlier". */
  it('says at the date which day the account is tracked after', async () => {
    refusing({
      type: '/problems/before-opening-balance',
      title: 'The date is not after the account’s opening balance',
      status: 422,
      opening_balance_date: '2026-09-30',
    })

    expect(await recordMoneyIn(client, { ...salary, date: '30.9' }, today)).toEqual({
      kind: 'invalid',
      field: 'date',
      message: 'Choose a date after 30 Sep 2026, the account’s opening balance.',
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
