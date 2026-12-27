<script setup lang="ts">
// The buttons that end a form or a dialog (docs/design/components.md, Button; ADR-0075,
// decision 19), in the same place everywhere: at the right on desktop, stacked at full
// width on phone. Pass the primary button last: it is the rightmost, and on phone the one
// on top.
</script>

<template>
  <div class="actions"><slot /></div>
</template>

<style scoped>
/* With a form's own gap of space-3 the buttons are space-6 below what they end. */
.actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: var(--space-2);
  margin-block-start: var(--space-3);
}

/* So that a short label ("Back") does not look lost beside a long one. */
:slotted(button) {
  min-inline-size: 7rem;
}

@media (width < 35rem) {
  .actions {
    flex-flow: column-reverse nowrap;
    align-items: stretch;
  }
}
</style>
