<script setup lang="ts">
// Recording a flow (S-005 to S-007), and correcting or voiding one (S-008): one form with
// the fields of FlowFields, chosen with the "Recording" toggle at its top. Before a
// choice the form has only the toggle and Record (ADR-0073). In a
// section of its own on the page until the app shell exists (OQ-049); the form does not
// depend on where it sits. It offers the accounts with a starting point and every
// counterparty, with a way to register a new one in a dialog. After a save the form
// stays: every field goes back to its default (today, the account used last, the rest
// empty), nothing is chosen, so the form folds back to the toggle with focus on it,
// Record says what its request is doing, and what was saved shows at the top of "Last
// recorded" under the form and is said to screen readers (ADR-0059, ADR-0060, ADR-0073,
// ADR-0074). "Last recorded" is what the signed-in member recorded, read from the API:
// three at first, ten more per "Show more". Each row corrects or voids its flow in a
// dialog (ADR-0075); a corrected row keeps its place and flashes, a void one goes. What
// changed goes out, as whether a starting point can be voided depends on the flows.
// A failed save clears nothing. A refusal shows at the field it is about, a failure of
// the whole request above the button.
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import type { AccountRow } from '../accounts/accounts'
import type { ApiClient, Currency, Transaction } from '../api/client'
import CounterpartyForm from '../counterparties/CounterpartyForm.vue'
import type { CounterpartyRow } from '../counterparties/counterparties'
import { usePartyDirectory } from '../household/directory'
import UiActions from '../ui/UiActions.vue'
import UiButton from '../ui/UiButton.vue'
import UiDialog from '../ui/UiDialog.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import UiRecentEntries from '../ui/UiRecentEntries.vue'
import UiRowActions from '../ui/UiRowActions.vue'
import { addedEntry } from '../ui/recentEntries'
import FlowCorrection from './FlowCorrection.vue'
import FlowFields from './FlowFields.vue'
import FlowVoiding from './FlowVoiding.vue'
import {
  enteredFlow,
  flowName,
  flowText,
  initialEntry,
  lastRecorded,
  recentEntry,
  recordFlow,
  rememberAccount,
  rememberedAccount,
  statusText,
  trackedAccounts,
  type FlowEntry,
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
  /** The household's time zone, in which a conflict says when it happened (ADR-0030). */
  timeZone: string
  /** What the household counts in (S-017). */
  currency: Currency
}>()

/** A flow was recorded, corrected or voided. */
const emit = defineEmits<{ changed: [] }>()

type Message = { field: FlowField; text: string } | { field: null; text: string }

const directory = usePartyDirectory()
const tracked = computed(() => trackedAccounts(props.accounts ?? []))
const entry = ref<FlowEntry>(initialEntry(props.today, [], null))
/** What is recorded: nothing chosen at first nor after a save (ADR-0060, decision 4). */
const kind = ref<FlowKind | null>(null)
const message = ref<Message | null>(null)
const status = ref<string | null>(null)
const recent = ref<Transaction[]>([])
const recentEntries = computed(() => recent.value.map(recentEntry))
/** The recent entries as read from the API (ADR-0074, decisions 2 and 8). */
const recentState = ref<'loading' | 'listed' | 'failed'>('loading')
const recentMore = ref<'none' | 'more' | 'loading' | 'failed'>('none')
const recentFailure = ref<string | null>(null)
const recentNext = ref<string | null>(null)
/** The row the last save added or corrected, to flash once. */
const arrived = ref<{ id: string } | null>(null)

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
  const read = new Set(result.transactions.map((each) => each.id))
  recent.value = [...recent.value.filter((each) => !read.has(each.id)), ...result.transactions]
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
  recent.value = [...recent.value, ...result.transactions]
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

/** Every field back to its default (ADR-0059, decision 2), nothing chosen (ADR-0060). */
function reset() {
  entry.value = initialEntry(props.today, tracked.value, rememberedAccount(localStorage))
  kind.value = null
}

// The accounts arrive after the form: the account used last is chosen once they do.
watch(
  tracked,
  (accounts, before) => {
    const chosen = entry.value.account
    if (chosen === null && (before === undefined || before.length === 0)) {
      entry.value.account = initialEntry(
        props.today,
        accounts,
        rememberedAccount(localStorage),
      ).account
    }
    // Its starting point was voided meanwhile (S-008).
    if (chosen !== null && !accounts.some(({ id }) => id === chosen)) entry.value.account = null
  },
  { immediate: true },
)

