<script setup lang="ts">
// First setup (S-001): the first member's name, and the household's time zone,
// prefilled from the browser (ADR-0030). A rejected value shows at its field; a failure
// of the whole request shows above the button (docs/design/patterns.md, Validation).
import { ref } from 'vue'
import type { ApiClient, MemberRef } from '../api/client'
import UiActions from '../ui/UiActions.vue'
import UiButton from '../ui/UiButton.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import UiField, { type FieldMessage } from '../ui/UiField.vue'
import { runFirstSetup } from './setup'
import { browserTimeZone, timeZoneSuggestions } from './timeZone'

const props = defineProps<{ client: ApiClient }>()
const emit = defineEmits<{ done: [member: MemberRef]; reload: [] }>()

const memberName = ref('')
const timeZone = ref(browserTimeZone())
const suggestions = timeZoneSuggestions()
const error = ref<{
  field: 'member_name' | 'time_zone' | 'currency' | 'form'
  message: string
} | null>(null)
const busy = ref(false)

function fieldMessage(field: 'member_name' | 'time_zone'): FieldMessage | null {
  return error.value?.field === field ? { level: 'error', text: error.value.message } : null
}

async function submit() {
  busy.value = true
  const result = await runFirstSetup(props.client, {
    memberName: memberName.value,
    timeZone: timeZone.value,
  })
  busy.value = false
  switch (result.kind) {
    case 'done':
      error.value = null
      emit('done', result.member)
      break
    case 'invalid':
      error.value = { field: result.field, message: result.message }
      break
    case 'household-exists':
      emit('reload')
      break
    case 'refused':
      error.value = { field: 'form', message: result.title }
      break
    case 'unreachable':
      error.value = { field: 'form', message: 'The server cannot be reached.' }
      break
  }
}
</script>

<template>
  <section class="setup" aria-labelledby="setup-heading">
    <h2 id="setup-heading">Set up the household</h2>
    <form class="form" @submit.prevent="submit">
      <UiField
        id="setup-member-name"
        v-model="memberName"
        label="Your name"
        type="text"
        autocomplete="name"
        :message="fieldMessage('member_name')"
      />
      <UiField
        id="setup-time-zone"
        v-model="timeZone"
        label="Time zone"
        type="text"
        list="setup-time-zones"
        autocomplete="off"
        :message="fieldMessage('time_zone')"
      />
      <datalist id="setup-time-zones">
        <option v-for="zone in suggestions" :key="zone" :value="zone" />
      </datalist>
      <UiErrorBox v-if="error?.field === 'form'">{{ error.message }}</UiErrorBox>
      <UiActions>
        <UiButton variant="primary" size="lg" type="submit" :disabled="busy">
          Set up the household
        </UiButton>
      </UiActions>
    </form>
  </section>
</template>

<style scoped>
.setup {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.form {
  display: flex;
  flex-direction: column;
  /* Each control keeps a line for its message; that line does the rest (ADR-0062,
     ADR-0063). */
  gap: var(--space-3);
  max-inline-size: 22.5rem;
}
</style>
