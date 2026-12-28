# 0053: Plain CSS with design tokens, no framework

- Status: accepted
- Date: 2026-11-29

## Context

The app has a design system of its own, with two themes, one typeface and a small set of components.
Its rules require WCAG 2.2 AA. The content security policy allows only what the app itself serves,
and no inline styles. Every dependency has a cost.

## Decision

Code cites these by number, so the numbers stay.

1. **Plain CSS,** in scoped styles of the components, with few global stylesheets.
2. **Every value is a token** in `web/src/styles/tokens.css`.
3. **No literal colour anywhere else.** A test fails on one.
4. **Dark on `:root`, light by the system's preference,** and `data-theme` on `<html>` overrides it.
5. **Contrast is tested** in both themes.
6. **Global styles are in cascade layers,** `reset`, `tokens` and `base`, so a component's own always
   win.
7. **Each component of the design system is a Vue component** in `web/src/ui/`. Class names are
   internal to it.
8. **The typeface, Manrope, is served by the app.**
9. **No inline style attributes.** A value known only at runtime is a custom property, set through
   `:style`.
10. **Type and spacing in `rem`,** borders and focus rings in `px`.
11. **The repository holds the design system,** and the copy in a design tool follows it.
12. **Icons and charts** are decided with the first change that needs a library.

## Alternatives considered

- **Tailwind or UnoCSS:** quick to write, but moves the design into long lists of classes in every
  template, for a handful of components.
- **A component library:** brings its own look to override, and far more than the app uses.
- **Sass:** CSS has nesting and variables by now.
- **CSS in JavaScript:** needs the inline styles that the policy refuses.
- **Manrope from Google Fonts:** refused by the policy, and tells a third party who opens the app.
- **Tokens as JSON, generated into CSS:** a build step for one file.

## Consequences

- Changing a colour is one edit, and the contrast test judges it.
- Components are written by hand, with their accessibility.
