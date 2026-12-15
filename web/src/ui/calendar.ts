// Where the date field's calendar sits and which years it shows (docs/design/
// components.md, Date field; ADR-0058 decisions 2 and 3). Plain functions of sizes in
// pixels and of years, so they are unit-tested without a browser.

/** The field the calendar opens from, as the browser measures it. */
export interface Anchor {
  top: number
  bottom: number
  left: number
  width: number
}

export interface Size {
  width: number
  height: number
}

/**
 * The calendar's width: the field's, at least `minimum`, at most the window less a
 * margin on either side.
 */
export function calendarWidth(
  fieldWidth: number,
  minimum: number,
  windowWidth: number,
  margin: number,
): number {
  return Math.min(Math.max(fieldWidth, minimum), windowWidth - 2 * margin)
}

/**
 * The calendar's top left corner: below the field if it fits there, above if not, and
 * moved into the window if it fits neither. `gap` separates it from the field, `margin`
 * from the window's edges.
 */
export function calendarPlace(
  field: Anchor,
  size: Size,
  window: Size,
  gap: number,
  margin: number,
): { top: number; left: number } {
  const below = field.bottom + gap
  const above = field.top - gap - size.height
  const bottomEdge = window.height - margin
  let top: number
  if (below + size.height <= bottomEdge) top = below
  else if (above >= margin) top = above
  else top = Math.max(margin, Math.min(below, bottomEdge - size.height))
  const left = Math.max(margin, Math.min(field.left, window.width - margin - size.width))
  return { top, left }
}

/**
 * The first of the twelve years shown with `year`. The blocks end with `latest`, and
 * every twelve years before it, so the latest year is always the last of its block and
 * paging by twelve keeps the same blocks.
 */
export function yearsFrom(year: number, latest: number): number {
  return latest - 11 - 12 * Math.floor((latest - year) / 12)
}
