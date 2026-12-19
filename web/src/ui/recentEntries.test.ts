// Recent entries (docs/design/components.md, Recent entries; ADR-0074, decision 2): the
// rows a form has saved since the page was opened, newest first, five shown and the rest
// behind "Show N more".
import { describe, expect, it } from 'vitest'
import { addedEntry, shownEntries } from './recentEntries'

const entries = (count: number) =>
  Array.from({ length: count }, (_, index) => ({ id: `entry-${index + 1}` }))

describe('addedEntry', () => {
  /** Newest first: a save goes to the top. */
  it('puts the newest entry first', () => {
    expect(addedEntry(entries(2), { id: 'entry-3' }).map(({ id }) => id)).toEqual([
      'entry-3',
      'entry-1',
      'entry-2',
    ])
  })
})

describe('shownEntries', () => {
  it('shows every entry up to five, with nothing more', () => {
    expect(shownEntries(entries(5), false)).toEqual({ shown: entries(5), more: 0 })
  })

  it('shows the first five and counts the rest', () => {
    expect(shownEntries(entries(7), false)).toEqual({ shown: entries(5), more: 2 })
  })

  it('shows every entry once the rest are asked for', () => {
    expect(shownEntries(entries(7), true)).toEqual({ shown: entries(7), more: 0 })
  })

  it('shows nothing before the first save', () => {
    expect(shownEntries([], false)).toEqual({ shown: [], more: 0 })
  })
})
