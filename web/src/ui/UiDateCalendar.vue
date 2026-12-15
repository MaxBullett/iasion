<script setup lang="ts">
// The date field's calendar (docs/design/components.md, Date field; ADR-0057): a month
// of days for the dates near today, opened by the field's button. It is part of the
// field, not a Dialog, so it may open inside one: a popover in the top layer, placed
// below the field, so the browser closes it alone on Escape or a click elsewhere and
// no overflow of a dialog clips it. The keyboard follows the WAI-ARIA Authoring
// Practices date picker dialog. Weeks start on Monday on every device; months page,
// years are typed. Days after the latest date are shown but cannot be chosen.
import { computed, nextTick, ref } from 'vue'
import { dateLabel } from './readDate'

const props = defineProps<{
  id: string
  /** What the calendar opens below: the field's control. */
  anchor: HTMLElement | null
  /** `YYYY-MM-DD`, marked as today. */
  today: string
  /** `YYYY-MM-DD`, the latest day that can be chosen. */
  latest: string
  /** `YYYY-MM-DD`, the field's date, or `null`. */
  value: string | null
}>()

const emit = defineEmits<{ choose: [date: string]; closed: [] }>()

const root = ref<HTMLElement | null>(null)
const grid = ref<HTMLTableElement | null>(null)
/** The month shown, as its first day. */
const month = ref(firstOf(props.today))
/** The day that takes focus in the grid. */
const focusDate = ref(props.today)
const titleId = `${props.id}-title`

const monthNames = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
]
const weekdays = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']

// --- Dates as `YYYY-MM-DD`, through UTC midnights so no time zone shifts them ---------

const asTime = (date: string) => Date.parse(`${date}T00:00:00Z`)
const asDate = (time: number) => new Date(time).toISOString().slice(0, 10)
const DAY = 86_400_000

function firstOf(date: string): string {
  return `${date.slice(0, 7)}-01`
}

function addDays(date: string, days: number): string {
  return asDate(asTime(date) + days * DAY)
}

/** The same day `months` months on, or the month's last day if it is shorter. */
function addMonths(date: string, months: number): string {
  const [year, month, day] = date.split('-').map(Number) as [number, number, number]
  const first = new Date(Date.UTC(year, month - 1 + months, 1))
  const last = new Date(Date.UTC(first.getUTCFullYear(), first.getUTCMonth() + 1, 0)).getUTCDate()
  first.setUTCDate(Math.min(day, last))
  return first.toISOString().slice(0, 10)
}

/** 0 for Monday to 6 for Sunday. */
const weekday = (date: string) => (new Date(asTime(date)).getUTCDay() + 6) % 7

/** The last day that can be shown: the end of the latest date's month. */
const lastShown = computed(() => addDays(firstOf(addMonths(firstOf(props.latest), 1)), -1))

const title = computed(() => {
  const [year, number] = month.value.split('-').map(Number) as [number, number]
  return `${monthNames[number - 1]} ${year}`
})

/** The weeks of the month shown, Monday first; days of other months are `null`. */
const weeks = computed(() => {
  const first = month.value
  const days: (string | null)[] = Array.from({ length: weekday(first) }, () => null)
  for (let day = first; day.slice(0, 7) === first.slice(0, 7); day = addDays(day, 1)) {
    days.push(day)
  }
  while (days.length % 7 !== 0) days.push(null)
  return Array.from({ length: days.length / 7 }, (_, index) => days.slice(index * 7, index * 7 + 7))
})

const nextDisabled = computed(() => addMonths(month.value, 1) > props.latest)

function dayOf(date: string): number {
  return Number(date.slice(8))
}

// --- Opening, placing and closing ------------------------------------------------------

function onToggle(event: Event) {
  if ((event as ToggleEvent).newState === 'open') {
    const start = props.value ?? (props.today > props.latest ? props.latest : props.today)
    focusDate.value = start
    month.value = firstOf(start)
    place()
    window.addEventListener('resize', place)
    void nextTick(focusCell)
  } else {
    window.removeEventListener('resize', place)
    emit('closed')
  }
}

/** Below the anchor, as wide as it but at least 16rem, within the window. */
function place() {
  const element = root.value
  if (!props.anchor || !element) return
  const rect = props.anchor.getBoundingClientRect()
  const rem = parseFloat(getComputedStyle(document.documentElement).fontSize)
  const margin = rem / 2
  const width = Math.min(Math.max(rect.width, 16 * rem), window.innerWidth - 2 * margin)
  const left = Math.min(Math.max(rect.left, margin), window.innerWidth - width - margin)
  element.style.inlineSize = `${width}px`
  element.style.left = `${left}px`
  element.style.top = `${rect.bottom + rem / 4}px`
}

function hide() {
  root.value?.hidePopover()
}

/** Focus leaving the calendar closes it, so Tab never strands it open. */
function onFocusout(event: FocusEvent) {
  const next = event.relatedTarget as Node | null
  if (next && !root.value?.contains(next)) hide()
}

// --- Choosing --------------------------------------------------------------------------

function choose(date: string) {
  if (date > props.latest) return
  emit('choose', date)
  hide()
}

