<script setup lang="ts">
// "Start tracking" (S-004, ADR-0069): from a day, the first day tracked, with the
// balance at its start, zero for a new account; or later. The question is asked only
// where both answers are open: while registering, with none chosen in advance, as there is
// no reason to guess, and when correcting a starting point nothing depends on yet
// (ADR-0075, decision 4). Otherwise the fields show with what starting means above them.
// The first day is a date field (ADR-0057) starting on today (docs/design/patterns.md,
// Entering data), up to today: tracking starts today at the latest (ADR-0069, decision
// 4). How many decimals and "not after today" are the backend's rules (ADR-0019, ADR-0030),
// shown at the field.
import { computed } from 'vue'
import type { Currency } from '../api/client'
import { wholeAmount } from '../household/currency'
import UiDateField from '../ui/UiDateField.vue'
import UiField, { type FieldMessage } from '../ui/UiField.vue'
import UiToggleGroup from '../ui/UiToggleGroup.vue'
import type { StartingPointField, StartTrackingAnswer } from './accounts'

const props = defineProps<{
  id: string
  /** Today in the household's time zone, `YYYY-MM-DD` (ADR-0030). */
  today: string
  /** What the household counts in (S-017). */
  currency: Currency
  /** Asks "Start tracking", offering "Later". */
  later?: boolean
  message?: { field: 'startTracking' | StartingPointField; text: string } | null
}>()

const answer = defineModel<StartTrackingAnswer | null>('answer', { required: true })
const firstDay = defineModel<string>('firstDay', { required: true })
const balance = defineModel<string>('balance', { required: true })

const hints: Record<StartTrackingAnswer, string> = {
  'from-day':
    'Starts at its balance at the start of the first day. Earlier transactions are left out.',
  later: 'It shows no starting point until you record one.',
}

const options = [
  { value: 'from-day' as const, label: 'From a day' },
  { value: 'later' as const, label: 'Later' },
]

/** The fields show once "From a day" is chosen, and always when there is no question. */
const fromDay = computed(() => !props.later || answer.value === 'from-day')

function fieldMessage(field: 'startTracking' | StartingPointField): FieldMessage | null {
  return props.message?.field === field ? { level: 'error', text: props.message.text } : null
}
</script>

<template>
  <UiToggleGroup
    v-if="later"
    :id="`${id}-start-tracking`"
    v-model="answer"
    label="Start tracking"
    :options="options"
    :hint="(option) => hints[option]"
    :message="fieldMessage('startTracking')"
  />
  <p v-else class="lead">{{ hints['from-day'] }}</p>
  <template v-if="fromDay">
    <UiDateField
      :id="`${id}-first-day`"
      v-model="firstDay"
      label="First day"
      :today="today"
      :message="fieldMessage('firstDay')"
    />
    <UiField
      :id="`${id}-balance`"
      v-model="balance"
      label="Balance at its start"
      type="text"
      inputmode="decimal"
      autocomplete="off"
      :suffix="currency.code"
      :hint="`${wholeAmount('0', currency)} for a new account`"
      :message="fieldMessage('balance')"
    />
  </template>
</template>

<style scoped>
.lead {
  color: var(--ink-2);
}
</style>
