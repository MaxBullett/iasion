# 0053: Styling is plain CSS with design tokens as custom properties

- Status: accepted
- Date: 2026-11-29
- Refines: ADR-0043

## Context

ADR-0043 (decision 18) left the CSS approach open beyond scoped styles in components,
to be decided with the first change that needs it. A design system now exists: semantic
colour tokens in a dark and a light theme, a type scale in one family (Manrope), spacing,
radius and control-size steps, a set of components (button, pill, figure, field, table
and others) and patterns for views, honest figures and validation levels. Its rules
require WCAG 2.2 AA in both themes.

Constraints from earlier decisions:

- The Content-Security-Policy allows content from the app's own origin only
  (`default-src 'self'`, ADR-0043, decision 14), and the built frontend has no inline
  styles. Fonts and stylesheets from another origin, such as a font CDN, are refused.
- Domain rules stay in the backend; components stay thin (`docs/conventions.md`).
- Every dependency goes through pnpm's release-age and provenance rules (ADR-0043,
  decision 7), so each one has a cost.
- Tests select elements by role and accessible name, never by CSS class.
- Playwright runs Chromium and Firefox; Safari matters on phones (ADR-0043, decision 10).

## Decision

1. **Plain CSS, no framework or preprocessor.** Components style themselves in scoped
   `<style>` blocks of their single-file components; a few global stylesheets hold the
   reset, the tokens and base typography. No Tailwind or other utility framework, no
   CSS-in-JS, no Sass. Current CSS (custom properties, nesting, cascade layers, `:has()`,
   container queries) is used as the three engines support it.
2. **The tokens are custom properties in `web/src/styles/tokens.css`,** the one place
   that holds colour, type, spacing, radius and size values, named as in the design
   system (`--ink`, `--surface`, `--signal`, `--space-4`, `--radius-md`). Everything
   else uses `var(--…)`.
3. **No literal colours outside `tokens.css`.** A Vitest test scans the styles of every
   `.vue` file and global stylesheet and fails on a hex, `rgb()`, `hsl()` or named
   colour outside it.
4. **Themes.** Dark is defined on `:root`. Light applies under
   `prefers-color-scheme: light`, and an explicit `data-theme="light"` or
   `data-theme="dark"` on `<html>` overrides the system. Whether and where a person
   picks a theme is not decided here.
5. **Contrast is tested.** A Vitest test reads `tokens.css` and checks, in both themes,
   every text pair the design system names at 4.5:1 or more, and control borders, the
   focus ring and chart marks at 3:1 or more (WCAG 2.2 AA). A token change that breaks
   AA fails CI.
6. **Cascade layers for the global styles.** `reset`, `tokens` and `base` are layers;
   component styles stay unlayered and so always win over them, without specificity
   contests.
7. **Each design-system component is a Vue component** in `web/src/ui/` (for example
   `UiButton`, `UiPill`, `UiFigure`), styled only in its own scoped style. Views compose
   them and add layout only. Class names are internal to a component; tests never use
   them.
8. **Manrope is served from the app's own origin,** from the
   `@fontsource-variable/manrope` package (SIL Open Font License 1.1), bundled by Vite.
   The CSP stays as it is, and opening the app sends no request to a third party.
9. **No inline style attributes.** A value that only exists at runtime, such as a
   member's share of a bar, goes through a Vue `:style` binding with an object, setting
   a custom property (`{ '--share': '52%' }`). The first component that needs this is
   checked under the production CSP.
10. **Type and spacing in `rem`,** borders and focus rings in `px`. The root font size
    stays the browser's, so a larger default text size scales the whole app.
11. **The repository holds the design system; the design tool mirrors it.** Its tokens
    are `tokens.css`; its rules (principles, patterns, component guidelines) are written
    into `docs/` with the first implementation, as part of the spec. A design system is
    also kept in a design tool outside the repository, for browsing and for designing
    new screens. The two are kept in step both ways: a change to the design system in
    the repository is copied to the tool in the same piece of work, and a change worked
    out in the tool is brought into the repository by a pull request, which is when it
    takes effect. Where they disagree, the repository wins.
12. **Not decided here:** the icon set, the story tool (ADR-0043, decision 11) and the
    charting library. Each is decided with the first change that needs it.

## Alternatives considered

- **Tailwind (or UnoCSS):** fast to write and can carry the tokens, but it moves the
  design into long class lists in every template, adds a build step and a dependency
  chain, and the semantic tokens and a handful of components do not need it.
- **A component library (PrimeVue, Vuetify and the like):** many ready components, but
  each brings its own look, which would have to be overridden to match the design
  system, and far more code than the few components the app has.
- **CSS Modules:** the same isolation as Vue's scoped styles, with an extra convention.
- **Sass:** nesting and variables are now in CSS itself; nothing left that needs it.
- **CSS-in-JS:** a runtime cost, and inline styles that the CSP refuses.
- **Manrope from Google Fonts:** refused by the CSP, and every page load would tell a
  third party who opens the app.
- **Tokens in a JSON file, generated into CSS:** the format design tools exchange, but a
  build step for one file. Worth it once tokens go back and forth with a tool often.
- **Stylelint for the literal-colour rule:** a well-known linter, but a dependency and
  a config for one rule that a short test covers.

## Consequences

- `docs/conventions.md` (Frontend) gains a Styling section: tokens only, components in
  `web/src/ui/`, no literal colours, both themes AA. `architecture.md` lists the
  styling approach.
- The first implementation adds `tokens.css`, the reset and base layers, the font
  package, the two tests and the design rules under `docs/`. The existing scoped styles
  (session view, not-found view) move to tokens then.
- Changing a colour means changing `tokens.css` and passing the contrast test; there is
  no other place a colour can come from.
- Every pull request that changes the design system says that the design tool was
  updated to match, or why it was not.
- ADR-0043 gets a `Refined by` line.
