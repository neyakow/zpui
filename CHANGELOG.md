# Changelog

All notable changes to ZPUI are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
prerelease semantic versions.

## [0.1.0-alpha.5] — Stage 5 renderer & first wgpu backend

### Added

- `zpui-renderer`: backend-neutral renderer trait, ordered draw commands,
  validation and logical/physical coordinate conversion.
- `zpui-wgpu`: real wgpu 26 offscreen backend with solid, border and textured
  quad rendering, scissor clipping, resource lifecycle, resize and readback.
- `FrameScheduler` paint-phase renderer bridge with resize tracking, typed
  errors and `FrameResult.rendered`.
- CPU-only renderer tests plus separate GPU tests with pixel assertions;
  ADRs 0020–0023.

### Changed

- Stage references in ADRs 0004–0007 updated; architecture and roadmap now
  reflect the implemented renderer.

## [0.1.0-alpha.4] — Stage 4 reactive application state

### Added

- `zpui-state`: typed `StateStore`, `State<T>` handles, optional `PartialEq`
  change detection, subscriptions with weak liveness tokens and element
  instance owners, nested batching, coalesced notifications and explicit
  invalidation impact.
- `FrameScheduler::run_frame_with_state` bridges store notifications and
  element-lifecycle pruning into the existing frame lifecycle.
- ADRs 0016–0019 with unit, property and frame integration tests.

## [0.1.0-alpha.3] — Stage 3 frame scheduler & invalidation

### Added

- `Invalidation` flags with fixed compose → layout → paint propagation.
- `FrameScheduler` with bounded event processing, deterministic phase order
  and frame result reporting.
- `FrameContext` callbacks for animation, composition and paint; ADRs 0013–0015.

## [0.1.0-alpha.2] — Stage 2 event & input infrastructure

### Added

- `zpui-input`: typed events, modifiers, phases, dispatch context and hit testing.
- Focus ownership, traversal, invalidation and keyboard routing.
- ADRs 0009–0012 and deterministic integration/property tests.

## [0.1.0-alpha.1] — Stage 1 foundation

### Added

- Workspace, core types, Taffy layout, element reconciliation, headless `Ui`,
  example, architecture, roadmap, ADRs and CI.
