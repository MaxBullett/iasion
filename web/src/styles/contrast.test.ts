// ADR-0053, decisions 4 and 5: tokens.css defines dark on :root and light for the
// system preference and for an explicit data-theme="light", and every pair the design
// system names meets WCAG 2.2 AA in both themes: 4.5:1 for text (1.4.3), 3:1 for control
// borders, the focus ring and chart marks (1.4.11). The pairs are the ones the token
// notes in docs/design/README.md name.
import { describe, expect, test } from 'vitest'
import tokensCss from './tokens.css?raw'
import { contrastRatio, customProperties, resolveToken, ruleBody } from './cssText'

const layer = ruleBody(tokensCss, '@layer tokens')
const dark = customProperties(ruleBody(layer, ':root'))
const lightForSystem = customProperties(
  ruleBody(
    ruleBody(layer, '@media (prefers-color-scheme: light)'),
    ":root:not([data-theme='dark'])",
  ),
)
const lightChosen = customProperties(ruleBody(layer, ":root[data-theme='light']"))
const light = new Map([...dark, ...lightForSystem])

const hex = /^#[0-9a-f]{3,8}$/i
const colourTokens = [...dark].filter(([, value]) => hex.test(value)).map(([name]) => name)

describe('the contrast ratio', () => {
  test('is 21 for black on white and 1 for a colour on itself', () => {
    expect(contrastRatio('#000000', '#ffffff')).toBeCloseTo(21, 5)
    expect(contrastRatio('#fff', '#000')).toBeCloseTo(21, 5)
    expect(contrastRatio('#7fe0bc', '#7fe0bc')).toBe(1)
  })

  test('matches a known pair', () => {
    // #767676 on white is the classic 4.54:1.
    expect(contrastRatio('#767676', '#ffffff')).toBeCloseTo(4.54, 2)
  })
})

describe('the themes', () => {
  test('dark defines the colour tokens', () => {
    expect(colourTokens.length).toBeGreaterThan(20)
  })

  test('light gives every colour token a value of its own', () => {
    expect(colourTokens.filter((name) => !lightForSystem.has(name))).toEqual([])
  })

  test('light only redefines tokens that dark has', () => {
    expect([...lightForSystem.keys()].filter((name) => !dark.has(name))).toEqual([])
  })

  test('the system preference and data-theme="light" give the same light theme', () => {
    expect(lightChosen).toEqual(lightForSystem)
  })

  test('every colour is an opaque hex value or another token', () => {
    for (const theme of [dark, light]) {
      for (const name of colourTokens) {
        expect(resolveToken(theme, name)).toMatch(/^#([0-9a-f]{3}|[0-9a-f]{6})$/i)
      }
    }
  })
})

type Pair = [foreground: string, background: string]

const surfaces = ['bg', 'surface', 'surface-2']

const textPairs: Pair[] = [
  ...[...surfaces, 'surface-3'].map((ground): Pair => ['ink', ground]),
  ...surfaces.map((ground): Pair => ['ink-2', ground]),
  ...surfaces.map((ground): Pair => ['ink-3', ground]),
  // A selected segment inverts: bg text on an ink fill.
  ['bg', 'ink'],
  ['on-signal', 'signal'],
  ['on-signal', 'signal-hover'],
  ...['info', 'attention', 'error'].flatMap((level): Pair[] =>
    [`${level}-bg`, 'bg', 'surface'].map((ground): Pair => [level, ground]),
  ),
]

const nonTextPairs: Pair[] = [
  ...surfaces.map((ground): Pair => ['control', ground]),
  ...[...surfaces, 'surface-3'].map((ground): Pair => ['focus', ground]),
  ...[1, 2, 3, 4, 5, 6, 7].map((n): Pair => [`series-${n}`, 'surface']),
  ['series-kept', 'surface'],
  ['hatch-line', 'surface'],
  ...['member-1', 'member-2'].flatMap((member): Pair[] => [
    [member, 'bg'],
    [member, 'surface'],
  ]),
  ['member-2', 'member-1'],
]

const cases = (pairs: Pair[], minimum: number) =>
  (['dark', 'light'] as const).flatMap((theme) =>
    pairs.map(([foreground, background]) => ({ theme, foreground, background, minimum })),
  )

describe('WCAG 2.2 AA in both themes', () => {
  test.each([...cases(textPairs, 4.5), ...cases(nonTextPairs, 3)])(
    '$theme: $foreground on $background at $minimum:1',
    ({ theme, foreground, background, minimum }) => {
      const tokens = theme === 'dark' ? dark : light
      const ratio = contrastRatio(
        resolveToken(tokens, foreground),
        resolveToken(tokens, background),
      )
      expect(ratio).toBeGreaterThanOrEqual(minimum)
    },
  )
})
