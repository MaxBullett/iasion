<script setup lang="ts">
// Correcting a recorded flow (S-008, ADR-0075): the "Correct transaction" dialog, with the
// fields it was recorded with, filled with the current version. There is nothing to save
// until a value differs (decision 8). A party missing from a picker is registered on a
// detour in the same dialog (decision 6). When the flow was corrected meanwhile, the
// dialog says by whom, when and to what, and saves nothing until "Use current version"
// has filled the form with it (decision 9); when it was voided, only "Close" is left
// (decision 10).
import { computed, nextTick, ref, watch } from 'vue'
import type { AccountRow } from '../accounts/accounts'
import type { ApiClient, Currency, FactVersion, Transaction } from '../api/client'
import CounterpartyForm from '../counterparties/CounterpartyForm.vue'
import type { CounterpartyRow } from '../counterparties/counterparties'
import { changedText, conflictText } from '../household/conflict'
import { usePartyDirectory } from '../household/directory'
import UiActions from '../ui/UiActions.vue'
import UiButton from '../ui/UiButton.vue'
import UiDialog from '../ui/UiDialog.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import FlowFields from './FlowFields.vue'
import {
  correctFlow,
  enteredFlow,
  flowChanged,
  flowText,
  type FlowEntry,
  type FlowField,
  type FlowKind,
} from './flows'

const props = defineProps<{
  client: ApiClient
  today: string
  timeZone: string
  /** What the household counts in (S-017). */
  currency: Currency
  tracked: AccountRow[]
}>()

const emit = defineEmits<{
  corrected: [transaction: Transaction]
  /** The flow was corrected meanwhile: this is its current version. */
  current: [transaction: Transaction]
  /** The flow was voided meanwhile, and the dialog that said so is closed. */
  gone: [transaction: Transaction]
}>()

const directory = usePartyDirectory()
const dialog = ref<InstanceType<typeof UiDialog> | null>(null)
/** The version the form was filled with, which a correction replaces. */
const replaced = ref<Transaction | null>(null)
const kind = ref<FlowKind | null>(null)
const entry = ref<FlowEntry | null>(null)
/** Counts the fillings, so that the fields start afresh with each. */
const fillings = ref(0)
const message = ref<{ field: FlowField | null; text: string } | null>(null)
/** The version recorded meanwhile, until the form uses it. */
const newer = ref<Transaction | null>(null)
/** Who voided it meanwhile, and when; then only that is said. */
const gone = ref<FactVersion | null>(null)
const busy = ref(false)
const detour = ref<{
  title: string
  from: HTMLElement
  for: 'other' | 'chargedBy'
  name: string
} | null>(null)

const recordedChargedBy = computed(() =>
  replaced.value ? (enteredFlow(replaced.value)?.entry.chargedBy ?? null) : null,
)

const changed = computed(
  () =>
    replaced.value !== null &&
    entry.value !== null &&
    kind.value !== null &&
    flowChanged(replaced.value, kind.value, entry.value, props.today),
)

const conflict = computed(() =>
  newer.value
    ? conflictText(
        newer.value.version,
        directory.members.value ?? [],
        { timeZone: props.timeZone, today: props.today },
        flowText(newer.value),
      )
    : null,
)

const goneText = computed(() =>
  gone.value
    ? changedText(gone.value, 'voided this transaction', directory.members.value ?? [], {
        timeZone: props.timeZone,
        today: props.today,
      })
    : null,
)

function fill(transaction: Transaction) {
  const shown = enteredFlow(transaction)
  if (!shown) return
  replaced.value = transaction
  kind.value = shown.kind
  entry.value = shown.entry
  fillings.value += 1
  message.value = null
  newer.value = null
}

/** Focus on the direction chosen: a browser would take the first one, chosen or not. */
function focusStart() {
  document.getElementById(`correct-flow-kind-${kind.value}`)?.focus()
}

/** Opens the dialog for `transaction`; `from` gets focus back. */
async function show(transaction: Transaction, from: HTMLElement) {
  gone.value = null
  detour.value = null
  fill(transaction)
  await dialog.value?.show(from)
  focusStart()
}

