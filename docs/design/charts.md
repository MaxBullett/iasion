# Charts

Part of the design system ([README](README.md)). Chart data is shaped in tested
TypeScript modules and charts expose their values in an accessible form
(`docs/conventions.md`, Charts). The charting library is not chosen yet (ADR-0053,
decision 12).

## Rules

- A chart answers one question, and the view's title or the chart's label says which.
- Label directly: names and values next to the marks, not in a legend, wherever they
  fit. Where they don't (phone), the list below the chart is the legend, with a swatch
  per row.
- Every value in a chart is also there as text: labels, a table or a list. The SVG has
  `role="img"` and an `aria-label` summarising it.
- Little ink that isn't data: no grid unless values are read off it, no axes for a
  Sankey, no 3D, no gradients.
- Colours: `series-1` to `series-7` in order, `series-1` for income. More than seven
  categories: group the smallest as "Other". `series-kept` for what stays; the hatch
  (`hatch-line` over `hatch-bg`) for unclassified or untracked amounts.
- Marks that carry meaning (nodes, bars, lines) reach 3:1 against `surface`; the
  contrast test checks the series, `series-kept` and `hatch-line`. Translucent
  connecting bands may be fainter, because the nodes and labels carry the values.
- Charts sit on `surface`, with `radius-lg` and `space-5` padding.

## In and out: the Sankey

The chart of the In and out view (S-013): where the money came from, and where it went. It is
grouped like the list: by purpose, counterparty or account.

- Left: what came in. Centre: the household, or the member chosen. Right: what went out.
  Unclassified is hatched, and on both sides if there is some on both.
- What is neither in nor out but explains the rest is in `series-kept`:

| Node | Side | When |
|---|---|---|
| "Into the mortgage", by the account's name | Right | That debt got smaller |
| "Stayed in your accounts" | Right | The accounts hold more than before |
| "From your accounts" | Left | The accounts hold less than before |
| "Borrowed on the car loan", by the account's name | Left | That debt got bigger |
| "From Sam", "To Sam" | Left, right | In a member's view, what is between members |

- Nodes are 12px wide with `radius-sm`; band opacity 0.45 in dark and 0.32 in light;
  12px between nodes.
- Order by size, largest first, then unclassified, then the nodes above, with what stayed last.
- Transfers between the household's own accounts are neither in nor out and are not
  drawn (glossary, Transfer); say so once near the chart.
- It is one view of In and out, beside the list ([structure.md](structure.md#in-and-out)).
- On phone the Sankey turns: what came in as a bar at the top, what went out as a row of nodes
  at the bottom. The nodes above are named in text at its edge, all other values are in the list
  beneath.

How much each of them is: [Views](../../crates/views/SPEC.md#what-became-of-the-difference). What
happens to purposes netted to zero is open:
[OQ-044](../open-questions.md#oq-044-the-in-and-out-chart-and-s-013).

## Projections (later releases)

- Show distributions, not single lines: a median line with bands for the ranges,
  labelled with what they mean ("half of the scenarios end in this range").
- The as-of date separates what happened from what might; draw it as a vertical rule
  labelled with the date.
