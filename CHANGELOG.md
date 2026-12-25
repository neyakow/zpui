# Changelog

All notable changes to ZPUI are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
prerelease semantic versions.

## [0.1.0-alpha.3] — Stage 3 frame scheduler & invalidation

### Added

- `Invalidation` flags with fixed compose → layout → paint propagation.
- `FrameScheduler` with a bounded event queue, pending spec/resize, frame
  results and deterministic input → animation → compose → layout → paint
  execution.
- `FrameContext` with callbacks for frame-aware event observation, animation,
  composition and paint; the paint hook is the future renderer attachment
  point.
- Unit, property and integration tests for frame behavior, plus ADRs 0013–0015.

### Changed

- Immediate runtime APIs now share the scheduler's phase helpers; their
  existing behavior and signatures are unchanged.
- Roadmap stage numbering updated: rendering/text moved to Stage 4.

## [0.1.0-alpha.2] — Stage 2 event & input infrastructure

### Added

- `zpui-input`: platform-neutral typed events, metadata, modifiers, phases,
  dispatch context and a pure hit-test scene.
- Runtime event submission (`Ui::submit_event`), three-phase dispatch with
  cancellation, hover enter/leave synthesis and keyboard routing.
- Focus ownership with instance tokens, focus traversal, focus invalidation
  after reconciliation, and `focusable`/`interactive` element metadata.
- ADRs 0009–0012 and deterministic integration/property tests.

### Changed

- `ElementNode` gained `instance`, `focusable` and `interactive`; builders keep
  existing construction code source compatible.

## [0.1.0-alpha.1] — Stage 1 foundation

### Added

- Workspace with `zpui-core`, `zpui-layout`, `zpui-element` and `zpui-runtime`.
- Geometry, color, identity and layout style vocabulary in `zpui-core`.
- Taffy-backed, GPU-independent layout engine with custom measure hook.
- Element spec model, retained tree, keyed reconciliation and state slots.
- Headless `Ui` pipeline: compose → reconcile → layout.
- `headless-counter` example and cross-crate integration tests.
- Architecture, roadmap, status, ADRs and CI workflow.
