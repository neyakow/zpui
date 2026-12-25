//! Shared vocabulary of the ZPUI framework.
//!
//! This crate is the bottom of the dependency graph. It contains no logic that
//! needs a GPU, a window, or an event loop. Everything in it is deterministic
//! and cheap to construct so it can be used both by the retained tree and by
//! immediate-mode composition.
//!
//! # Scope
//!
//! - [`geometry`]: logical-pixel geometry primitives.
//! - [`color`]: sRGBA colors.
//! - [`id`]: element identity and stable key paths.
//! - [`style`]: the layout style vocabulary, backed by Taffy.

pub mod color;
pub mod geometry;
pub mod id;
pub mod invalidation;
pub mod style;

/// Re-export of the layout style type used in element descriptions.
pub use style::LayoutStyle;
