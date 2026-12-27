<script setup lang="ts">
// A dialog (docs/design/components.md, Dialog): a short task on top of the view, such
// as registering a party from a picker, that leaves what was entered beneath it as it
// was. A native modal <dialog>: it traps focus, Escape closes it and the page behind is
// inert. Its content is made afresh each time it opens, and focus goes back to the
// control that opened it when it closes. A detour (ADR-0075, decision 6) is a step aside
// in the same dialog: the `detour` slot under its own title, with the dialog's title on a
// line above. What was entered stays, out of sight, and Escape goes back to it, with
// focus on the control the detour started from.
import { nextTick, ref, watch } from 'vue'

const props = defineProps<{
  id: string
  title: string
  /** The detour's title and the control it started from, while there is one. */
  detour?: { title: string; from: HTMLElement } | null
}>()
/** `back`: Escape was pressed in the detour, which the parent then ends. */
const emit = defineEmits<{ close: []; back: [] }>()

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
const detourContent = ref<HTMLElement | null>(null)

watch(
  () => props.detour,
  async (detour, before) => {
    await nextTick()
    if (!open.value) return
    if (detour) detourContent.value?.querySelector('input')?.focus()
    else before?.from.focus()
  },
)

// Prevented as a key press, not only as the dialog's `cancel` event: a browser may close
// a dialog on a second Escape whatever `cancel` says. `cancel` alone comes from other
// ways to go back, such as a phone's gesture.
function onEscape(event: KeyboardEvent) {
  if (!props.detour || event.defaultPrevented) return
  event.preventDefault()
  emit('back')
}

function onCancel(event: Event) {
  if (!props.detour || event.target !== dialog.value) return
  event.preventDefault()
  emit('back')
}

defineExpose({ show, close })
</script>

<template>
  <!-- eslint-disable-next-line vuejs-accessibility/no-static-element-interactions -->
  <dialog
    :id="id"
    ref="dialog"
    class="dialog"
    :aria-labelledby="titleId"
    @close="closed"
    @cancel="onCancel"
    @keydown.esc="onEscape"
  >
    <template v-if="open">
      <div v-if="detour" ref="detourContent" class="content">
        <div>
          <p class="task">{{ title }}</p>
          <h2 :id="titleId" class="title">{{ detour.title }}</h2>
        </div>
        <slot name="detour" :title-id="titleId" />
      </div>
      <div v-show="!detour" class="content">
        <h2 v-if="!detour" :id="titleId" class="title">{{ title }}</h2>
        <slot :title-id="titleId" />
      </div>
    </template>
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

.task {
  color: var(--ink-3);
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
}

.title {
  font-size: var(--heading-size);
  line-height: var(--heading-line);
  font-weight: var(--heading-weight);
}

@media (width < 35rem) {
  .dialog {
    /* Near the edges: a period has to fit its field. */
    inline-size: calc(100% - 2 * var(--space-2));
    padding: var(--space-5) var(--space-4);
  }
}
</style>
