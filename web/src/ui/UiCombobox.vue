<script setup lang="ts">
// A combobox (docs/design/components.md, Combobox): picks one value, or several, from a
// list that grows, such as parties, filtered by what is typed. Chosen values of a
// multiple combobox show as chips with a button to remove each; a single one shows its
// value in the field, with a button to clear it. The last option can create a new
// value, handed what was typed. The WAI-ARIA combobox pattern with a listbox popup:
// focus stays in the field, arrow keys move the active option, Enter picks it, Escape
// closes the list, Backspace in an empty field removes the last chip. Options of more
// than one kind sit in groups under a heading each, in the order given; the create
// option then ends the group of what it creates. The arrow keys follow the order shown.
// Like a field, its
// label sits above and at most one message below (docs/design/patterns.md, Validation),
// in a line kept for it (ADR-0062).
import { computed, ref, watch } from 'vue'
import type { FieldMessage } from './UiField.vue'
import UiValidationIcon from './UiValidationIcon.vue'

/** `group` heads the options of one kind; options of a group are given together. */
type Option = { value: string; label: string; group?: string }

const props = defineProps<{
  id: string
  label: string
  /** Every value that can be chosen, chosen ones included. */
  options: readonly Option[]
  /** Several values, as chips; otherwise one, or none. */
  multiple?: boolean
  /** The label of a last option that creates a new value, such as "New member…". */
  createLabel?: string
  /** With groups: the group the create option ends, kept when nothing in it matches. */
  createGroup?: string
  message?: FieldMessage | null
}>()

const emit = defineEmits<{
  /** The create option was picked, with what was typed and the field to refocus. */
  create: [text: string, field: HTMLElement]
}>()

/** `string[]` when multiple, otherwise the chosen value or `null`. */
const value = defineModel<string[] | string | null>({ required: true })

const input = ref<HTMLInputElement | null>(null)
const text = ref('')
/** Whether the text is what the member typed, not a chosen value's label. */
const typed = ref(false)
const open = ref(false)
const active = ref(-1)

const labelId = `${props.id}-label`
const listId = `${props.id}-list`
const messageId = `${props.id}-message`
const optionId = (index: number) => `${props.id}-option-${index}`

const chosen = computed<string[]>(() => {
  const current = value.value
  if (Array.isArray(current)) return current
  return current ? [current] : []
})

const chips = computed(() =>
  props.multiple
    ? chosen.value.map((each) => ({
        value: each,
        label: props.options.find((option) => option.value === each)?.label ?? '',
      }))
    : [],
)

const singleLabel = computed(() =>
  props.multiple ? '' : (props.options.find((option) => option.value === value.value)?.label ?? ''),
)

/** The options shown: not yet chosen when multiple, matching what was typed. */
const shown = computed(() => {
  const query = typed.value ? text.value.trim().toLocaleLowerCase() : ''
  return props.options.filter(
    (option) =>
      !(props.multiple && chosen.value.includes(option.value)) &&
      option.label.toLocaleLowerCase().includes(query),
  )
})

/** An entry of the open list: an option, or the option that creates a new value. */
type Item = { option: Option; index: number } | { create: true; index: number }

/**
 * The open list in the order shown, which the arrow keys follow: the groups, each with
 * its options and, for `createGroup`, the create option at its end; or, without groups,
 * the options. A create option not in a group comes last.
 */
const layout = computed(() => {
  let index = 0
  const option = (each: Option): Item => ({ option: each, index: index++ })
  const create = (): Item => ({ create: true, index: index++ })
  const grouped = props.options.some((each) => each.group)
  const names = grouped ? [...new Set(props.options.map((each) => each.group ?? ''))] : []
  const inGroup = props.createLabel !== undefined && names.includes(props.createGroup ?? '')
  const sections = names
    .map((name) => {
      const items = shown.value.filter((each) => (each.group ?? '') === name).map(option)
      if (inGroup && props.createGroup === name) items.push(create())
      return { name, items }
    })
    .filter((section) => section.items.length > 0)
  const rest = grouped ? [] : shown.value.map(option)
  if (props.createLabel !== undefined && !inGroup) rest.push(create())
  return { sections, rest, items: [...sections.flatMap((section) => section.items), ...rest] }
})
const groupId = (index: number) => `${props.id}-group-${index}`

/** Every item of the open list. */
const count = computed(() => layout.value.items.length)

