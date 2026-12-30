// Correcting and voiding a starting point against a mocked API (S-008, ADR-0015,
// ADR-0075). The rules are the backend's.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { setupServer } from 'msw/node'
import { createApiClient, type Account } from '../api/client'
import {
  accountsHandler,
  changeOpeningBalanceHandler,
  changeProblemHandler,
  householdAccounts,
} from '../mocks/handlers'
import {
  correctOpeningBalance,
  loadAccounts,
  startingPointChanged,
  voidOpeningBalance,
  type AccountOpeningBalance,
} from './accounts'

const baseUrl = 'http://iasion.test'
const server = setupServer()
const client = createApiClient(baseUrl)
/** What the household counts in (S-017). */
const euro = { code: 'EUR', decimals: 2 }

beforeAll(() => server.listen({ onUnhandledFrame: 'error' }))
afterEach(() => server.resetHandlers())
afterAll(() => server.close())

const joint = householdAccounts[0]!
const recorded = joint.opening_balance!

/** The joint account's opening balance as the section holds it. */
const shown: AccountOpeningBalance = {
  id: recorded.id,
  version: 1,
  date: '2026-09-30',
  firstDay: '2026-10-01',
  amount: '2450.00',
  unit: 'EUR',
  canVoid: true,
}

const corrected: Account = {
  ...joint,
  opening_balance: {
    ...recorded,
    version: { ...recorded.version, number: 2 },
    balance: { amount: '2540.00', unit: 'EUR' },
  },
}

/** Sam voided the fact in another tab (ADR-0075, decision 10). */
const voided = {
  number: 2,
  recorded_at: '2026-11-29T05:32:00Z',
  recorded_by: '019acb3e-0000-7000-8000-000000000002',
}

describe('AccountRow.openingBalance', () => {
  /** ADR-0075, decisions 4 and 15: what the row's buttons need. */
  it('has its ID, its version and whether it can be voided', async () => {
    server.use(accountsHandler(baseUrl))
    const loaded = await loadAccounts(client)

    if (loaded.kind !== 'loaded') throw new Error('not loaded')
    expect(loaded.accounts[0]!.openingBalance).toEqual(shown)
  })
})

describe('startingPointChanged', () => {
  const today = '2026-11-29'
  const changed = (firstDay: string, balance: string) =>
    startingPointChanged(shown, { answer: 'from-day', firstDay, balance }, today)

  /** Decision 8: values are compared, not how they are written. */
  it('compares the first day and the balance as values', () => {
    expect(changed('Thu 1 Oct 2026', '2,450.00')).toBe(false)
    expect(changed('1.10.2026', '2450')).toBe(false)
    expect(changed('1.10.2026', '2.450,00')).toBe(false)
    expect(changed('2.10.2026', '2450')).toBe(true)
    expect(changed('1.10.2026', '-2450')).toBe(true)
  })

  it('is changed by what cannot be read', () => {
    expect(changed('soon', '2450')).toBe(true)
    expect(changed('1.10.2026', '2,45,0')).toBe(true)
  })
})

