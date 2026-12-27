<script setup lang="ts" generic="T extends string">
// A toggle group (docs/design/components.md, Toggle group): picks one value of a few
// fixed ones, all visible, for a field that needs one. Radios in a radio group, so the
// browser gives arrow keys and screen readers their usual meaning; the radio covers its
// option, invisible, so a click anywhere on the option is a click on it. Like a field,
// its label sits above and at most one message below (docs/design/patterns.md,
// Validation), after the help text, if the chosen option needs one (docs/design/
// components.md, Field). The room for the help text is that of the longest one at this
// width, so choosing moves nothing (ADR-0075, decision 20). Joined segments of one width in a row; stacked when its
// container is narrow.
import { computed } from 'vue'
import type { FieldMessage } from './UiField.vue'
import UiValidationIcon from './UiValidationIcon.vue'

const props = defineProps<{
  id: string
  label: string
  options: readonly { value: T; label: string }[]
  message?: FieldMessage | null
  /** Help text: what an option means, said once it is chosen. */
  hint?: (value: T) => string | null
}>()

const value = defineModel<T | null>({ required: true })
const labelId = computed(() => `${props.id}-label`)
const messageId = computed(() => `${props.id}-message`)
const hintId = computed(() => `${props.id}-hint`)
const hints = computed(() =>
  props.options.flatMap(({ value: option }) => {
    const text = props.hint?.(option)
    return text ? [{ option, text }] : []
  }),
)
const chosenHint = computed(
  () => hints.value.find(({ option }) => option === value.value)?.text ?? null,
)
const describedBy = computed(
  () =>
    [chosenHint.value ? hintId.value : null, props.message ? messageId.value : null]
      .filter((id) => id !== null)
      .join(' ') || undefined,
)
</script>

<template>
  <div class="toggle-group" :class="message?.level">
    <span :id="labelId" class="label-text">{{ label }}</span>
    <div
      class="options"
      role="radiogroup"
      :aria-labelledby="labelId"
      :aria-invalid="message?.level === 'error'"
      :aria-describedby="describedBy"
    >
      <label
        v-for="option in options"
        :key="option.value"
        class="option"
        :for="`${id}-${option.value}`"
      >
        <input
          :id="`${id}-${option.value}`"
          v-model="value"
          class="input"
          type="radio"
          :name="id"
          :value="option.value"
        />
        <span>{{ option.label }}</span>
      </label>
    </div>
    <div class="slot">
      <span v-for="{ option, text } in hints" :key="option" class="room" :data-text="text" />
      <p v-if="chosenHint" :id="hintId" class="hint">{{ chosenHint }}</p>
      <p v-if="message" :id="messageId" class="message" :class="{ below: chosenHint }" role="alert">
        <UiValidationIcon :level="message.level" />
        <span>{{ message.text }}</span>
      </p>
    </div>
  </div>
</template>

<style scoped>
/* The line kept for the help text and the message, said or not, space-1 under the
   options; the two space-1 apart within it (ADR-0062, ADR-0063). All help texts share one
   cell, which is as tall as the longest; a message takes it while none is said. */
.slot {
  display: grid;
  align-content: start;
  row-gap: var(--space-1);
  min-block-size: var(--message-line);
  margin-block-start: var(--space-1);
}
.toggle-group {
  display: flex;
  flex-direction: column;
  container-type: inline-size;
}

.label-text {
  margin-block-end: var(--space-2);
  font-weight: var(--body-strong-weight);
}

/* Joined segments of one width in a row; stacked, apart, in a narrow container. */
.options {
  display: grid;
  grid-auto-columns: 1fr;
  grid-auto-flow: column;
}

.option {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  min-block-size: var(--control-lg);
  padding: 0 var(--space-3);
  border: 1px solid var(--control);
  background: var(--bg);
  color: var(--ink);
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
  white-space: nowrap;
  cursor: pointer;
}

.option + .option {
  margin-inline-start: -1px;
}

.option:first-child {
  border-start-start-radius: var(--radius-md);
  border-end-start-radius: var(--radius-md);
}

.option:last-child {
  border-start-end-radius: var(--radius-md);
  border-end-end-radius: var(--radius-md);
}

.error .options {
  border-radius: var(--radius-md);
  outline: 2px solid var(--error);
}

@container (width < 34rem) {
  .options {
    grid-auto-flow: row;
    gap: var(--space-2);
  }

  .option {
    justify-content: flex-start;
    padding: 0 var(--space-4);
    border-radius: var(--radius-md);
    font-size: var(--body-size);
    line-height: var(--body-line);
  }

  .option + .option {
    margin-inline-start: 0;
  }

  .error .options {
    outline: none;
  }

  .error .option:not(:has(.input:checked)) {
    border: 2px solid var(--error);
    padding: 0 calc(var(--space-4) - 1px);
  }
}

/* One step up from the option's fill. */
.option:hover {
  background: var(--surface);
}

.option:has(.input:checked) {
  z-index: 1;
  border-color: var(--ink);
  background: var(--ink);
  color: var(--bg);
}

.option:has(.input:focus-visible) {
  z-index: 2;
  outline: 2px solid var(--focus);
  outline-offset: 2px;
}

.input {
  position: absolute;
  inset: 0;
  inline-size: 100%;
  block-size: 100%;
  margin: 0;
  opacity: 0;
  cursor: pointer;
}

/* The radio draws no ring of its own; its option does. */
.input:focus-visible {
  outline: none;
}

.room,
.hint,
.message {
  grid-area: 1 / 1;
}

.message.below {
  grid-row: 2;
}

/* Takes a help text's room without saying it to anyone: the words are not in the page. */
.room {
  visibility: hidden;
}

.room::before {
  content: attr(data-text);
}

.room,
.hint {
  color: var(--ink-2);
  font-size: var(--label-size);
  line-height: var(--label-line);
}

.message {
  display: flex;
  align-items: flex-start;
  gap: var(--space-2);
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
