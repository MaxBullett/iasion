// Reading CSS as text, for the tests that hold the styles to ADR-0053 (decisions 3 and
// 5). The app never imports this module.

/** `css` without its comments. */
export function stripComments(css: string): string {
  return css.replace(/\/\*[\s\S]*?\*\//g, '')
}

/** The contents of every `<style>` block of a single-file component. */
export function styleBlocks(vueSource: string): string[] {
  return [...vueSource.matchAll(/<style\b[^>]*>([\s\S]*?)<\/style>/g)].map((match) => match[1]!)
}

export interface Declaration {
  property: string
  value: string
}

/**
 * The declarations in `css`, nested rules included. A declaration starts after `{`, `;`
 * or `}` and ends at `;` or `}`; a selector such as `a:hover {` ends at `{` and so is
 * never taken for one.
 */
export function declarations(css: string): Declaration[] {
  const pattern = /(?:^|[{};])\s*(-{0,2}[a-zA-Z][\w-]*)\s*:\s*([^;{}]*)(?=[;}])/g
  return [...stripComments(css).matchAll(pattern)].map((match) => ({
    property: match[1]!,
    value: match[2]!.trim(),
  }))
}

// The named colours of CSS Color Level 4. `transparent` and `currentColor` are keywords
// rather than colours of their own and stay allowed.
const namedColours = `aliceblue antiquewhite aqua aquamarine azure beige bisque black
  blanchedalmond blue blueviolet brown burlywood cadetblue chartreuse chocolate coral
  cornflowerblue cornsilk crimson cyan darkblue darkcyan darkgoldenrod darkgray darkgreen
  darkgrey darkkhaki darkmagenta darkolivegreen darkorange darkorchid darkred darksalmon
  darkseagreen darkslateblue darkslategray darkslategrey darkturquoise darkviolet deeppink
  deepskyblue dimgray dimgrey dodgerblue firebrick floralwhite forestgreen fuchsia
  gainsboro ghostwhite gold goldenrod gray green greenyellow grey honeydew hotpink
  indianred indigo ivory khaki lavender lavenderblush lawngreen lemonchiffon lightblue
  lightcoral lightcyan lightgoldenrodyellow lightgray lightgreen lightgrey lightpink
  lightsalmon lightseagreen lightskyblue lightslategray lightslategrey lightsteelblue
  lightyellow lime limegreen linen magenta maroon mediumaquamarine mediumblue
  mediumorchid mediumpurple mediumseagreen mediumslateblue mediumspringgreen
  mediumturquoise mediumvioletred midnightblue mintcream mistyrose moccasin navajowhite
  navy oldlace olive olivedrab orange orangered orchid palegoldenrod palegreen
  paleturquoise palevioletred papayawhip peachpuff peru pink plum powderblue purple
  rebeccapurple red rosybrown royalblue saddlebrown salmon sandybrown seagreen seashell
  sienna silver skyblue slateblue slategray slategrey snow springgreen steelblue tan teal
  thistle tomato turquoise violet wheat white whitesmoke yellow yellowgreen`
  .split(/\s+/)
  .filter(Boolean)

const literalColourPatterns = [
  /#[0-9a-fA-F]{3,8}(?![\w-])/g,
  /(?<![\w-])(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(/gi,
  new RegExp(`(?<![\\w-])(?:${namedColours.join('|')})(?![\\w-])`, 'gi'),
]

/**
 * Every literal colour in the declaration values of `css`, as the declarations that
 * hold them. Custom property names inside `var()` and quoted strings are not colours,
 * even when they contain a colour's name.
 */
export function literalColours(css: string): string[] {
  return declarations(css)
    .filter(({ value }) => {
      const withoutVars = value.replace(/(['"]).*?\1/g, '""').replace(/var\(\s*--[\w-]+/g, 'var(')
      return literalColourPatterns.some((pattern) => {
        pattern.lastIndex = 0
        return pattern.test(withoutVars)
      })
    })
    .map(({ property, value }) => `${property}: ${value}`)
}

/**
 * The body of the first rule in `css` whose selector is exactly `selector`, up to its
 * matching brace. Throws if there is none.
 */
export function ruleBody(css: string, selector: string): string {
  const text = stripComments(css)
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const start = new RegExp(`(?:^|[{};])\\s*${escaped}\\s*\\{`).exec(text)
  if (!start) throw new Error(`no rule for ${selector}`)
  let depth = 1
  let index = start.index + start[0].length
  const bodyStart = index
  while (depth > 0) {
    if (index >= text.length) throw new Error(`unbalanced braces after ${selector}`)
    const char = text[index++]
    if (char === '{') depth++
    else if (char === '}') depth--
  }
  return text.slice(bodyStart, index - 1)
}

/** The custom properties declared directly in a rule body (not in nested rules). */
export function customProperties(body: string): Map<string, string> {
  let flat = ''
  let depth = 0
  for (const char of body) {
    if (char === '{') depth++
    if (depth === 0) flat += char
    if (char === '}') depth--
  }
  return new Map(
    declarations(flat)
      .filter(({ property }) => property.startsWith('--'))
      .map(({ property, value }) => [property.slice(2), value]),
  )
}

/** The value of token `name` in `tokens`, following `var(--…)` references. */
export function resolveToken(
  tokens: Map<string, string>,
  name: string,
  seen: string[] = [],
): string {
  if (seen.includes(name)) throw new Error(`circular token: ${[...seen, name].join(' → ')}`)
  const value = tokens.get(name)
  if (value === undefined) throw new Error(`no token --${name}`)
  const reference = /^var\(\s*--([\w-]+)\s*\)$/.exec(value)
  return reference ? resolveToken(tokens, reference[1]!, [...seen, name]) : value
}

/** The relative luminance of an opaque hex colour (WCAG 2.2, "relative luminance"). */
export function relativeLuminance(hex: string): number {
  const digits = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(hex)?.[1]
  if (!digits) throw new Error(`not an opaque hex colour: ${hex}`)
  const full = digits.length === 3 ? [...digits].map((d) => d + d).join('') : digits
  const [r, g, b] = [0, 2, 4].map((at) => {
    const channel = parseInt(full.slice(at, at + 2), 16) / 255
    return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4
  }) as [number, number, number]
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

/** The contrast ratio of two opaque hex colours (WCAG 2.2, "contrast ratio"). */
export function contrastRatio(a: string, b: string): number {
  const [lighter, darker] = [relativeLuminance(a), relativeLuminance(b)].sort((x, y) => y - x)
  return (lighter! + 0.05) / (darker! + 0.05)
}
