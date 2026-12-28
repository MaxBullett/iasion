// Loading and registering accounts, and recording their opening balances, against a
// mocked API (S-003, S-004, ADR-0015, ADR-0069, ADR-0019, ADR-0023, ADR-0027, ADR-0030, ADR-0055,
// ADR-0056). The rules are the backend's; this only turns the form into a request and
// the answers into what the accounts section shows.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { setupServer } from 'msw/node'
import { createApiClient, type Problem } from '../api/client'
import {
  accountsHandler,
  accountsProblemHandler,
  exampleBank,
  householdAccounts,
  householdMembers,
  recordOpeningBalanceHandler,
  recordOpeningBalanceProblemHandler,
  recordOpeningBalanceUnreachableHandler,
  registerAccountHandler,
  registerAccountProblemHandler,
  registerAccountUnreachableHandler,
} from '../mocks/handlers'
import {
  loadAccounts,
  openingBalanceText,
  ownersText,
  recordOpeningBalance,
  registerAccount,
  startTracking,
  type AccountRow,
  type RegisterAccountForm,
  type StartTrackingEntry,
} from './accounts'

const baseUrl = 'http://iasion.test'
const server = setupServer()
const client = createApiClient(baseUrl)
/** What the household counts in (S-017). */
const euro = { code: 'EUR', decimals: 2 }

beforeAll(() => server.listen({ onUnhandledFrame: 'error' }))
afterEach(() => server.resetHandlers())
afterAll(() => server.close())

const alex = householdMembers[0]!.id
const sam = householdMembers[1]!.id

/** The joint current account at Example Bank, split equally. */
const joint: RegisterAccountForm = {
  name: 'Joint current account',
  owners: [
    { party: alex, share: '' },
    { party: sam, share: '' },
  ],
  split: 'equal',
  institution: exampleBank.id,
  despiteSameName: false,
  startTracking: 'later',
}

async function sent(form: RegisterAccountForm): Promise<unknown[]> {
  const received: unknown[] = []
  server.use(registerAccountHandler(baseUrl, (body) => received.push(body)))
  await registerAccount(client, form, euro)
  return received
}

describe('loadAccounts', () => {
  it('returns the accounts in the order the API lists them', async () => {
    server.use(accountsHandler(baseUrl))

    expect(await loadAccounts(client)).toEqual({
      kind: 'loaded',
      accounts: [
        {
          id: householdAccounts[0]!.id,
          name: 'Joint current account',
          institution: 'Example Bank',
          institutionId: exampleBank.id,
          owners: [
            { id: alex, name: 'Alex', share: { numerator: 1, denominator: 2 } },
            { id: sam, name: 'Sam', share: { numerator: 1, denominator: 2 } },
          ],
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
          id: householdAccounts[1]!.id,
          name: "Alex's cash wallet",
          institution: null,
          institutionId: null,
          owners: [{ id: alex, name: 'Alex', share: { numerator: 1, denominator: 1 } }],
          openingBalance: null,
        },
      ],
    })
  })

  it('returns an empty list as loaded, not as a failure', async () => {
    server.use(accountsHandler(baseUrl, []))

    expect(await loadAccounts(client)).toEqual({ kind: 'loaded', accounts: [] })
  })

  it('passes on a refusal with its title', async () => {
    server.use(
      accountsProblemHandler(baseUrl, {
        type: '/problems/database-unavailable',
        title: 'The database is not available',
        status: 503,
      }),
    )

    expect(await loadAccounts(client)).toEqual({
      kind: 'refused',
      status: 503,
      title: 'The database is not available',
    })
  })
})

describe('ownersText', () => {
  it('names each owner with their share', async () => {
    server.use(accountsHandler(baseUrl))
    const loaded = await loadAccounts(client)
    if (loaded.kind !== 'loaded') throw new Error('not loaded')

    expect(loaded.accounts.map(ownersText)).toEqual(['Alex 50% · Sam 50%', 'Alex 100%'])
  })
})

