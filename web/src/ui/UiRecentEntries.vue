<script setup lang="ts">
// Recent entries (docs/design/components.md, Recent entries; ADR-0074): what a form
// saved, latest first, read from the API so it survives a reload and shows where work
// stopped. Each row shows which way the money went by an icon and a signed amount,
// never by colour. Three rows at first; "Show more" fetches the next ten. While the list loads,
// its heading and three skeleton rows stand in, and three while more load; when it
// cannot be read, an error box with "Try again". Not shown while empty, but the room of the
// skeleton stays, so that a page scrolled to the form does not jump. A row a save
// adds flashes once: its `surface-3` fill fades out over about 1.5 seconds, or under
// reduced motion holds for two and goes without fading. Each save is said once to
// screen readers by a visually hidden status region; the list is not live. A row ends in
// the `actions` slot, its row actions (ADR-0075).
import { computed, nextTick, ref, watch } from 'vue'
import UiButton from './UiButton.vue'
import UiErrorBox from './UiErrorBox.vue'
import type { RecentEntry } from './recentEntries'

/** What the direction icon says to screen readers (ADR-0074, decision 2). */
const directionNames: Record<RecentEntry['direction'], string> = {
  in: 'Money in',
  out: 'Money out',
  transfer: 'Transfer',
}

const props = defineProps<{
  id: string
  /** What the list holds, as its heading says it: "Last recorded". */
  heading: string
  entries: readonly RecentEntry[]
  /** The first page: loading, read, or not read. */
  state: 'loading' | 'listed' | 'failed'
  /** What follows the rows shown: nothing, more to fetch, fetching, or not fetched. */
  more: 'none' | 'more' | 'loading' | 'failed'
  /** What failed, in plain words, when the list or more of it could not be read. */
  failure: string | null
  /**
   * The row a save just added or corrected, to flash once, a new object each time; rows
   * read with the page never are.
   */
  arrived: { id: string } | null
  /** The sentence a screen reader hears for the last save; nothing before the first. */
  announcement: string | null
}>()

defineEmits<{ more: []; retry: [] }>()

const headingId = computed(() => `${props.id}-heading`)
const shown = computed(
  () => props.state === 'loading' || (props.state === 'listed' && props.entries.length > 0),
)
/** Skeleton rows: three while the list loads or more of it does. */
const skeletons = computed(() => (props.state === 'loading' || props.more === 'loading' ? 3 : 0))
/** Unseen rows that keep the skeleton's room once fewer than three have been read. */
const spares = computed(() =>
  skeletons.value > 0 ? 0 : Math.max(0, 3 - (shown.value ? props.entries.length : 0)),
)

/** The added row while it is marked: about two seconds after it arrives. */
const marked = ref<string | null>(null)
let unmark: ReturnType<typeof setTimeout> | undefined
watch(
  () => props.arrived,
  async (arrived) => {
    if (arrived === null) return
    clearTimeout(unmark)
    // A row still marked flashes again.
    marked.value = null
    await nextTick()
    marked.value = arrived.id
    unmark = setTimeout(() => (marked.value = null), 2000)
  },
)
</script>

<template>
  <p class="announcement" role="status">{{ announcement ?? '' }}</p>
  <UiErrorBox v-if="state === 'failed'">
    {{ failure }}
    <template #action>
      <UiButton @click="$emit('retry')">Try again</UiButton>
    </template>
  </UiErrorBox>
  <section v-if="shown" class="recent" :aria-labelledby="headingId">
    <h3 :id="headingId" class="heading">{{ heading }}</h3>
    <ul class="list" :aria-labelledby="headingId" :aria-busy="skeletons > 0 ? 'true' : undefined">
      <li
        v-for="entry in entries"
        :key="entry.id"
        class="row"
        :class="{ marked: entry.id === marked }"
      >
        <svg
          role="img"
          :aria-label="directionNames[entry.direction]"
          class="direction"
          viewBox="0 0 14 14"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path v-if="entry.direction === 'in'" d="M8.5 2.5h4v9h-4M1.5 7H9M6.5 4.5L9 7 6.5 9.5" />
          <path
            v-else-if="entry.direction === 'out'"
            d="M5.5 2.5h-4v9h4M5 7h7.5M10 4.5L12.5 7 10 9.5"
          />
          <path v-else d="M2.5 5h9M9 2.5L11.5 5 9 7.5M11.5 9h-9M5 6.5L2.5 9 5 11.5" />
        </svg>
        <span class="what">
          <span class="title">{{ entry.title }}</span>
          <span class="detail">{{ entry.detail }}</span>
          <span v-if="entry.note" class="note">{{ entry.note }}</span>
        </span>
        <span class="amount">
          <span class="figure">{{ entry.amount }}</span> <span class="unit">{{ entry.unit }}</span>
        </span>
        <span class="actions"><slot name="actions" :entry="entry" /></span>
      </li>
      <li v-for="n in skeletons" :key="`skeleton-${n}`" class="row skeleton" aria-hidden="true">
        <span class="bar direction-bar" />
        <span class="what">
          <span class="bar title-bar" />
          <span class="bar detail-bar" />
        </span>
        <span class="bar amount-bar" />
        <span class="actions" />
      </li>
    </ul>
    <button v-if="more === 'more'" type="button" class="more" @click="$emit('more')">
      Show more
    </button>
    <UiErrorBox v-else-if="more === 'failed'">
      {{ failure }}
      <template #action>
        <UiButton @click="$emit('more')">Try again</UiButton>
      </template>
    </UiErrorBox>
  </section>
  <div v-if="spares > 0" class="recent spare" aria-hidden="true">
    <span v-if="!shown" class="heading">&nbsp;</span>
    <div class="list">
      <div v-for="n in spares" :key="n" class="row">
        <span class="bar direction-bar" />
        <span class="what">
          <span class="bar title-bar" />
          <span class="bar detail-bar" />
        </span>
        <span class="bar amount-bar" />
        <span class="actions" />
      </div>
    </div>
  </div>
