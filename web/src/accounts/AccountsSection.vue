<script setup lang="ts">
// The accounts, and registering one (S-003). The owners of an account are all members
// or all outside the household (ADR-0023), so the form asks whose account it is first:
// members are a checkbox group, counterparties a select that adds them one at a time.
// Shares split equally unless the member enters them, as a percentage or a fraction
// (ADR-0019); the ownership split shows how far they are from the whole. Members,
// counterparties and institutions can be created from the pickers, in a dialog that
// leaves the account as entered (docs/design/components.md, Dialog). A name an
// account has already is a warning the member can override (ADR-0055).
import { computed, onMounted, reactive, ref, watch } from 'vue'
import type { ApiClient, MemberRef } from '../api/client'
import CounterpartyForm from '../counterparties/CounterpartyForm.vue'
import type { CounterpartyRow } from '../counterparties/counterparties'
import { usePartyDirectory } from '../household/directory'
import MemberForm from '../members/MemberForm.vue'
import UiButton from '../ui/UiButton.vue'
import UiCheckboxGroup from '../ui/UiCheckboxGroup.vue'
import UiDialog from '../ui/UiDialog.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import UiField, { type FieldMessage } from '../ui/UiField.vue'
import UiOwnershipSplit from '../ui/UiOwnershipSplit.vue'
import UiSelect from '../ui/UiSelect.vue'
import UiToggleGroup from '../ui/UiToggleGroup.vue'
import { loadAccounts, ownersText, registerAccount, type AccountRow } from './accounts'
import { allocation, allocationText, equalShares, parseShare, shareValue } from './shares'

const props = defineProps<{ client: ApiClient }>()

type Whose = 'household' | 'counterparty'
type Split = 'equal' | 'custom'
type Message =
  | { kind: 'same-name'; text: string }
  | { kind: 'invalid'; field: 'name' | 'owners' | 'shares'; text: string }
  | { kind: 'failed'; text: string }

const directory = usePartyDirectory()
const accounts = ref<AccountRow[] | null>(null)
const loadError = ref<string | null>(null)

const name = ref('')
const whose = ref<Whose>('household')
const memberOwners = ref<string[]>([])
const counterpartyOwners = ref<string[]>([])
const counterpartyChoice = ref('')
const split = ref<Split>('equal')
const shares = reactive<Record<string, string>>({})
const institution = ref('')
const message = ref<Message | null>(null)
const pickMessage = ref<FieldMessage | null>(null)
const busy = ref(false)
const nameField = ref<InstanceType<typeof UiField> | null>(null)

const memberDialog = ref<InstanceType<typeof UiDialog> | null>(null)
const counterpartyDialog = ref<InstanceType<typeof UiDialog> | null>(null)
const institutionDialog = ref<InstanceType<typeof UiDialog> | null>(null)

const whoseOptions = [
  { value: 'household', label: 'Household' },
  { value: 'counterparty', label: 'Counterparty' },
] as const satisfies readonly { value: Whose; label: string }[]

const splitOptions = [
  { value: 'equal', label: 'Split equally' },
  { value: 'custom', label: 'Custom' },
] as const satisfies readonly { value: Split; label: string }[]

const members = computed(() => directory.members.value ?? [])
const counterparties = computed(() => directory.counterparties.value ?? [])

const memberOptions = computed(() =>
  members.value.map((member) => ({ value: member.id, label: member.name })),
)

const counterpartyOptions = computed(() => [
  { value: '', label: 'Choose a counterparty' },
  ...counterparties.value
    .filter((counterparty) => !counterpartyOwners.value.includes(counterparty.id))
    .map((counterparty) => ({ value: counterparty.id, label: counterparty.name })),
])

const institutionOptions = computed(() => [
  { value: '', label: 'None' },
  ...counterparties.value
    .filter((counterparty) => counterparty.kind === 'institution')
    .map((counterparty) => ({ value: counterparty.id, label: counterparty.name })),
])

/** The owners chosen for the kind of account, in the order they are shown. */
const owners = computed(() => {
  if (whose.value === 'household') {
    return members.value
      .filter((member) => memberOwners.value.includes(member.id))
      .map((member) => ({ party: member.id, name: member.name }))
  }
  return counterpartyOwners.value.map((party) => ({
    party,
    name: counterparties.value.find((counterparty) => counterparty.id === party)?.name ?? '',
  }))
})

/** The shares as far as they can be read, for the ownership split. */
const enteredShares = computed(() => {
  if (split.value === 'equal') {
    const equal = equalShares(owners.value.length)
    return owners.value.map((owner, index) => ({ party: owner.party, share: equal[index]! }))
  }
  return owners.value.flatMap((owner) => {
    const share = parseShare(shares[owner.party] ?? '')
    return share ? [{ party: owner.party, share }] : []
  })
})

const allocated = computed(() => allocation(enteredShares.value.map((entry) => entry.share)))