describe('registerAccount', () => {
  it('sends the name as entered, equal shares as exact fractions, and the institution', async () => {
    expect(await sent({ ...joint, name: ' Joint current account ' })).toEqual([
      {
        name: ' Joint current account ',
        owners: [
          { party: alex, share: { numerator: 1, denominator: 2 } },
          { party: sam, share: { numerator: 1, denominator: 2 } },
        ],
        institution: exampleBank.id,
        despite_same_name: false,
        opening_balance: null,
      },
    ])
  })

  it('sends custom shares as the exact fractions entered (ADR-0019)', async () => {
    const thirds: RegisterAccountForm = {
      ...joint,
      split: 'custom',
      owners: [
        { party: alex, share: '1/3' },
        { party: sam, share: '2/3' },
      ],
    }

    const [body] = await sent(thirds)

    expect((body as { owners: unknown }).owners).toEqual([
      { party: alex, share: { numerator: 1, denominator: 3 } },
      { party: sam, share: { numerator: 2, denominator: 3 } },
    ])
  })

  it('sends custom percentages as fractions, even when they do not sum to 100%', async () => {
    const [body] = await sent({
      ...joint,
      split: 'custom',
      owners: [
        { party: alex, share: '50' },
        { party: sam, share: '33,3' },
      ],
    })

    expect((body as { owners: unknown }).owners).toEqual([
      { party: alex, share: { numerator: 1, denominator: 2 } },
      { party: sam, share: { numerator: 333, denominator: 1000 } },
    ])
  })

  it('sends no institution for a cash wallet', async () => {
    const [body] = await sent({
      ...joint,
      name: "Alex's cash wallet",
      owners: [{ party: alex, share: '' }],
      institution: null,
    })

    expect(body).toMatchObject({
      owners: [{ party: alex, share: { numerator: 1, denominator: 1 } }],
      institution: null,
    })
  })

  /**
   * S-003: "Given an account with one owner, then I am not asked for shares: the sole
   * owner owns the whole account." Custom shares entered while there were more owners
   * no longer apply.
   */
  it('sends a sole owner as owning the whole account, whatever shares were entered', async () => {
    const [body] = await sent({
      ...joint,
      name: "Alex's cash wallet",
      split: 'custom',
      owners: [{ party: alex, share: '30' }],
    })

    expect((body as { owners: unknown }).owners).toEqual([
      { party: alex, share: { numerator: 1, denominator: 1 } },
    ])
  })

  it('returns the registered account', async () => {
    server.use(registerAccountHandler(baseUrl))

    expect(await registerAccount(client, joint, euro)).toEqual({
      kind: 'registered',
      account: {
        id: householdAccounts[0]!.id,
        name: 'Joint current account',
        institution: 'Example Bank',
        institutionId: exampleBank.id,
        owners: [
          { id: alex, name: 'Alex', share: { numerator: 1, denominator: 2 } },
          { id: sam, name: 'Sam', share: { numerator: 1, denominator: 2 } },
        ],
        openingBalance: null,
      },
    })
  })

  it('asks for an owner without asking the API when none is chosen', async () => {
    expect(await sent({ ...joint, owners: [] })).toEqual([])
    server.use(registerAccountHandler(baseUrl))
    expect(await registerAccount(client, { ...joint, owners: [] }, euro)).toEqual({
      kind: 'invalid',
      field: 'owners',
      message: 'Choose at least one owner.',
    })
  })

  it('asks for shares it can read without asking the API', async () => {
    const unreadable: RegisterAccountForm = {
      ...joint,
      split: 'custom',
      owners: [
        { party: alex, share: '50' },
        { party: sam, share: 'half' },
      ],
    }

    expect(await sent(unreadable)).toEqual([])
    expect(await registerAccount(client, unreadable, euro)).toEqual({
      kind: 'invalid',
      field: 'shares',
      message: 'Enter each share as a percentage, like 50, or a fraction, like 1/3.',
    })
  })

  it('names the actual sum when the shares do not sum to 100%', async () => {
    server.use(
      registerAccountProblemHandler(baseUrl, {
        type: '/problems/shares-do-not-sum-to-one',
        title: 'The ownership shares do not sum to 1',
        status: 422,
        sum: { numerator: 5, denominator: 6 },
      }),
    )

    expect(await registerAccount(client, joint, euro)).toEqual({
      kind: 'invalid',
      field: 'shares',
      message: 'The shares add up to 83.3%, not 100%.',
    })
  })

  it('asks to confirm a name that exists, naming it as entered', async () => {
    server.use(
      registerAccountProblemHandler(baseUrl, {
        type: '/problems/same-name',
        title: 'An account with this name exists',
        status: 409,
        accounts: [householdAccounts[0]!.id],
      }),
    )

    expect(
      await registerAccount(client, { ...joint, name: ' joint current account' }, euro),
    ).toEqual({
      kind: 'same-name',
      message:
        'An account named “joint current account” exists already. Register another one anyway?',
    })
  })

  it('points an empty name at the name field', async () => {
    server.use(
      registerAccountProblemHandler(baseUrl, {
        type: '/problems/empty-name',
        title: 'A name must not be empty',
        status: 422,
      }),
    )

    expect(await registerAccount(client, { ...joint, name: '  ' }, euro)).toEqual({
      kind: 'invalid',
      field: 'name',
      message: 'Enter a name.',
    })
  })

  it('passes on any other refusal with its title', async () => {
    server.use(
      registerAccountProblemHandler(baseUrl, {
        type: '/problems/owner-not-a-member',
        title: 'Only members own an account',
        status: 422,
      }),
    )

    expect(await registerAccount(client, joint, euro)).toEqual({
      kind: 'refused',
      status: 422,
      title: 'Only members own an account',
    })
  })

  it('reports a server that cannot be reached', async () => {
    server.use(registerAccountUnreachableHandler(baseUrl))

    expect(await registerAccount(client, joint, euro)).toEqual({ kind: 'unreachable' })
  })
})

