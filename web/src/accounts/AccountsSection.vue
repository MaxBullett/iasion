<script setup lang="ts">
// The accounts, and registering one (S-003). A registered account is owned by members
// only (ADR-0023, ADR-0056), so the owners combobox offers members. With two or more
// owners the form asks for shares, split equally unless the member enters them, as a
// percentage or a fraction (ADR-0019), and the ownership split shows how far they are
// from the whole; a sole owner owns the whole account, so nothing is asked
// (docs/design/patterns.md, Entering data). The last option of each
// combobox creates a member or an institution, in a dialog that starts with what was
// typed and leaves the account as entered (docs/design/components.md, Dialog).
// A name an account has already is a warning the member can override (ADR-0055). The
// form asks when to start tracking the account, with no answer chosen, and records its
// starting point with it (S-004, ADR-0015). Each account shows its opening balance, or
// that it has no starting point, not zero, with a button that records one in the
// "Starting point" dialog. The list goes out as it changes, for the flow form (S-005).
import { computed, onMounted, reactive, ref, watch } from 'vue'
import type { ApiClient, MemberRef } from '../api/client'
import CounterpartyForm from '../counterparties/CounterpartyForm.vue'
import type { CounterpartyRow } from '../counterparties/counterparties'
import { usePartyDirectory } from '../household/directory'
import MemberForm from '../members/MemberForm.vue'
import UiButton from '../ui/UiButton.vue'
import UiCombobox from '../ui/UiCombobox.vue'
import UiDialog from '../ui/UiDialog.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import UiField, { type FieldMessage } from '../ui/UiField.vue'
import UiOwnershipSplit from '../ui/UiOwnershipSplit.vue'
import UiPill from '../ui/UiPill.vue'
import UiToggleGroup from '../ui/UiToggleGroup.vue'
import {
  loadAccounts,
  openingBalanceText,
  ownersText,
  registerAccount,
  startTracking,
  type AccountRow,
  type StartingPointField,
  type StartTrackingEntry,
} from './accounts'
import OpeningBalanceForm from './OpeningBalanceForm.vue'
import StartTracking from './StartTracking.vue'
import { allocation, allocationText, equalShares, parseShare, shareValue } from './shares'
import { dateLabel } from '../ui/readDate'

const props = defineProps<{
  client: ApiClient
  /** Today in the household's time zone, `YYYY-MM-DD` (ADR-0030). */
  today: string
}>()

const emit = defineEmits<{
  /** The accounts as listed, each time the list changes. */
  accounts: [accounts: AccountRow[]]
}>()

type Split = 'equal' | 'custom'
type StartTrackingField = 'startTracking' | StartingPointField
type Message =
  | { kind: 'same-name'; text: string }
  | { kind: 'invalid'; field: 'name' | 'owners' | 'shares' | StartTrackingField; text: string }
  | { kind: 'failed'; text: string }

const directory = usePartyDirectory()
const accounts = ref<AccountRow[] | null>(null)
const loadError = ref<string | null>(null)

const name = ref('')
/** The chosen owners, members all, in the order they were chosen. */
const ownerValues = ref<string[]>([])
const split = ref<Split>('equal')
const shares = reactive<Record<string, string>>({})
const institution = ref<string | null>(null)
const start = reactive<StartTrackingEntry>(freshStart())
const message = ref<Message | null>(null)
/** What was typed in the picker that opened a dialog: the new party's name to start with. */
const newName = ref('')
const busy = ref(false)
const nameField = ref<InstanceType<typeof UiField> | null>(null)

const memberDialog = ref<InstanceType<typeof UiDialog> | null>(null)
const institutionDialog = ref<InstanceType<typeof UiDialog> | null>(null)
const startingPointDialog = ref<InstanceType<typeof UiDialog> | null>(null)
/** The account whose starting point the dialog records. */
const startingPointOf = ref<AccountRow | null>(null)
/** Counts the dialog's openings, so that each starts afresh. */
const startingPointOpenings = ref(0)

const splitOptions = [
  { value: 'equal', label: 'Split equally' },
  { value: 'custom', label: 'Custom' },
] as const satisfies readonly { value: Split; label: string }[]

const members = computed(() => directory.members.value ?? [])
const counterparties = computed(() => directory.counterparties.value ?? [])

/** The parties that can own an account: the members (ADR-0056). */
const ownerOptions = computed(() =>
  members.value.map((member) => ({ value: member.id, label: member.name })),
)

const institutionOptions = computed(() =>
  counterparties.value
    .filter((counterparty) => counterparty.kind === 'institution')
    .map((counterparty) => ({ value: counterparty.id, label: counterparty.name })),
)

const owners = computed(() =>
  ownerValues.value.map((party) => ({
    party,
    name: ownerOptions.value.find((option) => option.value === party)?.label ?? '',
  })),
)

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

