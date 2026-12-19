<script setup lang="ts">
// Recent entries (docs/design/components.md, Recent entries; ADR-0074): what a form saved
// since the page was opened, newest first, so each entry can be checked against what it
// was entered from. Five rows show, the rest behind "Show N more"; not shown while
// empty. The newest row flashes once: its `surface-3` fill fades out over about 1.5
// seconds, or under reduced motion holds for two and goes without fading. Each save is
// said once to screen readers by a visually hidden status region; the list is not live.
import { computed, ref, watch } from 'vue'
import { shownEntries, type RecentEntry } from './recentEntries'

const props = defineProps<{
  id: string
  /** What the list holds, as its heading says it: "Recorded just now". */
  heading: string
  entries: readonly RecentEntry[]
  /** The sentence a screen reader hears for the last save; nothing before the first. */
  announcement: string | null
}>()

const all = ref(false)
const rows = computed(() => shownEntries(props.entries, all.value))
const headingId = computed(() => `${props.id}-heading`)

/** The newest row while it is marked: about two seconds after it arrives. */
const marked = ref<string | null>(null)
let unmark: ReturnType<typeof setTimeout> | undefined
watch(
  () => props.entries[0]?.id,
  (newest, before) => {
    if (newest === undefined || newest === before) return
    clearTimeout(unmark)
    marked.value = newest
    unmark = setTimeout(() => (marked.value = null), 2000)
  },
)
</script>

<template>
  <p class="announcement" role="status">{{ announcement ?? '' }}</p>
  <section v-if="entries.length > 0" class="recent" :aria-labelledby="headingId">
    <h3 :id="headingId" class="heading">{{ heading }}</h3>
    <ul class="list" :aria-labelledby="headingId">
      <li
        v-for="entry in rows.shown"
        :key="entry.id"
        class="row"
        :class="{ marked: entry.id === marked }"
      >
        <span class="what">
          <span class="title">{{ entry.title }}</span>
          <span class="detail">{{ entry.detail }}</span>
        </span>
        <span class="amount">
          {{ entry.amount }} <span class="unit">{{ entry.unit }}</span>
        </span>
      </li>
    </ul>
    <button v-if="rows.more > 0" type="button" class="more" @click="all = true">
      Show {{ rows.more }} more
    </button>
  </section>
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

.detail {
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
  color: var(--ink-2);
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

/* An action link (components.md, Button): "Show 7 more". */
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
