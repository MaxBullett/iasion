<script setup lang="ts">
// An error box (docs/design/components.md, States): what failed, in plain words, where
// the content or the form's answer would be. Not for a field's own validation; that is
// the field's message.
import UiValidationIcon from './UiValidationIcon.vue'
</script>

<template>
  <p class="error-box" role="alert">
    <UiValidationIcon level="error" />
    <span><slot /></span>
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
</style>
