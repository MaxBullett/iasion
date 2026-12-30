<script setup lang="ts">
// A field for an amount in the household's currency (S-017; docs/design/components.md,
// Field). Left, or saved from with Enter, it shows how the amount was read, as a date field
// does: "1,200.00" for "1.200". The refusals are the form's.
import type { Currency } from '../api/client'
import UiField, { type FieldMessage } from '../ui/UiField.vue'
import { settledAmount } from './amount'

const props = defineProps<{
  id: string
  label: string
  currency: Currency
  /** Takes a minus, as a balance does. Without it, one is left for the form to refuse. */
  signed?: boolean
  message?: FieldMessage | null
  hint?: string | null
}>()

const amount = defineModel<string>({ required: true })

function settle() {
  if (!props.signed && amount.value.trim().startsWith('-')) return
  amount.value = settledAmount(amount.value, props.currency)
}
</script>

<template>
  <UiField
    :id="id"
    v-model="amount"
    :label="label"
    type="text"
    inputmode="decimal"
    autocomplete="off"
    :suffix="currency.code"
    :hint="hint"
    :message="message"
    @blur="settle"
    @keydown.enter="settle"
  />
</template>
