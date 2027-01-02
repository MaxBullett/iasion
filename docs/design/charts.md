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

The chart of the In and out view (S-013), a Sankey from the household's income to its
spending.

- Left: income by purpose. Centre: the household (or the member chosen). Right:
  spending by purpose, unclassified hatched, and what stays in the household in
  `series-kept`.
- Nodes are 12px wide with `radius-sm`; band opacity 0.45 in dark and 0.32 in light;
  12px between nodes.
- Order spending by size, largest first, then unclassified, then what stays last.
- Transfers between the household's own accounts are neither in nor out and are not
  drawn (glossary, Transfer); say so once near the chart.
- It is one view of In and out, beside the list ([structure.md](structure.md#in-and-out)).
- On phone the Sankey turns: income as a bar at the top, purposes as a row of nodes at
  the bottom, the values in the list beneath.

The chart was drawn before S-013 was specified in full. How it shows what S-013 asks
for (unclassified in and out separately, purposes netted to zero, between members in a
member view) and what the node for what stays is called are open:
[OQ-044](../open-questions.md#oq-044-the-in-and-out-chart-and-s-013).

## Projections (later releases)

- Show distributions, not single lines: a median line with bands for the ranges,
  labelled with what they mean ("half of the scenarios end in this range").
- The as-of date separates what happened from what might; draw it as a vertical rule
  labelled with the date.
