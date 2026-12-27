<script setup lang="ts">
// The button at the end of a control that empties it (docs/design/components.md, Field;
// ADR-0075, decision 21), named after what it clears: "Clear first day". Pressing it does
// not take the focus from the control first, so leaving the control says nothing about
// what is about to go.
defineProps<{ label: string }>()
defineEmits<{ click: [] }>()
</script>

<template>
  <button
    type="button"
    class="clear"
    :aria-label="`Clear ${label.toLocaleLowerCase()}`"
    @mousedown.prevent
    @click="$emit('click')"
  >
    <svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12">
      <path d="M3 3l6 6M9 3l-6 6" stroke="currentColor" stroke-width="1.6" />
    </svg>
  </button>
</template>

<style scoped>
.clear {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  inline-size: var(--control-sm);
  block-size: var(--control-sm);
  padding: 0;
  border: 0;
  border-radius: var(--radius-pill);
  background: transparent;
  color: var(--ink-2);
  cursor: pointer;
}

.clear:hover {
  background: var(--surface-3);
  color: var(--ink);
}

.clear:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: 1px;
}
</style>
