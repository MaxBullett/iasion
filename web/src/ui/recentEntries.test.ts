// Recent entries (docs/design/components.md, Recent entries; ADR-0074, decision 2): what
// a form saved, latest first. The list is read from the API in pages; a save adds its
// row at the top.
import { describe, expect, it } from 'vitest'
import { addedEntry } from './recentEntries'

const entries = (count: number) =>
  Array.from({ length: count }, (_, index) => ({ id: `entry-${index + 1}` }))

describe('addedEntry', () => {
  /** Latest first: a save goes to the top. */
  it('puts the newest entry first', () => {
    expect(addedEntry(entries(2), { id: 'entry-3' }).map(({ id }) => id)).toEqual([
      'entry-3',
      'entry-1',
      'entry-2',
    ])
  })
})
