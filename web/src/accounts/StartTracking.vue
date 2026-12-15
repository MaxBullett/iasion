<script setup lang="ts">
// "Start tracking" (S-004, ADR-0015, decision 2): from the account's opening day, which
// starts at EUR 0.00, from a balance at the end of a day, or, while registering, later.
// No answer is chosen in advance: there is no reason to guess. Each answer asks only
// what it needs, and says in a hint what it means. Dates are date fields (ADR-0057)
// starting on today (docs/design/patterns.md, Entering data); "Opened on" reads up to
// tomorrow, since the day before it is at most today (ADR-0015). Whole cents and "not
// after today" are the backend's rules (ADR-0019, ADR-0030), shown at the field.
import { computed } from 'vue'
import UiDateField from '../ui/UiDateField.vue'
import UiField, { type FieldMessage } from '../ui/UiField.vue'
import UiToggleGroup from '../ui/UiToggleGroup.vue'
import { dayAfter, type StartingPointField, type StartTrackingAnswer } from './accounts'

const props = defineProps<{
  id: string
  /** Today in the household's time zone, `YYYY-MM-DD` (ADR-0030). */
  today: string
  /** Offers "Later": while registering. In a dialog, closing it is later. */
  later?: boolean
  message?: { field: 'startTracking' | StartingPointField; text: string } | null
}>()

const answer = defineModel<StartTrackingAnswer | null>('answer', { required: true })
const balance = defineModel<string>('balance', { required: true })
const date = defineModel<string>('date', { required: true })
const openedOn = defineModel<string>('openedOn', { required: true })

const hints: Record<StartTrackingAnswer, string> = {
  'opening-day': 'Starts at EUR 0.00. You add every transaction since it opened.',
  balance: 'Starts at its balance at the end of a day. Transactions before then are left out.',
  later: 'It shows no starting point until you record one.',
}

const options = computed(() => [
  { value: 'opening-day' as const, label: 'From its opening day' },
  { value: 'balance' as const, label: 'From a balance' },
  ...(props.later ? [{ value: 'later' as const, label: 'Later' }] : []),
])

function fieldMessage(field: 'startTracking' | StartingPointField): FieldMessage | null {
  return props.message?.field === field ? { level: 'error', text: props.message.text } : null
}
</script>

<template>
  <UiToggleGroup
    :id="`${id}-start-tracking`"
    v-model="answer"
    label="Start tracking"
    :options="options"
    :hint="answer ? hints[answer] : null"
    :message="fieldMessage('startTracking')"
  />
  <template v-if="answer === 'balance'">
    <UiField
      :id="`${id}-balance`"
      v-model="balance"
      label="Balance"
      type="text"
      inputmode="decimal"
      autocomplete="off"
      suffix="EUR"
      :message="fieldMessage('balance')"
    />
    <UiDateField
      :id="`${id}-date`"
      v-model="date"
      label="At the end of"
      :today="today"
      :message="fieldMessage('date')"
    />
  </template>
  <UiDateField
    v-else-if="answer === 'opening-day'"
    :id="`${id}-opened-on`"
    v-model="openedOn"
    label="Opened on"
    :today="today"
    :latest="dayAfter(today)"
    :message="fieldMessage('openedOn')"
  />
</template>
