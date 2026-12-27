<script setup lang="ts">
// A field (docs/design/components.md, Field): one value, its label above and at most one
// message below, at one of the three validation levels the backend decides
// (docs/design/patterns.md, Validation), in a line kept for it whether there is one or
// not, so nothing below moves when it appears (ADR-0062). Attributes such as type, autocomplete and list
// go to the input. An amount field names its unit once, as a suffix, and right-aligns
// its figures (docs/design/patterns.md, Entering data). While it holds something, a
// button at its end empties it (ADR-0075, decision 21). Tab goes past that button: with
// the keyboard, the text is selected and deleted, and typing on to the next field takes
// one key.
import { ref } from 'vue'
import UiClearButton from './UiClearButton.vue'
import UiValidationIcon from './UiValidationIcon.vue'

export interface FieldMessage {
  level: 'error' | 'attention' | 'info'
  text: string
}

defineOptions({ inheritAttrs: false })

const props = defineProps<{
  id: string
  label: string
  message?: FieldMessage | null
  /** The unit of an amount, shown after the input: "EUR". */
  suffix?: string
  /** Shown in the message line while there is no message: "0.00 for a new account". */
  hint?: string | null
}>()

const value = defineModel<string>({ required: true })
const input = ref<HTMLInputElement | null>(null)
const labelId = `${props.id}-label`
const suffixId = `${props.id}-suffix`
const messageId = `${props.id}-message`
const hintId = `${props.id}-hint`

function clear() {
  value.value = ''
  input.value?.focus()
}

defineExpose({
  focus: () => input.value?.focus(),
})
</script>

<template>
  <div class="field" :class="message?.level">
    <div class="labelled">
      <label :id="labelId" class="label-text" :for="id">{{ label }}</label>
      <div class="control">
        <span class="entry">
          <input
            :id="id"
            ref="input"
            v-model="value"
            class="input"
            :class="{ amount: suffix }"
            v-bind="$attrs"
            :aria-labelledby="suffix ? `${labelId} ${suffixId}` : undefined"
            :aria-invalid="message?.level === 'error'"
            :aria-describedby="message ? messageId : hint ? hintId : undefined"
          />
          <UiClearButton v-if="value" class="clear" tabindex="-1" :label="label" @click="clear" />
        </span>
        <span v-if="suffix" :id="suffixId" class="suffix">{{ suffix }}</span>
      </div>
    </div>
    <div class="slot">
      <p v-if="message" :id="messageId" class="message" role="alert">
        <UiValidationIcon :level="message.level" />
        <span>{{ message.text }}</span>
      </p>
      <p v-else-if="hint" :id="hintId" class="hint">{{ hint }}</p>
    </div>
  </div>
</template>

<style scoped>
/* The line kept for the message, said or not, space-1 under the control (ADR-0062, ADR-0063). */
.slot {
  min-block-size: var(--message-line);
}
.field {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.labelled {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.label-text {
  font-weight: var(--body-strong-weight);
}

.input {
  min-block-size: var(--control-lg);
  /* Room for the button that empties it, there or not, so the text never moves, and
     space-2 before it: an amount ends right there. */
  padding: 0 calc(var(--control-sm) + 2 * var(--space-2)) 0 var(--space-3);
  border: 1px solid var(--control);
  border-radius: var(--radius-md);
  background: var(--bg);
  color: var(--ink);
  font-weight: var(--label-weight);
  font-variant-numeric: tabular-nums;
}

.control {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.entry {
  position: relative;
  display: flex;
  flex: 1 1 auto;
  min-inline-size: 0;
}

.input {
  flex: 1 1 auto;
  min-inline-size: 0;
}

/* In line with a combobox's. */
.clear {
  position: absolute;
  inset-inline-end: calc(var(--space-2) + 1px);
  inset-block: 0;
  margin-block: auto;
}

.amount {
  text-align: end;
}

.suffix {
  color: var(--ink-2);
  font-weight: var(--label-weight);
}

.error .input {
  border: 2px solid var(--error);
  padding: 0 calc(var(--control-sm) + 2 * var(--space-2) - 1px) 0 calc(var(--space-3) - 1px);
}

.message {
  display: flex;
  align-items: flex-start;
  gap: var(--space-2);
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
}

.hint {
  color: var(--ink-2);
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
}

.error .message {
  color: var(--error);
}

.attention .message {
  color: var(--attention);
}

.info .message {
  color: var(--info);
}
</style>