describe('registerAccount with a starting point', () => {
  const bodySent = async (startTracking: RegisterAccountForm['startTracking']) =>
    ((await sent({ ...joint, startTracking }))[0] as { opening_balance?: unknown } | undefined)
      ?.opening_balance

  /**
   * S-004: "Given I register an account and start tracking it from a day, then the
   * account and its opening balance are recorded together." One request: the first day
   * and the balance at its start go with the account, in the shape of recording them
   * later (ADR-0069, decision 5).
   */
  it('sends the first day and the balance at its start with the account', async () => {
    expect(await bodySent({ firstDay: '2026-10-01', balance: '2,450.00' })).toEqual({
      first_day: '2026-10-01',
      balance: { amount: '2450.00', unit: 'EUR' },
    })
  })

  /** S-004: a new account, from the day it opened at EUR 0.00. */
  it('sends a new account as its first day at EUR 0.00', async () => {
    expect(await bodySent({ firstDay: '2026-10-15', balance: '0.00' })).toEqual({
      first_day: '2026-10-15',
      balance: { amount: '0.00', unit: 'EUR' },
    })
  })

  /** S-004: "… choose to start tracking it later, then it is registered without an opening balance." */
  it('sends no opening balance to start later', async () => {
    expect(await bodySent('later')).toBeNull()
  })

  /** S-004: "… with no answer chosen for me." The member must answer; nothing is sent until then. */
  it('asks when to start tracking without asking the API when nothing is chosen', async () => {
    expect(await sent({ ...joint, startTracking: null })).toEqual([])
    expect(await registerAccount(client, { ...joint, startTracking: null }, euro)).toEqual({
      kind: 'invalid',
      field: 'startTracking',
      message: 'Choose when to start tracking.',
    })
  })

  it('asks for the owners before asking when to start tracking', async () => {
    expect(
      await registerAccount(client, { ...joint, owners: [], startTracking: null }, euro),
    ).toEqual({
      kind: 'invalid',
      field: 'owners',
      message: 'Choose at least one owner.',
    })
  })

  it('asks for a balance it can read without asking the API', async () => {
    const unreadable: RegisterAccountForm = {
      ...joint,
      startTracking: { firstDay: '2026-10-01', balance: '12,50' },
    }

    expect(await sent(unreadable)).toEqual([])
    expect(await registerAccount(client, unreadable, euro)).toEqual({
      kind: 'invalid',
      field: 'balance',
      message: 'Enter the balance as an amount, like 2450.00.',
    })
  })

  /** S-004 criterion 1, entered while registering: the account comes back with it. */
  it('returns the registered account with its opening balance', async () => {
    server.use(registerAccountHandler(baseUrl))

    const result = await registerAccount(
      client,
      {
        ...joint,
        startTracking: { firstDay: '2026-10-01', balance: '2450.00' },
      },
      euro,
    )

    if (result.kind !== 'registered') throw new Error('not registered')
    expect(result.account.openingBalance).toMatchObject({
      date: '2026-09-30',
      firstDay: '2026-10-01',
      amount: '2450.00',
    })
  })

  /**
   * S-004: "… when the opening balance is rejected, the account is not registered
   * either." Its refusals point at the field the member entered, as when recording it
   * later.
   */
  it('points a rejected starting point at its field', async () => {
    const fromBalance: RegisterAccountForm = {
      ...joint,
      startTracking: { firstDay: '2026-11-30', balance: '0.001' },
    }
    const cases: [Problem, RegisterAccountForm, unknown][] = [
      [
        {
          type: '/problems/not-whole-minor-units',
          title: 'The amount has more decimals than its currency',
          status: 422,
        },
        fromBalance,
        {
          kind: 'invalid',
          field: 'balance',
          message: 'Enter the balance with two decimals at most, like 2450.00.',
        },
      ],
      [
        { type: '/problems/amount-out-of-range', title: 'The amount is too large', status: 422 },
        fromBalance,
        { kind: 'invalid', field: 'balance', message: 'The balance is too large.' },
      ],
      [
        {
          type: '/problems/after-today',
          title: 'The date is after today',
          status: 422,
          today: '2026-11-29',
        },
        fromBalance,
        { kind: 'invalid', field: 'firstDay', message: 'Choose today or an earlier day.' },
      ],
    ]
    for (const [problem, form, expected] of cases) {
      server.use(registerAccountProblemHandler(baseUrl, problem))
      expect(await registerAccount(client, form, euro), problem.type).toEqual(expected)
    }
  })
})