/** No answer, nothing entered, dates today. */
function freshStart(): StartTrackingEntry {
  const today = dateLabel(props.today)
  return { answer: null, balance: '', date: today, openedOn: today }
}

/** What was said about "Start tracking" or one of its fields. */
const startTrackingMessage = computed(() => {
  const current = message.value
  if (current?.kind !== 'invalid') return null
  switch (current.field) {
    case 'startTracking':
    case 'balance':
    case 'date':
    case 'openedOn':
      return { field: current.field, text: current.text }
  }
  return null
})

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
    institution: institution.value,
    despiteSameName,
    startTracking: startTracking(start, props.today),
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

/** Starts the next account afresh. */
function reset() {
  name.value = ''
  ownerValues.value = []
  split.value = 'equal'
  for (const party of Object.keys(shares)) delete shares[party]
  institution.value = null
  Object.assign(start, freshStart())
}

/** Opens the dialog that adds a member as an owner, starting with what was typed. */
function createOwner(text: string, field: HTMLElement) {
  newName.value = text
  void memberDialog.value?.show(field)
}

function createInstitution(text: string, field: HTMLElement) {
  newName.value = text
  void institutionDialog.value?.show(field)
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
  ownerValues.value = [...ownerValues.value, member.id]
  memberDialog.value?.close()
}

/** Opens the "Starting point" dialog for `account`; `button` gets focus back. */
function recordStartingPoint(account: AccountRow, button: EventTarget | null) {
  startingPointOf.value = account
  startingPointOpenings.value += 1
  void startingPointDialog.value?.show(button as HTMLElement | null)
}

function startingPointRecorded(account: AccountRow) {
  accounts.value = (accounts.value ?? []).map((row) => (row.id === account.id ? account : row))
  startingPointDialog.value?.close()
}

function institutionAdded(counterparty: CounterpartyRow) {
  directory.counterpartyRegistered(counterparty)
  institution.value = counterparty.id
  institutionDialog.value?.close()
}

// Changing the account clears what was said about it: it may no longer hold.
watch(
  [name, ownerValues, split, shares, institution, start],
  () => {
    message.value = null
  },
  { deep: true },
)

watch(accounts, (rows) => {
  if (rows) emit('accounts', rows)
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
          <span v-if="account.openingBalance" class="detail">
            {{ openingBalanceText(account) }}
          </span>
          <span v-else class="starting-point">
            <UiPill level="info">No starting point</UiPill>
            <UiButton
              :aria-label="`Record starting point for ${account.name}`"
              @click="recordStartingPoint(account, $event.currentTarget)"
            >
              Record starting point
            </UiButton>
          </span>
        </li>
      </ul>
    </template>
    <form
      class="form"
      aria-labelledby="register-account-heading"
      novalidate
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
      <UiCombobox
        id="register-account-owners"
        v-model="ownerValues"
        label="Owners"
        multiple
        :options="ownerOptions"
        create-label="New member…"
        :message="fieldMessage('owners')"
        @create="createOwner"
      />
      <template v-if="owners.length > 1">
        <UiToggleGroup
          id="register-account-split"
          v-model="split"
          label="Shares"
          :options="splitOptions"
        />
        <div v-if="split === 'custom'" class="shares">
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
      </template>
      <UiCombobox
        id="register-account-institution"
        v-model="institution"
        label="Institution"
        :options="institutionOptions"
        create-label="New institution…"
        @create="createInstitution"
      />
      <StartTracking
        id="register-account"
        v-model:answer="start.answer"
        v-model:balance="start.balance"
        v-model:date="start.date"
        v-model:opened-on="start.openedOn"
        :today="today"
        later
        :message="startTrackingMessage"
      />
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
          :initial-name="newName"
          cancellable
          @added="memberAdded"
          @cancel="memberDialog?.close()"
        />
      </template>
    </UiDialog>
    <UiDialog id="starting-point" ref="startingPointDialog" title="Starting point">
      <OpeningBalanceForm
        v-if="startingPointOf"
        id="starting-point-form"
        :key="startingPointOpenings"
        :client="client"
        :account-id="startingPointOf.id"
        :today="today"
        @recorded="startingPointRecorded"
        @cancel="startingPointDialog?.close()"
      />
    </UiDialog>
    <UiDialog id="new-institution" ref="institutionDialog" title="New institution">
      <template #default="{ titleId }">
        <CounterpartyForm
          id="new-institution-form"
          :client="client"
          :labelledby="titleId"
          kind="institution"
          :initial-name="newName"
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

.starting-point {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2) var(--space-3);
}

.form {
  display: flex;
  flex-direction: column;
  /* Each control keeps a line for its message; that line does the rest (ADR-0062). */
  gap: var(--space-2);
  margin-block-start: var(--space-4);
}

.form > h3 {
  margin-block-end: var(--space-2);
}

.shares {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(10rem, 1fr));
  gap: var(--space-2) var(--space-3);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