// The next entry has started: Record is ready again.
watch(kind, (chosen) => {
  if (chosen) done.value = false
})

async function submit() {
  if (busy.value || done.value) return
  if (kind.value === null) {
    message.value = { field: 'kind', text: 'Choose what you are recording.' }
    return
  }
  busy.value = true
  const result = await recordFlow(
    props.client,
    kind.value,
    { ...entry.value },
    props.today,
    props.currency,
  )
  busy.value = false
  switch (result.kind) {
    case 'recorded':
      if (entry.value.account) rememberAccount(localStorage, entry.value.account)
      reset()
      status.value = statusText(result.transaction)
      recent.value = addedEntry(recent.value, result.transaction)
      arrived.value = { id: result.transaction.id }
      emit('changed')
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
  entry.value.other = { counterparty: counterparty.id }
  counterpartyDialog.value?.close()
}

function institutionRegistered(institution: CounterpartyRow) {
  directory.counterpartyRegistered(institution)
  entry.value.chargedBy = institution.id
  institutionDialog.value?.close()
}

// Changing what was entered clears what was said about it: it may no longer hold.
watch(
  [entry, kind],
  () => {
    message.value = null
  },
  { deep: true },
)

// --- Correcting and voiding (ADR-0075) ---

const correction = ref<InstanceType<typeof FlowCorrection> | null>(null)
const voiding = ref<InstanceType<typeof FlowVoiding> | null>(null)

function transactionOf(id: string): Transaction {
  return recent.value.find((each) => each.id === id)!
}

/** The current version of a flow, in its place (decision 14). */
function replace(current: Transaction) {
  recent.value = recent.value.map((each) => (each.id === current.id ? current : each))
  emit('changed')
}

function corrected(transaction: Transaction) {
  replace(transaction)
  arrived.value = { id: transaction.id }
  status.value = `Corrected ${flowText(transaction)}`
}

function voided(transaction: Transaction) {
  status.value = `Voided ${flowText(transaction)}`
  void remove(transaction)
}

/** The row goes, and focus with it to the next one, or as decision 7 says. */
async function remove({ id }: Transaction) {
  const at = recent.value.findIndex((each) => each.id === id)
  if (at < 0) return
  recent.value = recent.value.filter((each) => each.id !== id)
  emit('changed')
  await nextTick()
  const near = recent.value[at] ?? recent.value[at - 1]
  const focus = near ? `recent-flow-${near.id}-void` : 'record-flow-kind-money_in'
  document.getElementById(focus)?.focus()
}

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
      <FlowFields
        id="record-flow"
        v-model:kind="kind"
        v-model:entry="entry"
        :today="today"
        :currency="currency"
        :tracked="tracked"
        :message="message"
        @create-counterparty="createCounterparty"
        @create-institution="createInstitution"
      />
      <UiErrorBox v-if="message && message.field === null">{{ message.text }}</UiErrorBox>
      <UiActions>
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
      </UiActions>
    </form>
    <UiRecentEntries
      id="record-flow-recent"
      heading="Last recorded"
      :entries="recentEntries"
      :state="recentState"
      :more="recentMore"
      :failure="recentFailure"
      :arrived="arrived"
      :announcement="status"
      @more="showMoreRecent"
      @retry="loadRecent"
    >
      <template #actions="{ entry: { id } }">
        <UiRowActions
          :id="`recent-flow-${id}`"
          :name="flowName(transactionOf(id))"
          :correctable="enteredFlow(transactionOf(id)) !== null"
          voidable
          @correct="correction?.show(transactionOf(id), $event)"
          @void="voiding?.show(transactionOf(id), $event)"
        />
      </template>
    </UiRecentEntries>
    <FlowCorrection
      ref="correction"
      :client="client"
      :today="today"
      :time-zone="timeZone"
      :currency="currency"
      :tracked="tracked"
      @corrected="corrected"
      @current="replace"
      @gone="remove"
    />
    <FlowVoiding
      ref="voiding"
      :client="client"
      :today="today"
      :time-zone="timeZone"
      @voided="voided"
      @current="replace"
      @gone="remove"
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

/* One width for Record, Recording… and Recorded, so nothing moves (ADR-0074, 1). */
.save {
  min-inline-size: 9rem;
}

.check {
  inline-size: 1em;
  block-size: 1em;
}
</style>