</template>

<style scoped>
/* Visually hidden, still read: one sentence per save (ADR-0074, decision 4). */
.announcement {
  position: absolute;
  inline-size: 1px;
  block-size: 1px;
  margin: -1px;
  padding: 0;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
}

.recent {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: var(--space-2);
}

.heading {
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
  color: var(--ink-3);
}

.list {
  align-self: stretch;
  max-inline-size: var(--measure);
  margin: 0;
  padding: 0;
  list-style: none;
  border-radius: var(--radius-lg);
  overflow: hidden;
  background: var(--surface);
}

.row {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  padding: var(--space-3) var(--space-4);
}

/* Room for two buttons, also in a skeleton row, so loading moves nothing. They reach into
   the row's padding: the icons, not the buttons' edges, line up with it. */
.actions {
  display: flex;
  flex: none;
  justify-content: flex-end;
  min-inline-size: calc(2 * var(--control-lg) + var(--space-1));
  min-block-size: var(--control-lg);
  margin-block: calc(-1 * var(--space-1));
  margin-inline: calc(-1 * var(--space-2)) calc(-1 * var(--space-3));
}

/* On phone the buttons go under the amount, leaving the words their width. */
@media (width < 35rem) {
  .row {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    column-gap: var(--space-3);
  }

  .direction,
  .direction-bar,
  .what {
    grid-row: 1 / span 2;
  }

  .amount,
  .amount-bar {
    grid-column: 3;
    justify-self: end;
  }

  .actions {
    grid-column: 3;
    margin-inline-start: 0;
  }
}

.row + .row {
  border-block-start: 1px solid var(--line);
}

/* The newest row, once: the fill fades out over about 1.5 seconds (ADR-0074, 3). */
.marked {
  animation: arrived 1.5s ease-out;
}

@keyframes arrived {
  from {
    background: var(--surface-3);
  }
}

/* Under reduced motion the fill holds while marked, then goes without fading. */
@media (prefers-reduced-motion: reduce) {
  .marked {
    animation: none;
    background: var(--surface-3);
  }
}

/* Which way the money went, in ink-3: never told by colour (ADR-0074, decision 2).
   Horizontal, as the title reads: the box is the household's account, on the side the
   title names it; nothing points up or down, which would read as a gain or a loss. */
.direction {
  flex: none;
  inline-size: 1em;
  block-size: 1em;
  color: var(--ink-3);
}

.what {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-inline-size: 0;
}

.title {
  font-weight: var(--body-strong-weight);
}

.detail,
.note {
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
  color: var(--ink-2);
}

/* The note in full, wrapping (ADR-0074, decision 2). */
.note {
  overflow-wrap: anywhere;
}

/* A skeleton row in the shape of a row (components.md, States): blocks in surface-2,
   pulsing, still under reduced motion. */
.skeleton {
  animation: pulse 1.6s ease-in-out infinite;
}

@keyframes pulse {
  50% {
    opacity: 0.5;
  }
}

@media (prefers-reduced-motion: reduce) {
  .skeleton {
    animation: none;
  }
}

/* The skeleton's room, kept but not seen. */
.spare {
  visibility: hidden;
}

.bar {
  display: block;
  border-radius: var(--radius-sm);
  background: var(--surface-2);
}

.direction-bar {
  flex: none;
  inline-size: 1em;
  block-size: 1em;
}

.title-bar {
  inline-size: 60%;
  block-size: calc(var(--body-size) * var(--body-line));
}

.detail-bar {
  inline-size: 40%;
  block-size: calc(var(--label-size) * var(--label-line));
}

.amount-bar {
  inline-size: 4.5rem;
  block-size: calc(var(--figure-row-size) * var(--figure-row-line));
}

.amount {
  font-size: var(--figure-row-size);
  line-height: var(--figure-row-line);
  font-weight: var(--figure-row-weight);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.unit {
  font-size: var(--label-size);
  font-weight: var(--label-weight);
  color: var(--ink-3);
}

/* An action link (components.md, Button): "Show more". */
.more {
  padding: 0;
  border: 0;
  background: none;
  color: var(--ink);
  font-weight: var(--body-strong-weight);
  text-decoration: underline;
  text-decoration-color: var(--signal);
  text-decoration-thickness: 2px;
  text-underline-offset: 4px;
  cursor: pointer;

  &:hover {
    text-decoration-thickness: 3px;
  }
}
</style>
