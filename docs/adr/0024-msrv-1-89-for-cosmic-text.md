# ADR-0024: Raise MSRV to Rust 1.89

- Status: Accepted
- Date: 2026-12-25

## Context

ADR-0005 selected cosmic-text for shaping and typography. The current version
(0.19) requires Rust 1.89, while the workspace declared 1.85. Older cosmic-text
versions would avoid the bump but lack the current harfrust shaping stack and
font fallback fixes that this text subsystem relies on.

## Decision

Raise `workspace.package.rust-version` from 1.85 to 1.89. The project remains
on stable Rust; the installed toolchains used for verification are newer than
1.89. No nightly features are used.

## Consequences

- Contributors must use Rust 1.89 or newer.
- cosmic-text 0.19 can be used without MSRV-aware resolver downgrades.
- Future dependency upgrades that need a newer MSRV require another ADR.
