<script setup lang="ts">
// A date field (docs/design/components.md, Date field; ADR-0057, ADR-0058): a date typed
// as text, read as it is typed with the grammar in readDate.ts. While typing, the
// reading shows below; on leaving the field or on Enter the text becomes the reading,
// so what is saved is what is shown. What cannot be read is said at the field once it
// is left, and kept as typed. The line below is kept even when empty, as under every
// control (ADR-0062), so nothing moves under the pointer as the reading comes and goes. A button at its end opens a calendar
// for the dates near today, or on touch devices the system's date picker; nothing
// steps the date. Today, the latest date, only decides what a missing year means and
// which days can be picked: a date after it is still the API's to refuse (ADR-0030).
//
// An interval field takes a date or a period, and says so in its line. Its button picks
// a period in two steps, start then end, the same on every device; what the field holds
// decides the step, and in the end step the button says "End date" (ADR-0064).
import { computed, ref } from 'vue'
import UiDateCalendar from './UiDateCalendar.vue'
import type { FieldMessage } from './UiField.vue'
import UiValidationIcon from './UiValidationIcon.vue'
import { dateLabel, intervalLabel, intervalStep, readDate, readingText } from './readDate'

const props = defineProps<{
  id: string
  label: string
  /** Today in the household's time zone, `YYYY-MM-DD` (glossary, Today): the latest date. */
  today: string
  /** What the form or the API says about the field; it replaces the field's own. */
  message?: FieldMessage | null
  /** `interval`: a date or a period (ADR-0057, decision 6; ADR-0064). */
  mode?: 'date' | 'interval'
}>()

/** The text as typed, or as read once the field is left. */
const text = defineModel<string>({ required: true })

const interval = computed(() => props.mode === 'interval')
const reading = computed(() =>
  readDate(text.value, props.today, interval.value ? 'interval' : 'date', props.today),
)
/** In an interval field, the step of picking a period (ADR-0064, decision 3). */
const step = computed(() => (interval.value ? intervalStep(text.value) : null))
/** In the end step, the start already in the field. */
const start = computed(() =>
  step.value === 'end' && reading.value.kind === 'interval' ? reading.value.start : null,
)
const hint = 'A date, or a period like “oct”'
/** Whether the field was left since the last edit: its own rejection shows only then. */
const left = ref(false)
const control = ref<HTMLElement | null>(null)
const button = ref<HTMLButtonElement | null>(null)
const picker = ref<HTMLInputElement | null>(null)
const inputElement = ref<HTMLInputElement | null>(null)

const calendarId = `${props.id}-calendar`
const messageId = `${props.id}-message`
const noteId = `${props.id}-reading`

const shown = computed<FieldMessage | null>(() => {
  if (props.message) return props.message
  const current = reading.value
  return left.value && current.kind === 'rejected' ? { level: 'error', text: current.reason } : null
})

/** What the field shows for what it read: a date, a period, or one day of a period. */
function textFor(current: typeof reading.value): string | null {
  switch (current.kind) {
    case 'date':
      return dateLabel(current.date)
    case 'interval':
      return intervalLabel(current.start, current.end)
    default:
      return null
  }
}

/**
 * The line below the field: in the end step what is missing; the reading while it
 * differs from what the field shows; in an interval field otherwise the hint.
 */
const note = computed(() => {
  if (shown.value) return null
  if (start.value) {
    return `From ${dateLabel(start.value)}. Choose the end date, or leave it for one day.`
  }
  const current = reading.value
  const shownAs = textFor(current)
  if (shownAs !== null && text.value.trim() !== shownAs) {
    return current.kind === 'interval' && current.start === current.end
      ? dateLabel(current.start)
      : readingText(current)
  }
  return interval.value ? hint : null
})

/** The date the field holds, for the calendar and the system's picker. */
const chosen = computed(() => {
  const current = reading.value
  if (current.kind === 'date') return current.date
  return current.kind === 'interval' && current.start === current.end ? current.start : null
})

/**
 * Leaving the field: the text becomes what it reads as. In the end step it keeps the
 * start and its joining word, so the step stays (ADR-0064, decision 3).
 */
function settle() {
  left.value = true
  if (start.value) {
    text.value = `${dateLabel(start.value)} to `
    return
  }
  const shownAs = textFor(reading.value)
  if (shownAs !== null) text.value = shownAs
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Enter') settle()
}

/**
 * A date picked in the calendar or the system's picker. In an interval field the start
 * step writes it followed by " to ", with the cursor after it; the end step completes
 * the period, or makes a day before the start the new start (ADR-0064, decisions 3 and
 * 5).
 */
function choose(date: string) {
  left.value = true
  if (!interval.value) {
    text.value = dateLabel(date)
    return
  }
  if (start.value && date >= start.value) {
    text.value = intervalLabel(start.value, date)
    return
  }
  text.value = `${dateLabel(date)} to `
  const input = inputElement.value
  if (input) {
    const end = text.value.length
    requestAnimationFrame(() => input.setSelectionRange(end, end))
  }
}

/**
 * With a coarse pointer the button opens the system's date picker instead of the
 * calendar (ADR-0058, decision 4): cancelling the click keeps the calendar closed. Where
 * the picker cannot open, the calendar does.
 */
