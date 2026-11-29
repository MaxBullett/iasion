<script setup lang="ts">
// First setup (S-001): the first member's name, and the household's time zone,
// prefilled from the browser (ADR-0030). No styling of its own yet.
import { ref } from 'vue'
import type { ApiClient, MemberRef } from '../api/client'
import { runFirstSetup } from './setup'
import { browserTimeZone, timeZoneSuggestions } from './timeZone'

const props = defineProps<{ client: ApiClient }>()
const emit = defineEmits<{ done: [member: MemberRef]; reload: [] }>()

const memberName = ref('')
const timeZone = ref(browserTimeZone())
const suggestions = timeZoneSuggestions()
const error = ref<{ field: 'member_name' | 'time_zone' | 'form'; message: string } | null>(null)
const busy = ref(false)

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
  <section aria-labelledby="setup-heading">
    <h2 id="setup-heading">Set up the household</h2>
    <form @submit.prevent="submit">
      <p>
        <label for="setup-member-name">
          Your name
          <input
            id="setup-member-name"
            v-model="memberName"
            type="text"
            autocomplete="name"
            :aria-invalid="error?.field === 'member_name'"
            :aria-describedby="error?.field === 'member_name' ? 'setup-error' : undefined"
          />
        </label>
      </p>
      <p>
        <label for="setup-time-zone">
          Time zone
          <input
            id="setup-time-zone"
            v-model="timeZone"
            type="text"
            list="setup-time-zones"
            autocomplete="off"
            :aria-invalid="error?.field === 'time_zone'"
            :aria-describedby="error?.field === 'time_zone' ? 'setup-error' : undefined"
          />
        </label>
        <datalist id="setup-time-zones">
          <option v-for="zone in suggestions" :key="zone" :value="zone" />
        </datalist>
      </p>
      <p v-if="error" id="setup-error" role="alert">{{ error.message }}</p>
      <p>
        <button type="submit" :disabled="busy">Set up the household</button>
      </p>
    </form>
  </section>
</template>
