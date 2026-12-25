# ADR-0010: Hit testing from a layout snapshot

- Status: Accepted
- Date: 2026-12-25

## Context

Hit testing must be deterministic, GPU-independent, and must never return ids
of elements removed by reconciliation. It also needs to respect bounds,
clipping, stacking, hidden elements and non-interactive nodes.

## Decision

- `zpui-input` defines a pure `HitScene`: a flat list of `HitNode` records in
  document (pre-order) order with absolute rects, inherited clip rects,
  visibility and interactivity flags.
- Hit testing walks the list in reverse, so descendants beat ancestors and
  later siblings beat earlier ones. A point must lie inside both the node's
  rect and its inherited clip.
- The runtime rebuilds the scene from the live element tree and current layout
  after every `new`, `compose` and `set_available`. Overlapping elements
  therefore resolve against the most recent layout, never stale ids.
- Clipping derives from Taffy's `overflow` style via `clips_content`;
  `display: none` removes a node and its subtree from the scene.
- Interactivity is explicit element metadata (`with_interactive(false)`), and
  focusability is separate (`with_focusable(true)`). Non-interactive parents
  remain in the event path for their interactive children.

## Consequences

- Hit testing is testable without a window and has a deterministic reference
  invariant (result is the last matching node).
- Snapshot rebuilding costs one tree walk per composition; this is acceptable
  until layout synchronization becomes incremental.
- Pointer capture, transforms and rounded/clipped shapes are not modeled yet;
  they require extending `HitNode`, not changing the dispatch API.
- The top-level clip is the available viewport rect.
