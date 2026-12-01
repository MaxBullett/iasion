<script setup lang="ts">
// A dialog (docs/design/components.md, Dialog): a short task on top of the view, such
// as registering a party from a picker, that leaves what was entered beneath it as it
// was. A native modal <dialog>: it traps focus, Escape closes it and the page behind is
// inert. Its content is made afresh each time it opens, and focus goes back to the
// control that opened it when it closes.
import { nextTick, ref } from 'vue'

const props = defineProps<{ id: string; title: string }>()
const emit = defineEmits<{ close: [] }>()

const dialog = ref<HTMLDialogElement | null>(null)
const open = ref(false)
let opener: HTMLElement | null = null

/** Opens the dialog; `from` gets focus back when it closes. */
async function show(from?: HTMLElement | null) {
  opener = from ?? (document.activeElement as HTMLElement | null)
  open.value = true
  await nextTick()
  dialog.value?.showModal()
}

function close() {
  dialog.value?.close()
}

function closed() {
  open.value = false
  opener?.focus()
  opener = null
  emit('close')
}

const titleId = `${props.id}-title`

defineExpose({ show, close })
</script>

<template>
  <dialog :id="id" ref="dialog" class="dialog" :aria-labelledby="titleId" @close="closed">
    <div v-if="open" class="content">
      <h2 :id="titleId" class="title">{{ title }}</h2>
      <slot :title-id="titleId" />
    </div>
  </dialog>
</template>

<style scoped>
.dialog {
  inline-size: min(28rem, 100% - 2 * var(--space-4));
  max-inline-size: none;
  max-block-size: calc(100% - 2 * var(--space-4));
  margin: auto;
  padding: var(--space-6);
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--bg);
  color: var(--ink);
}

.dialog::backdrop {
  background: color-mix(in srgb, var(--ink) 40%, transparent);
}

.content {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.title {
  font-size: var(--heading-size);
  line-height: var(--heading-line);
  font-weight: var(--heading-weight);
}

@media (width < 35rem) {
  .dialog {
    padding: var(--space-5) var(--space-4);
  }
}
</style>
