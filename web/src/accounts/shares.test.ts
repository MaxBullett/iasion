// Entering ownership shares (S-003, ADR-0019): percentages or fractions, turned into
// exact fractions; splitting equally; and what the allocation line says. The sum to 1
// is the backend's rule; this only helps the member reach it.
import { describe, expect, it } from 'vitest'
import { allocation, allocationText, equalShares, parseShare, percentText } from './shares'

const f = (numerator: number, denominator: number) => ({ numerator, denominator })

describe('parseShare', () => {
  it('reads a whole percentage as an exact fraction, reduced', () => {
    expect(parseShare('70')).toEqual(f(7, 10))
    expect(parseShare('50')).toEqual(f(1, 2))
    expect(parseShare('100')).toEqual(f(1, 1))
  })

  it('reads a percentage with decimals, with a point or a comma', () => {
    expect(parseShare('33.3')).toEqual(f(333, 1000))
    expect(parseShare('12,5')).toEqual(f(1, 8))
    expect(parseShare('0.25')).toEqual(f(1, 400))
  })

  it('takes a percent sign and spaces around it', () => {
    expect(parseShare(' 50 % ')).toEqual(f(1, 2))
    expect(parseShare('50%')).toEqual(f(1, 2))
  })

  it('reads a fraction as it is, reduced', () => {
    expect(parseShare('1/3')).toEqual(f(1, 3))
    expect(parseShare(' 2 / 4 ')).toEqual(f(1, 2))
    expect(parseShare('3/3')).toEqual(f(1, 1))
  })

  it('rejects what is no share: nothing, zero, more than the whole, or not a number', () => {
    for (const text of ['', '  ', '0', '0%', '0/3', '101', '100.01', '4/3', '1/0', 'abc']) {
      expect(parseShare(text), text).toBeNull()
    }
  })

  it('rejects negative numbers and other notations', () => {
    for (const text of ['-50', '1e2', '½', '1/3/4', '50 50', '1.5/3', '0x10']) {
      expect(parseShare(text), text).toBeNull()
    }
  })

  it('takes at most four decimals of a percentage', () => {
    expect(parseShare('33.3333')).toEqual(f(333333, 1000000))
    expect(parseShare('33.33333')).toBeNull()
  })
})

describe('equalShares', () => {
  it('splits into exact equal fractions that sum to the whole (ADR-0019)', () => {
    expect(equalShares(1)).toEqual([f(1, 1)])
    expect(equalShares(2)).toEqual([f(1, 2), f(1, 2)])
    expect(equalShares(3)).toEqual([f(1, 3), f(1, 3), f(1, 3)])
    expect(allocation(equalShares(7))).toEqual({ kind: 'whole' })
  })

  it('gives nothing for no owners', () => {
    expect(equalShares(0)).toEqual([])
  })
})

describe('percentText', () => {
  it('shows a share as a percentage with one decimal at most, as a rule', () => {
    expect(percentText(f(1, 2))).toBe('50%')
    expect(percentText(f(1, 3))).toBe('33.3%')
    expect(percentText(f(2, 3))).toBe('66.7%')
    expect(percentText(f(1, 8))).toBe('12.5%')
    expect(percentText(f(1, 1))).toBe('100%')
  })

  it('adds decimals, up to four, where one would hide that a share is not 0 or 100%', () => {
    expect(percentText(f(1, 2500))).toBe('0.04%')
    expect(percentText(f(1, 3000))).toBe('0.03%')
    expect(percentText(f(1, 1_000_000))).toBe('0.0001%')
    expect(percentText(f(2499, 2500))).toBe('99.96%')
    expect(percentText(f(1999, 2000))).toBe('99.95%')
  })

  it('says a share is below or above what four decimals can show', () => {
    expect(percentText(f(1, 10_000_000))).toBe('<0.0001%')
    expect(percentText(f(9_999_999, 10_000_000))).toBe('>99.9999%')
  })
})

describe('allocation', () => {
  it('is whole when the shares sum to exactly 1', () => {
    expect(allocation([f(1, 3), f(2, 3)])).toEqual({ kind: 'whole' })
    expect(allocation([f(7, 10), f(3, 10)])).toEqual({ kind: 'whole' })
  })

  it('says what is left when the shares sum to less', () => {
    expect(allocation([f(1, 2), f(3, 8)])).toEqual({ kind: 'short', by: f(1, 8) })
    expect(allocation([])).toEqual({ kind: 'short', by: f(1, 1) })
  })

  it('says by how much the shares exceed the whole', () => {
    expect(allocation([f(1, 2), f(29, 50)])).toEqual({ kind: 'over', by: f(2, 25) })
  })

  it('is exact where decimals are not: three times 33.3% is short', () => {
    const third = parseShare('33.3')!
    expect(allocation([third, third, third])).toEqual({ kind: 'short', by: f(1, 1000) })
  })

  it('sums large denominators exactly', () => {
    const big = Number.MAX_SAFE_INTEGER
    expect(allocation([f(1, big), f(big - 1, big)])).toEqual({ kind: 'whole' })
  })
})

describe('allocationText', () => {
  it('says what the allocation line shows', () => {
    expect(allocationText({ kind: 'whole' })).toBe('100% allocated')
    expect(allocationText({ kind: 'short', by: f(1, 8) })).toBe('12.5% left')
    expect(allocationText({ kind: 'over', by: f(2, 25) })).toBe('8% too much')
  })

  it('names a remainder or an excess too small for one decimal', () => {
    expect(allocationText(allocation([f(1, 2), f(1249, 2500)]))).toBe('0.04% left')
    expect(allocationText(allocation([f(1, 2), f(500001, 1000000)]))).toBe('0.0001% too much')
    expect(allocationText({ kind: 'short', by: f(1, 10_000_000) })).toBe('<0.0001% left')
  })
})
