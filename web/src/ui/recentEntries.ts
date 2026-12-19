// Recent entries (docs/design/components.md, Recent entries; ADR-0074, decision 2): what
// a form saved, latest first. The list is read from the API in pages, so it survives a
// reload; a save adds its row at the top from its answer.

/** One row: what identifies the save, as its form words it. */
export type RecentEntry = {
  id: string
  /** The first line, in `ink`: "ACME GmbH → Joint current account". */
  title: string
  /** The second line, in `ink-2`: "Wed 28 Oct 2026", "Sat 10 Oct 2026 · Transfer". */
  detail: string
  /** A third line in full, only when there is one. */
  note: string | null
  /** Which way the money went for the household, shown by an icon (ADR-0074, 2). */
  direction: 'in' | 'out' | 'transfer'
  /**
   * Formatted as the rest of the UI shows amounts, without a unit, signed for the
   * household: "+3,800.00", "−54.20", and unsigned for a transfer.
   */
  amount: string
  unit: string
}

/** The entries with `added` first: latest first. */
export function addedEntry<Entry>(entries: readonly Entry[], added: Entry): Entry[] {
  return [added, ...entries]
}
