// MSW handlers typed by the generated API types (ADR-0036, decision 5). The data is
// the reference household's (fixtures/README.md), written by hand.
import { http, HttpResponse } from 'msw'
import type {
  Account,
  Counterparty,
  FirstSetup,
  FirstSetupDone,
  Member,
  NewAccount,
  NewCounterparty,
  NewMember,
  NewOpeningBalance,
  NewTransaction,
  Problem,
  Session,
  Transaction,
} from '../api/client'

export const setupSession: Session = {
  email: 'first.member@example.com',
  first_setup_pending: true,
  member: null,
  household: null,
  schema_version: 20261126000004,
  revision: '0123456789abcdef0123456789abcdef01234567',
}

export const householdMembers: Member[] = [
  { id: '019acb3e-0000-7000-8000-000000000001', name: 'Alex', party_kind: 'natural_person' },
  { id: '019acb3e-0000-7000-8000-000000000002', name: 'Sam', party_kind: 'natural_person' },
]

/** Alex's session once first setup has run, in a household in Tokyo. */
export const memberSession: Session = {
  ...setupSession,
  first_setup_pending: false,
  member: { id: householdMembers[0]!.id, name: 'Alex' },
  household: { time_zone: 'Asia/Tokyo', today: '2026-11-29' },
}

function problem(body: Problem) {
  return HttpResponse.json<Problem>(body, {
    status: body.status,
    headers: { 'content-type': 'application/problem+json' },
  })
}

export function sessionHandler(baseUrl: string, session: Session = setupSession) {
  return http.get<never, never, Session>(`${baseUrl}/api/session`, () => HttpResponse.json(session))
}

export function problemHandler(baseUrl: string, body: Problem) {
  return http.get<never, never, Problem>(`${baseUrl}/api/session`, () => problem(body))
}

export function unreachableHandler(baseUrl: string) {
  return http.get(`${baseUrl}/api/session`, () => HttpResponse.error())
}

/** First setup succeeds with Alex; `received` sees each request body. */
export function firstSetupHandler(baseUrl: string, received?: (body: FirstSetup) => void) {
  return http.post<never, FirstSetup, FirstSetupDone>(
    `${baseUrl}/api/household`,
    async ({ request }) => {
      received?.(await request.json())
      return HttpResponse.json(
        { member: { id: householdMembers[0]!.id, name: 'Alex' } },
        { status: 201 },
      )
    },
  )
}

export function firstSetupProblemHandler(baseUrl: string, body: Problem) {
  return http.post<never, FirstSetup, Problem>(`${baseUrl}/api/household`, () => problem(body))
}

export function firstSetupUnreachableHandler(baseUrl: string) {
  return http.post(`${baseUrl}/api/household`, () => HttpResponse.error())
}

export function membersHandler(baseUrl: string, members: Member[] = householdMembers) {
  return http.get<never, never, Member[]>(`${baseUrl}/api/members`, () =>
    HttpResponse.json(members),
  )
}

/** Adding a member succeeds with Sam; `received` sees each request body. */
export function addMemberHandler(baseUrl: string, received?: (body: NewMember) => void) {
  return http.post<never, NewMember, Member>(`${baseUrl}/api/members`, async ({ request }) => {
    received?.(await request.json())
    return HttpResponse.json(householdMembers[1]!, { status: 201 })
  })
}

export function addMemberProblemHandler(baseUrl: string, body: Problem) {
  return http.post<never, NewMember, Problem>(`${baseUrl}/api/members`, () => problem(body))
}

/** The reference household's counterparties, in the order they were registered. */
export const householdCounterparties: Counterparty[] = [
  { id: '019acb3e-0000-7000-9000-000000000001', name: 'ACME GmbH', party_kind: 'legal_entity' },
  {
    id: '019acb3e-0000-7000-9000-000000000002',
    name: 'Grocery merchants',
    party_kind: 'aggregate',
  },
]

export function counterpartiesHandler(
  baseUrl: string,
  counterparties: Counterparty[] = householdCounterparties,
) {
  return http.get<never, never, Counterparty[]>(`${baseUrl}/api/counterparties`, () =>
    HttpResponse.json(counterparties),
  )
}

export function counterpartiesProblemHandler(baseUrl: string, body: Problem) {
  return http.get<never, never, Problem>(`${baseUrl}/api/counterparties`, () => problem(body))
}

/** Registering succeeds with ACME GmbH; `received` sees each request body. */
export function registerCounterpartyHandler(
  baseUrl: string,
  received?: (body: NewCounterparty) => void,
) {
  return http.post<never, NewCounterparty, Counterparty>(
    `${baseUrl}/api/counterparties`,
    async ({ request }) => {
      received?.(await request.json())
      return HttpResponse.json(householdCounterparties[0]!, { status: 201 })
    },
  )
}

