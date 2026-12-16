<script setup lang="ts">
// A status line (docs/design/components.md, Status line): what a form just saved, so it
// can be checked, while the form stays for the next entry (ADR-0059). Its room is
// reserved for one line whether or not it says anything, so nothing moves when it
// appears; it says it until the next save replaces it. Never for errors.
defineProps<{
  /** What was saved, or nothing before the first save. */
  text: string | null
}>()
</script>

<template>
  <p class="status-line" role="status">{{ text ?? '' }}</p>
</template>

<style scoped>
.status-line {
  min-block-size: calc(var(--body-size) * var(--body-line));
  max-inline-size: var(--measure);
  color: var(--ink-2);
  font-variant-numeric: tabular-nums;
}
</style>
