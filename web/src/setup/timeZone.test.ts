// The time zone first setup is prefilled with (S-001, ADR-0030): the browser's.
import { describe, expect, it } from 'vitest'
import { browserTimeZone, timeZoneSuggestions } from './timeZone'

describe('browserTimeZone', () => {
  it("is the browser's IANA time zone", () => {
    expect(browserTimeZone(() => 'Pacific/Auckland')).toBe('Pacific/Auckland')
  })

  it('is empty when the browser does not know its time zone', () => {
    for (const unknown of [undefined, '', 'Etc/Unknown']) {
      expect(browserTimeZone(() => unknown)).toBe('')
    }
  })

  it('is empty when asking the browser fails', () => {
    expect(
      browserTimeZone(() => {
        throw new RangeError('no time zone')
      }),
    ).toBe('')
  })
})

describe('timeZoneSuggestions', () => {
  it("lists the browser's time zones", () => {
    const zones = timeZoneSuggestions()

    expect(zones).toContain('Asia/Tokyo')
    expect(zones).toContain('America/New_York')
  })
})
