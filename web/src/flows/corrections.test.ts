// Correcting and voiding a flow against a mocked API (S-008, ADR-0075): the recorded
// transaction as the form shows it, the correction as flows that say which one they
// continue, and the answers as what the dialogs show. The rules are the backend's.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { setupServer } from 'msw/node'
import {
  createApiClient,
  type NewTransaction,
  type Transaction,
  type TransactionCorrection,
} from '../api/client'
import {
  changeProblemHandler,
  changeUnreachableHandler,
  correctTransactionHandler,
  exampleBank,
  householdAccounts,
  householdCounterparties,
  transactionAnswer,
  voidTransactionHandler,
} from '../mocks/handlers'
import {
  correctFlow,
  enteredFlow,
  flowChanged,
  flowName,
  flowText,
  voidFlow,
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

const today = '2026-11-29'
const joint = { account: householdAccounts[0]!.id }
const wallet = { account: householdAccounts[1]!.id }
const acme = { counterparty: householdCounterparties[0]!.id }
const merchants = { counterparty: householdCounterparties[1]!.id }
const bank = { counterparty: exampleBank.id }

type Side = NewTransaction['flows'][number]['from']
const flow = (from: Side, to: Side, amount: string) => ({
  from,
  to,
  amount: { amount, unit: 'EUR' as const },
})

const salary = transactionAnswer({
  date: '2026-10-28',
  flows: [flow(acme, joint, '3800.00')],
  note: 'October salary, includes bonus',
})
const groceries = transactionAnswer({
  date: '2026-10-14',
  flows: [flow(joint, merchants, '54.20')],
})
const withdrawal = transactionAnswer({
  date: '2026-10-10',
  flows: [flow(joint, wallet, '200.00'), flow(joint, bank, '2.00')],
})

/** The recorded transaction as the form shows it, with `changed` entered. */
function entered(
  transaction: Transaction,
  changed: Partial<FlowEntry> = {},
): { kind: FlowKind; entry: FlowEntry } {
  const shown = enteredFlow(transaction)
  if (!shown) throw new Error('the form cannot hold it')
  return { kind: shown.kind, entry: { ...shown.entry, ...changed } }
}

/** What a correction of `transaction` sends. */
async function sentFor(transaction: Transaction, kind: FlowKind, entry: FlowEntry) {
  const received: { id: string; body: TransactionCorrection }[] = []
  server.use(
    correctTransactionHandler(baseUrl, nextVersion(transaction), (id, body) =>
      received.push({ id, body }),
    ),
  )
  await correctFlow(client, transaction, kind, entry, today, euro)
  expect(received).toHaveLength(1)
  return received[0]!
}

function nextVersion(transaction: Transaction): Transaction {
  return { ...transaction, version: { ...transaction.version, number: 2 } }
}

/** Sam voided the fact in another tab (ADR-0075, decision 10). */
const voided = {
  number: 2,
  recorded_at: '2026-11-29T05:32:00Z',
  recorded_by: '019acb3e-0000-7000-8000-000000000002',
}

describe('flowText', () => {
  /** One wording for the status line and the dialogs. */
  it('names money in, money out and a move with a fee', () => {
    expect(flowText(salary)).toBe(
      'EUR 3,800.00 from ACME GmbH into Joint current account, Wed 28 Oct 2026',
    )
    expect(flowText(groceries)).toBe(
      'EUR 54.20 to Grocery merchants from Joint current account, Wed 14 Oct 2026',
    )
    expect(flowText(withdrawal)).toBe(
      "EUR 200.00 from Joint current account to Alex's cash wallet, fee EUR 2.00 to Example Bank, Sat 10 Oct 2026",
    )
  })
})

describe('flowName', () => {
  /** Decision 1: which flow a row's button is about, without the account and the fee. */
  it('names the amount, the other side and the date', () => {
    expect(flowName(salary)).toBe('EUR 3,800.00 from ACME GmbH, Wed 28 Oct 2026')
    expect(flowName(groceries)).toBe('EUR 54.20 to Grocery merchants, Wed 14 Oct 2026')
    expect(flowName(withdrawal)).toBe("EUR 200.00 to Alex's cash wallet, Sat 10 Oct 2026")
  })
})

describe('flowChanged', () => {
  const changed = (transaction: Transaction, change: Partial<FlowEntry>, kind?: FlowKind) => {
    const shown = entered(transaction, change)
    return flowChanged(transaction, kind ?? shown.kind, shown.entry, today)
  }

  /** Decision 8: values are compared, not how they are written. */
  it('is not changed by another way to write the same value', () => {
    expect(changed(salary, {})).toBe(false)
    expect(changed(salary, { amount: '3800' })).toBe(false)
    expect(changed(salary, { amount: ' 3,800.0 ' })).toBe(false)
    expect(changed(salary, { amount: '3.800,00' })).toBe(false)
    expect(changed(salary, { date: '28.10.2026' })).toBe(false)
    expect(changed(salary, { note: ' October salary, includes bonus ' })).toBe(false)
    expect(changed(withdrawal, { fee: '2' })).toBe(false)
  })

  it('is changed by any value that differs, and by the direction', () => {
    expect(changed(salary, { amount: '3800.01' })).toBe(true)
    expect(changed(salary, { date: '27.10.2026' })).toBe(true)
    expect(changed(salary, { note: '' })).toBe(true)
    expect(changed(salary, { account: wallet.account })).toBe(true)
    expect(changed(salary, { other: merchants })).toBe(true)
    expect(changed(salary, {}, 'money_out')).toBe(true)
    expect(changed(withdrawal, { fee: '' })).toBe(true)
    expect(changed(withdrawal, { chargedBy: acme.counterparty })).toBe(true)
  })

  /** It can be saved, so that saving says at the field what is wrong. */
  it('is changed by what cannot be read or is missing', () => {
    expect(changed(groceries, { amount: '5,4,2' })).toBe(true)
    expect(changed(groceries, { date: 'soon' })).toBe(true)
    expect(changed(groceries, { other: null })).toBe(true)
  })
})

describe('enteredFlow', () => {
  /** Decision 5: every field filled with the current version, as the fields show it. */
  it('fills the form with money in', () => {
    expect(enteredFlow(salary)).toEqual({
      kind: 'money_in',
      entry: {
        account: joint.account,
        other: acme,
        date: 'Wed 28 Oct 2026',
        amount: '3,800.00',
        note: 'October salary, includes bonus',
        fee: '',
        chargedBy: null,
      },
    })
  })

  it('fills the form with money out to an account, its fee and who charged it', () => {
    expect(enteredFlow(withdrawal)).toEqual({
      kind: 'money_out',
      entry: {
        account: joint.account,
        other: wallet,
        date: 'Sat 10 Oct 2026',
        amount: '200.00',
        note: '',
        fee: '2.00',
        chargedBy: exampleBank.id,
      },
    })
  })

  it('fills the date field with a period', () => {
    const october = transactionAnswer({
      interval: { first: '2026-10-01', last: '2026-10-31' },
      flows: [flow(joint, merchants, '640.00')],
    })

    expect(enteredFlow(october)?.entry.date).toBe('Thu 1 Oct – Sat 31 Oct 2026')
  })

  /**
   * ADR-0075, consequences: the form holds one flow and money out's fee. A
   * transaction recorded through the API with others is not squeezed into it.
   */
  it('holds no transaction with flows it has no fields for', () => {
    const three = transactionAnswer({
      date: '2026-10-10',
      flows: [
        flow(joint, wallet, '200.00'),
        flow(joint, bank, '2.00'),
        flow(joint, merchants, '5.00'),
      ],
    })
    const secondFromAnotherAccount = transactionAnswer({
      date: '2026-10-10',
      flows: [flow(joint, merchants, '200.00'), flow(wallet, bank, '2.00')],
    })
    const feeOnMoneyIn = transactionAnswer({
      date: '2026-10-10',
      flows: [flow(acme, joint, '200.00'), flow(joint, bank, '2.00')],
    })

    // Kept from before ADR-0013, decision 6.
    const betweenOutsiders = transactionAnswer({
      date: '2026-10-10',
      flows: [flow(acme, bank, '5.00')],
    })

    for (const transaction of [three, secondFromAnotherAccount, feeOnMoneyIn, betweenOutsiders]) {
      expect(enteredFlow(transaction)).toBeNull()
    }
  })
})

describe('correctFlow', () => {
  /**
   * S-008: "Given a recorded flow of EUR 54.20, when I correct the amount to EUR 45.20".
   * Decision 15: the whole transaction, the version it replaces, and the flow it
   * continues.
   */
  it('sends the whole transaction, naming the version and the flow it continues', async () => {
    const { kind, entry } = entered(groceries, { amount: '45.20' })

    expect(await sentFor(groceries, kind, entry)).toEqual({
      id: groceries.id,
      body: {
        version: 1,
        date: '2026-10-14',
        flows: [
          {
            ...flow(joint, merchants, '45.20'),
            continues: groceries.flows[0]!.id,
          },
        ],
        note: null,
      },
    })
  })

  /**
   * S-008: "Given money in recorded by mistake for money out, when I correct it to money
   * out, then the flow keeps its ID" and its sides are swapped.
   */
  it('keeps the flow when the direction changes', async () => {
    const { entry } = entered(salary)
    const { body } = await sentFor(salary, 'money_out', entry)

    expect(body.flows).toEqual([
      {
        ...flow(joint, acme, '3800.00'),
        continues: salary.flows[0]!.id,
      },
    ])
  })

  /** S-008: "when I correct the fee's amount, then its flow keeps its ID". */
  it('continues the fee with the fee', async () => {
    const { kind, entry } = entered(withdrawal, { fee: '3.00' })
    const { body } = await sentFor(withdrawal, kind, entry)

    expect(body.flows[1]).toEqual({
      ...flow(joint, bank, '3.00'),
      continues: withdrawal.flows[1]!.id,
    })
  })

  /**
   * S-008: "when I remove the fee, then its flow is not in the new version; when I add
   * a fee again, then its flow has a new ID".
   */
  it('leaves out a fee removed and continues nothing for one added', async () => {
    const removed = entered(withdrawal, { fee: '', chargedBy: null })
    const added = entered(groceries, { fee: '1.00', chargedBy: exampleBank.id })

    const without = await sentFor(withdrawal, removed.kind, removed.entry)
    const withFee = await sentFor(groceries, added.kind, added.entry)

    expect(without.body.flows).toHaveLength(1)
    expect(withFee.body.flows).toHaveLength(2)
    expect(withFee.body.flows[0]!.continues).toBe(groceries.flows[0]!.id)
    expect(withFee.body.flows[1]!.continues ?? null).toBeNull()
  })

  it('answers with the new version', async () => {
    const { kind, entry } = entered(groceries, { note: 'For the weekend' })
    server.use(correctTransactionHandler(baseUrl, nextVersion(groceries)))

    expect(await correctFlow(client, groceries, kind, entry, today, euro)).toEqual({
      kind: 'corrected',
      transaction: nextVersion(groceries),
    })
  })

  /** Decision 8: the backend answers with the version it had, so nothing was stored. */
  it('tells a correction that changed nothing', async () => {
    const { kind, entry } = entered(groceries)
    server.use(correctTransactionHandler(baseUrl, groceries))

    expect(await correctFlow(client, groceries, kind, entry, today, euro)).toEqual({
      kind: 'unchanged',
    })
  })

  /** Decisions 9 and 10: the current version in full, or that it is void. */
  it('tells a conflict with the current version, and a void', async () => {
    const { kind, entry } = entered(groceries, { amount: '45.20' })
    server.use(
      changeProblemHandler(baseUrl, 'transactions', 'correction', {
        type: '/problems/version-not-current',
        title: 'Another version was recorded meanwhile',
        status: 409,
        current: nextVersion(groceries),
      }),
    )
    expect(await correctFlow(client, groceries, kind, entry, today, euro)).toEqual({
      kind: 'not-current',
      current: nextVersion(groceries),
    })

    server.use(
      changeProblemHandler(baseUrl, 'transactions', 'correction', {
        type: '/problems/already-void',
        title: 'The transaction is void',
        status: 409,
        voided,
      }),
    )
    expect(await correctFlow(client, groceries, kind, entry, today, euro)).toEqual({
      kind: 'void',
      voided,
    })
  })

  /** Decision 16: the refusals of recording, at the same fields with the same words. */
  it('says a refusal of recording at its field', async () => {
    const { kind, entry } = entered(groceries, { amount: '0' })
    server.use(
      changeProblemHandler(baseUrl, 'transactions', 'correction', {
        type: '/problems/zero-amount',
        title: 'The amount is zero',
        status: 422,
        pointer: '/flows/0/amount',
      }),
    )

    expect(await correctFlow(client, groceries, kind, entry, today, euro)).toEqual({
      kind: 'invalid',
      field: 'amount',
      message: 'Enter an amount more than zero.',
    })
  })

  /** As when recording: said at the field, and nothing is sent. */
  it('says what it cannot read without a request', async () => {
    const { kind, entry } = entered(groceries, { amount: '4,5,20' })

    expect(await correctFlow(client, groceries, kind, entry, today, euro)).toEqual({
      kind: 'invalid',
      field: 'amount',
      message: 'Enter the amount as a number, like 3800.00.',
    })
  })

  it('says when the server cannot be reached', async () => {
    const { kind, entry } = entered(groceries)
    server.use(changeUnreachableHandler(baseUrl, 'transactions', 'correction'))

    expect(await correctFlow(client, groceries, kind, entry, today, euro)).toEqual({
      kind: 'unreachable',
    })
  })
})

describe('voidFlow', () => {
  /** ADR-0031: a void names the version it replaces, the one the dialog showed. */
  it('sends the version shown', async () => {
    const received: { id: string; body: { version: number } }[] = []
    server.use(voidTransactionHandler(baseUrl, (id, body) => received.push({ id, body })))

    expect(await voidFlow(client, nextVersion(groceries))).toEqual({ kind: 'voided' })
    expect(received).toEqual([{ id: groceries.id, body: { version: 2 } }])
  })

  it('tells a conflict with the current version, a void and a failure', async () => {
    server.use(
      changeProblemHandler(baseUrl, 'transactions', 'void', {
        type: '/problems/version-not-current',
        title: 'Another version was recorded meanwhile',
        status: 409,
        current: nextVersion(groceries),
      }),
    )
    expect(await voidFlow(client, groceries)).toEqual({
      kind: 'not-current',
      current: nextVersion(groceries),
    })

    server.use(
      changeProblemHandler(baseUrl, 'transactions', 'void', {
        type: '/problems/already-void',
        title: 'The transaction is void',
        status: 409,
        voided,
      }),
    )
    expect(await voidFlow(client, groceries)).toEqual({ kind: 'void', voided })

    server.use(changeUnreachableHandler(baseUrl, 'transactions', 'void'))
    expect(await voidFlow(client, groceries)).toEqual({ kind: 'unreachable' })
  })
})