const splitParts = computed(() =>
  enteredShares.value.map((entry) => ({ key: entry.party, value: shareValue(entry.share) })),
)

function fieldMessage(field: 'name' | 'owners' | 'shares'): FieldMessage | null {
  const current = message.value
  if (field === 'name' && current?.kind === 'same-name') {
    return { level: 'attention', text: current.text }
  }
  if (current?.kind === 'invalid' && current.field === field) {
    return { level: 'error', text: current.text }
  }
  return null
}

const counterpartyMessage = computed(() => fieldMessage('owners') ?? pickMessage.value)

async function load() {
  const result = await loadAccounts(props.client)
  if (result.kind === 'loaded') {
    accounts.value = result.accounts
    loadError.value = null
  } else {
    loadError.value = result.kind === 'refused' ? result.title : 'The server cannot be reached.'
  }
}

async function submit(despiteSameName: boolean) {
  busy.value = true
  const result = await registerAccount(props.client, {
    name: name.value,
    owners: owners.value.map((owner) => ({
      party: owner.party,
      share: shares[owner.party] ?? '',
    })),
    split: split.value,
    institution: institution.value || null,
    despiteSameName,
  })
  busy.value = false
  switch (result.kind) {
    case 'registered':
      accounts.value = [...(accounts.value ?? []), result.account]
      reset()
      break
    case 'same-name':
      message.value = { kind: 'same-name', text: result.message }
      break
    case 'invalid':
      message.value = { kind: 'invalid', field: result.field, text: result.message }
      break
    case 'refused':
      message.value = { kind: 'failed', text: result.title }
      break
    case 'unreachable':
      message.value = { kind: 'failed', text: 'The server cannot be reached.' }
      break
  }
}

/** Starts the next account afresh; whose account it is stays. */
function reset() {
  name.value = ''
  memberOwners.value = []
  counterpartyOwners.value = []
  counterpartyChoice.value = ''
  split.value = 'equal'
  for (const party of Object.keys(shares)) delete shares[party]
  institution.value = ''
}

function addOwner() {
  if (counterpartyChoice.value === '') {
    pickMessage.value = { level: 'error', text: 'Choose a counterparty to add.' }
    return
  }
  counterpartyOwners.value = [...counterpartyOwners.value, counterpartyChoice.value]
  counterpartyChoice.value = ''
}

function removeOwner(party: string) {
  counterpartyOwners.value = counterpartyOwners.value.filter((owner) => owner !== party)
}

// While the warning is up, the form's only way forward is to confirm it, so Enter
// means "Register anyway". Cancel is choosing another name, so it starts the name
// afresh and keeps the rest.
function cancelSameName() {
  name.value = ''
  nameField.value?.focus()
}

function memberAdded(member: MemberRef) {
  directory.memberAdded(member)
  memberOwners.value = members.value
    .map((each) => each.id)
    .filter((id) => id === member.id || memberOwners.value.includes(id))
  memberDialog.value?.close()
}

function counterpartyAdded(counterparty: CounterpartyRow) {
  directory.counterpartyRegistered(counterparty)
  counterpartyOwners.value = [...counterpartyOwners.value, counterparty.id]
  counterpartyDialog.value?.close()
}

function institutionAdded(counterparty: CounterpartyRow) {
  directory.counterpartyRegistered(counterparty)
  institution.value = counterparty.id
  institutionDialog.value?.close()
}

function opener(event: Event): HTMLElement | null {
  return event.currentTarget instanceof HTMLElement ? event.currentTarget : null
}

// Changing the account clears what was said about it: it may no longer hold.
watch(
  [name, whose, memberOwners, counterpartyOwners, split, shares, institution],
  () => {
    message.value = null
  },
  { deep: true },
)
watch([counterpartyChoice, whose], () => {
  pickMessage.value = null
})

onMounted(() => {
  void directory.load()
  void load()
})
</script>