// A single combobox shows its value's label unless the member is typing.
watch(
  singleLabel,
  (label) => {
    if (!props.multiple && !typed.value) text.value = label
  },
  { immediate: true },
)

function openList() {
  open.value = true
}

function closeList() {
  open.value = false
  active.value = -1
}

function onInput() {
  typed.value = true
  active.value = -1
  openList()
}

function pick(index: number) {
  const item = layout.value.items[index]
  if (!item) return
  if (!('option' in item)) {
    const field = input.value
    const typedText = typed.value ? text.value.trim() : ''
    closeList()
    resetText()
    if (field) emit('create', typedText, field)
    return
  }
  const option = item.option
  if (props.multiple) {
    value.value = [...chosen.value, option.value]
    text.value = ''
    typed.value = false
    active.value = -1
  } else {
    value.value = option.value
    typed.value = false
    text.value = option.label
    closeList()
  }
}

function remove(each: string) {
  value.value = chosen.value.filter((other) => other !== each)
  input.value?.focus()
}

function clear() {
  value.value = null
  typed.value = false
  text.value = ''
  input.value?.focus()
}

defineExpose({
  focus: () => input.value?.focus(),
})

/** What the field shows when nothing is being typed. */
function resetText() {
  typed.value = false
  text.value = props.multiple ? '' : singleLabel.value
}

function onBlur() {
  closeList()
  resetText()
}

function onKeydown(event: KeyboardEvent) {
  switch (event.key) {
    case 'ArrowDown':
      event.preventDefault()
      if (!open.value) {
        openList()
        active.value = count.value > 0 ? 0 : -1
      } else if (count.value > 0) {
        active.value = (active.value + 1) % count.value
      }
      break
    case 'ArrowUp':
      event.preventDefault()
      if (!open.value) openList()
      if (count.value > 0) active.value = active.value <= 0 ? count.value - 1 : active.value - 1
      break
    case 'Enter':
      if (open.value && active.value >= 0) {
        event.preventDefault()
        pick(active.value)
      }
      break
    case 'Escape':
      if (open.value) {
        event.preventDefault()
        closeList()
      }
      break
    case 'Backspace':
      if (props.multiple && text.value === '' && chosen.value.length > 0) {
        value.value = chosen.value.slice(0, -1)
      }
      break
  }
}
</script>

<template>
  <div class="combobox" :class="message?.level">
    <span :id="labelId" class="label-text">{{ label }}</span>
    <div class="box">
      <ul v-if="chips.length > 0" class="chips" :aria-label="`Chosen: ${label}`">
        <li v-for="chip in chips" :key="chip.value" class="chip">
          <span>{{ chip.label }}</span>
          <button
            type="button"
            class="chip-remove"
            :aria-label="`Remove ${chip.label}`"
            @click="remove(chip.value)"
          >
            <svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12">
              <path d="M3 3l6 6M9 3l-6 6" stroke="currentColor" stroke-width="1.6" />
            </svg>
          </button>
        </li>
      </ul>
      <input
        :id="id"
        ref="input"
        v-model="text"
        class="input"
        type="text"
        role="combobox"
        :aria-labelledby="labelId"
        autocomplete="off"
        aria-autocomplete="list"
        :aria-expanded="open"
        :aria-controls="listId"
        :aria-activedescendant="open && active >= 0 ? optionId(active) : undefined"
        :aria-invalid="message?.level === 'error'"
        :aria-describedby="message ? messageId : undefined"
        @input="onInput"
        @click="openList"
        @keydown="onKeydown"
        @blur="onBlur"
      />
      <button
        v-if="!multiple && value"
        type="button"
        class="clear"
        :aria-label="`Clear ${label.toLocaleLowerCase()}`"
        @click="clear"
      >
        <svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12">
          <path d="M3 3l6 6M9 3l-6 6" stroke="currentColor" stroke-width="1.6" />
        </svg>
      </button>
      <ul v-if="open" :id="listId" class="list" role="listbox" :aria-labelledby="labelId">
        <!-- Options take no focus: it stays in the field, which names the active option
             with aria-activedescendant and handles the keys (WAI-ARIA combobox pattern). -->
        <li
          v-for="(section, at) in layout.sections"
          :key="section.name"
          class="group"
          role="presentation"
        >
          <span :id="groupId(at)" class="group-label">{{ section.name }}</span>
          <ul class="group-options" role="group" :aria-labelledby="groupId(at)">
            <!-- eslint-disable-next-line vuejs-accessibility/click-events-have-key-events, vuejs-accessibility/interactive-supports-focus -->
            <li
              v-for="item in section.items"
              :id="optionId(item.index)"
              :key="'option' in item ? item.option.value : 'create'"
              class="option"
              :class="{ active: item.index === active, create: !('option' in item) }"
              role="option"
              :aria-selected="item.index === active"
              @mousedown.prevent
              @click="pick(item.index)"
            >
              {{ 'option' in item ? item.option.label : createLabel }}
            </li>
          </ul>
        </li>
        <!-- eslint-disable-next-line vuejs-accessibility/click-events-have-key-events, vuejs-accessibility/interactive-supports-focus -->
        <li
          v-for="item in layout.rest"
          :id="optionId(item.index)"
          :key="'option' in item ? item.option.value : 'create'"
          class="option"
          :class="{ active: item.index === active, create: !('option' in item) }"
          role="option"
          :aria-selected="item.index === active"
          @mousedown.prevent
          @click="pick(item.index)"
        >
          {{ 'option' in item ? item.option.label : createLabel }}
        </li>
      </ul>
    </div>
    <div class="slot">
      <p v-if="message" :id="messageId" class="message" role="alert">
        <UiValidationIcon :level="message.level" />
        <span>{{ message.text }}</span>
      </p>
    </div>
  </div>
