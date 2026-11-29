<script setup lang="ts">
// The counterparties, and registering one (S-002). The kind is a toggle group with
// nothing chosen at first: a default nobody looks at stays wrong unnoticed. A name a
// party has already is a warning the member can override (ADR-0048). A rejected value
// shows at its field; a failure of the whole request above the buttons.
import { computed, onMounted, ref } from 'vue'
import type { ApiClient, CounterpartyKindName } from '../api/client'
import UiButton from '../ui/UiButton.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import UiField, { type FieldMessage } from '../ui/UiField.vue'
import UiToggleGroup from '../ui/UiToggleGroup.vue'
import {
  counterpartyKinds,
  kindLabel,
  loadCounterparties,
  registerCounterparty,
  type CounterpartyRow,
} from './counterparties'

const props = defineProps<{ client: ApiClient }>()

type Message =
  | { kind: 'same-name'; text: string }
  | { kind: 'invalid'; field: 'name' | 'kind'; text: string }
  | { kind: 'failed'; text: string }

const counterparties = ref<CounterpartyRow[] | null>(null)
const loadError = ref<string | null>(null)
const name = ref('')
const kind = ref<CounterpartyKindName | null>(null)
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

async function load() {
  const result = await loadCounterparties(props.client)
  if (result.kind === 'loaded') {
    counterparties.value = result.counterparties
    loadError.value = null
  } else {
    loadError.value = result.kind === 'refused' ? result.title : 'The server cannot be reached.'
  }
}

async function submit(despiteSameName: boolean) {
  busy.value = true
  const result = await registerCounterparty(props.client, {
    name: name.value,
    kind: kind.value,
    despiteSameName,
  })
  busy.value = false
  switch (result.kind) {
    case 'registered':
      counterparties.value = [...(counterparties.value ?? []), result.counterparty]
      name.value = ''
      kind.value = null
      message.value = null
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
// afresh and keeps the kind.
function cancelSameName() {
  message.value = null
  name.value = ''
  nameField.value?.focus()
}

onMounted(load)
</script>

<template>
  <section class="counterparties" aria-labelledby="counterparties-heading">
    <h2 id="counterparties-heading">Counterparties</h2>
    <UiErrorBox v-if="loadError">{{ loadError }}</UiErrorBox>
    <template v-else-if="counterparties">
      <p v-if="counterparties.length === 0" class="empty">No counterparties yet.</p>
      <ul v-else class="list" aria-labelledby="counterparties-heading">
        <li v-for="counterparty in counterparties" :key="counterparty.id" class="item">
          <span class="name">{{ counterparty.name }}</span>
          <span class="kind">{{ kindLabel(counterparty.kind) }}</span>
        </li>
      </ul>
    </template>
    <form
      class="form"
      aria-labelledby="register-counterparty-heading"
      @submit.prevent="submit(message?.kind === 'same-name')"
    >
      <h3 id="register-counterparty-heading">Register a counterparty</h3>
      <UiField
        id="register-counterparty-name"
        ref="nameField"
        v-model="name"
        label="Name"
        type="text"
        autocomplete="off"
        :message="nameMessage"
        @input="changed"
      />
      <UiToggleGroup
        id="register-counterparty-kind"
        v-model="kind"
        label="Kind"
        :options="kindOptions"
        :message="kindMessage"
        @update:model-value="changed"
      />
      <UiErrorBox v-if="message?.kind === 'failed'">{{ message.text }}</UiErrorBox>
      <div class="actions">
        <template v-if="message?.kind === 'same-name'">
          <UiButton variant="primary" size="lg" type="submit" :disabled="busy">
            Register anyway
          </UiButton>
          <UiButton size="lg" :disabled="busy" @click="cancelSameName">Cancel</UiButton>
        </template>
        <UiButton v-else variant="primary" size="lg" type="submit" :disabled="busy">
          Register
        </UiButton>
      </div>
    </form>
  </section>
</template>

<style scoped>
.counterparties {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.empty {
  color: var(--ink-2);
}

.list {
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.item {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--space-1) var(--space-3);
}

.kind {
  color: var(--ink-2);
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
}

.form {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  margin-block-start: var(--space-4);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