<template>
  <section class="accounts" aria-labelledby="accounts-heading">
    <h2 id="accounts-heading">Accounts</h2>
    <UiErrorBox v-if="loadError">{{ loadError }}</UiErrorBox>
    <template v-else-if="accounts">
      <p v-if="accounts.length === 0" class="empty">No accounts yet.</p>
      <ul v-else class="list" aria-labelledby="accounts-heading">
        <li v-for="account in accounts" :key="account.id" class="item">
          <span class="name">{{ account.name }}</span>
          <span v-if="account.institution" class="detail">{{ account.institution }}</span>
          <span class="detail">{{ ownersText(account) }}</span>
        </li>
      </ul>
    </template>
    <form
      class="form"
      aria-labelledby="register-account-heading"
      @submit.prevent="submit(message?.kind === 'same-name')"
    >
      <h3 id="register-account-heading">Register an account</h3>
      <UiField
        id="register-account-name"
        ref="nameField"
        v-model="name"
        label="Name"
        type="text"
        autocomplete="off"
        :message="fieldMessage('name')"
      />
      <UiToggleGroup
        id="register-account-whose"
        v-model="whose"
        label="Whose account?"
        :options="whoseOptions"
      />
      <div v-if="whose === 'household'" class="picker">
        <UiCheckboxGroup
          id="register-account-members"
          v-model="memberOwners"
          label="Owners"
          :options="memberOptions"
          :message="fieldMessage('owners')"
        />
        <div class="picker-actions">
          <UiButton @click="memberDialog?.show(opener($event))">New member</UiButton>
        </div>
      </div>
      <div v-else class="picker">
        <div class="pick">
          <UiSelect
            id="register-account-counterparty"
            v-model="counterpartyChoice"
            class="grow"
            label="Counterparty"
            :options="counterpartyOptions"
            :message="counterpartyMessage"
          />
          <UiButton class="add" size="lg" @click="addOwner">Add owner</UiButton>
        </div>
        <ul v-if="owners.length > 0" class="owners" aria-label="Owners">
          <li v-for="owner in owners" :key="owner.party" class="owner">
            <span>{{ owner.name }}</span>
            <UiButton :aria-label="`Remove ${owner.name}`" @click="removeOwner(owner.party)">
              Remove
            </UiButton>
          </li>
        </ul>
        <div class="picker-actions">
          <UiButton @click="counterpartyDialog?.show(opener($event))">New counterparty</UiButton>
        </div>
      </div>
      <UiToggleGroup
        id="register-account-split"
        v-model="split"
        label="Shares"
        :options="splitOptions"
      />
      <div v-if="split === 'custom' && owners.length > 0" class="shares">
        <UiField
          v-for="owner in owners"
          :id="`register-account-share-${owner.party}`"
          :key="owner.party"
          :model-value="shares[owner.party] ?? ''"
          :label="`Share of ${owner.name}`"
          type="text"
          inputmode="decimal"
          autocomplete="off"
          @update:model-value="shares[owner.party] = $event"
        />
      </div>
      <UiOwnershipSplit
        :parts="splitParts"
        :status="allocated.kind"
        :text="allocationText(allocated)"
        :message="fieldMessage('shares')"
      />
      <div class="picker">
        <UiSelect
          id="register-account-institution"
          v-model="institution"
          label="Institution"
          :options="institutionOptions"
        />
        <div class="picker-actions">
          <UiButton @click="institutionDialog?.show(opener($event))">New institution</UiButton>
        </div>
      </div>
      <UiErrorBox v-if="message?.kind === 'failed'">{{ message.text }}</UiErrorBox>
      <div class="actions">
        <template v-if="message?.kind === 'same-name'">
          <UiButton variant="primary" size="lg" type="submit" :disabled="busy">
            Register anyway
          </UiButton>
          <UiButton size="lg" :disabled="busy" @click="cancelSameName">Cancel</UiButton>
        </template>
        <UiButton v-else variant="primary" size="lg" type="submit" :disabled="busy">
          Register
        </UiButton>
      </div>
    </form>
    <UiDialog id="new-member" ref="memberDialog" title="New member">
      <template #default="{ titleId }">
        <MemberForm
          id="new-member-form"
          :client="client"
          :labelledby="titleId"
          submit-label="Add"
          cancellable
          @added="memberAdded"
          @cancel="memberDialog?.close()"
        />
      </template>
    </UiDialog>
    <UiDialog id="new-counterparty" ref="counterpartyDialog" title="New counterparty">
      <template #default="{ titleId }">
        <CounterpartyForm
          id="new-counterparty-form"
          :client="client"
          :labelledby="titleId"
          cancellable
          @registered="counterpartyAdded"
          @cancel="counterpartyDialog?.close()"
        />
      </template>
    </UiDialog>
    <UiDialog id="new-institution" ref="institutionDialog" title="New institution">
      <template #default="{ titleId }">
        <CounterpartyForm
          id="new-institution-form"
          :client="client"
          :labelledby="titleId"
          kind="institution"
          cancellable
          @registered="institutionAdded"
          @cancel="institutionDialog?.close()"
        />
      </template>
    </UiDialog>
  </section>
</template>

<style scoped>
.accounts {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.empty {
  color: var(--ink-2);
}

.list {
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.item {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--space-1) var(--space-3);
}

.name {
  flex: 1 0 100%;
}

.detail {
  color: var(--ink-2);
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
  font-variant-numeric: tabular-nums;
}

.form {
  display: flex;
  flex-direction: column;
  gap: var(--space-5);
  margin-block-start: var(--space-4);
}

.picker {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.pick {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: var(--space-2);
}

.grow {
  flex: 1 1 12rem;
}

.owners {
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.owner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.picker-actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.shares {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(10rem, 1fr));
  gap: var(--space-3);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
