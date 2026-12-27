<script setup lang="ts">
// A date field (docs/design/components.md, Date field; ADR-0057, ADR-0058): a date typed
// as text, read as it is typed with the grammar in readDate.ts. While typing, the
// reading shows below; on leaving the field or on Enter the text becomes the reading,
// so what is saved is what is shown. What cannot be read is said at the field once it
// is left, and kept as typed. The line below is kept even when empty, as under every
// control (ADR-0062), so nothing moves under the pointer as the reading comes and goes.
// A button at its end opens the field's own calendar, on every device (ADR-0066);
// nothing steps the date. While it holds something, a button inside it empties it, as in
// every field (ADR-0075, decision 21). Today, the latest date, only decides what a missing year means
// and which days can be picked: a date after it is still the API's to refuse (ADR-0030).
//
// An interval field takes a date or a period, and says so in its line. Its button picks
// a period in two steps, start then end; what the field holds decides the step, and in
// the end step the button changes its icon only. The calendar says what is missing, not
// the line under the field it covers (ADR-0064, ADR-0066, ADR-0067).
import { computed, ref } from 'vue'
import UiClearButton from './UiClearButton.vue'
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
 * The line below the field: the reading while it differs from what the field shows (in
 * the end step, the start alone); in an interval field otherwise the hint.
 */
const note = computed(() => {
  if (shown.value) return null
  const current = reading.value
  const shownAs = textFor(current)
  if (shownAs !== null && text.value.trim() !== shownAs) {
    return current.kind === 'interval' && current.start === current.end
      ? dateLabel(current.start)
      : readingText(current)
  }
  return interval.value ? hint : null
})

/** The date the field holds, for the calendar. */
const chosen = computed(() => {
  const current = reading.value
  if (current.kind === 'date') return current.date
  return current.kind === 'interval' && current.start === current.end && !start.value
    ? current.start
    : null
})

/** The period the field holds, marked in the calendar (ADR-0066, decision 4). */
const period = computed(() => {
  const current = reading.value
  return current.kind === 'interval' && current.start !== current.end
    ? { first: current.start, last: current.end }
    : null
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

function clear() {
  text.value = ''
  left.value = false
  inputElement.value?.focus()
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Enter') settle()
}

/**
 * A date picked in the calendar. In an interval field the start step writes it followed
 * by " to ", with the cursor after it; the end step completes the period, the start
 * itself keeps that one day, and a day before the start becomes the new start (ADR-0064,
 * decisions 3 and 5; ADR-0066, decision 3).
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
</script>

<template>
  <div class="field" :class="shown?.level">
    <div class="row">
      <div class="labelled">
        <label class="label-text" :for="id">{{ label }}</label>
        <div ref="control" class="control">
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
          <UiClearButton v-if="text" class="clear" tabindex="-1" :label="label" @click="clear" />
        </div>
      </div>
      <span class="opener">
        <button
          ref="button"
          type="button"
          class="open"
          :aria-label="
            step === 'end' ? 'Choose the end date' : interval ? 'Choose dates' : 'Choose date'
          "
          aria-haspopup="dialog"
          :popovertarget="calendarId"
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
            <!-- The end mark: a bar at the end of the week row, the only change in the end
                 step (ADR-0066, decision 2). -->
            <path
              v-if="step === 'end'"
              d="M6 11.5h5M11.5 9.5v4"
              stroke="currentColor"
              stroke-width="1.5"
            />
          </svg>
        </button>
      </span>
    </div>
    <UiDateCalendar
      :id="calendarId"
      :anchor="control"
      :today="today"
      :latest="today"
      :value="chosen"
      :period="period"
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

.labelled {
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
  position: relative;
  display: flex;
}

.input {
  flex: 1 1 auto;
  min-inline-size: 0;
  min-block-size: var(--control-lg);
  /* Room for the button that empties it, there or not, so the text never moves. */
  padding: 0 calc(var(--control-sm) + var(--space-1)) 0 var(--space-3);
  border: 1px solid var(--control);
  border-radius: var(--radius-md);
  background: var(--bg);
  color: var(--ink);
  font-weight: var(--label-weight);
  font-variant-numeric: tabular-nums;
}

.clear {
  position: absolute;
  inset-inline-end: calc(var(--space-2) + 1px);
  inset-block: 0;
  margin-block: auto;
}

.opener {
  position: relative;
  flex: none;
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

.open:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: 2px;
}

.error .input {
  border: 2px solid var(--error);
  padding: 0 calc(var(--control-sm) + var(--space-1) - 1px) 0 calc(var(--space-3) - 1px);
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