const wallet = householdAccounts[1]!.id

/** Alex's cash wallet, which has no opening balance, as the accounts section has it. */
const walletRow: AccountRow = {
  id: wallet,
  name: "Alex's cash wallet",
  institution: null,
  institutionId: null,
  owners: [{ id: alex, name: 'Alex', share: { numerator: 1, denominator: 1 } }],
  openingBalance: null,
}

/** An opening balance at the end of `date`, tracked from `firstDay`, the day after. */
const withOpeningBalance = (date: string, firstDay: string, amount: string): AccountRow => ({
  ...walletRow,
  openingBalance: {
    id: '019acb3e-0000-7000-b000-000000000001',
    version: 1,
    date,
    firstDay,
    amount,
    unit: 'EUR',
    canVoid: true,
  },
})

describe('startTracking', () => {
  // Tuesday 15 December 2026, the household's today.
  const today = '2026-12-15'
  const entry = (fields: Partial<StartTrackingEntry>): StartTrackingEntry => ({
    answer: 'from-day',
    firstDay: '',
    balance: '2,450.00',
    ...fields,
  })

  /**
   * ADR-0057 decision 1, ADR-0069 decision 2: the first day is typed into a date field
   * and read with the grammar; the form sends the day read, `YYYY-MM-DD`, with the
   * balance as typed.
   */
  it('sends the first day as it was read, with the balance', () => {
    expect(startTracking(entry({ firstDay: '1.10.2026' }), today)).toEqual({
      firstDay: '2026-10-01',
      balance: '2,450.00',
    })
    expect(startTracking(entry({ firstDay: 'Tue 15 Dec 2026' }), today)).toEqual({
      firstDay: '2026-12-15',
      balance: '2,450.00',
    })
  })

  /**
   * ADR-0069 decision 4: tracking starts today at the latest, so a day and month without
   * a year read up to today. "tomorrow" is read, and refused by the API as after today
   * (components.md, Date field).
   */
  it('reads the first day up to today', () => {
    const from = (firstDay: string) => startTracking(entry({ firstDay }), today)
    expect(from('15.12')).toEqual({ firstDay: '2026-12-15', balance: '2,450.00' })
    expect(from('16.12')).toEqual({ firstDay: '2025-12-16', balance: '2,450.00' })
    expect(from('tomorrow')).toEqual({ firstDay: '2026-12-16', balance: '2,450.00' })
  })

  /** components.md, Date field: what it cannot read is said at the field, nothing sent. */
  it('points at the first day it cannot read, with its reason', () => {
    expect(startTracking(entry({ firstDay: 'xyz' }), today)).toEqual({
      kind: 'invalid',
      field: 'firstDay',
      message: "Can't read “xyz” as a date. Try 30.9 or 30 Sep.",
    })
    expect(startTracking(entry({ firstDay: '31.9.2025' }), today)).toEqual({
      kind: 'invalid',
      field: 'firstDay',
      message: 'September has 30 days.',
    })
  })

  it('asks for a first day when the date field is empty', () => {
    expect(startTracking(entry({ firstDay: '  ' }), today)).toEqual({
      kind: 'invalid',
      field: 'firstDay',
      message: 'Enter a date.',
    })
  })

  it('reads no first day for "Later" or no answer', () => {
    expect(startTracking(entry({ answer: 'later', firstDay: 'xyz' }), today)).toBe('later')
    expect(startTracking(entry({ answer: null, firstDay: 'xyz' }), today)).toBeNull()
  })
})

