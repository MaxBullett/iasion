<script setup lang="ts">
// The members, and adding one (S-001). A name a party has already is a warning the
// member can override (ADR-0048). No styling of its own yet.
import { onMounted, ref } from 'vue'
import type { ApiClient, MemberRef } from '../api/client'
import { addMember, loadMembers } from './members'

const props = defineProps<{ client: ApiClient }>()

const members = ref<MemberRef[]>([])
const loadError = ref<string | null>(null)
const name = ref('')
const message = ref<{ kind: 'same-name' | 'error'; text: string } | null>(null)
const busy = ref(false)
const nameInput = ref<HTMLInputElement | null>(null)

async function load() {
  const result = await loadMembers(props.client)
  if (result.kind === 'loaded') {
    members.value = result.members
    loadError.value = null
  } else {
    loadError.value = result.kind === 'refused' ? result.title : 'The server cannot be reached.'
  }
}

async function submit(despiteSameName: boolean) {
  busy.value = true
  const result = await addMember(props.client, { name: name.value, despiteSameName })
  busy.value = false
  switch (result.kind) {
    case 'added':
      members.value = [...members.value, result.member]
      name.value = ''
      message.value = null
      break
    case 'same-name':
      message.value = { kind: 'same-name', text: result.message }
      break
    case 'invalid':
      message.value = { kind: 'error', text: result.message }
      break
    case 'refused':
      message.value = { kind: 'error', text: result.title }
      break
    case 'unreachable':
      message.value = { kind: 'error', text: 'The server cannot be reached.' }
      break
  }
}

// While the warning is up, the form's only way forward is to confirm it, so Enter
// means "Add anyway". Cancel is choosing another name, so it starts the field afresh.
function cancelSameName() {
  message.value = null
  name.value = ''
  nameInput.value?.focus()
}

onMounted(load)
</script>

<template>
  <section aria-labelledby="members-heading">
    <h2 id="members-heading">Members</h2>
    <p v-if="loadError" role="alert">{{ loadError }}</p>
    <ul v-else aria-labelledby="members-heading">
      <li v-for="member in members" :key="member.id">{{ member.name }}</li>
    </ul>
    <form
      aria-labelledby="add-member-heading"
      @submit.prevent="submit(message?.kind === 'same-name')"
    >
      <h3 id="add-member-heading">Add a member</h3>
      <p>
        <label for="add-member-name">
          Name
          <input
            id="add-member-name"
            ref="nameInput"
            v-model="name"
            type="text"
            autocomplete="off"
            :aria-invalid="message?.kind === 'error'"
            :aria-describedby="message ? 'add-member-message' : undefined"
            @input="message = null"
          />
        </label>
      </p>
      <p v-if="message" id="add-member-message" role="alert">{{ message.text }}</p>
      <p>
        <template v-if="message?.kind === 'same-name'">
          <button type="submit" :disabled="busy">Add anyway</button>
          <button type="button" :disabled="busy" @click="cancelSameName">Cancel</button>
        </template>
        <button v-else type="submit" :disabled="busy">Add member</button>
      </p>
    </form>
  </section>
</template>
