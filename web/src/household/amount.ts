// How an amount is typed and shown (S-017, Reading what is typed). People write 1200.50 as
// "1,200.50" or "1.200,50", and a phone may offer only one of the two separators. The
// decimals the currency has tell them apart. All of it works on the text, never through a
// floating-point number, so no amount is rounded (ADR-0019).
import type { Currency } from '../api/client'

export type AmountReading =
  /** As the API takes it: "-1200.50". */
  | { kind: 'read'; amount: string }
  | { kind: 'unreadable' }
  /** Decimals the currency does not have, though only zeros: "0.500" in euros. */
  | { kind: 'too-precise' }

/** Whether `separator` splits all of `digits` into thousands: "1.200", "12,345,678". */
function inThousands(digits: string, separator: string): boolean {
  const [first = '', ...groups] = digits.split(separator)
  return (
    groups.length > 0 &&
    /^[1-9]\d{0,2}$/.test(first) &&
    groups.every((group) => /^\d{3}$/.test(group))
  )
}

/** `digits`, with separators, as a plain decimal, or `null` if they fit neither use. */
function plainDecimal(digits: string, decimals: number): string | null {
  const last = Math.max(digits.lastIndexOf('.'), digits.lastIndexOf(','))
  if (last === -1) return digits
  const separator = digits[last]!
  const other = separator === '.' ? ',' : '.'
  const [whole, fraction] = [digits.slice(0, last), digits.slice(last + 1)]
  if (fraction === '') return null
  // Repeated, it can only be for thousands.
  if (whole.includes(separator)) {
    return inThousands(digits, separator) ? digits.replaceAll(separator, '') : null
  }
  // After the other one, it can only be for decimals.
  if (whole.includes(other)) {
    return inThousands(whole, other) ? `${whole.replaceAll(other, '')}.${fraction}` : null
  }
  // Alone, "1.200" is thousands unless the currency has three decimals. Then it can be
  // either, and is read as amounts are shown: "." for decimals, "," for thousands.
  if (inThousands(digits, separator) && (decimals < 3 || separator === ',')) {
    return `${whole}${fraction}`
  }
  return `${whole}.${fraction}`
}

/**
 * What was typed as an amount in `currency`, with an optional leading minus. How many
 * decimals an amount may have is the backend's rule, which it checks by value: it takes
 * "0.500" for 0.50. As typed, that may as well have been meant as thousands, so it is
 * refused here.
 */
export function readAmount(typed: string, { decimals }: Currency): AmountReading {
  const [, sign = '', digits] = /^(-?)(\d[\d.,]*)$/.exec(typed.trim()) ?? []
  const plain = digits === undefined ? null : plainDecimal(digits, decimals)
  if (plain === null) return { kind: 'unreadable' }
  const fraction = plain.split('.')[1] ?? ''
  if (fraction.length >= 3 && /^0+$/.test(fraction.slice(decimals))) return { kind: 'too-precise' }
  return { kind: 'read', amount: `${sign}${plain}` }
}

/**
 * An exact decimal string as the API writes it, with all of its currency's decimals, with
 * grouped thousands: "-2,450.00".
 */
export function amountText(amount: string): string {
  const negative = amount.startsWith('-')
  const [whole = '0', fraction] = (negative ? amount.slice(1) : amount).split('.')
  const grouped = whole.replace(/\B(?=(\d{3})+(?!\d))/g, ',')
  return `${negative ? '-' : ''}${grouped}${fraction === undefined ? '' : `.${fraction}`}`
}

/**
 * What a field shows for `typed` once it is left: how it was read, "1,200.00" for "1.200"
 * in euros. As typed if it cannot be read or has more decimals than the currency.
 */
export function settledAmount(typed: string, currency: Currency): string {
  const reading = readAmount(typed, currency)
  if (reading.kind !== 'read') return typed
  const [whole = '', fraction = ''] = reading.amount.split('.')
  if (fraction.length > currency.decimals) return typed
  const digits = whole.replace(/^(-?)0+(?=\d)/, '$1')
  return amountText(
    currency.decimals === 0 ? digits : `${digits}.${fraction.padEnd(currency.decimals, '0')}`,
  )
}
