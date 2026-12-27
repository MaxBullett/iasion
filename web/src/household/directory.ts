// The household's members and counterparties as the sections share them: a party
// added in one section, or from a picker of another (S-003), shows in all of them at
// once. Each list loads once, when the first section that shows it asks for it; a party
// added before it arrives stays in it.
import { inject, provide, ref, type InjectionKey, type Ref } from 'vue'
import type { ApiClient, MemberRef } from '../api/client'
import { loadCounterparties, type CounterpartyRow } from '../counterparties/counterparties'
import { loadMembers } from '../members/members'
import { withAdded } from './lateList'

export type PartyDirectory = {
  /** `null` until loaded. */
  members: Ref<MemberRef[] | null>
  membersError: Ref<string | null>
  counterparties: Ref<CounterpartyRow[] | null>
  counterpartiesError: Ref<string | null>
  /** Loads both lists, unless they are loaded or loading. */
  load(): Promise<void>
  memberAdded(member: MemberRef): void
  counterpartyRegistered(counterparty: CounterpartyRow): void
}

const key: InjectionKey<PartyDirectory> = Symbol('party directory')

export function createPartyDirectory(client: ApiClient): PartyDirectory {
  const members = ref<MemberRef[] | null>(null)
  const membersError = ref<string | null>(null)
  const counterparties = ref<CounterpartyRow[] | null>(null)
  const counterpartiesError = ref<string | null>(null)
  let loading: Promise<void> | null = null

  async function loadAll() {
    const [loadedMembers, loadedCounterparties] = await Promise.all([
      loadMembers(client),
      loadCounterparties(client),
    ])
    if (loadedMembers.kind === 'loaded') {
      members.value = withAdded(loadedMembers.members, members.value)
    } else {
      membersError.value = failure(loadedMembers)
    }
    if (loadedCounterparties.kind === 'loaded') {
      counterparties.value = withAdded(loadedCounterparties.counterparties, counterparties.value)
    } else {
      counterpartiesError.value = failure(loadedCounterparties)
    }
  }

  return {
    members,
    membersError,
    counterparties,
    counterpartiesError,
    load() {
      loading ??= loadAll()
      return loading
    },
    memberAdded(member) {
      members.value = [...(members.value ?? []), member]
    },
    counterpartyRegistered(counterparty) {
      counterparties.value = [...(counterparties.value ?? []), counterparty]
    },
  }
}

function failure(result: { kind: 'refused'; title: string } | { kind: 'unreachable' }): string {
  return result.kind === 'refused' ? result.title : 'The server cannot be reached.'
}

export function providePartyDirectory(directory: PartyDirectory) {
  provide(key, directory)
}

export function usePartyDirectory(): PartyDirectory {
  const directory = inject(key)
  if (!directory) throw new Error('no party directory provided')
  return directory
}
