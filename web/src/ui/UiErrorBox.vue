<script setup lang="ts">
// An error box (docs/design/components.md, States): what failed, in plain words, where
// the content or the form's answer would be, with "Try again" in `action` when loading
// failed. Not for a field's own validation; that is the field's message.
import UiValidationIcon from './UiValidationIcon.vue'
</script>

<template>
  <p class="error-box" role="alert">
    <UiValidationIcon level="error" />
    <span class="text"><slot /></span>
    <span v-if="$slots.action" class="action"><slot name="action" /></span>
  </p>
</template>

<style scoped>
.error-box {
  display: flex;
  align-items: flex-start;
  gap: var(--space-2);
  max-inline-size: var(--measure);
  padding: var(--space-3) var(--space-4);
  border-radius: var(--radius-md);
  background: var(--error-bg);
  color: var(--error);
  font-weight: var(--label-weight);
}

/* With "Try again", the icon and the words centre on the button. */
.error-box:has(.action) {
  align-items: center;
}

.text {
  flex: 1;
}

.action {
  flex: none;
}
</style>
