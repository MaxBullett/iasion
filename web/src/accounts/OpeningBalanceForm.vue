<script setup lang="ts">
// Recording an account's starting point later (S-004), in the "Starting point" dialog:
// from a day, the first day tracked, with the balance at its start (ADR-0069). There is
// one way to start, so no question: "Later" is Cancel. The form does not validate in the
// browser beyond a first day and a balance it can read; a refusal shows at the field it
// is about, a failure of the whole request above the buttons.
import { reactive, ref, watch } from 'vue'
import type { ApiClient, Currency } from '../api/client'
import { wholeAmount } from '../household/currency'
import UiActions from '../ui/UiActions.vue'
import UiButton from '../ui/UiButton.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import {
  recordOpeningBalance,
  startTracking,
  type AccountRow,
  type StartingPointField,
  type StartTrackingEntry,
} from './accounts'
import StartTracking from './StartTracking.vue'
import { dateLabel } from '../ui/readDate'

const props = defineProps<{
  client: ApiClient
  id: string
  /** The account whose starting point this is. */
  accountId: string
  /** Today in the household's time zone, `YYYY-MM-DD` (ADR-0030). */
  today: string
  /** What the household counts in (S-017). */
  currency: Currency
}>()

const emit = defineEmits<{ recorded: [account: AccountRow]; cancel: [] }>()

type Field = 'startTracking' | StartingPointField

const entry = reactive<StartTrackingEntry>({
  answer: 'from-day',
  firstDay: dateLabel(props.today),
  balance: wholeAmount('0', props.currency),
})
const message = ref<{ field: Field | null; text: string } | null>(null)
const busy = ref(false)

async function submit() {
  const form = startTracking(entry, props.today)
  if (form === null || form === 'later') {
    message.value = { field: 'startTracking', text: 'Choose when to start tracking.' }
    return
  }
  if ('kind' in form) {
    message.value = { field: form.field, text: form.message }
    return
  }
  busy.value = true
  const result = await recordOpeningBalance(props.client, props.accountId, form, props.currency)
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
watch(entry, () => {
  message.value = null
})
</script>

<template>
  <form class="form" aria-label="Record starting point" novalidate @submit.prevent="submit">
    <StartTracking
      :id="id"
      v-model:answer="entry.answer"
      v-model:first-day="entry.firstDay"
      v-model:balance="entry.balance"
      :today="today"
      :currency="currency"
      :message="message && message.field ? { field: message.field, text: message.text } : null"
    />
    <UiErrorBox v-if="message && message.field === null">{{ message.text }}</UiErrorBox>
    <UiActions>
      <UiButton size="lg" @click="emit('cancel')">Cancel</UiButton>
      <UiButton variant="primary" size="lg" type="submit" :disabled="busy">Record</UiButton>
    </UiActions>
  </form>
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
