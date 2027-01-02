# Design system

Iasion is a self-hosted tool for one household to understand its money: what it owns,
where money comes from and goes, and later what the future might hold. It serves the
household's own intentions and nothing else: it sells nothing and rewards no streaks.

This is the design system's spec ([ADR-0053](../adr/0053-css-approach.md)):

- this file: principles, voice, colour, type, space, interaction, accessibility, logo,
  icons and motion;
- [structure.md](structure.md): the app's places, what each answers, and how to get around;
- [patterns.md](patterns.md): how a view is built, honest figures, validation,
  entering data, empty, loading and error states, phone layouts;
- [charts.md](charts.md): charts, and the In and out chart;
- [components.md](components.md): the guidelines per component.

The values (colours in both themes, type sizes, spacing, radii, control heights) live
in [`web/src/styles/tokens.css`](../../web/src/styles/tokens.css) and nowhere else. This
spec says what each token is for.

## Source of truth

- The repository holds the design system: the tokens in `tokens.css`, the rules here.
- A copy is kept in a design tool outside the repository, for browsing and for
  designing new screens. The two are kept in step both ways: a change here is copied to
  the tool in the same piece of work; a change worked out in the tool takes effect once
  it lands here by pull request. Where they disagree, the repository wins
  (ADR-0053, decision 11).
- Every pull request that changes the design system says that the design tool was
  updated to match, or why not.

## Principles

- **One main thing per view.** Every view has one figure or one chart that answers its
  question. Context sits next to it, controls above it, detail and side information
  around it. Pull focus with weight, position and space, not with size alone.
- **Density grows as you drill down.** Summaries breathe; detail is tight tables. Every
  figure opens to the flows behind it.
- **Honest figures.** Approximate, partial and unknown figures say so in words (`info`
  pills, "unknown" in place of a number), never as a quiet zero (ADR-0021).
  Unclassified amounts stay visible as their own band instead of being guessed into
  another.