describe('AccountRow.openingBalance', () => {
  /**
   * S-004: "Given an account without an opening balance, when I view the accounts, then
   * it is shown as having no starting point, not as zero": an account without one maps
   * to `null`, never to an amount. The first day is the API's (ADR-0069, decision 5).
   */
  it('takes the dates and the amount as the API sends them, and none as null', async () => {
    server.use(
      accountsHandler(baseUrl, [
        householdAccounts[0]!,
        householdAccounts[1]!,
        {
          ...householdAccounts[1]!,
          opening_balance: {
            ...householdAccounts[0]!.opening_balance!,
            date: '2026-10-14',
            first_day: '2026-10-15',
            balance: { amount: '-120.50', unit: 'EUR' },
          },
        },
      ]),
    )
    const loaded = await loadAccounts(client)
    if (loaded.kind !== 'loaded') throw new Error('not loaded')

    expect(loaded.accounts.map((account) => account.openingBalance)).toEqual([
      expect.objectContaining({ date: '2026-09-30', firstDay: '2026-10-01', amount: '2450.00' }),
      null,
      expect.objectContaining({ date: '2026-10-14', firstDay: '2026-10-15', amount: '-120.50' }),
    ])
  })
})

describe('openingBalanceText', () => {
  /**
   * ADR-0069 decision 6: "Tracked from Thu 1 Oct 2026, starting at EUR 2,450.00"
   * (docs/design/README.md: two decimals, grouped thousands).
   */
  it('names the first day and the balance at its start', () => {
    expect(openingBalanceText(withOpeningBalance('2026-09-30', '2026-10-01', '2450.00'))).toBe(
      'Tracked from Thu 1 Oct 2026, starting at EUR 2,450.00',
    )
  })

  /** S-004: a new account, tracked from the day it opened at EUR 0.00. */
  it('shows a zero balance as an amount', () => {
    expect(openingBalanceText(withOpeningBalance('2026-10-14', '2026-10-15', '0.00'))).toBe(
      'Tracked from Thu 15 Oct 2026, starting at EUR 0.00',
    )
  })

  /** ADR-0030: a negative opening balance is allowed, shown with a minus sign. */
  it('shows a negative balance with a minus sign, grouped as any other', () => {
    expect(openingBalanceText(withOpeningBalance('2026-09-30', '2026-10-01', '-120.50'))).toBe(
      'Tracked from Thu 1 Oct 2026, starting at EUR -120.50',
    )
    expect(openingBalanceText(withOpeningBalance('2026-09-30', '2026-10-01', '-2450.00'))).toBe(
      'Tracked from Thu 1 Oct 2026, starting at EUR -2,450.00',
    )
  })

  /**
   * ADR-0019, ADR-0033 decision 11: amounts are exact. The largest balance in range has
   * more digits than a floating-point number holds; grouping must not round it.
   */
  it('groups every thousand of a large balance without rounding it', () => {
    expect(openingBalanceText(withOpeningBalance('2026-09-30', '2026-10-01', '1234567.89'))).toBe(
      'Tracked from Thu 1 Oct 2026, starting at EUR 1,234,567.89',
    )
    expect(
      openingBalanceText(withOpeningBalance('2026-09-30', '2026-10-01', '999999999999999999.99')),
    ).toBe('Tracked from Thu 1 Oct 2026, starting at EUR 999,999,999,999,999,999.99')
  })

  /**
   * S-004: "Given an account without an opening balance, when I view the accounts, then
   * it is shown as having no starting point, not as zero".
   */
  it('says nothing for an account without an opening balance, rather than zero', () => {
    expect(openingBalanceText(walletRow)).toBeNull()
  })
})

