<script setup lang="ts">
// Recording a flow (S-005 to S-007): one form, chosen with the "Recording" toggle at its
// top, Money in or Money out, each with help text once chosen (ADR-0060, ADR-0072).
// Before a choice the form has only the toggle and Record; choosing shows that kind's
// fields (ADR-0073). Money in comes from a counterparty, "From"; money out goes to "To",
// a counterparty or another of the household's accounts, in two groups. A move between
// the household's accounts is money out. Money out asks for a fee, with "Charged by"
// once a fee is entered: institutions only, prefilled with the account's institution
// (ADR-0072, decisions 9 and 10). "When" takes a date or a period (ADR-0064). In a
// section of its own on the page until the app shell exists (OQ-049); the form does not
// depend on where it sits. It offers the accounts with a starting point and every
// counterparty, with a way to register a new one in a dialog. After a save the form
// stays: every field goes back to its default (today, the account used last, the rest
// empty), nothing is chosen, so the form folds back to the toggle with focus on it,
// Record says what its request is doing, and what was saved shows at the top of "Last
// recorded" under the form and is said to screen readers (ADR-0059, ADR-0060, ADR-0073,
// ADR-0074). "Last recorded" is what the signed-in member recorded, read from the API:
// three at first, ten more per "Show more".
// A failed save clears nothing. A refusal shows at the field it is about, a failure of
// the whole request above the button.
import { computed, nextTick, onMounted, reactive, ref, watch } from 'vue'
import type { AccountRow } from '../accounts/accounts'
import type { ApiClient } from '../api/client'
import CounterpartyForm from '../counterparties/CounterpartyForm.vue'
import type { CounterpartyRow } from '../counterparties/counterparties'
import { usePartyDirectory } from '../household/directory'
import UiButton from '../ui/UiButton.vue'
import UiCombobox from '../ui/UiCombobox.vue'
import UiDateField from '../ui/UiDateField.vue'
import UiDialog from '../ui/UiDialog.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import UiField, { type FieldMessage } from '../ui/UiField.vue'
import UiRecentEntries from '../ui/UiRecentEntries.vue'
import UiToggleGroup from '../ui/UiToggleGroup.vue'
import { addedEntry, type RecentEntry } from '../ui/recentEntries'
import {
  chargedByOptions,
  endpointOf,
  endpointValue,
  fromOptions,
  initialEntry,
  kindHint,
  prefilledChargedBy,
  lastRecorded,
  recentEntry,
  recordFlow,
  rememberAccount,
  rememberedAccount,
  statusText,
  switchKind,
  toOptions,
  trackedAccounts,
  type FlowField,
  type FlowKind,
} from './flows'

const props = defineProps<{
  client: ApiClient
  /** Today in the household's time zone, `YYYY-MM-DD` (ADR-0030). */
  today: string
  /** The accounts as the accounts section lists them; `null` until loaded. */
  accounts: AccountRow[] | null
  /** The signed-in member, whose last recorded the recent entries show (ADR-0074). */
  member: string
}>()

type Message = { field: FlowField; text: string } | { field: null; text: string }

const directory = usePartyDirectory()
const tracked = computed(() => trackedAccounts(props.accounts ?? []))
const entry = reactive(initialEntry(props.today, [], null))
/** What is recorded: nothing chosen at first nor after a save (ADR-0060, decision 4). */
const kind = ref<FlowKind | null>(null)
const kindOptions = [
  { value: 'money_in', label: 'Money in' },
  { value: 'money_out', label: 'Money out' },
] as const
const moneyOut = computed(() => kind.value === 'money_out')
/** "Charged by" is asked once a fee is entered (ADR-0072, decision 9). */
const feeEntered = computed(() => moneyOut.value && entry.fee.trim() !== '')
/** The other side: where money in comes from, or where money out goes. */
const otherLabel = computed(() => (moneyOut.value ? 'To' : 'From'))
const message = ref<Message | null>(null)
const status = ref<string | null>(null)
const recent = ref<RecentEntry[]>([])
/** The recent entries as read from the API (ADR-0074, decisions 2 and 8). */
const recentState = ref<'loading' | 'listed' | 'failed'>('loading')
const recentMore = ref<'none' | 'more' | 'loading' | 'failed'>('none')
const recentFailure = ref<string | null>(null)
const recentNext = ref<string | null>(null)
/** The row the last save added, to flash once. */
const arrived = ref<string | null>(null)

function failureText(result: { kind: 'refused'; title: string } | { kind: 'unreachable' }) {
  return result.kind === 'refused' ? result.title : 'The server cannot be reached.'
}

/** The last three, latest first; a save made meanwhile stays at the top. */
async function loadRecent() {
  recentState.value = 'loading'
  const result = await lastRecorded(props.client, props.member)
  if (result.kind !== 'listed') {
    recentFailure.value = failureText(result)
    recentState.value = 'failed'
    return
  }
  const read = new Set(result.entries.map((each) => each.id))
  recent.value = [...recent.value.filter((each) => !read.has(each.id)), ...result.entries]
  recentNext.value = result.next
  recentMore.value = result.next === null ? 'none' : 'more'
  recentState.value = 'listed'
}

