// What a dialog says when the fact changed meanwhile (S-008, ADR-0031; ADR-0075,
// decision 9).
import { describe, expect, it } from 'vitest'
import { changedText, conflictText } from './conflict'

const alex = '019acb3e-0000-7000-8000-000000000001'
const sam = '019acb3e-0000-7000-8000-000000000002'
const members = [
  { id: alex, name: 'Alex' },
  { id: sam, name: 'Sam' },
]
const tokyo = { timeZone: 'Asia/Tokyo', today: '2026-11-29' }
const now = 'EUR 45.20 to Corner Grocer from Joint current account, Wed 14 Oct 2026'

const version = (recorded_at: string, recorded_by = sam) => ({
  number: 2,
  recorded_at,
  recorded_by,
})

describe('changedText', () => {
  /** Decision 10: who voided it, and when. */
  it('says who did what, when', () => {
    const said = (recorded_at: string) =>
      changedText(version(recorded_at), 'voided this transaction', members, tokyo)

    expect(said('2026-11-29T05:32:10Z')).toBe('Sam voided this transaction at 14:32.')
    expect(said('2026-11-27T05:05:00Z')).toBe(
      'Sam voided this transaction on Fri 27 Nov 2026 at 14:05.',
    )
  })
})

describe('conflictText', () => {
  /** Who, when and what it is now; the time is the household's, here nine hours ahead. */
  it('says who corrected it, when today and what it is now', () => {
    expect(conflictText(version('2026-11-29T05:32:10Z'), members, tokyo, now)).toBe(
      `Sam corrected this at 14:32. It is now ${now}.`,
    )
  })

  /** 23:30 UTC on the 28th is 08:30 on the 29th in Tokyo: the day is the household's too. */
  it('takes the day from the household’s time zone', () => {
    expect(conflictText(version('2026-11-28T23:30:00Z'), members, tokyo, now)).toBe(
      `Sam corrected this at 08:30. It is now ${now}.`,
    )
  })

  it('names the day when it was not today', () => {
    expect(conflictText(version('2026-11-27T05:05:00Z'), members, tokyo, now)).toBe(
      `Sam corrected this on Fri 27 Nov 2026 at 14:05. It is now ${now}.`,
    )
  })

  /** The members may not be loaded, or lack one; the sentence still holds. */
  it('says that someone did when the member is not known', () => {
    expect(conflictText(version('2026-11-29T05:32:10Z'), [], tokyo, now)).toBe(
      `Someone corrected this at 14:32. It is now ${now}.`,
    )
  })
})
