//! Element description and the retained element tree.
//!
//! Both retained-mode and immediate-mode composition produce the same
//! [`ElementSpec`] tree. [`ElementTree::reconcile`] turns that description into
//! a persistent tree of [`ElementNode`] values, preserving node identity and
//! widget state wherever a keyed child survives a recomposition. This is the
//! single convergence point of ZPUI's hybrid UI model (see ADR-0003).
//!
//! This crate has no dependency on layout computation, rendering or windowing.

mod spec;
mod state;
mod tree;

pub use spec::{ElementKind, ElementSpec, Props};
pub use state::StateSlots;
pub use tree::{ElementNode, ElementTree, ReconcileError, Result};