function focusCell() {
  grid.value?.querySelector<HTMLElement>(`[data-date="${focusDate.value}"]`)?.focus()
}

function moveTo(date: string) {
  const target = date > lastShown.value ? lastShown.value : date
  focusDate.value = target
  month.value = firstOf(target)
  void nextTick(focusCell)
}

function page(months: number) {
  month.value = firstOf(addMonths(month.value, months))
  focusDate.value = addMonths(focusDate.value, months)
  if (focusDate.value > lastShown.value) focusDate.value = lastShown.value
}

function onKeydown(event: KeyboardEvent) {
  const from = focusDate.value
  const moves: Record<string, () => string> = {
    ArrowLeft: () => addDays(from, -1),
    ArrowRight: () => addDays(from, 1),
    ArrowUp: () => addDays(from, -7),
    ArrowDown: () => addDays(from, 7),
    Home: () => addDays(from, -weekday(from)),
    End: () => addDays(from, 6 - weekday(from)),
    PageUp: () => addMonths(from, event.shiftKey ? -12 : -1),
    PageDown: () => addMonths(from, event.shiftKey ? 12 : 1),
  }
  const move = moves[event.key]
  if (move) {
    event.preventDefault()
    moveTo(move())
  } else if (event.key === 'Enter' || event.key === ' ') {
    event.preventDefault()
    choose(from)
  }
}
</script>

<template>
  <div
    :id="id"
    ref="root"
    class="calendar"
    popover="auto"
    role="dialog"
    :aria-labelledby="titleId"
    @toggle="onToggle"
    @focusout="onFocusout"
  >
    <div class="head">
      <button type="button" class="step" aria-label="Previous month" @click="page(-1)">
        <svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14">
          <path d="M9 2L4 7l5 5" fill="none" stroke="currentColor" stroke-width="1.6" />
        </svg>
      </button>
      <h2 :id="titleId" class="title">{{ title }}</h2>
      <button
        type="button"
        class="step"
        aria-label="Next month"
        :disabled="nextDisabled"
        @click="page(1)"
      >
        <svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14">
          <path d="M5 2l5 5-5 5" fill="none" stroke="currentColor" stroke-width="1.6" />
        </svg>
      </button>
    </div>
    <!-- Focus is on one day at a time (a roving tabindex), and the grid handles the keys
         for all of them (WAI-ARIA date picker dialog). -->
    <!-- eslint-disable-next-line vuejs-accessibility/interactive-supports-focus -->
    <table ref="grid" class="grid" role="grid" :aria-labelledby="titleId" @keydown="onKeydown">
      <thead>
        <tr>
          <th v-for="name in weekdays" :key="name" scope="col">{{ name }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(week, row) in weeks" :key="row">
          <template v-for="(date, column) in week" :key="date ?? `blank-${row}-${column}`">
            <!-- The grid handles the keys for every day (WAI-ARIA date picker dialog). -->
            <!-- eslint-disable-next-line vuejs-accessibility/click-events-have-key-events -->
            <td
              v-if="date"
              class="day"
              role="gridcell"
              :data-date="date"
              :tabindex="date === focusDate ? 0 : -1"
              :aria-label="dateLabel(date)"
              :aria-selected="date === value"
              :aria-current="date === today ? 'date' : undefined"
              :aria-disabled="date > latest ? 'true' : undefined"
              @click="choose(date)"
            >
              {{ dayOf(date) }}
            </td>
            <td v-else role="gridcell"></td>
          </template>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.calendar {
  position: fixed;
  inset: auto;
  margin: 0;
  padding: var(--space-3);
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--bg);
  color: var(--ink);
}

.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  margin-block-end: var(--space-2);
}

.title {
  font-size: inherit;
  font-weight: var(--body-strong-weight);
}

.step {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  inline-size: var(--control-md);
  block-size: var(--control-md);
  padding: 0;
  border: 0;
  border-radius: var(--radius-pill);
  background: transparent;
  color: var(--ink);
  cursor: pointer;
}

.step:hover:not(:disabled) {
  background: var(--surface-3);
}

.step:disabled {
  color: var(--ink-3);
  cursor: default;
}

.step:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: 1px;
}

.grid {
  inline-size: 100%;
  table-layout: fixed;
  border-collapse: separate;
  border-spacing: 2px;
}

th {
  padding-block-end: var(--space-1);
  color: var(--ink-2);
  font-size: var(--label-size);
  font-weight: var(--label-weight);
  text-align: center;
}

.day {
  block-size: var(--control-md);
  border-radius: var(--radius-sm);
  text-align: center;
  font-variant-numeric: tabular-nums;
  cursor: pointer;
}

.day:hover:not([aria-disabled='true']) {
  background: var(--surface-3);
}

.day[aria-current='date'] {
  font-weight: var(--body-strong-weight);
  box-shadow: inset 0 0 0 1px var(--control);
}

.day[aria-selected='true'] {
  background: var(--signal);
  color: var(--on-signal);
}

.day[aria-disabled='true'] {
  color: var(--ink-3);
  cursor: default;
}

.day:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: 1px;
}
</style>