</template>

<style scoped>
/* The line kept for the message, said or not, space-1 under the control (ADR-0062,
   ADR-0063); the label sits space-2 above it. */
.slot {
  min-block-size: var(--message-line);
  margin-block-start: var(--space-1);
}
.combobox {
  display: flex;
  flex-direction: column;
  min-inline-size: 0;
}

.label-text {
  margin-block-end: var(--space-2);
  font-weight: var(--body-strong-weight);
}

.box {
  position: relative;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
  min-block-size: var(--control-lg);
  padding: var(--space-1) var(--space-2) var(--space-1) var(--space-3);
  border: 1px solid var(--control);
  border-radius: var(--radius-md);
  background: var(--bg);
  cursor: text;
}

.box:has(.input:focus-visible) {
  outline: 2px solid var(--focus);
  outline-offset: 2px;
}

.error .box {
  border: 2px solid var(--error);
  padding: calc(var(--space-1) - 1px) calc(var(--space-2) - 1px) calc(var(--space-1) - 1px)
    calc(var(--space-3) - 1px);
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}

.chip {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  min-block-size: var(--control-sm);
  padding-inline: var(--space-3) var(--space-1);
  border-radius: var(--radius-pill);
  background: var(--surface-2);
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
}

.chip-remove,
.clear {
  display: inline-flex;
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

.chip-remove:hover,
.clear:hover {
  background: var(--surface-3);
  color: var(--ink);
}

.chip-remove:focus-visible,
.clear:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: 1px;
}

.input {
  flex: 1 1 6rem;
  align-self: stretch;
  min-inline-size: 0;
  /* As tall as a chip: with the box's padding and border, the box is control-lg. */
  min-block-size: var(--control-sm);
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--ink);
  font-weight: var(--label-weight);
}

/* The box draws the ring. */
.input:focus-visible {
  outline: none;
}

.list {
  position: absolute;
  inset-inline: -1px;
  inset-block-start: calc(100% + var(--space-1));
  z-index: 10;
  max-block-size: 16rem;
  overflow-y: auto;
  margin: 0;
  padding: var(--space-1);
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--bg);
  list-style: none;
}

.option {
  display: flex;
  align-items: center;
  min-block-size: var(--control-md);
  padding: 0 var(--space-3);
  border-radius: var(--radius-sm);
  cursor: pointer;
}

.option:hover,
.option.active {
  background: var(--surface-2);
}

.create {
  font-weight: var(--body-strong-weight);
}

.group-options {
  margin: 0;
  padding: 0;
  list-style: none;
}

/* A heading in ink-2 at label size, as help text is (components.md, Combobox). */
.group-label {
  display: block;
  padding: var(--space-2) var(--space-3) var(--space-1);
  color: var(--ink-2);
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
}

.group + .group {
  margin-block-start: var(--space-1);
  border-block-start: 1px solid var(--line);
}

.option:not(.create) + .create,
.group + .create {
  margin-block-start: var(--space-1);
  border-block-start: 1px solid var(--line);
  border-start-start-radius: 0;
  border-start-end-radius: 0;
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
