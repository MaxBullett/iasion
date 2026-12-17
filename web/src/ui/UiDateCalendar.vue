<script setup lang="ts">
// The date field's calendar (docs/design/components.md, Date field; ADR-0057, ADR-0058):
// a month of days for the dates near today, opened by the field's button. Its title goes
// to the twelve months of the year and from there to twelve years, so another year is
// two presses away. It is part of the field, not a Dialog, so it may open inside one: a
// popover in the top layer, so the browser closes it alone on Escape or a click
// elsewhere and no overflow of a dialog clips it. It opens below the field or above it,
// whichever it fits, and stays in the window (calendar.ts). The keyboard follows the
// WAI-ARIA Authoring Practices date picker dialog. Weeks start on Monday on every device,
// and every month shows six weeks, so the calendar keeps its size as it pages. Days,
// months and years after the latest date are shown but cannot be chosen. In an interval
// field it picks a period in two steps, start then end, naming the step above its title
// and staying open after the start, the range following the pointer (ADR-0064); in the
// end step the step name says that the start chosen again keeps that one day. It opens
// on what the field holds, and Today, at the end of the same top row, brings back
// today's month without choosing it (ADR-0068). The same calendar serves every device,
// its targets touch-sized with a coarse pointer (ADR-0066).
import { computed, nextTick, ref } from 'vue'
import { calendarPlace, calendarWidth, yearsFrom } from './calendar'
import { dateLabel } from './readDate'

const props = defineProps<{
  id: string
  /** What the calendar opens beside: the field's control. */
  anchor: HTMLElement | null
  /** `YYYY-MM-DD`, marked as today. */
  today: string
  /** `YYYY-MM-DD`, the latest day that can be chosen. */
  latest: string
  /** `YYYY-MM-DD`, the field's date, or `null`. */
  value: string | null
  /** The period the field holds, marked (ADR-0066, decision 4). */
  period?: { first: string; last: string } | null
  /** In an interval field, the step the field is in (ADR-0064, decision 3). */
  phase?: 'start' | 'end' | null
  /** In the end step, the start already chosen, `YYYY-MM-DD`. */
  start?: string | null
}>()

const emit = defineEmits<{ choose: [date: string]; closed: [] }>()

type View = 'days' | 'months' | 'years'

const root = ref<HTMLElement | null>(null)
const body = ref<HTMLElement | null>(null)
const view = ref<View>('days')
/** The month shown, as its first day. */
const month = ref(firstOf(props.today))
/** The day that takes focus among the days. */
const focusDate = ref(props.today)
/** The year whose months are shown, and the month among them that takes focus. */
const shownYear = ref(yearOf(props.today))
const focusMonth = ref(firstOf(props.today))
/** The first of the twelve years shown, and the year among them that takes focus. */
const yearsStart = ref(yearOf(props.today) - 11)
const focusYear = ref(yearOf(props.today))
/** Not shown until placed, so it never flashes where it was last. */
const placed = ref(false)
/** The height of the six weeks, kept by the months and the years. */
const bodyHeight = ref<number | null>(null)
const titleId = `${props.id}-title`
/** The day under the pointer, for the range shown in the end step. */
const hovered = ref<string | null>(null)

/** The step's name; in the end step it says how to keep one day (ADR-0068, decision 2). */
const prompt = computed(() => {
  switch (props.phase) {
    case 'start':
      return 'Choose the start date'
    case 'end':
      return props.start
        ? `Choose the end date, or ${dayAndMonth(props.start)} again for one day`
        : 'Choose the end date'
    default:
      return null
  }
})

/** "1 Oct": the day and month of a date's label, without its weekday and year. */
function dayAndMonth(date: string): string {
  return dateLabel(date)
    .replace(/^\S+ /, '')
    .replace(/ \d{4}$/, '')
}

/**
 * In the end step, the days from the start to the one pointed at or focused; otherwise
 * the days inside the period the field holds.
 */
function inRange(date: string): boolean {
  if (props.phase === 'end' && props.start) {
    const end = hovered.value ?? focusDate.value
    return end > props.start && date > props.start && date <= end
  }
  const period = props.period
  return !!period && date > period.first && date < period.last
}

