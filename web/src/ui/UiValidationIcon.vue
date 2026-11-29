<script setup lang="ts">
// The icon beside a validation message (docs/design/patterns.md, Validation): a
// crossed circle for rejected, a triangle for warned, an i for noted. Decorative; the
// message says it in words. No icon set is chosen yet (ADR-0053, decision 12), so the
// few icons the design system draws are drawn here.
defineProps<{ level: 'error' | 'attention' | 'info' }>()
</script>

<template>
  <svg
    aria-hidden="true"
    class="icon"
    viewBox="0 0 14 14"
    fill="none"
    stroke="currentColor"
    stroke-width="1.8"
    stroke-linecap="round"
    stroke-linejoin="round"
  >
    <template v-if="level === 'error'">
      <circle cx="7" cy="7" r="5.5" />
      <path d="M5 5l4 4M9 5l-4 4" />
    </template>
    <template v-else-if="level === 'attention'">
      <path d="M7 2.1L12.6 11.7H1.4z" />
      <path d="M7 6.1v2.3" />
    </template>
    <template v-else>
      <circle cx="7" cy="7" r="5.5" />
      <path d="M7 6.5v3.5M7 4.3v.1" />
    </template>
  </svg>
</template>

<style scoped>
.icon {
  flex: none;
  inline-size: 1em;
  block-size: 1em;
  /* Centred on the first line of the message beside it. */
  margin-block-start: calc((1lh - 1em) / 2);
}
</style>