describe('correctOpeningBalance', () => {
  /** S-008: "Given an opening balance, when I correct its amount …" */
  it('sends the version, the first day and the balance, and answers the account', async () => {
    const received: unknown[] = []
    server.use(
      changeOpeningBalanceHandler(baseUrl, 'correction', corrected, (id, body) =>
        received.push({ id, body }),
      ),
    )

    const result = await correctOpeningBalance(
      client,
      shown,
      {
        firstDay: '2026-10-01',
        balance: '2,540.00',
      },
      euro,
    )

    expect(received).toEqual([
      {
        id: recorded.id,
        body: {
          version: 1,
          first_day: '2026-10-01',
          balance: { amount: '2540.00', unit: 'EUR' },
        },
      },
    ])
    expect(result).toMatchObject({
      kind: 'corrected',
      account: { id: joint.id, openingBalance: { version: 2, amount: '2540.00' } },
    })
  })

  /** Decision 8. */
  it('tells a correction that changed nothing', async () => {
    server.use(changeOpeningBalanceHandler(baseUrl, 'correction', joint))

    expect(
      await correctOpeningBalance(
        client,
        shown,
        { firstDay: '2026-10-01', balance: '2450.00' },
        euro,
      ),
    ).toEqual({ kind: 'unchanged' })
  })

  /**
   * S-008: "when I correct the opening date to 2026-10-14 or later, then it is rejected
   * with a typed error naming the flow." Decision 16: at the first day, how many flows
   * and the first one's date, with its year only when it is another one.
   */
  it('says at the first day how many flows are before it', async () => {
    const said = async (firstDay: string, dates: string[]) => {
      server.use(
        changeProblemHandler(baseUrl, 'opening-balances', 'correction', {
          type: '/problems/facts-before-first-day',
          title: 'The account has transactions before this day',
          status: 422,
          transactions: dates.map((date, n) => ({
            id: `019acb3e-0000-7000-f000-00000000000${n + 1}`,
            date,
          })),
        }),
      )
      const result = await correctOpeningBalance(
        client,
        shown,
        { firstDay, balance: '2450.00' },
        euro,
      )
      if (result.kind !== 'invalid') throw new Error(`not invalid: ${result.kind}`)
      expect(result.field).toBe('firstDay')
      return result.message
    }

    expect(await said('2026-10-15', ['2026-10-02', '2026-10-10', '2026-10-14'])).toBe(
      '3 flows are before 15 Oct 2026, the first on 2 Oct. Void them or choose an earlier day.',
    )
    expect(await said('2026-10-15', ['2026-10-14'])).toBe(
      '1 flow is before 15 Oct 2026, on 14 Oct. Void it or choose an earlier day.',
    )
    expect(await said('2027-01-02', ['2026-10-14'])).toBe(
      '1 flow is before 2 Jan 2027, on 14 Oct 2026. Void it or choose an earlier day.',
    )
  })

  /** The refusals of recording a starting point, at the same fields. */
  it('says a refusal of recording at its field', async () => {
    server.use(
      changeProblemHandler(baseUrl, 'opening-balances', 'correction', {
        type: '/problems/after-today',
        title: 'The date is after today',
        status: 422,
        today: '2026-11-29',
      }),
    )

    expect(
      await correctOpeningBalance(
        client,
        shown,
        { firstDay: '2026-11-30', balance: '2450.00' },
        euro,
      ),
    ).toEqual({ kind: 'invalid', field: 'firstDay', message: 'Choose today or an earlier day.' })
  })

  /** Decision 9: the account as it is now, with who recorded that version and when. */
  it('tells a conflict with the current version, and a void', async () => {
    const form = { firstDay: '2026-10-01', balance: '2500.00' }
    server.use(
      changeProblemHandler(baseUrl, 'opening-balances', 'correction', {
        type: '/problems/version-not-current',
        title: 'Another version was recorded meanwhile',
        status: 409,
        current: corrected,
      }),
    )
    expect(await correctOpeningBalance(client, shown, form, euro)).toMatchObject({
      kind: 'not-current',
      account: { openingBalance: { version: 2, amount: '2540.00' } },
      version: corrected.opening_balance!.version,
    })

    server.use(
      changeProblemHandler(baseUrl, 'opening-balances', 'correction', {
        type: '/problems/already-void',
        title: 'The opening balance is void',
        status: 409,
        voided,
      }),
    )
    expect(await correctOpeningBalance(client, shown, form, euro)).toEqual({ kind: 'void', voided })
  })
})

describe('voidOpeningBalance', () => {
  /** S-008: "Given an opening balance on an account with no other facts, when I void it". */
  it('sends the version shown and answers the account without a starting point', async () => {
    const received: unknown[] = []
    server.use(
      changeOpeningBalanceHandler(
        baseUrl,
        'void',
        { ...joint, opening_balance: null },
        (id, body) => received.push({ id, body }),
      ),
    )

    expect(await voidOpeningBalance(client, shown)).toMatchObject({
      kind: 'voided',
      account: { id: joint.id, openingBalance: null },
    })
    expect(received).toEqual([{ id: recorded.id, body: { version: 1 } }])
  })

  /** A flow recorded meanwhile: the backend refuses, and the dialog says why. */
  it('says that flows need it', async () => {
    server.use(
      changeProblemHandler(baseUrl, 'opening-balances', 'void', {
        type: '/problems/opening-balance-in-use',
        title: 'The account has transactions that need its opening balance',
        status: 409,
        transactions: [{ id: '019acb3e-0000-7000-f000-000000000001', date: '2026-10-14' }],
      }),
    )

    expect(await voidOpeningBalance(client, shown)).toEqual({
      kind: 'invalid',
      field: 'startTracking',
      message: 'This account has flows now, so it needs its starting point.',
    })
  })
})
