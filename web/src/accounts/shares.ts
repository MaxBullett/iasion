// Entering ownership shares (S-003, ADR-0019): percentages or fractions, turned into
// exact fractions; splitting equally; and what the allocation line says. That the
// shares sum to 1 is the backend's rule; this only helps the member reach it. Sums are
// taken over BigInt, so that they stay exact for any denominator.

/** An exact fraction, reduced, with a positive denominator. */
export type Fraction = { numerator: number; denominator: number }

/** How far the shares are from the whole account. */
export type Allocation = { kind: 'whole' } | { kind: 'short' | 'over'; by: Fraction }

/** A percentage with at most four decimals, a point or a comma, and an optional %. */
const PERCENT = /^(\d+)(?:[.,](\d{1,4}))?\s*%?$/
/** A fraction of two whole numbers. */
const FRACTION = /^(\d+)\s*\/\s*(\d+)$/

/**
 * The share `text` stands for, or `null` unless it is greater than 0 and at most the
 * whole account: "70", "33.3", "12,5", "50 %" or "1/3".
 */
export function parseShare(text: string): Fraction | null {
  const trimmed = text.trim()
  const fraction = FRACTION.exec(trimmed)
  if (fraction) return share(BigInt(fraction[1]!), BigInt(fraction[2]!))
  const percent = PERCENT.exec(trimmed)
  if (percent) {
    const decimals = percent[2] ?? ''
    const scale = 10n ** BigInt(decimals.length)
    return share(BigInt(percent[1]!) * scale + BigInt(decimals || '0'), 100n * scale)
  }
  return null
}

/** `n` exact shares of 1/n each, which sum to exactly 1 (ADR-0019). */
export function equalShares(n: number): Fraction[] {
  return Array.from({ length: n }, () => fraction(1n, BigInt(n)))
}

/**
 * A share as a percentage, with one decimal at most: "50%", "33.3%". Where one decimal
 * would round a share that is not 0 or 100% to either, up to four: "0.04%", "99.95%".
 * Beyond that, "<0.0001%" or ">99.9999%".
 */
export function percentText(share: Fraction): string {
  const numerator = BigInt(share.numerator)
  const denominator = BigInt(share.denominator)
  for (let decimals = 1; decimals <= 4; decimals++) {
    const scale = 10n ** BigInt(decimals)
    // Units of the last decimal, rounded half up.
    const units = (numerator * 200n * scale + denominator) / (2n * denominator)
    const hidesSome = units === 0n && numerator !== 0n
    const hidesRest = units === 100n * scale && numerator !== denominator
    if (!hidesSome && !hidesRest) return `${decimalText(units, decimals)}%`
  }
  return 2n * numerator < denominator ? '<0.0001%' : '>99.9999%'
}

/** `units` of 10^-decimals, without trailing zeros: "50", "0.04". */
function decimalText(units: bigint, decimals: number): string {
  const scale = 10n ** BigInt(decimals)
  const fraction = (units % scale).toString().padStart(decimals, '0').replace(/0+$/, '')
  return fraction ? `${units / scale}.${fraction}` : `${units / scale}`
}

/** How far `shares` are from summing to exactly 1. */
export function allocation(shares: readonly Fraction[]): Allocation {
  let numerator = 0n
  let denominator = 1n
  for (const share of shares) {
    numerator = numerator * BigInt(share.denominator) + BigInt(share.numerator) * denominator
    denominator = denominator * BigInt(share.denominator)
    const divisor = gcd(numerator, denominator)
    numerator /= divisor
    denominator /= divisor
  }
  if (numerator === denominator) return { kind: 'whole' }
  return numerator < denominator
    ? { kind: 'short', by: fraction(denominator - numerator, denominator) }
    : { kind: 'over', by: fraction(numerator - denominator, denominator) }
}

/** What the allocation line says. */
export function allocationText(allocated: Allocation): string {
  switch (allocated.kind) {
    case 'whole':
      return '100% allocated'
    case 'short':
      return `${percentText(allocated.by)} left`
    case 'over':
      return `${percentText(allocated.by)} too much`
  }
}

/** A share's value as a plain number, for drawing it. */
export function shareValue(share: Fraction): number {
  return share.numerator / share.denominator
}

/** `numerator / denominator` as a share, or `null` unless it is in (0, 1]. */
function share(numerator: bigint, denominator: bigint): Fraction | null {
  if (numerator === 0n || denominator === 0n || numerator > denominator) return null
  const reduced = fraction(numerator, denominator)
  const safe = Number.isSafeInteger(reduced.numerator) && Number.isSafeInteger(reduced.denominator)
  return safe ? reduced : null
}

function fraction(numerator: bigint, denominator: bigint): Fraction {
  const divisor = gcd(numerator, denominator)
  return { numerator: Number(numerator / divisor), denominator: Number(denominator / divisor) }
}

function gcd(a: bigint, b: bigint): bigint {
  while (b !== 0n) [a, b] = [b, a % b]
  return a
}
