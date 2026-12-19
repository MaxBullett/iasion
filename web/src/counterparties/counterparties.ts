// Loading and registering counterparties, as results the counterparties section renders
// (S-002, ADR-0048; docs/conventions.md: view logic outside components).
import type { ApiClient, Counterparty, CounterpartyKindName } from '../api/client'

export type CounterpartyRow = { id: string; name: string; kind: CounterpartyKindName }

/** Every kind a member can register, in the order of the glossary: all but system. */
export const counterpartyKinds: readonly CounterpartyKindName[] = [
  'natural_person',
  'legal_entity',
  'institution',
  'public_body',
  'aggregate',
]

const labels: Record<CounterpartyKindName, string> = {
  natural_person: 'Natural person',
  legal_entity: 'Legal entity',
  institution: 'Institution',
  public_body: 'Public body',
  aggregate: 'Aggregate',
}

export function kindLabel(kind: CounterpartyKindName): string {
  return labels[kind]
}

const hints: Record<CounterpartyKindName, string> = {
  natural_person: 'A person, such as a friend or a landlord.',
  legal_entity: 'A company or association that is not a bank, such as a shop or an employer.',
  institution: 'A bank or other provider that holds accounts or handles payments.',
  public_body: 'A government office or authority, such as the tax office.',
  aggregate: 'Stands in for many small counterparties, such as grocery merchants.',
}

/**
 * What the chosen kind means, under the toggle (ADR-0072, decision 11). A bank is also a
 * legal entity, so Legal entity says where the line is. Nothing before a choice.
 */
export function kindHint(kind: CounterpartyKindName | null): string | null {
  return kind === null ? null : hints[kind]
}

export type CounterpartiesResult =
  | { kind: 'loaded'; counterparties: CounterpartyRow[] }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

export type RegisterForm = {
  name: string
  /** `null` until one is chosen: no kind is preselected. */
  kind: CounterpartyKindName | null
  despiteSameName: boolean
}

export type RegisterResult =
  | { kind: 'registered'; counterparty: CounterpartyRow }
  /** A party has this name already: a warning the member can override (ADR-0048). */
  | { kind: 'same-name'; message: string }
  | { kind: 'invalid'; field: 'name' | 'kind'; message: string }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

/** A counterparty as the API answers it. The API never lists a system party. */
function row(counterparty: Counterparty): CounterpartyRow {
  return {
    id: counterparty.id,
    name: counterparty.name,
    kind: counterparty.party_kind as CounterpartyKindName,
  }
}

export async function loadCounterparties(client: ApiClient): Promise<CounterpartiesResult> {
  try {
    const { data, error, response } = await client.GET('/api/counterparties')
    if (data) return { kind: 'loaded', counterparties: data.map(row) }
    return {
      kind: 'refused',
      status: response.status,
      title: error?.title ?? `The server answered ${response.status}`,
    }
  } catch {
    return { kind: 'unreachable' }
  }
}

/**
 * Sends the name as entered: trimming and comparing are the backend's rules. A kind
 * is required by the form, so without one nothing is sent.
 */
export async function registerCounterparty(
  client: ApiClient,
  form: RegisterForm,
): Promise<RegisterResult> {
  if (form.kind === null) return { kind: 'invalid', field: 'kind', message: 'Choose a kind.' }
  try {
    const { data, error, response } = await client.POST('/api/counterparties', {
      body: { name: form.name, party_kind: form.kind, despite_same_name: form.despiteSameName },
    })
    if (data) return { kind: 'registered', counterparty: row(data) }
    switch (error?.type) {
      case '/problems/same-name':
        return {
          kind: 'same-name',
          message: `A party named “${form.name.trim()}” exists already. Register another one anyway?`,
        }
      case '/problems/empty-name':
        return { kind: 'invalid', field: 'name', message: 'Enter a name.' }
      default:
        return {
          kind: 'refused',
          status: response.status,
          title: error?.title ?? `The server answered ${response.status}`,
        }
    }
  } catch {
    return { kind: 'unreachable' }
  }
}
