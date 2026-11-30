<script setup lang="ts">
// A select (docs/design/components.md, Select): picks one value of a list that grows,
// such as a party. Like a field, its label sits above and at most one message below
// (docs/design/patterns.md, Validation). A native select, so that keyboards, screen
// readers and phones give it their usual behaviour.
import { ref } from 'vue'
import type { FieldMessage } from './UiField.vue'
import UiValidationIcon from './UiValidationIcon.vue'

defineOptions({ inheritAttrs: false })

const props = defineProps<{
  id: string
  label: string
  options: readonly { value: string; label: string }[]
  message?: FieldMessage | null
}>()

const value = defineModel<string>({ required: true })
const select = ref<HTMLSelectElement | null>(null)
const messageId = `${props.id}-message`

defineExpose({
  focus: () => select.value?.focus(),
})
</script>

<template>
  <div class="field" :class="message?.level">
    <label class="label" :for="id">
      <span class="label-text">{{ label }}</span>
      <select
        :id="id"
        ref="select"
        v-model="value"
        class="select"
        v-bind="$attrs"
        :aria-invalid="message?.level === 'error'"
        :aria-describedby="message ? messageId : undefined"
      >
        <option v-for="option in options" :key="option.value" :value="option.value">
          {{ option.label }}
        </option>
      </select>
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
  min-inline-size: 0;
}

.label {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.label-text {
  font-weight: var(--body-strong-weight);
}

.select {
  min-block-size: var(--control-lg);
  min-inline-size: 0;
  padding: 0 var(--space-3);
  border: 1px solid var(--control);
  border-radius: var(--radius-md);
  background: var(--bg);
  color: var(--ink);
  font-weight: var(--label-weight);
}

.error .select {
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
