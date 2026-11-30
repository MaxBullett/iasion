<script setup lang="ts" generic="T extends string">
// A checkbox group (docs/design/components.md, Checkbox group): picks any number of
// values from a short list, all visible, such as the members who own an account. A
// fieldset with its legend above and at most one message below, as on a field
// (docs/design/patterns.md, Validation). The chosen values keep the options' order.
import { computed } from 'vue'
import type { FieldMessage } from './UiField.vue'
import UiValidationIcon from './UiValidationIcon.vue'

const props = defineProps<{
  id: string
  label: string
  options: readonly { value: T; label: string }[]
  message?: FieldMessage | null
}>()

const value = defineModel<T[]>({ required: true })
const messageId = computed(() => `${props.id}-message`)

function toggle(option: T, checked: boolean) {
  const chosen = new Set(value.value)
  if (checked) chosen.add(option)
  else chosen.delete(option)
  value.value = props.options.map((each) => each.value).filter((each) => chosen.has(each))
}
</script>

<template>
  <fieldset
    class="checkbox-group"
    :class="message?.level"
    :aria-describedby="message ? messageId : undefined"
  >
    <legend class="label-text">{{ label }}</legend>
    <div class="options">
      <label
        v-for="option in options"
        :key="option.value"
        class="option"
        :for="`${id}-${option.value}`"
      >
        <input
          :id="`${id}-${option.value}`"
          class="input"
          type="checkbox"
          :value="option.value"
          :checked="value.includes(option.value)"
          :aria-invalid="message?.level === 'error'"
          @change="toggle(option.value, ($event.target as HTMLInputElement).checked)"
        />
        <span>{{ option.label }}</span>
      </label>
    </div>
    <p v-if="message" :id="messageId" class="message" role="alert">
      <UiValidationIcon :level="message.level" />
      <span>{{ message.text }}</span>
    </p>
  </fieldset>
</template>

<style scoped>
.checkbox-group {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  min-inline-size: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

.label-text {
  padding: 0;
  font-weight: var(--body-strong-weight);
}

.options {
  display: flex;
  flex-wrap: wrap;
  gap: 0 var(--space-5);
}

.option {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  min-block-size: var(--control-lg);
  cursor: pointer;
}

.input {
  inline-size: 1.25rem;
  block-size: 1.25rem;
  margin: 0;
  accent-color: var(--ink);
  cursor: pointer;
}

.input:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: 2px;
}

.error .input {
  outline: 2px solid var(--error);
  outline-offset: 1px;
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