function onOpen(event: MouseEvent) {
  const input = picker.value
  if (!input || !window.matchMedia('(pointer: coarse)').matches) return
  try {
    input.showPicker()
    event.preventDefault()
  } catch {
    // Not opened, e.g. without the user's gesture: the calendar opens instead.
  }
}

/** A date picked in the system's picker, written into the field as if typed. */
function onPicked(event: Event) {
  const value = (event.target as HTMLInputElement).value
  if (value) choose(value)
}
</script>

<template>
  <div class="field" :class="shown?.level">
    <div class="row">
      <label class="label" :for="id">
        <span class="label-text">{{ label }}</span>
        <span ref="control" class="control">
          <input
            :id="id"
            ref="inputElement"
            v-model="text"
            class="input"
            type="text"
            autocomplete="off"
            spellcheck="false"
            :aria-invalid="shown?.level === 'error'"
            :aria-describedby="shown ? messageId : note ? noteId : undefined"
            @input="left = false"
            @blur="settle"
            @keydown="onKeydown"
          />
        </span>
      </label>
      <span class="opener">
        <!-- The system's date picker on touch devices opens from this input, hidden
             behind the button so the picker appears beside it. It is not a field of its
             own: out of the tab order and of the accessibility tree. -->
        <!-- eslint-disable-next-line vuejs-accessibility/form-control-has-label -->
        <input
          ref="picker"
          class="picker"
          type="date"
          tabindex="-1"
          aria-hidden="true"
          :max="today"
          :min="start ?? undefined"
          :value="start ?? chosen ?? ''"
          @change="onPicked"
          @input="onPicked"
        />
        <button
          ref="button"
          type="button"
          class="open"
          :class="{ pending: step === 'end' }"
          :aria-label="
            step === 'end' ? 'Choose the end date' : interval ? 'Choose dates' : 'Choose date'
          "
          aria-haspopup="dialog"
          :popovertarget="calendarId"
          @click="onOpen"
        >
          <svg aria-hidden="true" width="18" height="18" viewBox="0 0 18 18">
            <rect
              x="2.5"
              y="3.5"
              width="13"
              height="12"
              rx="2"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
            />
            <path d="M2.5 7.5h13M6 2v3M12 2v3" stroke="currentColor" stroke-width="1.5" />
            <!-- The end marker: a bar at the end of the week row (ADR-0064, decision 3). -->
            <path
              v-if="step === 'end'"
              d="M6 11.5h5M11.5 9.5v4"
              stroke="currentColor"
              stroke-width="1.5"
            />
          </svg>
          <span v-if="step === 'end'" class="open-label">End date</span>
        </button>
      </span>
    </div>
    <UiDateCalendar
      :id="calendarId"
      :anchor="control"
      :today="today"
      :latest="today"
      :value="chosen"
      :phase="step"
      :start="start"
      @choose="choose"
      @closed="button?.focus()"
    />
    <div class="slot">
      <p v-if="shown" :id="messageId" class="message" role="alert">
        <UiValidationIcon :level="shown.level" />
        <span>{{ shown.text }}</span>
      </p>
      <!-- The line is kept when empty, so nothing below moves as the reading comes and goes
         (docs/design/patterns.md, Entering data). -->
      <p v-else-if="note" :id="noteId" class="note">{{ note }}</p>
    </div>
  </div>
</template>

<style scoped>
.field {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.row {
  display: flex;
  align-items: flex-end;
  gap: var(--space-2);
}

.label {
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  gap: var(--space-2);
  min-inline-size: 0;
}

.label-text {
  font-weight: var(--body-strong-weight);
}

.control {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.input {
  flex: 1 1 auto;
  min-inline-size: 0;
  min-block-size: var(--control-lg);
  padding: 0 var(--space-3);
  border: 1px solid var(--control);
  border-radius: var(--radius-md);
  background: var(--bg);
  color: var(--ink);
  font-weight: var(--label-weight);
  font-variant-numeric: tabular-nums;
}

.opener {
  position: relative;
  flex: none;
}

.picker {
  position: absolute;
  inset: 0;
  inline-size: 100%;
  block-size: 100%;
  padding: 0;
  border: 0;
  opacity: 0;
  pointer-events: none;
}

.open {
  position: relative;
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  inline-size: var(--control-lg);
  block-size: var(--control-lg);
  padding: 0;
  border: 1px solid var(--control);
  border-radius: var(--radius-md);
  background: var(--bg);
  color: var(--ink);
  cursor: pointer;
}

.open:hover {
  background: var(--surface-2);
}

/* The end step: a visible label and the outline of the next thing to do (ADR-0064,
   decision 3). */
.open.pending {
  gap: var(--space-2);
  inline-size: auto;
  padding: 0 var(--space-3);
  border: 2px solid var(--signal);
  font-weight: var(--label-weight);
}

.open:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: 2px;
}

.error .input {
  border: 2px solid var(--error);
  padding: 0 calc(var(--space-3) - 1px);
}

/* The line kept for the reading or the message, said or not, space-1 under the control
   (ADR-0062, ADR-0063). */
.slot {
  min-block-size: var(--message-line);
}

.note {
  color: var(--ink-2);
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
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
