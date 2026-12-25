# Changelog

All notable changes to ZPUI are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
prerelease semantic versions.

## [0.1.0-alpha.1] — Stage 1 foundation

### Added

- Workspace with `zpui-core`, `zpui-layout`, `zpui-element` and `zpui-runtime`.
- Geometry, color, identity and layout style vocabulary in `zpui-core`.
- Taffy-backed, GPU-independent layout engine with custom measure hook.
- Element spec model, retained tree, keyed reconciliation and state slots.
- Headless `Ui` pipeline: compose → reconcile → layout.
- `headless-counter` example and cross-crate integration tests.
- Architecture, roadmap, status, ADRs and CI workflow.

### Changed

- Initial repository scaffold replaced with a modular workspace.

### Notes

- No rendering, windowing, text or input implementations exist yet.
