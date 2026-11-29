<script setup lang="ts">
// The members, and adding one (S-001). A name a party has already is a warning the
// member can override (ADR-0048): a warned value (docs/design/patterns.md, Validation).
// A rejected name shows at the field; a failure of the whole request above the buttons.
import { computed, onMounted, ref } from 'vue'
import type { ApiClient, MemberRef } from '../api/client'
import UiButton from '../ui/UiButton.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import UiField, { type FieldMessage } from '../ui/UiField.vue'
import { addMember, loadMembers } from './members'

const props = defineProps<{ client: ApiClient }>()

const members = ref<MemberRef[]>([])
const loadError = ref<string | null>(null)
const name = ref('')
const message = ref<{ kind: 'same-name' | 'invalid' | 'failed'; text: string } | null>(null)
const busy = ref(false)
const nameField = ref<InstanceType<typeof UiField> | null>(null)

const fieldMessage = computed<FieldMessage | null>(() => {
  switch (message.value?.kind) {
    case 'same-name':
      return { level: 'attention', text: message.value.text }
    case 'invalid':
      return { level: 'error', text: message.value.text }
    default:
      return null
  }
})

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
      message.value = { kind: 'invalid', text: result.message }
      break
    case 'refused':
      message.value = { kind: 'failed', text: result.title }
      break
    case 'unreachable':
      message.value = { kind: 'failed', text: 'The server cannot be reached.' }
      break
  }
}

// While the warning is up, the form's only way forward is to confirm it, so Enter
// means "Add anyway". Cancel is choosing another name, so it starts the field afresh.
function cancelSameName() {
  message.value = null
  name.value = ''
  nameField.value?.focus()
}

onMounted(load)
</script>

<template>
  <section class="members" aria-labelledby="members-heading">
    <h2 id="members-heading">Members</h2>
    <UiErrorBox v-if="loadError">{{ loadError }}</UiErrorBox>
    <ul v-else aria-labelledby="members-heading">
      <li v-for="member in members" :key="member.id">{{ member.name }}</li>
    </ul>
    <form
      class="form"
      aria-labelledby="add-member-heading"
      @submit.prevent="submit(message?.kind === 'same-name')"
    >
      <h3 id="add-member-heading">Add a member</h3>
      <UiField
        id="add-member-name"
        ref="nameField"
        v-model="name"
        label="Name"
        type="text"
        autocomplete="off"
        :message="fieldMessage"
        @input="message = null"
      />
      <UiErrorBox v-if="message?.kind === 'failed'">{{ message.text }}</UiErrorBox>
      <div class="actions">
        <template v-if="message?.kind === 'same-name'">
          <UiButton variant="primary" size="lg" type="submit" :disabled="busy">
            Add anyway
          </UiButton>
          <UiButton size="lg" :disabled="busy" @click="cancelSameName">Cancel</UiButton>
        </template>
        <UiButton v-else variant="primary" size="lg" type="submit" :disabled="busy">
          Add member
        </UiButton>
      </div>
    </form>
  </section>
</template>

<style scoped>
.members {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.form {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  max-inline-size: 22.5rem;
  margin-block-start: var(--space-4);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
