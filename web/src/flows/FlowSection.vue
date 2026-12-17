<script setup lang="ts">
// Recording a flow (S-005 to S-007): one form for what the flow form records, chosen
// with the "Recording" toggle at its top: money in, money out or a transfer (ADR-0060).
// The fields of money in and out are there from the start, so nothing moves when one of
// them is chosen; the counterparty is "From" for money in and "To" for money out. A
// transfer relabels the account "From", puts an account "To" in the counterparty's
// place and adds a fee, with "Charged by" once a fee is entered, prefilled with From's
// institution (ADR-0071, decision 8). "When" takes a
// date or a period (ADR-0064). In a section of its own on the page until the app shell
// exists (OQ-049); the form does not depend on where it sits. It offers the accounts
// with a starting point and every counterparty, with a way to register a new one in a
// dialog. After a save the form stays: every field goes back to its default (nothing
// chosen, today, the account used last, the rest empty), focus goes to the toggle, and
// the status line says what was saved until the next save (ADR-0059, ADR-0060). A failed save clears nothing. A refusal shows at the field it is about, a
// failure of the whole request above the button.
import { computed, nextTick, reactive, ref, watch } from 'vue'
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
import UiStatusLine from '../ui/UiStatusLine.vue'
import UiToggleGroup from '../ui/UiToggleGroup.vue'
import {
  chargedBy,
  initialEntry,
  recordFlow,
  rememberAccount,
  rememberedAccount,
  statusText,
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
  { value: 'transfer', label: 'Transfer' },
] as const
const transfer = computed(() => kind.value === 'transfer')
/** "Charged by" is asked once a fee is entered (ADR-0071, decision 8). */
const feeEntered = computed(() => transfer.value && entry.fee.trim() !== '')
const counterpartyLabel = computed(() => {
  switch (kind.value) {
    case 'money_in':
      return 'From'
    case 'money_out':
      return 'To'
    default:
      return 'Counterparty'
  }
})
const message = ref<Message | null>(null)
const status = ref<string | null>(null)
const busy = ref(false)
const newName = ref('')
const counterpartyDialog = ref<InstanceType<typeof UiDialog> | null>(null)
/** The field a counterparty registered in the dialog goes to. */
const registeringFor = ref<'counterparty' | 'feeCounterparty'>('counterparty')

const accountOptions = computed(() =>
  tracked.value.map((account) => ({ value: account.id, label: account.name })),
)

const counterpartyOptions = computed(() =>
  (directory.counterparties.value ?? []).map((counterparty) => ({
    value: counterparty.id,
    label: counterparty.name,
  })),
)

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

async function submit() {
  if (kind.value === null) {
    message.value = { field: 'kind', text: 'Choose what you are recording.' }
    return
  }
  busy.value = true
  const result = await recordFlow(props.client, kind.value, entry, props.today)
  busy.value = false
  switch (result.kind) {
    case 'recorded':
      if (entry.account) rememberAccount(localStorage, entry.account)
      reset()
      status.value = statusText(result.transaction)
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

function createCounterparty(
  text: string,
  field: HTMLElement,
  into: 'counterparty' | 'feeCounterparty' = 'counterparty',
) {
  newName.value = text
  registeringFor.value = into
  void counterpartyDialog.value?.show(field)
}

function counterpartyRegistered(counterparty: CounterpartyRow) {
  directory.counterpartyRegistered(counterparty)
  entry[registeringFor.value] = counterparty.id
  counterpartyDialog.value?.close()
}

// "Charged by" starts with From's institution when it appears, and follows From while
// it still holds what was prefilled (ADR-0071, decision 8).
let prefilled: string | null = null
watch([feeEntered, () => entry.account], ([entered]) => {
  if (!entered) {
    entry.feeCounterparty = null
    prefilled = null
    return
  }
  if (entry.feeCounterparty === null || entry.feeCounterparty === prefilled) {
    prefilled = chargedBy(entry.account, tracked.value)
    entry.feeCounterparty = prefilled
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
        :message="fieldMessage('kind')"
      />
      <UiCombobox
        id="record-flow-account"
        v-model="entry.account"
        :label="transfer ? 'From' : 'Account'"
        :options="accountOptions"
        :message="fieldMessage('account')"
      />
      <UiCombobox
        v-if="transfer"
        id="record-flow-to"
        v-model="entry.to"
        label="To"
        :options="accountOptions"
        :message="fieldMessage('to')"
      />
      <UiCombobox
        v-else
        id="record-flow-from"
        v-model="entry.counterparty"
        :label="counterpartyLabel"
        :options="counterpartyOptions"
        create-label="New counterparty…"
        :message="fieldMessage('counterparty')"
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
      <template v-if="transfer">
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
          v-model="entry.feeCounterparty"
          label="Charged by"
          :options="counterpartyOptions"
          create-label="New counterparty…"
          :message="fieldMessage('feeCounterparty')"
          @create="
            (text: string, field: HTMLElement) => createCounterparty(text, field, 'feeCounterparty')
          "
        />
      </template>
      <UiField
        id="record-flow-note"
        v-model="entry.note"
        label="Note"
        type="text"
        autocomplete="off"
      />
      <UiErrorBox v-if="message && message.field === null">{{ message.text }}</UiErrorBox>
      <div class="actions">
        <UiButton variant="primary" size="lg" type="submit" :disabled="busy">Record</UiButton>
      </div>
      <UiStatusLine :text="status" />
    </form>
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
</style>
