// Recent entries (docs/design/components.md, Recent entries; ADR-0074, decision 2): what
// a form saved since the page was opened, newest first, five shown and the rest behind
// "Show N more". Kept in the page, not the browser: a reload starts empty.

/** One row: what identifies the save, as its form words it. */
export type RecentEntry = {
  id: string
  /** The first line, in `ink`: "ACME GmbH → Joint current account". */
  title: string
  /** The second line, in `ink-2`: "Wed 28 Oct 2026 · Money in". */
  detail: string
  /** Formatted as the rest of the UI shows amounts, without a unit. */
  amount: string
  unit: string
}

/** How many rows show before "Show N more". */
const shownAtFirst = 5

/** The entries with `added` first: newest first. */
export function addedEntry<Entry>(entries: readonly Entry[], added: Entry): Entry[] {
  return [added, ...entries]
}

/** The rows to show, and how many more there are behind "Show N more". */
export function shownEntries<Entry>(
  entries: readonly Entry[],
  all: boolean,
): { shown: Entry[]; more: number } {
  if (all || entries.length <= shownAtFirst) return { shown: [...entries], more: 0 }
  return { shown: entries.slice(0, shownAtFirst), more: entries.length - shownAtFirst }
}