/** "Show more": the next ten after the last page (decision 8). */
async function showMoreRecent() {
  if (recentNext.value === null || recentMore.value === 'loading') return
  recentMore.value = 'loading'
  const result = await lastRecorded(props.client, props.member, recentNext.value)
  if (result.kind !== 'listed') {
    recentFailure.value = failureText(result)
    recentMore.value = 'failed'
    return
  }
  recent.value = [...recent.value, ...result.entries]
  recentNext.value = result.next
  recentMore.value = result.next === null ? 'none' : 'more'
}

onMounted(loadRecent)
/** Record while its request runs, and just after it succeeded (ADR-0074, decision 1). */
const busy = ref(false)
const done = ref(false)
let undone: ReturnType<typeof setTimeout> | undefined
function showDone() {
  done.value = true
  clearTimeout(undone)
  undone = setTimeout(() => (done.value = false), 2000)
}
const newName = ref('')
const counterpartyDialog = ref<InstanceType<typeof UiDialog> | null>(null)
const institutionDialog = ref<InstanceType<typeof UiDialog> | null>(null)

const accountOptions = computed(() =>
  tracked.value.map((account) => ({ value: account.id, label: account.name })),
)

const counterparties = computed(() => directory.counterparties.value ?? [])

/** From, counterparties only, for money in; To, with the accounts, for money out. */
const otherOptions = computed(() =>
  moneyOut.value
    ? toOptions(counterparties.value, tracked.value)
    : fromOptions(counterparties.value),
)

/** The other side as the combobox holds it. */
const other = computed<string | null>({
  get: () => endpointValue(entry.other),
  set: (value) => {
    entry.other = endpointOf(value)
  },
})

const institutionOptions = computed(() => chargedByOptions(counterparties.value))

function fieldMessage(field: FlowField): FieldMessage | null {
  const current = message.value
  return current?.field === field ? { level: 'error', text: current.text } : null
}

/** Every field back to its default (ADR-0059, decision 2), nothing chosen (ADR-0060). */
function reset() {
  Object.assign(entry, initialEntry(props.today, tracked.value, rememberedAccount(localStorage)))
  kind.value = null
}

// The accounts arrive after the form: the account used last is chosen once they do.
watch(
  tracked,
  (accounts, before) => {
    if (entry.account === null && (before === undefined || before.length === 0)) {
      entry.account = initialEntry(props.today, accounts, rememberedAccount(localStorage)).account
    }
  },
  { immediate: true },
)

// What both kinds share is kept when the choice changes, but not an account as money
// in's From (ADR-0060, decision 2).
watch(kind, (chosen) => {
  if (chosen) Object.assign(entry, switchKind({ ...entry }, chosen))
  // The next entry has started: Record is ready again.
  if (chosen) done.value = false
})

async function submit() {
  if (busy.value || done.value) return
  if (kind.value === null) {
    message.value = { field: 'kind', text: 'Choose what you are recording.' }
    return
  }
  busy.value = true
  const result = await recordFlow(props.client, kind.value, { ...entry }, props.today)
  busy.value = false
  switch (result.kind) {
    case 'recorded':
      if (entry.account) rememberAccount(localStorage, entry.account)
      reset()
      status.value = statusText(result.transaction)
      recent.value = addedEntry(recent.value, recentEntry(result.transaction))
      arrived.value = result.transaction.id
      showDone()
      // Resetting is a change; what was said about the last entry no longer holds.
      await nextTick()
      message.value = null
      // Choosing costs one key (ADR-0060, decision 4).
      document.getElementById('record-flow-kind-money_in')?.focus()
      break
    case 'invalid':
      message.value = { field: result.field, text: result.message }
      break
    case 'refused':
      message.value = { field: null, text: result.title }
      break
    case 'unreachable':
      message.value = { field: null, text: 'The server cannot be reached.' }
      break
  }
}

function createCounterparty(text: string, field: HTMLElement) {
  newName.value = text
  void counterpartyDialog.value?.show(field)
}

function createInstitution(text: string, field: HTMLElement) {
  newName.value = text
  void institutionDialog.value?.show(field)
}

function counterpartyRegistered(counterparty: CounterpartyRow) {
  directory.counterpartyRegistered(counterparty)
  entry.other = { counterparty: counterparty.id }
  counterpartyDialog.value?.close()
}

function institutionRegistered(institution: CounterpartyRow) {
  directory.counterpartyRegistered(institution)
  entry.chargedBy = institution.id
  institutionDialog.value?.close()
}

