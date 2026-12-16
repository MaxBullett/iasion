<script setup lang="ts">
// An ownership split (docs/design/components.md, Ownership split): how the shares
// entered for an account fill the whole of it, as a line of text and a bar with one
// segment per owner. The text says it all; the bar repeats it for the eye and is hidden
// from screen readers. Over the whole, the bar is drawn full and the text turns to
// `error`. Like a field, at most one message below (docs/design/patterns.md,
// Validation).
import { computed } from 'vue'
import type { FieldMessage } from './UiField.vue'
import UiValidationIcon from './UiValidationIcon.vue'

const props = defineProps<{
  /** Each owner's share as a number between 0 and 1, in the order of the owners. */
  parts: readonly { key: string; value: number }[]
  status: 'whole' | 'short' | 'over'
  text: string
  message?: FieldMessage | null
}>()

/** Widths in percent of the bar, scaled down to fit when the shares exceed it. */
const segments = computed(() => {
  const total = props.parts.reduce((sum, part) => sum + part.value, 0)
  const scale = total > 1 ? 1 / total : 1
  return props.parts.map((part) => ({ key: part.key, width: `${part.value * scale * 100}%` }))
})
</script>

<template>
  <div class="split" :class="[status, message?.level]">
    <p class="text" aria-live="polite">{{ text }}</p>
    <div class="bar" aria-hidden="true">
      <span
        v-for="segment in segments"
        :key="segment.key"
        class="segment"
        :style="{ '--width': segment.width }"
      />
    </div>
    <div class="slot">
      <p v-if="message" class="message" role="alert">
        <UiValidationIcon :level="message.level" />
        <span>{{ message.text }}</span>
      </p>
    </div>
  </div>
</template>

<style scoped>
/* The line kept for the message, said or not, space-1 under the bar (ADR-0062,
   ADR-0063). */
.slot {
  min-block-size: var(--message-line);
  margin-block-start: calc(var(--space-1) - var(--space-2));
}
.split {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.text {
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
  font-variant-numeric: tabular-nums;
  color: var(--ink-2);
}

.whole .text {
  color: var(--ink);
}

.over .text {
  color: var(--error);
}

.bar {
  display: flex;
  gap: 2px;
  block-size: var(--space-3);
  overflow: hidden;
  border-radius: var(--radius-pill);
  background: var(--surface-2);
}

.over .bar {
  outline: 2px solid var(--error);
  outline-offset: 1px;
}

.segment {
  flex: 0 1 auto;
  inline-size: var(--width);
  background: var(--series-1);
}

.segment:nth-child(7n + 2) {
  background: var(--series-2);
}

.segment:nth-child(7n + 3) {
  background: var(--series-3);
}

.segment:nth-child(7n + 4) {
  background: var(--series-4);
}

.segment:nth-child(7n + 5) {
  background: var(--series-5);
}

.segment:nth-child(7n + 6) {
  background: var(--series-6);
}

.segment:nth-child(7n) {
  background: var(--series-7);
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
