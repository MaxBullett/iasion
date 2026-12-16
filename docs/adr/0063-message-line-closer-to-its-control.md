# 0063: The message line sits closer to its control than to the next one

- Status: accepted
- Date: 2026-12-16
- Related: ADR-0062

## Context

ADR-0062 keeps one line for the message under every control, `space-2` below the
control, and puts controls `space-2` apart. Built, the spacing is even and a refusal
moves nothing. But a message now sits exactly between two controls, 8px from its own
and 8px from the next label: "Choose an account." under Account reads as belonging to
From as much as to Account, and a toggle group's help text crowds the label of the
field after it. What is close together reads as belonging together, so a message must
be nearer its own control than the next one.

## Decision

Refines ADR-0062, decisions 1 and 4:

1. The line kept for the message sits `space-1` below its control.
2. Controls in a form are `space-3` apart, on the page and in dialogs alike.
3. Within the line, a toggle group's help text and its message are `space-1` apart.

Between two silent controls the space stays what ADR-0062 gave, about 34px
(`space-1`, the line, `space-3`). A message is now 4px from its own control and 12px
from the next.

## Consequences

- Nothing moves and nothing grows compared with ADR-0062; only where the empty space
  sits changes.
- The label stays `space-2` above its control, so a control has its label and its
  message on either side, both closer to it than to anything else.
- The design tool's copy of the design system needs the same change (ADR-0053,
  decision 11).

## Alternatives

- **Keep `space-2` on both sides** (ADR-0062 as built): even, but a message is as near
  the next control as its own.
- **Wider gaps between controls, the line still `space-2` below**: makes a message
  belong to its control too, but every form grows again, by about 4px per control.
