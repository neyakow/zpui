# ADR-0008: Safety and error policy

- Status: Accepted
- Date: 2026-12-25

## Context

Graphics and platform code often tempt projects into unchecked pointer work,
`unwrap` in libraries and silently ignored errors. The project requires
predictable resource management and honest failure reporting.

## Decision

- The workspace sets `unsafe_code = "forbid"`. Any future unsafe code requires
  a new ADR that names the invariant and a safety comment at the block.
- Library code returns typed errors (`thiserror`) and uses `?`; errors are not
  logged and discarded. Debug assertions are not a substitute for validation.
- Public APIs avoid panics on caller input. Duplicate keys, invalid nodes and
  backend failures are reported as errors.
- `expect` is confined to invariants already established by construction
  (for example, a computed root layout in `root_rect`).
- Tests assert both success and failure paths, including invalid descriptions.

## Consequences

- Adding a backend that needs unsafe code triggers explicit review.
- Error variants are part of the API and will evolve with semver care.
- A few internal `expect` sites remain where the invariant is local; they are
  documented where they occur.