describe('recordOpeningBalance', () => {
  type Form = Parameters<typeof recordOpeningBalance>[2]

  /** Alex's cash wallet held EUR 2,450.00 at the start of 2026-10-01. */
  const existing: Form = { firstDay: '2026-10-01', balance: '2450.00' }

  /** Alex's cash wallet is new, opened on 2026-10-15: EUR 0.00 at its start. */
  const opened: Form = { firstDay: '2026-10-15', balance: '0.00' }

  async function sentFor(form: Form): Promise<{ body: unknown; account: string }[]> {
    const received: { body: unknown; account: string }[] = []
    server.use(
      recordOpeningBalanceHandler(baseUrl, (body, account) => received.push({ body, account })),
    )
    await recordOpeningBalance(client, wallet, form, euro)
    return received
  }

  const balanceSent = async (balance: string) =>
    ((await sentFor({ ...existing, balance }))[0]?.body as { balance: unknown } | undefined)
      ?.balance

  /**
   * S-004: "Given an account holding EUR 2,450.00 at the start of 2026-10-01, when I
   * start tracking it from that day …" (ADR-0069 decision 5; ADR-0036 decisions 6 and 12:
   * the account in the path, the amount as a decimal string, dates as YYYY-MM-DD). The
   * day before is the backend's.
   */
  it('sends the first day and the balance at its start for the account', async () => {
    expect(await sentFor(existing)).toEqual([
      {
        account: wallet,
        body: { first_day: '2026-10-01', balance: { amount: '2450.00', unit: 'EUR' } },
      },
    ])
  })

  /** S-004 criterion 1, entered as "2,450.00": the amount as typed, without separators. */
  it('removes thousands separators and spaces around the balance before sending it', async () => {
    expect(await balanceSent('2,450.00')).toEqual({ amount: '2450.00', unit: 'EUR' })
    expect(await balanceSent(' 2,450.00 ')).toEqual({ amount: '2450.00', unit: 'EUR' })
    expect(await balanceSent('1,234,567.89')).toEqual({ amount: '1234567.89', unit: 'EUR' })
  })

  /**
   * ADR-0030: negative and zero balances are allowed. ADR-0019: whole cents are the
   * backend's rule, so an amount with more decimals is sent as typed and its refusal
   * shown at the field.
   */
  it('sends negative, zero, whole and too precise amounts as typed', async () => {
    expect(await balanceSent('-120.50')).toEqual({ amount: '-120.50', unit: 'EUR' })
    expect(await balanceSent('-1,200.00')).toEqual({ amount: '-1200.00', unit: 'EUR' })
    expect(await balanceSent('0')).toEqual({ amount: '0', unit: 'EUR' })
    expect(await balanceSent('2450')).toEqual({ amount: '2450', unit: 'EUR' })
    expect(await balanceSent('0.001')).toEqual({ amount: '0.001', unit: 'EUR' })
  })

  /** S-004 criterion 1: the recorded account comes back with its opening balance. */
  it('returns the account with its opening balance', async () => {
    server.use(recordOpeningBalanceHandler(baseUrl))

    expect(await recordOpeningBalance(client, wallet, existing, euro)).toEqual({
      kind: 'recorded',
      account: withOpeningBalance('2026-09-30', '2026-10-01', '2450.00'),
    })
  })

  /**
   * S-004: "Given a new account opened on 2026-10-15, when I start tracking it from that
   * day with a balance of EUR 0.00 at its start, then an opening balance of EUR 0.00 is
   * recorded for the end of 2026-10-14."
   */
  it('returns a new account with a zero balance at the end of the day before', async () => {
    server.use(recordOpeningBalanceHandler(baseUrl))

    const result = await recordOpeningBalance(client, wallet, opened, euro)

    expect(result).toEqual({
      kind: 'recorded',
      account: withOpeningBalance('2026-10-14', '2026-10-15', '0.00'),
    })
    if (result.kind !== 'recorded') throw new Error('not recorded')
    expect(openingBalanceText(result.account)).toBe(
      'Tracked from Thu 15 Oct 2026, starting at EUR 0.00',
    )
  })

  /**
   * The balance as typed must be a plain decimal: an optional leading minus, "." as the
   * decimal point, "," only between groups of three digits. Anything else could be
   * misread (a decimal comma, "12,50", must not become 1250), so nothing is sent.
   */
  it('asks for a balance it can read without asking the API', async () => {
    for (const balance of [
      '',
      '   ',
      'abc',
      '12,50',
      '2.450,00',
      '1,2345.00',
      '2 450.00',
      '1.2.3',
      '1e3',
      '+5',
      '--5',
      '- 5',
      '5-',
      '0x10',
      'EUR 2450.00',
      '2450.00 EUR',
    ]) {
      expect(await sentFor({ ...existing, balance }), balance).toEqual([])
      expect(
        await recordOpeningBalance(client, wallet, { ...existing, balance }, euro),
        balance,
      ).toEqual({
        kind: 'invalid',
        field: 'balance',
        message: 'Enter the balance as an amount, like 2450.00.',
      })
    }
  })

  /** ADR-0019, ADR-0033 decision 11: EUR in whole cents. */
  it('points an amount in fractions of a cent at the balance field', async () => {
    server.use(
      recordOpeningBalanceProblemHandler(baseUrl, {
        type: '/problems/not-whole-minor-units',
        title: 'The amount has more decimals than its currency',
        status: 422,
      }),
    )

    expect(
      await recordOpeningBalance(client, wallet, { ...existing, balance: '0.001' }, euro),
    ).toEqual({
      kind: 'invalid',
      field: 'balance',
      message: 'Enter the balance with two decimals at most, like 2450.00.',
    })
  })

  /** ADR-0033 decision 11: an amount of 10^18 or more is out of range. */
  it('points an amount out of range at the balance field', async () => {
    server.use(
      recordOpeningBalanceProblemHandler(baseUrl, {
        type: '/problems/amount-out-of-range',
        title: 'The amount is too large',
        status: 422,
      }),
    )

    expect(
      await recordOpeningBalance(
        client,
        wallet,
        {
          ...existing,
          balance: '1,000,000,000,000,000,000.00',
        },
        euro,
      ),
    ).toEqual({ kind: 'invalid', field: 'balance', message: 'The balance is too large.' })
  })

  /** ADR-0069 decision 4: tracking starts today at the latest, whatever the balance. */
  it('points a first day after today at the first day field', async () => {
    server.use(
      recordOpeningBalanceProblemHandler(baseUrl, {
        type: '/problems/after-today',
        title: 'The date is after today',
        status: 422,
        today: '2026-11-29',
      }),
    )
    for (const form of [
      { ...existing, firstDay: '2026-11-30' },
      { ...opened, firstDay: '2026-12-01' },
    ]) {
      expect(await recordOpeningBalance(client, wallet, form, euro)).toEqual({
        kind: 'invalid',
        field: 'firstDay',
        message: 'Choose today or an earlier day.',
      })
    }
  })

  /**
   * S-004: "Given an account with an opening balance, when I record a second one, then it
   * is rejected." (ADR-0015 decision 4)
   */
  it('passes on a second opening balance’s refusal with its title', async () => {
    server.use(
      recordOpeningBalanceProblemHandler(baseUrl, {
        type: '/problems/opening-balance-exists',
        title: 'The account has an opening balance',
        status: 409,
        opening_balance: '019acb3e-0000-7000-b000-000000000001',
      }),
    )

    expect(await recordOpeningBalance(client, householdAccounts[0]!.id, existing, euro)).toEqual({
      kind: 'refused',
      status: 409,
      title: 'The account has an opening balance',
    })
  })

  /**
   * S-004: "Given counterparty 'ACME GmbH', when I record an opening balance on its
   * implicit account, then it is rejected: implicit accounts never take one (ADR-0056)."
   */
  it('passes on an implicit account’s refusal with its title', async () => {
    server.use(
      recordOpeningBalanceProblemHandler(baseUrl, {
        type: '/problems/implicit-account',
        title: 'An implicit account takes no opening balance',
        status: 422,
      }),
    )

    expect(
      await recordOpeningBalance(client, '019acb3e-0000-7000-a000-0000000000ac', existing, euro),
    ).toEqual({
      kind: 'refused',
      status: 422,
      title: 'An implicit account takes no opening balance',
    })
  })

  /** ADR-0036 decision 9: any other problem is passed on with its title. */
  it('passes on any other refusal with its title', async () => {
    server.use(
      recordOpeningBalanceProblemHandler(baseUrl, {
        type: '/problems/database-unavailable',
        title: 'The database is not available',
        status: 503,
      }),
    )

    expect(await recordOpeningBalance(client, wallet, opened, euro)).toEqual({
      kind: 'refused',
      status: 503,
      title: 'The database is not available',
    })
  })

  /** docs/design/patterns.md: a server that cannot be reached is reported in the form. */
  it('reports a server that cannot be reached', async () => {
    server.use(recordOpeningBalanceUnreachableHandler(baseUrl))

    expect(await recordOpeningBalance(client, wallet, existing, euro)).toEqual({
      kind: 'unreachable',
    })
  })
})
