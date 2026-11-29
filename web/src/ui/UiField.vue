<script setup lang="ts">
// A field (docs/design/components.md, Field): one value, its label above and at most one
// message below, at one of the three validation levels the backend decides
// (docs/design/patterns.md, Validation). Attributes such as type, autocomplete and list
// go to the input.
import { ref } from 'vue'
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
}>()

const value = defineModel<string>({ required: true })
const input = ref<HTMLInputElement | null>(null)
const messageId = `${props.id}-message`

defineExpose({
  focus: () => input.value?.focus(),
})
</script>

<template>
  <div class="field" :class="message?.level">
    <label class="label" :for="id">
      <span class="label-text">{{ label }}</span>
      <input
        :id="id"
        ref="input"
        v-model="value"
        class="input"
        v-bind="$attrs"
        :aria-invalid="message?.level === 'error'"
        :aria-describedby="message ? messageId : undefined"
      />
    </label>
    <p v-if="message" :id="messageId" class="message" role="alert">
      <UiValidationIcon :level="message.level" />
      <span>{{ message.text }}</span>
    </p>
  </div>
</template>

<style scoped>
.field {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.label {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.label-text {
  font-weight: var(--body-strong-weight);
}

.input {
  min-block-size: var(--control-lg);
  padding: 0 var(--space-3);
  border: 1px solid var(--control);
  border-radius: var(--radius-md);
  background: var(--bg);
  color: var(--ink);
  font-weight: var(--label-weight);
  font-variant-numeric: tabular-nums;
}

.error .input {
  border: 2px solid var(--error);
  padding: 0 calc(var(--space-3) - 1px);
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
