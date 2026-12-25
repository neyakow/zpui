# Changelog

All notable changes to ZPUI are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
prerelease semantic versions.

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
- Architecture and roadmap updated for the input/focus boundaries.

## [0.1.0-alpha.1] — Stage 1 foundation

### Added

- Workspace with `zpui-core`, `zpui-layout`, `zpui-element` and `zpui-runtime`.
- Geometry, color, identity and layout style vocabulary in `zpui-core`.
- Taffy-backed, GPU-independent layout engine with custom measure hook.
- Element spec model, retained tree, keyed reconciliation and state slots.
- Headless `Ui` pipeline: compose → reconcile → layout.
- `headless-counter` example and cross-crate integration tests.
- Architecture, roadmap, status, ADRs and CI workflow.

### Notes

- No rendering, windowing, text or platform input implementations exist yet.