- **Opinions show what they rest on.** Iasion has opinions, and shows what each one rests on: a
  budget or target the household set, its own history, or a default it can change. It says what
  stands out and by how much, never what kind of person you are
  ([structure.md](structure.md#what-needs-a-look)).
- **Information looks different from action.** Information is a round pill or plain
  text. Anything you can act on is a button (rounded rectangle) or a link underlined in
  `signal`. A pill is never clickable.
- **Validate early, in three levels.** Rejected (`error`): it cannot be saved as it is.
  Warned (`attention`): it can be saved, but look first. Noted (`info`): shown, nothing
  blocked. The backend decides, for now on save only; the frontend shows the answer
  (`docs/conventions.md`, Where logic lives).
- **Say it where the person is looking.** Hints, messages, confirmations and follow-up
  actions appear next to what they are about: at the field, at the save button, inside
  the picker that is open. Nothing over the page uses what it covers, no toasts, no
  banners elsewhere; when something closes, what follows is said where the focus goes
  back. A message about the whole page is at the top of the view.
- **Entering data is a chore, so it is fast.** Sensible defaults (today, the last
  account used, the sign that fits), keyboard first on desktop, one thumb and the
  number pad on phone, and input is never lost.

## Voice and copy

- Plain, short, active. Name things the way the household does: "Joint current
  account", "Groceries".
- Use the [glossary](../glossary.md)'s terms for the domain (position, checkpoint,
  starting point, purpose, member, unclassified) and explain what follows from them:
  "Tracked from 26 Oct, so nothing is known about it before then."
- Say what stands out and against what, never a verdict on the person: "Eating out is EUR 80
  over your budget of EUR 250", not "You spend too much on eating out".
- In and out are told apart by sign and direction, never by good or bad colours. `error` is
  only for input that cannot be saved.
- Errors say what is wrong and how to fix it, with the actual values: "Ownership shares
  add up to 90%. They must add up to 100%."
- Controls say what happens: "Record", "Assign purposes", "Show 25 Oct". A confirmation
  repeats it: "Recorded".
- No emoji, no exclamation marks, no "Oops".
- Amounts: the decimals of the currency (`EUR` two, `JPY` none), grouped thousands, tabular figures, the currency once per
  column or figure (`EUR`), not on every number. Approximate amounts start with "≈ ".
  Dates: "Tue 20 Oct 2026" in controls, "20 Oct" in running text.

## Colour

Dark is the primary theme and light its equal; both meet WCAG 2.2 AA. Every colour
comes from a token; a test fails on a literal colour anywhere but `tokens.css`. The
theme follows the system preference; `data-theme="light"` or `data-theme="dark"` on
`<html>` overrides it (ADR-0053, decision 4).

- Ground: `bg` for the page, `surface` for the one raised area of a view. Never put a
  surface on a surface.
- Text: `ink` for main text and figures, `ink-2` for explanations and secondary
  figures, `ink-3` for labels, headers and units only.
- `signal` is the only action colour: primary buttons, action link underlines, the
  focus ring. One primary button per view.
- Status: `info`, `attention` and `error`, each on its own `-bg`. Each always carries a
  word, and attention and error also an icon.
- Members: `member-1` and `member-2`, told apart by lightness and always named in text.
- Charts: `series-1` to `series-7`, `series-kept`, and the hatch. See
  [charts.md](charts.md).

| Token | Use | Checked against (both themes) |
|---|---|---|
| `bg` | Page background. Everything sits on it unless it needs to be set apart. | |
| `surface` | The one raised surface per view: a table, a chart panel, a list on phone. Never nested in another surface. | |
| `surface-2` | Fill of secondary buttons, segmented controls, the current navigation item and empty bar tracks. | |
| `surface-3` | Hover fill of anything that rests on `surface-2`. | |
| `ink` | Main text and figures. Fill of a selected segment. | 4.5:1 on `bg`, `surface`, `surface-2`, `surface-3`; `bg` on `ink` 4.5:1 |
| `ink-2` | Secondary text: explanations, per-member figures, unselected navigation. | 4.5:1 on `bg`, `surface`, `surface-2` |
| `ink-3` | Labels, column headers, units, the approximate sign. Not for body copy. | 4.5:1 on `bg`, `surface`, `surface-2` |
| `ink-disabled` | Text of disabled controls only. Below 4.5:1 on purpose: WCAG exempts inactive controls; never for anything a person must read. | not checked |
| `line` | Hairline rules between rows and sections. Decorative: never the only way to see a control. | not checked |
| `control` | Borders of inputs, steppers and secondary buttons, so a control's edge is visible. | 3:1 on `bg`, `surface`, `surface-2` |
| `signal` | The one action colour: fill of the primary button, underline of action links, the focus ring. Means "you can act here" and nothing else. | |
| `signal-hover` | Hover fill of the primary button. | |
| `on-signal` | Text and icons on `signal` and `signal-hover`. | 4.5:1 on `signal`, `signal-hover` |
| `focus` | Keyboard focus ring: 2px solid, 2px offset. The same as `signal`. | 3:1 on `bg`, `surface`, `surface-2`, `surface-3` |
| `info` | Text of info pills and notes, and of "unknown" in place of a figure. | 4.5:1 on `info-bg`, `bg`, `surface` |
| `info-bg` | Fill of info pills: approximate, partial, not tracked yet, unclassified. | |
| `attention` | Text of attention pills and warned field messages. Something deserves a look; nothing is wrong with the input. | 4.5:1 on `attention-bg`, `bg`, `surface` |
| `attention-bg` | Fill of attention pills: a checkpoint difference, a name that exists already. | |
| `error` | Text, icon and border of rejected input. Only for "this cannot be saved as it is". | 4.5:1 on `error-bg`, `bg`, `surface` |
| `error-bg` | Fill behind a rejection message. | |
| `member-1` | First member's segment in member splits. | 3:1 on `bg`, `surface` |
| `member-2` | Second member's segment. | 3:1 on `bg`, `surface`, `member-1` |
| `series-1` to `series-7` | Chart series, `series-1` for income by default. More than seven categories: group the smallest as "Other" in `ink-3`. | 3:1 on `surface` |
| `series-kept` | What stays in the household in the In and out chart (see [charts.md](charts.md)). | 3:1 on `surface` |
| `hatch-line` | Stripes of the hatch that marks unclassified or untracked amounts in charts. | 3:1 on `surface` |
| `hatch-bg` | Ground between the hatch stripes. | |

The last column is what
[`contrast.test.ts`](../../web/src/styles/contrast.test.ts) checks: text 4.5:1
(WCAG 2.2, 1.4.3), control borders, the focus ring and chart marks 3:1 (1.4.11). A
token change that breaks one fails CI.

## Type

- One family, Manrope (SIL Open Font License 1.1), served from the app's own origin
  from the `@fontsource-variable/manrope` package; the app never loads fonts from
  another site (ADR-0053, decision 8). The font files name the license only by its URL,
  so its text is in the frontend's license notices, `/licenses/frontend.txt`
  (OFL 1.1, condition 2).
- Weight does the work: the `body` weight for text, the `label` weight for labels, the
  `body-strong` weight for names and buttons, the `title` and figure weights for
  figures and titles.
- All figures use tabular numerals and right-align in columns.
- Running text stops at about 65 characters per line (`--measure`).
- Type is in `rem`, so a larger default text size in the browser scales the whole app
  (ADR-0053, decision 10).

Each style is a group of tokens: `--<style>-size`, `--<style>-line`,
`--<style>-weight`, and `--<style>-tracking` where it has one.

| Style | Use |
|---|---|
| `figure-l` | The one main figure of a view. Smaller on phone. |
| `figure-m` | Summary figures beside or under the main one. Smaller on phone. |
| `figure-row` | Amounts in tables and lists. |
| `title` | A view's title, once per view (`<h1>`). Smaller on phone. |
| `heading` | Section headings inside a view (`<h2>`, `<h3>`). |
| `body` | Running text and explanations. |
| `body-strong` | Names of accounts, parties and purposes; button labels (a weight on `body`). |
| `label` | Labels above figures, column headers, secondary lines in rows, definition terms. |
| `pill` | Text in pills only. |

## Space, radius, surfaces and sizes

- Spacing steps `space-1` to `space-7`. Page gutter `space-7` on desktop, `space-4` on
  phone. Sections `space-6` apart on desktop, `space-5` on phone. Controls in a form
  `space-3` apart: the line each keeps for its message, `space-1` under it, does the
  rest.
- Radii: `radius-md` for buttons, inputs and segments; `radius-lg` for surfaces;
  `radius-pill` for pills and bar segments only; `radius-sm` for swatches and chart
  nodes.
- No shadows. Separation comes from `surface` against `bg` and from `line` hairlines.
- Control heights: `control-md` on desktop, `control-lg` on phone and for every field;
  `control-sm` for the segments of a segmented control. Nothing interactive is smaller
  than 24px (WCAG 2.2, 2.5.8).
- Phone is narrower than 35rem (560px at the default text size). Every screen works
  from 360px wide up; phone layouts are designed, not shrunk.

## Interaction and focus

- Every interactive element shows keyboard focus as a 2px solid `focus` ring with a
  2px offset.
- Hover changes the fill one step (`surface-2` to `surface-3`, `signal` to
  `signal-hover`); it never carries information on its own.
- Selected states (a segment, the current view) invert: `ink` fill with `bg` text, or
  `surface-2` with bold `ink`.
- Disabled controls use `ink-disabled` on `surface-2` and say why nearby when it isn't
  obvious.

## Accessibility

- WCAG 2.2 AA is the floor: text 4.5:1, control borders, focus rings, icons and chart
  marks 3:1, in both themes.
- Semantic HTML: real buttons, links, inputs with labels, tables with headers. Every
  control has an accessible name; icon-only buttons have an `aria-label`.
- Nothing is told by colour alone: states have words, charts have their values as text
  or a table.
- Motion only explains (a figure opening into its flows) and stops under
  `prefers-reduced-motion`.

## Logo

- The mark is a fork: one stroke that splits into two, the way money splits in the In
  and out chart. A short stem and two branches, each a quarter circle of the same
  radius, in one stroke weight with round ends, on a mint square with rounded corners.
- It keeps the same fixed colours on dark and light grounds (mint `#7FE0BC`, glyph
  `#0B2219`), so the brand always looks the same. It does not follow the `signal`
  token, which turns deep green in light.
- Variants: the mark; a one-colour mark with the fork cut out of the square, for pinned
  tabs and anything that keeps only the shape; the fork alone; and a full-bleed app
  icon with the fork in the safe zone, for maskable icons.
- The mark alone in the phone header and as the app icon; on desktop, the mark and then
  the name "iasion" in Manrope at the `title` weight, lower case.
- Never stretch, rotate, recolour or outline it, and never add effects.
- The files are in the design tool. They come into the repository with the first change
  that shows the logo.

## Icons

- Line icons drawn inline as SVG: 1.8 to 2px stroke, round caps and joins,
  `currentColor`. Decorative icons get `aria-hidden="true"`.
- No icon set is chosen yet (ADR-0053, decision 12); components draw the few icons they
  need. Pick one set when the frontend needs more, and keep to it.
- No emoji anywhere.

## Motion

- 120ms ease for hover and press; up to 240ms for a figure opening into its detail.
- A recent entry's fill fades out over about 1.5 seconds, once, to show which row is
  new.
- No motion for its own sake: no bouncing, no confetti, no animated counters.
- Under `prefers-reduced-motion: reduce`, nothing moves; skeletons stop pulsing. The
  reset layer enforces it. What declares no transition starts none there either.
