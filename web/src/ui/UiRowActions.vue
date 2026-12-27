<script setup lang="ts">
// Row actions (docs/design/components.md, Button; ADR-0075, decision 1): a pencil that
// corrects the row's fact and a trash can that voids it, always visible. Either can be
// left out: a fact its form cannot hold is not corrected here, and an opening balance in
// use is not voided. The IDs of the buttons, `…-correct` and `…-void`, are for giving
// focus to a row's button after another row went.
import UiIconButton from './UiIconButton.vue'

defineProps<{
  id: string
  /** What the buttons act on: "EUR 54.20 to Corner Grocer, Wed 14 Oct 2026". */
  name: string
  correctable: boolean
  voidable: boolean
}>()

/** `button` gets focus back from the dialog it opens. */
defineEmits<{ correct: [button: HTMLElement]; void: [button: HTMLElement] }>()
</script>

<template>
  <span class="row-actions">
    <UiIconButton
      v-if="correctable"
      :id="`${id}-correct`"
      :label="`Correct ${name}`"
      tooltip="Correct"
      @press="$emit('correct', $event)"
    >
      <svg aria-hidden="true" class="icon" viewBox="0 0 14 14">
        <path d="M2 12l.6-2.8L9.7 2.1a1.1 1.1 0 0 1 1.6 0l.6.6a1.1 1.1 0 0 1 0 1.6L4.8 11.4z" />
        <path d="M8.4 3.4l2.2 2.2" />
      </svg>
    </UiIconButton>
    <UiIconButton
      v-if="voidable"
      :id="`${id}-void`"
      :label="`Void ${name}`"
      tooltip="Void"
      @press="$emit('void', $event)"
    >
      <svg aria-hidden="true" class="icon" viewBox="0 0 14 14">
        <path d="M1.8 3.6h10.4M5 3.4V1.9h4v1.5M3.1 3.8l.6 8.3h6.6l.6-8.3M5.8 6v3.8M8.2 6v3.8" />
      </svg>
    </UiIconButton>
  </span>
</template>

<style scoped>
.row-actions {
  display: inline-flex;
  flex: none;
  gap: var(--space-1);
}

.icon {
  inline-size: 1.125em;
  block-size: 1.125em;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.3;
  stroke-linecap: round;
  stroke-linejoin: round;
}
</style>