export function registerCounterpartyProblemHandler(baseUrl: string, body: Problem) {
  return http.post<never, NewCounterparty, Problem>(`${baseUrl}/api/counterparties`, () =>
    problem(body),
  )
}

export function registerCounterpartyUnreachableHandler(baseUrl: string) {
  return http.post(`${baseUrl}/api/counterparties`, () => HttpResponse.error())
}

/** Example Bank, the reference household's institution (fixtures/README.md). */
export const exampleBank: Counterparty = {
  id: '019acb3e-0000-7000-9000-000000000003',
  name: 'Example Bank',
  party_kind: 'institution',
}

/** The reference household's accounts, in the order they were registered. */
export const householdAccounts: Account[] = [
  {
    id: '019acb3e-0000-7000-a000-000000000001',
    name: 'Joint current account',
    owners: [
      { party: householdMembers[0]!.id, name: 'Alex', share: { numerator: 1, denominator: 2 } },
      { party: householdMembers[1]!.id, name: 'Sam', share: { numerator: 1, denominator: 2 } },
    ],
    institution: { party: exampleBank.id, name: 'Example Bank' },
    units: ['EUR'],
    opening_balance: {
      date: '2026-09-30',
      first_day: '2026-10-01',
      balance: { amount: '2450.00', unit: 'EUR' },
    },
  },
  {
    id: '019acb3e-0000-7000-a000-000000000002',
    name: "Alex's cash wallet",
    owners: [
      { party: householdMembers[0]!.id, name: 'Alex', share: { numerator: 1, denominator: 1 } },
    ],
    institution: null,
    units: ['EUR'],
    opening_balance: null,
  },
]

export function accountsHandler(baseUrl: string, accounts: Account[] = householdAccounts) {
  return http.get<never, never, Account[]>(`${baseUrl}/api/accounts`, () =>
    HttpResponse.json(accounts),
  )
}

export function accountsProblemHandler(baseUrl: string, body: Problem) {
  return http.get<never, never, Problem>(`${baseUrl}/api/accounts`, () => problem(body))
}

/**
 * Registering succeeds with the joint account, which has no opening balance yet;
 * `received` sees each request body.
 */
/**
 * Registering succeeds and answers the joint current account, with the opening balance
 * of the starting point sent, if any (S-004). `received` sees each request body.
 */
export function registerAccountHandler(baseUrl: string, received?: (body: NewAccount) => void) {
  return http.post<never, NewAccount, Account>(`${baseUrl}/api/accounts`, async ({ request }) => {
    const body = await request.json()
    received?.(body)
    const opening_balance = body.opening_balance ? openingBalanceOf(body.opening_balance) : null
    return HttpResponse.json({ ...householdAccounts[0]!, opening_balance }, { status: 201 })
  })
}

export function registerAccountProblemHandler(baseUrl: string, body: Problem) {
  return http.post<never, NewAccount, Problem>(`${baseUrl}/api/accounts`, () => problem(body))
}

export function registerAccountUnreachableHandler(baseUrl: string) {
  return http.post(`${baseUrl}/api/accounts`, () => HttpResponse.error())
}

/** The body of `POST /api/accounts/{id}/opening-balance` (S-004, ADR-0069). */
type OpeningBalanceBody = NewOpeningBalance

/** The day before a date given as YYYY-MM-DD, in the calendar alone. */
function dayBefore(date: string): string {
  const day = new Date(`${date}T00:00:00Z`)
  day.setUTCDate(day.getUTCDate() - 1)
  return day.toISOString().slice(0, 10)
}

/**
 * The opening balance a starting point records: the balance at the start of the first
 * day, at the end of the day before (ADR-0069, decision 3).
 */
function openingBalanceOf(body: OpeningBalanceBody): NonNullable<Account['opening_balance']> {
  return { date: dayBefore(body.first_day), first_day: body.first_day, balance: body.balance }
}

const openingBalancePath = (baseUrl: string) => `${baseUrl}/api/accounts/:id/opening-balance`

/**
 * Recording succeeds and answers the account with the opening balance sent: the balance
 * at the start of the first day, at the end of the day before (ADR-0069). `received` sees each request body and the account's ID.
 */
