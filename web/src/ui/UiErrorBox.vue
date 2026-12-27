<script setup lang="ts">
// An error box (docs/design/components.md, States): what failed, in plain words, where
// the content or the form's answer would be, with "Try again" in `action` when loading
// failed. The action sits beside words that fit on its line and goes below longer ones; on
// phone it is below them at full width (ADR-0075, decision 19). Not for a field's own validation; that is the field's message.
import UiValidationIcon from './UiValidationIcon.vue'
</script>

<template>
  <p class="error-box" role="alert">
    <span class="said">
      <UiValidationIcon level="error" />
      <span class="text"><slot /></span>
    </span>
    <span v-if="$slots.action" class="action"><slot name="action" /></span>
  </p>
</template>

<style scoped>
.error-box {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-3) var(--space-4);
  max-inline-size: var(--measure);
  padding: var(--space-3) var(--space-4);
  border-radius: var(--radius-md);
  background: var(--error-bg);
  color: var(--error);
  font-weight: var(--label-weight);
}

/* As wide as the words, so that the button wraps when they need more than its line. */
.said {
  display: flex;
  flex: 1 1 auto;
  align-items: flex-start;
  gap: var(--space-2);
  min-inline-size: 0;
}

.text {
  flex: 1;
}

.action {
  display: grid;
  flex: none;
  margin-inline-start: auto;
}

@media (width < 35rem) {
  .action {
    flex: 1 0 100%;
  }
}
</style>