// "Charged by" starts with the account's institution when it appears, and follows the
// account while it still holds what was prefilled (ADR-0072, decision 9).
let prefilled: string | null = null
watch([feeEntered, () => entry.account], ([entered]) => {
  if (!entered) {
    entry.chargedBy = null
    prefilled = null
    return
  }
  if (entry.chargedBy === null || entry.chargedBy === prefilled) {
    prefilled = prefilledChargedBy(entry.account, tracked.value)
    entry.chargedBy = prefilled
  }
})

// Changing what was entered clears what was said about it: it may no longer hold.
watch([entry, kind], () => {
  message.value = null
})

void directory.load()
</script>

<template>
  <section class="flows" aria-labelledby="record-flow-heading">
    <h2 id="record-flow-heading">Record a flow</h2>
    <p v-if="accounts && tracked.length === 0" class="empty">
      No account has a starting point yet. Record one to record its flows.
    </p>
    <form
      v-else-if="accounts"
      class="form"
      aria-labelledby="record-flow-heading"
      novalidate
      @submit.prevent="submit"
    >
      <UiToggleGroup
        id="record-flow-kind"
        v-model="kind"
        label="Recording"
        :options="kindOptions"
        :hint="kindHint(kind)"
        :message="fieldMessage('kind')"
      />
      <template v-if="kind">
        <UiCombobox
          id="record-flow-account"
          v-model="entry.account"
          label="Account"
          :options="accountOptions"
          :message="fieldMessage('account')"
        />
        <UiCombobox
          id="record-flow-from"
          v-model="other"
          :label="otherLabel"
          :options="otherOptions"
          create-label="New counterparty…"
          create-group="Counterparties"
          :message="fieldMessage('other')"
          @create="createCounterparty"
        />
        <UiDateField
          id="record-flow-date"
          v-model="entry.date"
          label="When"
          mode="interval"
          :today="today"
          :message="fieldMessage('date')"
        />
        <UiField
          id="record-flow-amount"
          v-model="entry.amount"
          label="Amount"
          type="text"
          inputmode="decimal"
          autocomplete="off"
          suffix="EUR"
          :message="fieldMessage('amount')"
        />
        <template v-if="moneyOut">
          <UiField
            id="record-flow-fee"
            v-model="entry.fee"
            label="Fee"
            type="text"
            inputmode="decimal"
            autocomplete="off"
            suffix="EUR"
            :message="fieldMessage('fee')"
          />
          <UiCombobox
            v-if="feeEntered"
            id="record-flow-charged-by"
            v-model="entry.chargedBy"
            label="Charged by"
            :options="institutionOptions"
            create-label="New institution…"
            :message="fieldMessage('chargedBy')"
            @create="createInstitution"
          />
        </template>
        <UiField
          id="record-flow-note"
          v-model="entry.note"
          label="Note"
          type="text"
          autocomplete="off"
        />
      </template>
      <UiErrorBox v-if="message && message.field === null">{{ message.text }}</UiErrorBox>
      <div class="actions">
        <UiButton class="save" variant="primary" size="lg" type="submit" :busy="busy || done">
          <template v-if="busy">Recording…</template>
          <template v-else-if="done">
            <svg
              aria-hidden="true"
              class="check"
              viewBox="0 0 14 14"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <path d="M2.8 7.4l2.8 2.8 5.6-6.2" />
            </svg>
            Recorded
          </template>
          <template v-else>Record</template>
        </UiButton>
      </div>
    </form>
    <UiRecentEntries
      id="record-flow-recent"
      heading="Last recorded"
      :entries="recent"
      :state="recentState"
      :more="recentMore"
      :failure="recentFailure"
      :arrived="arrived"
      :announcement="status"
      @more="showMoreRecent"
      @retry="loadRecent"
    />
    <UiDialog id="new-counterparty" ref="counterpartyDialog" title="New counterparty">
      <template #default="{ titleId }">
        <CounterpartyForm
          id="new-counterparty-form"
          :client="client"
          :labelledby="titleId"
          :initial-name="newName"
          cancellable
          @registered="counterpartyRegistered"
          @cancel="counterpartyDialog?.close()"
        />
      </template>
    </UiDialog>
    <UiDialog id="new-fee-institution" ref="institutionDialog" title="New institution">
      <template #default="{ titleId }">
        <CounterpartyForm
          id="new-fee-institution-form"
          :client="client"
          :labelledby="titleId"
          :initial-name="newName"
          kind="institution"
          cancellable
          @registered="institutionRegistered"
          @cancel="institutionDialog?.close()"
        />
      </template>
    </UiDialog>
  </section>
</template>

<style scoped>
.flows {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.empty {
  color: var(--ink-2);
}

.form {
  display: flex;
  flex-direction: column;
  /* Each control keeps a line for its message; that line does the rest (ADR-0062,
     ADR-0063). */
  gap: var(--space-3);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

/* One width for Record, Recording… and Recorded, so nothing moves (ADR-0074, 1). */
.save {
  min-inline-size: 9rem;
}

.check {
  inline-size: 1em;
  block-size: 1em;
}
</style>
