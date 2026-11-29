// Loading and adding members, as results the members section renders (S-001,
// ADR-0048; docs/conventions.md: view logic outside components).
import type { ApiClient, MemberRef } from '../api/client'

export type MembersResult =
  | { kind: 'loaded'; members: MemberRef[] }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

export type AddMemberForm = { name: string; despiteSameName: boolean }

export type AddMemberResult =
  | { kind: 'added'; member: MemberRef }
  /** A party has this name already: a warning the member can override (ADR-0048). */
  | { kind: 'same-name'; message: string }
  | { kind: 'invalid'; message: string }
  | { kind: 'refused'; status: number; title: string }
  | { kind: 'unreachable' }

export async function loadMembers(client: ApiClient): Promise<MembersResult> {
  try {
    const { data, error, response } = await client.GET('/api/members')
    if (data) {
      return { kind: 'loaded', members: data.map(({ id, name }) => ({ id, name })) }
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

/** Sends the name as entered: trimming and comparing are the backend's rules. */
export async function addMember(client: ApiClient, form: AddMemberForm): Promise<AddMemberResult> {
  try {
    const { data, error, response } = await client.POST('/api/members', {
      body: { name: form.name, despite_same_name: form.despiteSameName },
    })
    if (data) return { kind: 'added', member: { id: data.id, name: data.name } }
    switch (error?.type) {
      case '/problems/same-name':
        return {
          kind: 'same-name',
          message: `A party named “${form.name.trim()}” exists already. Add another one anyway?`,
        }
      case '/problems/empty-name':
        return { kind: 'invalid', message: 'Enter a name.' }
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
