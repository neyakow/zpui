# ADR-0001: Modular workspace and dependency direction

- Status: Accepted
- Date: 2026-12-25
- Deciders: ZPUI architecture

## Context

The initial repository is empty. The proposed layout lists eleven crates and
four graphics backends, but creating all of them before their subsystems exist
produces placeholder code and a large review surface. Dependency cycles would
make independent testing of layout, text and state impossible.

## Decision

Start with four crates that correspond to working subsystems:

- `zpui-core` — vocabulary only; leaf of the graph.
- `zpui-layout` — layout computation; depends on core.
- `zpui-element` — description and reconciliation; depends on core.
- `zpui-runtime` — owns both trees; depends on core, layout and element.

Dependencies point downward only. A new crate is added when its subsystem is
implemented and tested, not as an empty shell. Renderer backends live under
`backends/` and depend on a renderer interface, never on the runtime.

Workspace-level lints forbid `unsafe`, warn on missing public documentation and
deny unused results.

## Consequences

- Every existing crate is fully testable without a GPU or window.
- New subsystems have a clear attachment point and cannot reach into runtime
  internals through a back-dependency.
- The workspace will grow incrementally; the proposed crate names in the
  project brief are retained as targets, not as current structure.
