// ADR-0053, decision 3: no literal colour outside tokens.css. Every colour comes from a
// token, so that both themes and the contrast test cover it.
import { describe, expect, test } from 'vitest'
import { literalColours, styleBlocks } from './cssText'

// Vite reads these options statically, so they are written out for each glob.
const components = import.meta.glob<string>('../**/*.vue', {
  query: '?raw',
  import: 'default',
  eager: true,
})
const stylesheets = import.meta.glob<string>('../**/*.css', {
  query: '?raw',
  import: 'default',
  eager: true,
})

describe('the literal-colour scan', () => {
  test('finds hex, functional and named colours', () => {
    expect(
      literalColours(`
        .a { color: #fff; }
        .b { background: rgb(0 0 0 / 50%); border-color: hsl(10 20% 30%); }
        .c { outline-color: oklch(70% 0.1 150); fill: Red; }
        .d { box-shadow: 0 0 2px #14111b80; }
      `),
    ).toEqual([
      'color: #fff',
      'background: rgb(0 0 0 / 50%)',
      'border-color: hsl(10 20% 30%)',
      'outline-color: oklch(70% 0.1 150)',
      'fill: Red',
      'box-shadow: 0 0 2px #14111b80',
    ])
  })

  test('finds colours in nested rules and custom properties', () => {
    expect(literalColours('.a { &:hover { color: navy; } --x: #000; }')).toEqual([
      'color: navy',
      '--x: #000',
    ])
  })

  test('allows tokens, keywords and words that only contain a colour name', () => {
    expect(
      literalColours(`
        #app .a:hover { color: var(--ink); border-color: transparent; fill: currentColor; }
        .b { white-space: nowrap; background: var(--surface-2, var(--red)); }
        .c { font-family: 'Tan Sans', sans-serif; grid-template-areas: 'nav main'; }
        /* color: #fff */
      `),
    ).toEqual([])
  })
})

describe('no literal colours outside tokens.css', () => {
  test('there are components and stylesheets to check', () => {
    expect(Object.keys(components).length).toBeGreaterThan(0)
    expect(Object.keys(stylesheets)).toContain('./tokens.css')
    // Read as text, not blanked the way Vitest blanks CSS by default.
    expect(stylesheets['./tokens.css']).toContain('--ink:')
  })

  test.each(Object.entries(components))('%s', (_, source) => {
    expect(styleBlocks(source).flatMap(literalColours)).toEqual([])
  })

  test.each(Object.entries(stylesheets).filter(([path]) => path !== './tokens.css'))(
    '%s',
    (_, css) => {
      expect(literalColours(css)).toEqual([])
    },
  )
})
