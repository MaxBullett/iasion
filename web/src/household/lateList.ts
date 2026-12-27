// The answer to a page's first read of a list may be older than what was added to the
// list since: it was read before the addition was stored, and arrives after it.

/**
 * What was `read`, with what the list held already: an entry in both as the list holds
 * it, which is the later one, and one that was not read yet at the end, as the latest.
 */
export function withAdded<Row extends { id: string }>(
  read: readonly Row[],
  held: readonly Row[] | null,
): Row[] {
  const added = new Map((held ?? []).map((row) => [row.id, row]))
  const known = new Set(read.map((row) => row.id))
  return [
    ...read.map((row) => added.get(row.id) ?? row),
    ...[...added.values()].filter((row) => !known.has(row.id)),
  ]
}