/** Whether a day is chosen: the field's date, the start, or either end of its period. */
function isSelected(date: string): boolean {
  if (date === props.value) return true
  if (props.phase === 'end' && date === props.start) return true
  return !!props.period && (date === props.period.first || date === props.period.last)
}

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

function yearOf(date: string): number {
  return Number(date.slice(0, 4))
}

function monthIndexOf(date: string): number {
  return Number(date.slice(5, 7)) - 1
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

/** The day of `date` in the month starting `first`, or that month's last day. */
function sameDayIn(first: string, date: string): string {
  const last = Number(addDays(firstOf(addMonths(first, 1)), -1).slice(8))
  return `${first.slice(0, 8)}${String(Math.min(Number(date.slice(8)), last)).padStart(2, '0')}`
}

/** 0 for Monday to 6 for Sunday. */
const weekday = (date: string) => (new Date(asTime(date)).getUTCDay() + 6) % 7

const latestYear = computed(() => yearOf(props.latest))
/** Today, or the latest date if today is after it. */
const todayShown = computed(() => (props.today > props.latest ? props.latest : props.today))
/** Whether Today would change nothing: today's month shown, the focus on today. */
const atToday = computed(
  () =>
    view.value === 'days' &&
    month.value === firstOf(todayShown.value) &&
    focusDate.value === todayShown.value,
)
const latestMonth = computed(() => firstOf(props.latest))
/** The last day that can be shown: the end of the latest date's month. */
const lastShown = computed(() => addDays(firstOf(addMonths(latestMonth.value, 1)), -1))

// --- What is shown ---------------------------------------------------------------------

const title = computed(() => {
  switch (view.value) {
    case 'days':
      return `${monthNames[monthIndexOf(month.value)]} ${yearOf(month.value)}`
    case 'months':
      return String(shownYear.value)
    case 'years':
      return `${yearsStart.value} – ${yearsStart.value + 11}`
  }
  return ''
})

const titleLabel = computed(() =>
  view.value === 'days' ? `${title.value}, choose month and year` : `${title.value}, choose year`,
)

const stepLabels: Record<View, [string, string]> = {
  days: ['Previous month', 'Next month'],
  months: ['Previous year', 'Next year'],
  years: ['Previous years', 'Next years'],
}

/** Six weeks of the month shown, Monday first; days of other months are `null`. */
const weeks = computed(() => {
  const first = month.value
  const days: (string | null)[] = Array.from({ length: weekday(first) }, () => null)
  for (let day = first; day.slice(0, 7) === first.slice(0, 7); day = addDays(day, 1)) {
    days.push(day)
  }
  while (days.length < 42) days.push(null)
  return Array.from({ length: 6 }, (_, index) => days.slice(index * 7, index * 7 + 7))
})

interface Cell {
  key: string
  text: string
  name: string
  disabled: boolean
  selected: boolean
}

/** The twelve months of the year shown, three to a row. */
const monthRows = computed<Cell[][]>(() => {
  const cells = monthNames.map((name, index) => {
    const key = `${shownYear.value}-${String(index + 1).padStart(2, '0')}-01`
    return {
      key,
      text: name.slice(0, 3),
      name: `${name} ${shownYear.value}`,
      disabled: key > props.latest,
      selected: props.value !== null && firstOf(props.value) === key,
    }
  })
  return rows(cells)
})

/** The twelve years shown, three to a row. */
const yearRows = computed<Cell[][]>(() => {
  const cells = Array.from({ length: 12 }, (_, index) => {
    const year = yearsStart.value + index
    return {
      key: String(year),
      text: String(year),
      name: String(year),
      disabled: year > latestYear.value,
      selected: props.value !== null && yearOf(props.value) === year,
    }
  })
  return rows(cells)
})

function rows(cells: Cell[]): Cell[][] {
  return Array.from({ length: 4 }, (_, index) => cells.slice(index * 3, index * 3 + 3))
}

const nextDisabled = computed(() => {
  switch (view.value) {
    case 'days':
      return firstOf(addMonths(month.value, 1)) > props.latest
    case 'months':
      return shownYear.value + 1 > latestYear.value
    case 'years':
      return yearsStart.value + 12 > latestYear.value
  }
  return false
})

/** The key of the cell that takes focus in the view shown. */
const focusKey = computed(() => {
  switch (view.value) {
    case 'days':
      return focusDate.value
    case 'months':
      return focusMonth.value
    case 'years':
      return String(focusYear.value)
  }
  return ''
})

function dayOf(date: string): number {
  return Number(date.slice(8))
}

// --- Opening, placing and closing ------------------------------------------------------

function onBeforeToggle(event: Event) {
  if ((event as ToggleEvent).newState !== 'open') return
  const start = props.value ?? props.period?.first ?? props.start ?? todayShown.value
  view.value = 'days'
  hovered.value = null
  focusDate.value = start
  month.value = firstOf(start)
  placed.value = false
  bodyHeight.value = null
}

function onToggle(event: Event) {
  if ((event as ToggleEvent).newState === 'open') {
    place()
    bodyHeight.value = body.value?.offsetHeight ?? null
    placed.value = true
    window.addEventListener('resize', place)
    window.addEventListener('scroll', place, true)
    void nextTick(focusCell)
  } else {
    window.removeEventListener('resize', place)
    window.removeEventListener('scroll', place, true)
    emit('closed')
  }
}

/**
 * Beside the field, as wide as it but at least 16rem, within the window. With a coarse
 * pointer at least seven control-lg days wide, with their spacing and the padding
 * (ADR-0066, decision 1).
 */
function place() {
  const element = root.value
  if (!props.anchor || !element) return
  const rect = props.anchor.getBoundingClientRect()
  const rem = parseFloat(getComputedStyle(document.documentElement).fontSize)
  const margin = rem / 2
  const coarse = window.matchMedia('(pointer: coarse)').matches
  const minimum = coarse ? 7 * 2.75 * rem + 8 * 2 + 2 * (rem / 2) + 2 : 16 * rem
  const width = calendarWidth(rect.width, minimum, window.innerWidth, margin)
  element.style.inlineSize = `${width}px`
  const { top, left } = calendarPlace(
    rect,
    { width, height: element.offsetHeight },
    { width: window.innerWidth, height: window.innerHeight },
    rem / 4,
    margin,
  )
  element.style.top = `${top}px`
  element.style.left = `${left}px`
}

function hide() {
  root.value?.hidePopover()
}

/** Focus leaving the calendar closes it, so Tab never strands it open. */
function onFocusout(event: FocusEvent) {
  const next = event.relatedTarget as Node | null
  if (next && !root.value?.contains(next)) hide()
}

function focusCell() {
  body.value?.querySelector<HTMLElement>(`[data-key="${focusKey.value}"]`)?.focus()
}

// --- Days ------------------------------------------------------------------------------

/**
 * Choosing a day writes it into the field. A start, or in the end step a day before the
 * start (the new start), keeps the calendar open for the end (ADR-0064, decision 5).
 */
function choose(date: string) {
  if (date > props.latest) return
  emit('choose', date)
  const startChosen =
    props.phase === 'start' || (props.phase === 'end' && !!props.start && date < props.start)
  if (!startChosen) hide()
}

/** Today's month, with the focus on today; nothing is chosen (ADR-0066, decision 5). */
function goToToday() {
  view.value = 'days'
  moveTo(todayShown.value)
}

function moveTo(date: string) {
  const target = date > lastShown.value ? lastShown.value : date
  focusDate.value = target
  month.value = firstOf(target)
  void nextTick(focusCell)
}

function pageDays(months: number) {
  month.value = firstOf(addMonths(month.value, months))
  focusDate.value = addMonths(focusDate.value, months)
  if (focusDate.value > lastShown.value) focusDate.value = lastShown.value
}

function onDaysKey(event: KeyboardEvent) {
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

// --- Months ----------------------------------------------------------------------------

/** From the days to the months of the year shown. */
function showMonths() {
  view.value = 'months'
  shownYear.value = yearOf(month.value)
  focusMonth.value = month.value
  void nextTick(focusCell)
}

function chooseMonth(first: string) {
  if (first > props.latest) return
  view.value = 'days'
  month.value = first
  const day = sameDayIn(first, focusDate.value)
  focusDate.value = day > lastShown.value ? lastShown.value : day
  void nextTick(focusCell)
}

function moveToMonth(first: string) {
  const target = first > latestMonth.value ? latestMonth.value : first
  focusMonth.value = target
  shownYear.value = yearOf(target)
  void nextTick(focusCell)
}

function onMonthsKey(event: KeyboardEvent) {
  const steps: Record<string, number> = {
    ArrowLeft: -1,
    ArrowRight: 1,
    ArrowUp: -3,
    ArrowDown: 3,
    PageUp: -12,
    PageDown: 12,
  }
  const step = steps[event.key]
  if (step !== undefined) {
    event.preventDefault()
    moveToMonth(addMonths(focusMonth.value, step))
  } else if (event.key === 'Enter' || event.key === ' ') {
    event.preventDefault()
    chooseMonth(focusMonth.value)
  }
}

// --- Years -----------------------------------------------------------------------------

/** From the months to the twelve years around the year shown. */
function showYears() {
  view.value = 'years'
  yearsStart.value = yearsFrom(shownYear.value, latestYear.value)
  focusYear.value = shownYear.value
  void nextTick(focusCell)
}

function chooseYear(year: number) {
  if (year > latestYear.value) return
  view.value = 'months'
  shownYear.value = year
  const first = `${year}${focusMonth.value.slice(4)}`
  focusMonth.value = first > latestMonth.value ? latestMonth.value : first
  void nextTick(focusCell)
}

function moveToYear(year: number) {
  const target = Math.min(year, latestYear.value)
  focusYear.value = target
  yearsStart.value = yearsFrom(target, latestYear.value)
  void nextTick(focusCell)
}

function onYearsKey(event: KeyboardEvent) {
  const steps: Record<string, number> = {
    ArrowLeft: -1,
    ArrowRight: 1,
    ArrowUp: -3,
    ArrowDown: 3,
    PageUp: -12,
    PageDown: 12,
  }
  const step = steps[event.key]
  if (step !== undefined) {
    event.preventDefault()
    moveToYear(focusYear.value + step)
  } else if (event.key === 'Enter' || event.key === ' ') {
    event.preventDefault()
    chooseYear(focusYear.value)
  }
}

// --- The head --------------------------------------------------------------------------

function zoomOut() {
  if (view.value === 'days') showMonths()
  else if (view.value === 'months') showYears()
}

function step(direction: -1 | 1) {
  switch (view.value) {
    case 'days':
      pageDays(direction)
      break
    case 'months':
      shownYear.value += direction
      focusMonth.value = `${shownYear.value}${focusMonth.value.slice(4)}`
      if (focusMonth.value > latestMonth.value) focusMonth.value = latestMonth.value
      break
    case 'years':
      yearsStart.value += 12 * direction
      focusYear.value = Math.min(focusYear.value + 12 * direction, latestYear.value)
      break
  }
}

function onKeydown(event: KeyboardEvent) {
  if (view.value === 'days') onDaysKey(event)
  else if (view.value === 'months') onMonthsKey(event)
  else onYearsKey(event)
}
</script>

<template>
  <div
    :id="id"
    ref="root"
    class="calendar"
    :class="{ placed }"
    popover="auto"
    role="dialog"
    :aria-labelledby="titleId"
    @beforetoggle="onBeforeToggle"
    @toggle="onToggle"
    @focusout="onFocusout"
  >
    <div class="top" :class="{ stepped: prompt }">
      <p v-if="prompt" class="prompt">{{ prompt }}</p>
      <button type="button" class="today" :disabled="atToday" @click="goToToday">Today</button>
    </div>
    <div class="head">
      <button type="button" class="step" :aria-label="stepLabels[view][0]" @click="step(-1)">
        <svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14">
          <path d="M9 2L4 7l5 5" fill="none" stroke="currentColor" stroke-width="1.6" />
        </svg>
      </button>
      <h2 class="title">
        <button
          v-if="view !== 'years'"
          type="button"
          class="zoom"
          :aria-label="titleLabel"
          @click="zoomOut"
        >
          <span :id="titleId">{{ title }}</span>
          <svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12">
            <path d="M3 4.5l3 3 3-3" fill="none" stroke="currentColor" stroke-width="1.5" />
          </svg>
        </button>
        <span v-else :id="titleId">{{ title }}</span>
      </h2>
      <button
        type="button"
        class="step"
        :aria-label="stepLabels[view][1]"
        :disabled="nextDisabled"
        @click="step(1)"
      >
        <svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14">
          <path d="M5 2l5 5-5 5" fill="none" stroke="currentColor" stroke-width="1.6" />
        </svg>
      </button>
    </div>
    <!-- Focus is on one cell at a time (a roving tabindex), and the grid handles the keys
         for all of them (WAI-ARIA date picker dialog). -->
    <div ref="body" class="body" :style="bodyHeight ? { blockSize: `${bodyHeight}px` } : undefined">
      <!-- eslint-disable-next-line vuejs-accessibility/interactive-supports-focus -->
      <table
        v-if="view === 'days'"
        class="grid"
        role="grid"
        :aria-labelledby="titleId"
        @keydown="onKeydown"
      >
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
                :data-key="date"
                :tabindex="date === focusKey ? 0 : -1"
                :aria-label="dateLabel(date)"
                :class="{ 'in-range': inRange(date) }"
                :aria-selected="isSelected(date)"
                :aria-current="date === today ? 'date' : undefined"
                :aria-disabled="date > latest ? 'true' : undefined"
                @click="choose(date)"
                @pointerenter="hovered = date"
                @pointerleave="hovered = null"
              >
                {{ dayOf(date) }}
              </td>
              <td v-else role="gridcell"></td>
            </template>
          </tr>
        </tbody>
      </table>
      <!-- eslint-disable-next-line vuejs-accessibility/interactive-supports-focus -->
      <table v-else class="grid wide" role="grid" :aria-labelledby="titleId" @keydown="onKeydown">
        <tbody>
          <tr v-for="(cells, row) in view === 'months' ? monthRows : yearRows" :key="row">
            <!-- The grid handles the keys for every cell (WAI-ARIA date picker dialog). -->
            <!-- eslint-disable-next-line vuejs-accessibility/click-events-have-key-events -->
            <td
              v-for="cell in cells"
              :key="cell.key"
              class="day"
              role="gridcell"
              :data-key="cell.key"
              :tabindex="cell.key === focusKey ? 0 : -1"
              :aria-label="cell.name"
              :aria-selected="cell.selected"
              :aria-disabled="cell.disabled ? 'true' : undefined"
              @click="view === 'months' ? chooseMonth(cell.key) : chooseYear(Number(cell.key))"
            >
              {{ cell.text }}
            </td>
          </tr>
        </tbody>
      </table>
    </div>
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
  visibility: hidden;
}

.calendar.placed {
  visibility: visible;
}

/* The step's name and Today, in every mode, so the calendar keeps its shape (ADR-0068,
   decision 1). */
.top {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-block-size: var(--control-md);
  margin-block-end: var(--space-1);
}

/* Room for the step's name on two lines, which it takes in the end step at phone width,
   in both steps, so the days never move between them. */
.top.stepped {
  min-block-size: max(var(--control-md), calc(2 * var(--message-line)));
}

.prompt {
  min-inline-size: 0;
  color: var(--ink-2);
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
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
  white-space: nowrap;
}

.zoom {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  min-block-size: var(--control-md);
  padding: 0 var(--space-2);
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: inherit;
  font: inherit;
  cursor: pointer;
}

.zoom:hover {
  background: var(--surface-3);
}

.zoom:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: 1px;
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

.grid.wide {
  block-size: 100%;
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

.day.in-range {
  background: var(--surface-3);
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

/* An action link (components.md, Button; ADR-0068, decision 3). */
.today {
  flex: none;
  margin-inline-start: auto;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--ink);
  font: inherit;
  font-weight: var(--label-weight);
  text-decoration: underline;
  text-decoration-color: var(--signal);
  text-decoration-thickness: 2px;
  text-underline-offset: 3px;
  cursor: pointer;
}

.today:disabled {
  color: var(--ink-3);
  text-decoration: none;
  cursor: default;
}

.today:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: 2px;
}

/* Touch-sized targets with a coarse pointer (ADR-0066, decision 1). */
@media (pointer: coarse) {
  .calendar {
    padding: var(--space-2);
  }

  .day {
    block-size: var(--control-lg);
  }

  .step {
    inline-size: var(--control-lg);
    block-size: var(--control-lg);
  }

  .top,
  .top.stepped,
  .zoom {
    min-block-size: max(var(--control-lg), calc(2 * var(--message-line)));
  }

  .today {
    min-block-size: var(--control-lg);
    padding-inline: var(--space-2);
  }
}
</style>
