<script setup lang="ts">
// A pill (docs/design/components.md, Pill): a short phrase stating a fact about what is
// next to it. Information, never an action: no hover, never clickable. An icon only for
// attention and error; the phrase says it in words (docs/conventions.md, Accessibility).
import UiValidationIcon from './UiValidationIcon.vue'

withDefaults(defineProps<{ level?: 'info' | 'attention' | 'error' | 'neutral' }>(), {
  level: 'neutral',
})
</script>

<template>
  <span class="pill" :class="level">
    <UiValidationIcon v-if="level === 'attention' || level === 'error'" :level="level" />
    <slot />
  </span>
</template>

<style scoped>
.pill {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  padding: var(--space-1) var(--space-3);
  border-radius: var(--radius-pill);
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
  white-space: nowrap;
}

.neutral {
  background: var(--surface-2);
  color: var(--ink-2);
}

.info {
  background: var(--info-bg);
  color: var(--info);
}

.attention {
  background: var(--attention-bg);
  color: var(--attention);
}

.error {
  background: var(--error-bg);
  color: var(--error);
}
</style>
