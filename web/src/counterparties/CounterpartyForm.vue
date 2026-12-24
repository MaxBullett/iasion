<script setup lang="ts">
// Registering a counterparty (S-002), in the counterparties section and in the "New
// institution" dialog of the account's institution picker (S-003). The kind is a toggle
// group with nothing chosen at first: a default nobody looks at stays wrong unnoticed.
// A picker that needs an institution fixes the kind and leaves the group out. A name a
// party has already is a warning the member can override (ADR-0048). A rejected value
// shows at its field; a failure of the whole request above the buttons. In a dialog,
// Cancel is always there and closes it.
import { computed, ref } from 'vue'
import type { ApiClient, CounterpartyKindName } from '../api/client'
import UiButton from '../ui/UiButton.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import UiField, { type FieldMessage } from '../ui/UiField.vue'
import UiToggleGroup from '../ui/UiToggleGroup.vue'
import {
  counterpartyKinds,
  kindHint,
  kindLabel,
  registerCounterparty,
  type CounterpartyRow,
} from './counterparties'

const props = defineProps<{
  client: ApiClient
  id: string
  /** The ID of the heading that names the form. */
  labelledby: string
  /** The kind every counterparty registered here has; the form does not ask for it. */
  kind?: CounterpartyKindName
  /** Shows Cancel at all times, for a dialog. */
  cancellable?: boolean
  /** What Cancel is called: "Back" in a detour, where it does not close the dialog. */
  cancelLabel?: string
  /** The name to start with, such as what was typed in a picker. */
  initialName?: string
}>()

const emit = defineEmits<{ registered: [counterparty: CounterpartyRow]; cancel: [] }>()

type Message =
  | { kind: 'same-name'; text: string }
  | { kind: 'invalid'; field: 'name' | 'kind'; text: string }
  | { kind: 'failed'; text: string }

const name = ref(props.initialName ?? '')
const chosenKind = ref<CounterpartyKindName | null>(null)
const message = ref<Message | null>(null)
const busy = ref(false)
const nameField = ref<InstanceType<typeof UiField> | null>(null)

const kindOptions = counterpartyKinds.map((value) => ({ value, label: kindLabel(value) }))

const nameMessage = computed<FieldMessage | null>(() => {
  const current = message.value
  if (current?.kind === 'same-name') return { level: 'attention', text: current.text }
  if (current?.kind === 'invalid' && current.field === 'name') {
    return { level: 'error', text: current.text }
  }
  return null
})

const kindMessage = computed<FieldMessage | null>(() => {
  const current = message.value
  if (current?.kind === 'invalid' && current.field === 'kind') {
    return { level: 'error', text: current.text }
  }
  return null
})

async function submit(despiteSameName: boolean) {
  busy.value = true
  const result = await registerCounterparty(props.client, {
    name: name.value,
    kind: props.kind ?? chosenKind.value,
    despiteSameName,
  })
  busy.value = false
  switch (result.kind) {
    case 'registered':
      name.value = ''
      chosenKind.value = null
      message.value = null
      emit('registered', result.counterparty)
      break
    case 'same-name':
      message.value = { kind: 'same-name', text: result.message }
      break
    case 'invalid':
      message.value = { kind: 'invalid', field: result.field, text: result.message }
      break
    case 'refused':
      message.value = { kind: 'failed', text: result.title }
      break
    case 'unreachable':
      message.value = { kind: 'failed', text: 'The server cannot be reached.' }
      break
  }
}

// Changing what the message is about clears it: it may no longer hold.
function changed() {
  message.value = null
}

// While the warning is up, the form's only way forward is to confirm it, so Enter
// means "Register anyway". Cancel is choosing another name, so it starts the name
// afresh and keeps the kind; in a dialog, Cancel closes it.
function cancel() {
  if (props.cancellable) {
    emit('cancel')
    return
  }
  message.value = null
  name.value = ''
  nameField.value?.focus()
}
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
      :message="nameMessage"
      @input="changed"
    />
    <UiToggleGroup
      v-if="!kind"
      :id="`${id}-kind`"
      v-model="chosenKind"
      label="Kind"
      :options="kindOptions"
      :hint="kindHint(chosenKind)"
      :message="kindMessage"
      @update:model-value="changed"
    />
    <UiErrorBox v-if="message?.kind === 'failed'">{{ message.text }}</UiErrorBox>
    <div class="actions">
      <UiButton variant="primary" size="lg" type="submit" :disabled="busy">
        {{ message?.kind === 'same-name' ? 'Register anyway' : 'Register' }}
      </UiButton>
      <UiButton
        v-if="cancellable || message?.kind === 'same-name'"
        size="lg"
        :disabled="busy && !cancellable"
        @click="cancel"
      >
        {{ cancelLabel ?? 'Cancel' }}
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
