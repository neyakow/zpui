//! Platform-independent input vocabulary and hit testing.
//!
//! This crate defines ZPUI's event types, propagation primitives and a pure
//! hit test over a scene snapshot. It has no dependency on the element tree,
//! layout engine, windowing or graphics: platform adapters translate their
//! native events into [`Event`] values, and the runtime feeds it a snapshot
//! built from current layout (see ADR-0009 and ADR-0010).

mod event;
mod hit_test;

pub use event::{
    Dispatch, Event, EventContext, EventMeta, Key, Modifiers, NamedKey, Phase, PointerButton,
};
pub use hit_test::{HitNode, HitScene, hit_test};
