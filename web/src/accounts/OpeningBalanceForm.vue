<script setup lang="ts">
// Recording an account's starting point (S-004), in the "Starting point" dialog. The
// entry form's two options (ADR-0015, decision 2): an existing account's balance at the
// end of a date, or a new account's opening day, which the backend records as EUR 0.00
// at the end of the day before. Both dates default to today (docs/design/patterns.md,
// Entering data). Whole cents and "not after today" are the backend's rules (ADR-0019,
// ADR-0030): the form does not validate in the browser, and a refusal shows at the
// field it is about; a failure of the whole request above the buttons.
import { ref, watch } from 'vue'
import type { ApiClient } from '../api/client'
import UiButton from '../ui/UiButton.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import UiField, { type FieldMessage } from '../ui/UiField.vue'
import UiToggleGroup from '../ui/UiToggleGroup.vue'
import { dayAfter, recordOpeningBalance, type AccountRow } from './accounts'

const props = defineProps<{
  client: ApiClient
  id: string
  /** The account whose starting point this is. */
  accountId: string
  /** Today in the household's time zone, `YYYY-MM-DD` (ADR-0030). */
  today: string
}>()

const emit = defineEmits<{ recorded: [account: AccountRow]; cancel: [] }>()

type StartingPoint = 'existing' | 'new'
type Field = 'balance' | 'date' | 'openedOn'

const startingPointOptions = [
  { value: 'existing', label: 'Existing account' },
  { value: 'new', label: 'New account' },
] as const satisfies readonly { value: StartingPoint; label: string }[]

const startingPoint = ref<StartingPoint>('existing')
const balance = ref('')
const date = ref(props.today)
const openedOn = ref(props.today)
const message = ref<{ field: Field | null; text: string } | null>(null)
const busy = ref(false)

function fieldMessage(field: Field): FieldMessage | null {
  return message.value?.field === field ? { level: 'error', text: message.value.text } : null
}

async function submit() {
  busy.value = true
  const result = await recordOpeningBalance(
    props.client,
    props.accountId,
    startingPoint.value === 'existing'
      ? { startingPoint: 'existing', date: date.value, balance: balance.value }
      : { startingPoint: 'new', openedOn: openedOn.value },
  )
  busy.value = false
  switch (result.kind) {
    case 'recorded':
      emit('recorded', result.account)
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

// Changing what was entered clears what was said about it: it may no longer hold.
watch([startingPoint, balance, date, openedOn], () => {
  message.value = null
})
</script>

<template>
  <form class="form" aria-label="Record starting point" novalidate @submit.prevent="submit">
    <UiToggleGroup
      :id="`${id}-starting-point`"
      v-model="startingPoint"
      label="Account"
      :options="startingPointOptions"
    />
    <template v-if="startingPoint === 'existing'">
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
      <UiField
        :id="`${id}-date`"
        v-model="date"
        label="At the end of"
        type="date"
        :max="today"
        :message="fieldMessage('date')"
      />
    </template>
    <UiField
      v-else
      :id="`${id}-opened-on`"
      v-model="openedOn"
      label="Opened on"
      type="date"
      :max="dayAfter(today)"
      :message="fieldMessage('openedOn')"
    />
    <UiErrorBox v-if="message && message.field === null">{{ message.text }}</UiErrorBox>
    <div class="actions">
      <UiButton variant="primary" size="lg" type="submit" :disabled="busy">Record</UiButton>
      <UiButton size="lg" @click="emit('cancel')">Cancel</UiButton>
    </div>
  </form>
</template>

<style scoped>
.form {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
