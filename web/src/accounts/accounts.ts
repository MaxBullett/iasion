// Loading and registering accounts, as results the accounts section renders (S-003,
// ADR-0019, ADR-0023, ADR-0027, ADR-0055; docs/conventions.md: view logic outside
// components). The rules are the backend's; this only turns the form into a request
// and the answers into what the section shows.
import type { Account, ApiClient } from '../api/client'
import { equalShares, parseShare, percentText, type Fraction } from './shares'

export type AccountOwnerRow = { id: string; name: string; share: Fraction }

export type AccountRow = {
  id: string
  name: string
  /** The institution's name, or `null` for an account at none, such as cash. */
  institution: string | null
  owners: AccountOwnerRow[]
}

export type AccountsResult =
  | { kind: 'loaded'; accounts: AccountRow[] }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

export type RegisterAccountForm = {
  name: string
  /** In the order they are shown. `share` is the text entered, used when custom. */
  owners: { party: string; share: string }[]
  split: 'equal' | 'custom'
  /** A party of kind institution, or `null` for none. */
  institution: string | null
  despiteSameName: boolean
}

export type RegisterAccountResult =
  | { kind: 'registered'; account: AccountRow }
  /** An account has this name already: a warning the member can override (ADR-0055). */
  | { kind: 'same-name'; message: string }
  | { kind: 'invalid'; field: 'name' | 'owners' | 'shares'; message: string }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

const unreadableShares = 'Enter each share as a percentage, like 50, or a fraction, like 1/3.'

function row(account: Account): AccountRow {
  return {
    id: account.id,
    name: account.name,
    institution: account.institution?.name ?? null,
    owners: account.owners.map(({ party, name, share }) => ({ id: party, name, share })),
  }
}

/** The owners with their shares: "Alex 50% · Sam 50%". */
export function ownersText(account: AccountRow): string {
  return account.owners.map((owner) => `${owner.name} ${percentText(owner.share)}`).join(' · ')
}

export async function loadAccounts(client: ApiClient): Promise<AccountsResult> {
  try {
    const { data, error, response } = await client.GET('/api/accounts')
    if (data) return { kind: 'loaded', accounts: data.map(row) }
    return {
      kind: 'refused',
      status: response.status,
      title: error?.title ?? `The server answered ${response.status}`,
    }
  } catch {
    return { kind: 'unreachable' }
  }
}

/** The shares to send, or `null` if one entered cannot be read. */
function shares(form: RegisterAccountForm): Fraction[] | null {
  if (form.split === 'equal') return equalShares(form.owners.length)
  const parsed = form.owners.map((owner) => parseShare(owner.share))
  return parsed.every((share) => share !== null) ? (parsed as Fraction[]) : null
}

/**
 * Sends the name as entered: trimming and comparing are the backend's rules. Without
 * an owner, or with a share that cannot be read, nothing is sent.
 */
export async function registerAccount(
  client: ApiClient,
  form: RegisterAccountForm,
): Promise<RegisterAccountResult> {
  if (form.owners.length === 0) {
    return { kind: 'invalid', field: 'owners', message: 'Choose at least one owner.' }
  }
  const fractions = shares(form)
  if (fractions === null) return { kind: 'invalid', field: 'shares', message: unreadableShares }
  try {
    const { data, error, response } = await client.POST('/api/accounts', {
      body: {
        name: form.name,
        owners: form.owners.map((owner, index) => ({
          party: owner.party,
          share: fractions[index]!,
        })),
        institution: form.institution,
        despite_same_name: form.despiteSameName,
      },
    })
    if (data) return { kind: 'registered', account: row(data) }
    switch (error?.type) {
      case '/problems/same-name':
        return {
          kind: 'same-name',
          message: `An account named “${form.name.trim()}” exists already. Register another one anyway?`,
        }
      case '/problems/empty-name':
        return { kind: 'invalid', field: 'name', message: 'Enter a name.' }
      case '/problems/shares-do-not-sum-to-one':
        if (error.sum) {
          return {
            kind: 'invalid',
            field: 'shares',
            message: `The shares add up to ${percentText(error.sum)}, not 100%.`,
          }
        }
        break
    }
    return {
      kind: 'refused',
      status: response.status,
      title: error?.title ?? `The server answered ${response.status}`,
    }
  } catch {
    return { kind: 'unreachable' }
  }
}
