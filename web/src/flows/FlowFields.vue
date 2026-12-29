<script setup lang="ts">
// The fields of a flow (S-005 to S-007), as recording and correcting it share them
// (S-008, ADR-0075, decision 5): the "Recording" toggle, Money in or Money out, each with
// help text once chosen (ADR-0060, ADR-0072), and once chosen that kind's fields
// (ADR-0073). Money in comes from a counterparty, "From"; money out goes to "To", a
// counterparty or another of the household's accounts, in two groups. Money out asks for
// a fee, with "Charged by" once a fee is entered: institutions only, prefilled with the
// account's institution (ADR-0072, decisions 9 and 10). "When" takes a date or a period
// (ADR-0064). The pickers ask the parent to create a party that is missing.
import { computed, watch } from 'vue'
import type { AccountRow } from '../accounts/accounts'
import type { Currency } from '../api/client'
import { usePartyDirectory } from '../household/directory'
import UiCombobox from '../ui/UiCombobox.vue'
import UiDateField from '../ui/UiDateField.vue'
import UiField, { type FieldMessage } from '../ui/UiField.vue'
import UiToggleGroup from '../ui/UiToggleGroup.vue'
import {
  chargedByOptions,
  endpointOf,
  endpointValue,
  fromOptions,
  kindHint,
  prefilledChargedBy,
  switchKind,
  toOptions,
  type FlowEntry,
  type FlowField,
  type FlowKind,
} from './flows'

const props = defineProps<{
  id: string
  /** Today in the household's time zone, `YYYY-MM-DD` (ADR-0030). */
  today: string
  /** What the household counts in (S-017). */
  currency: Currency
  /** The accounts with a starting point. */
  tracked: AccountRow[]
  message: { field: FlowField | null; text: string } | null
  /** Who charged the recorded fee, to start "Charged by" with again if it is retyped. */
  recordedChargedBy?: string | null
}>()

defineEmits<{
  createCounterparty: [text: string, field: HTMLElement]
  createInstitution: [text: string, field: HTMLElement]
}>()

const kind = defineModel<FlowKind | null>('kind', { required: true })
const entry = defineModel<FlowEntry>('entry', { required: true })

const directory = usePartyDirectory()
const kindOptions = [
  { value: 'money_in', label: 'Money in' },
  { value: 'money_out', label: 'Money out' },
] as const
const moneyOut = computed(() => kind.value === 'money_out')
/** "Charged by" is asked once a fee is entered (ADR-0072, decision 9). */
const feeEntered = computed(() => moneyOut.value && entry.value.fee.trim() !== '')
/** The other side: where money in comes from, or where money out goes. */
const otherLabel = computed(() => (moneyOut.value ? 'To' : 'From'))

const accountOptions = computed(() =>
  props.tracked.map((account) => ({ value: account.id, label: account.name })),
)

const counterparties = computed(() => directory.counterparties.value ?? [])

/** From, counterparties only, for money in; To, with the accounts, for money out. */
const otherOptions = computed(() =>
  moneyOut.value
    ? toOptions(counterparties.value, props.tracked)
    : fromOptions(counterparties.value),
)

/** The other side as the combobox holds it. */
const other = computed<string | null>({
  get: () => endpointValue(entry.value.other),
  set: (value) => {
    entry.value.other = endpointOf(value)
  },
})

const institutionOptions = computed(() => chargedByOptions(counterparties.value))

function fieldMessage(field: FlowField): FieldMessage | null {
  return props.message?.field === field ? { level: 'error', text: props.message.text } : null
}

// What both kinds share is kept when the choice changes, but not an account as money
// in's From (ADR-0060, decision 2).
watch(kind, (chosen) => {
  if (chosen) Object.assign(entry.value, switchKind({ ...entry.value }, chosen))
})

// "Charged by" starts with the account's institution when it appears, and follows the
// account while it still holds what was prefilled (ADR-0072, decision 9).
let prefilled: string | null = null
watch([feeEntered, () => entry.value.account], ([entered]) => {
  if (!entered) {
    entry.value.chargedBy = null
    prefilled = null
    return
  }
  if (entry.value.chargedBy === null || entry.value.chargedBy === prefilled) {
    prefilled = props.recordedChargedBy ?? prefilledChargedBy(entry.value.account, props.tracked)
    entry.value.chargedBy = prefilled
  }
})
</script>

<template>
  <UiToggleGroup
    :id="`${id}-kind`"
    v-model="kind"
    label="Recording"
    :options="kindOptions"
    :hint="kindHint"
    :message="fieldMessage('kind')"
  />
  <template v-if="kind">
    <UiCombobox
      :id="`${id}-account`"
      v-model="entry.account"
      label="Account"
      :options="accountOptions"
      :message="fieldMessage('account')"
    />
    <UiCombobox
      :id="`${id}-from`"
      v-model="other"
      :label="otherLabel"
      :options="otherOptions"
      create-label="New counterparty…"
      create-group="Counterparties"
      :message="fieldMessage('other')"
      @create="(text, field) => $emit('createCounterparty', text, field)"
    />
    <UiDateField
      :id="`${id}-date`"
      v-model="entry.date"
      label="When"
      mode="interval"
      :today="today"
      :message="fieldMessage('date')"
    />
    <UiField
      :id="`${id}-amount`"
      v-model="entry.amount"
      label="Amount"
      type="text"
      inputmode="decimal"
      autocomplete="off"
      :suffix="currency.code"
      :message="fieldMessage('amount')"
    />
    <template v-if="moneyOut">
      <UiField
        :id="`${id}-fee`"
        v-model="entry.fee"
        label="Fee"
        type="text"
        inputmode="decimal"
        autocomplete="off"
        :suffix="currency.code"
        :message="fieldMessage('fee')"
      />
      <UiCombobox
        v-if="feeEntered"
        :id="`${id}-charged-by`"
        v-model="entry.chargedBy"
        label="Charged by"
        :options="institutionOptions"
        create-label="New institution…"
        :message="fieldMessage('chargedBy')"
        @create="(text, field) => $emit('createInstitution', text, field)"
      />
    </template>
    <UiField :id="`${id}-note`" v-model="entry.note" label="Note" type="text" autocomplete="off" />
  </template>
</template>