async function useCurrent() {
  if (!newer.value) return
  fill(newer.value)
  // The button pressed is gone; the form starts again from its first field.
  await nextTick()
  focusStart()
}

async function submit() {
  if (busy.value || newer.value || !changed.value) return
  if (!replaced.value || !entry.value || !kind.value) return
  busy.value = true
  const result = await correctFlow(
    props.client,
    replaced.value,
    kind.value,
    { ...entry.value },
    props.today,
    props.currency,
  )
  busy.value = false
  switch (result.kind) {
    case 'corrected':
      emit('corrected', result.transaction)
      dialog.value?.close()
      break
    case 'unchanged':
      dialog.value?.close()
      break
    case 'not-current':
      newer.value = result.current
      emit('current', result.current)
      break
    case 'void':
      gone.value = result.voided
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

function closed() {
  if (gone.value && replaced.value) emit('gone', replaced.value)
}

function registered(party: CounterpartyRow) {
  directory.counterpartyRegistered(party)
  if (entry.value && detour.value?.for === 'other') entry.value.other = { counterparty: party.id }
  if (entry.value && detour.value?.for === 'chargedBy') entry.value.chargedBy = party.id
  detour.value = null
}

// Changing what was entered clears what was said about it: it may no longer hold. A
// conflict holds until the form uses the current version.
watch(
  [entry, kind],
  () => {
    message.value = null
  },
  { deep: true },
)

defineExpose({ show })
</script>

<template>
  <UiDialog
    id="correct-flow-dialog"
    ref="dialog"
    title="Correct transaction"
    :detour="detour"
    @back="detour = null"
    @close="closed"
  >
    <template #default="{ titleId }">
      <div v-if="gone" class="form">
        <UiErrorBox>{{ goneText }}</UiErrorBox>
        <UiActions>
          <UiButton size="lg" @click="dialog?.close()">Close</UiButton>
        </UiActions>
      </div>
      <form
        v-else-if="entry"
        class="form"
        :aria-labelledby="titleId"
        novalidate
        @submit.prevent="submit"
      >
        <FlowFields
          id="correct-flow"
          :key="fillings"
          v-model:kind="kind"
          v-model:entry="entry"
          :today="today"
          :currency="currency"
          :tracked="tracked"
          :message="message"
          :recorded-charged-by="recordedChargedBy"
          @create-counterparty="
            (name, from) => (detour = { title: 'New counterparty', from, for: 'other', name })
          "
          @create-institution="
            (name, from) => (detour = { title: 'New institution', from, for: 'chargedBy', name })
          "
        />
        <UiErrorBox v-if="conflict && newer">
          {{ conflict }}
          <template v-if="enteredFlow(newer)" #action>
            <UiButton @click="useCurrent">Use current version</UiButton>
          </template>
        </UiErrorBox>
        <UiErrorBox v-else-if="message && message.field === null">{{ message.text }}</UiErrorBox>
        <UiActions>
          <UiButton size="lg" @click="dialog?.close()">Cancel</UiButton>
          <UiButton
            variant="primary"
            size="lg"
            type="submit"
            :disabled="!changed || newer !== null"
            :busy="busy"
          >
            Save correction
          </UiButton>
        </UiActions>
      </form>
    </template>
    <template #detour="{ titleId }">
      <CounterpartyForm
        v-if="detour"
        id="correct-flow-party"
        :client="client"
        :labelledby="titleId"
        :initial-name="detour.name"
        :kind="detour.for === 'chargedBy' ? 'institution' : undefined"
        cancellable
        cancel-label="Back"
        @registered="registered"
        @cancel="detour = null"
      />
    </template>
  </UiDialog>
</template>

<style scoped>
.form {
  display: flex;
  flex-direction: column;
  /* Each control keeps a line for its message; that line does the rest (ADR-0062,
     ADR-0063). */
  gap: var(--space-3);
}
</style>
