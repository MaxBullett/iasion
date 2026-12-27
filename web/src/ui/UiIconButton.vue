<script setup lang="ts">
// An icon-only button (docs/design/components.md, Button): its `label` names what it does
// to what, for screen readers, and a tooltip on hover and keyboard focus says it in a
// word. The tooltip is a popover, so nothing around the button clips it; it stays while
// the pointer is on it and goes on Escape. Touch has neither hover nor tooltip.
import { nextTick, ref } from 'vue'

defineProps<{ id?: string; label: string; tooltip: string }>()
defineEmits<{ press: [button: HTMLElement] }>()

const button = ref<HTMLButtonElement | null>(null)
const tip = ref<HTMLElement | null>(null)
const shown = ref(false)

async function show() {
  if (shown.value) return
  shown.value = true
  await nextTick()
  if (!tip.value || !button.value) return
  tip.value.showPopover()
  // Above the button and centred on it, within the window; below when there is no room.
  const at = button.value.getBoundingClientRect()
  const { width, height } = tip.value.getBoundingClientRect()
  const left = at.left + at.width / 2 - width / 2
  const right = document.documentElement.clientWidth - width
  tip.value.style.left = `${Math.max(0, Math.min(left, right))}px`
  tip.value.style.top = `${at.top >= height ? at.top - height : at.bottom}px`
}

function hide() {
  shown.value = false
}

function onEnter(event: PointerEvent) {
  if (event.pointerType !== 'touch') void show()
}

function onFocus() {
  if (button.value?.matches(':focus-visible')) void show()
}
</script>

<template>
  <span class="wrap" @pointerenter="onEnter" @pointerleave="hide">
    <button
      :id="id"
      ref="button"
      type="button"
      class="button"
      :aria-label="label"
      @focus="onFocus"
      @blur="hide"
      @keydown.esc="hide"
      @click="(hide(), $emit('press', $event.currentTarget as HTMLElement))"
    >
      <slot />
    </button>
    <span v-if="shown" ref="tip" role="tooltip" popover="manual" class="tooltip">
      <span class="words">{{ tooltip }}</span>
    </span>
  </span>
</template>

<style scoped>
.wrap {
  display: inline-flex;
  flex: none;
}

/* 44px on every screen (ADR-0075, decision 1). */
.button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  inline-size: var(--control-lg);
  block-size: var(--control-lg);
  padding: 0;
  border: 0;
  border-radius: var(--radius-md);
  background: none;
  color: var(--ink-2);
  cursor: pointer;
  transition: background-color 120ms ease;

  &:hover {
    background: var(--surface-3);
    color: var(--ink);
  }
}

/* The space around the words belongs to the tooltip, so the pointer can reach it. */
.tooltip {
  position: fixed;
  inset: auto;
  margin: 0;
  padding: var(--space-1);
  border: 0;
  background: none;
  overflow: visible;
}

.words {
  display: block;
  padding: var(--space-1) var(--space-2);
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-3);
  color: var(--ink);
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
  white-space: nowrap;
}
</style>
