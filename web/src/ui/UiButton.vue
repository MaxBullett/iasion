<script setup lang="ts">
// A button (docs/design/components.md, Button): primary in signal for the one main
// action of a view or form, secondary for every other action. A link that navigates
// is an <a>, not this.
withDefaults(
  defineProps<{
    variant?: 'primary' | 'secondary'
    type?: 'button' | 'submit'
    size?: 'md' | 'lg'
    disabled?: boolean
  }>(),
  { variant: 'secondary', type: 'button', size: 'md', disabled: false },
)
</script>

<template>
  <button :type="type" :disabled="disabled" class="button" :class="[variant, size]">
    <slot />
  </button>
</template>

<style scoped>
.button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-2);
  min-block-size: var(--control-md);
  padding: 0 var(--space-4);
  border: 1px solid transparent;
  border-radius: var(--radius-md);
  font-size: var(--body-size);
  font-weight: var(--body-strong-weight);
  line-height: 1;
  text-align: center;
  transition:
    background-color 120ms ease,
    border-color 120ms ease;
}

.lg {
  min-block-size: var(--control-lg);
}

.primary {
  background: var(--signal);
  color: var(--on-signal);

  &:hover:enabled {
    background: var(--signal-hover);
  }
}

.secondary {
  background: var(--surface-2);
  color: var(--ink);
  border-color: var(--control);

  &:hover:enabled {
    background: var(--surface-3);
  }
}

.button:disabled {
  background: var(--surface-2);
  color: var(--ink-disabled);
  border-color: var(--line);
  cursor: not-allowed;
}

/* Every control is 44px on phone. */
@media (width < 35rem) {
  .button {
    min-block-size: var(--control-lg);
  }
}
</style>
