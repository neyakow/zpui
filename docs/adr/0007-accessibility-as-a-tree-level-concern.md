# ADR-0007: Accessibility is a tree-level concern

- Status: Accepted; implementation deferred to Stage 7
- Date: 2026-12-25

## Context

Accessibility added after widgets are built usually ends up as a separate,
incomplete tree. Screen readers, keyboard navigation and focus announcements
need the same element identity, visibility state and labels that input and
layout use.

## Decision

- Semantic roles, labels, descriptions and actions are part of the element
  description model and survive reconciliation with the node.
- The accessibility adapter derives its tree from `ElementTree`, not from
  rendering output.
- Keyboard navigation uses the same tree traversal and key-path identity as
  focus management.
- Use AccessKit as the platform bridge, behind `zpui-accessibility`.
- Accessibility is not a compile-time or runtime option that can be skipped
  by widget authors; every widget must declare semantics.

## Consequences

- Widget APIs must be designed with semantics from their first version, even
  though the AccessKit adapter lands in Stage 4.
- The element description will gain semantic fields; this is an additive
  change that does not invalidate current tests.
- Hidden or clipped nodes must eventually be filtered consistently across
  hit testing, rendering and accessibility.
