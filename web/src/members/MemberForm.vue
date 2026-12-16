<script setup lang="ts">
// Adding a member (S-001), in the members section and in the "New member" dialog of a
// picker (S-003). A name a party has already is a warning the member can override
// (ADR-0048): a warned value (docs/design/patterns.md, Validation). A rejected name
// shows at the field; a failure of the whole request above the buttons. In a dialog,
// Cancel is always there and closes it.
import { computed, ref } from 'vue'
import type { ApiClient, MemberRef } from '../api/client'
import UiButton from '../ui/UiButton.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import UiField, { type FieldMessage } from '../ui/UiField.vue'
import { addMember } from './members'

const props = defineProps<{
  client: ApiClient
  id: string
  /** The ID of the heading that names the form. */
  labelledby: string
  submitLabel: string
  /** Shows Cancel at all times, for a dialog. */
  cancellable?: boolean
  /** The name to start with, such as what was typed in a picker. */
  initialName?: string
}>()

const emit = defineEmits<{ added: [member: MemberRef]; cancel: [] }>()

const name = ref(props.initialName ?? '')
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

async function submit(despiteSameName: boolean) {
  busy.value = true
  const result = await addMember(props.client, { name: name.value, despiteSameName })
  busy.value = false
  switch (result.kind) {
    case 'added':
      name.value = ''
      message.value = null
      emit('added', result.member)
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
// means "Add anyway". Cancel is choosing another name, so it starts the field afresh;
// in a dialog, Cancel closes it.
function cancel() {
  if (props.cancellable) {
    emit('cancel')
    return
  }
  message.value = null
  name.value = ''
  nameField.value?.focus()
}

defineExpose({ focus: () => nameField.value?.focus() })
</script>

<template>
  <form
    class="form"
    :aria-labelledby="labelledby"
    @submit.prevent="submit(message?.kind === 'same-name')"
  >
    <slot />
    <UiField
      :id="`${id}-name`"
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
      <UiButton variant="primary" size="lg" type="submit" :disabled="busy">
        {{ message?.kind === 'same-name' ? 'Add anyway' : submitLabel }}
      </UiButton>
      <UiButton
        v-if="cancellable || message?.kind === 'same-name'"
        size="lg"
        :disabled="busy && !cancellable"
        @click="cancel"
      >
        Cancel
      </UiButton>
    </div>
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

/* A heading passed in sits a little apart from the first control. */
.form > :slotted(h3) {
  margin-block-end: var(--space-2);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