export function recordOpeningBalanceHandler(
  baseUrl: string,
  received?: (body: OpeningBalanceBody, account: string) => void,
) {
  return http.post<{ id: string }, OpeningBalanceBody, Account>(
    openingBalancePath(baseUrl),
    async ({ request, params }) => {
      const body = await request.json()
      received?.(body, params.id)
      const account = householdAccounts.find(({ id }) => id === params.id) ?? householdAccounts[1]!
      return HttpResponse.json(
        { ...account, opening_balance: openingBalanceOf(body) },
        { status: 201 },
      )
    },
  )
}

export function recordOpeningBalanceProblemHandler(baseUrl: string, body: Problem) {
  return http.post<{ id: string }, OpeningBalanceBody, Problem>(openingBalancePath(baseUrl), () =>
    problem(body),
  )
}

export function recordOpeningBalanceUnreachableHandler(baseUrl: string) {
  return http.post(openingBalancePath(baseUrl), () => HttpResponse.error())
}

/**
 * The transaction `POST /api/transactions` answers for money in (S-005, ADR-0061): the
 * amount on the account, its opposite on the counterparty's implicit account. Accounts
 * and counterparties are the reference household's, named as the API names them.
 */
/**
 * The transaction the API answers for `body`: money in is the amount on the account and
 * its opposite on the counterparty's implicit account, money out the other way round
 * (ADR-0065, decision 1); the valid time is the date or the interval sent.
 */
/**
 * The transaction the API answers for `body`: money in and out as two flows, a transfer
 * as the amount and the fee off `from`, the amount on `to` and the fee on its
 * counterparty's implicit account (ADR-0013, ADR-0065, ADR-0071, decision 2).
 */
export function transactionAnswer(body: NewTransaction): Transaction {
  const registered = (id: string) => {
    const account = householdAccounts.find((known) => known.id === id) ?? householdAccounts[0]!
    return { kind: 'registered' as const, id: account.id, name: account.name }
  }
  const implicit = (id: string, n: number) => {
    const counterparty =
      [...householdCounterparties, exampleBank].find((known) => known.id === id) ??
      householdCounterparties[0]!
    return {
      kind: 'implicit' as const,
      id: `019acb3e-0000-7000-e000-00000000000${n}`,
      party: { id: counterparty.id, name: counterparty.name },
    }
  }
  const eur = (amount: string) => ({ amount, unit: 'EUR' as const })
  const negated = (amount: string) => (amount.startsWith('-') ? amount.slice(1) : `-${amount}`)
  const entered = body.amount.amount
  const flows =
    body.recording === 'transfer'
      ? [
          {
            account: registered(body.from),
            amount: eur(
              body.fee
                ? `-${(Number(entered) + Number(body.fee.amount.amount)).toFixed(2)}`
                : negated(entered),
            ),
          },
          { account: registered(body.to), amount: eur(entered) },
          ...(body.fee
            ? [{ account: implicit(body.fee.counterparty, 2), amount: eur(body.fee.amount.amount) }]
            : []),
        ]
      : [
          {
            account: registered(body.account),
            amount: eur(body.recording === 'money_in' ? entered : negated(entered)),
          },
          {
            account: implicit(body.counterparty, 1),
            amount: eur(body.recording === 'money_in' ? negated(entered) : entered),
          },
        ]
  return {
    id: '019acb3e-0000-7000-f000-000000000001',
    version: {
      number: 1,
      recorded_at: '2026-11-29T03:00:00Z',
      recorded_by: householdMembers[0]!.id,
    },
    valid_time:
      body.interval && body.interval.first !== body.interval.last
        ? { first: body.interval.first, last: body.interval.last }
        : { date: body.date ?? body.interval!.first },
    note: body.note?.trim() ? body.note.trim() : null,
    flows: flows.map((flow, n) => ({ id: `019acb3e-0000-7000-f00${n + 1}-000000000001`, ...flow })),
  }
}

/** S-005's name for `transactionAnswer`. */
export const moneyInAnswer = transactionAnswer

/** Recording succeeds with the money in sent; `received` sees each request body. */
export function recordTransactionHandler(
  baseUrl: string,
  received?: (body: NewTransaction) => void,
) {
  return http.post<never, NewTransaction, Transaction>(
    `${baseUrl}/api/transactions`,
    async ({ request }) => {
      const body = await request.json()
      received?.(body)
      return HttpResponse.json(transactionAnswer(body), { status: 201 })
    },
  )
}

export function recordTransactionProblemHandler(baseUrl: string, body: Problem) {
  return http.post<never, NewTransaction, Problem>(`${baseUrl}/api/transactions`, () =>
    problem(body),
  )
}

export function recordTransactionUnreachableHandler(baseUrl: string) {
  return http.post(`${baseUrl}/api/transactions`, () => HttpResponse.error())
}
