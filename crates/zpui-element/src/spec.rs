//! Lightweight, immutable descriptions of UI elements.

use core::any::{Any, TypeId};
use core::fmt;
use std::sync::Arc;

use zpui_core::id::Key;
use zpui_core::style::LayoutStyle;

/// Identifies the component type behind an element.
///
/// Kind is derived from a Rust type, so two different widgets can never be
/// confused even if they share a display name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ElementKind {
    type_id: TypeId,
    name: &'static str,
}

impl ElementKind {
    /// Returns the kind associated with `T`.
    pub fn of<T: 'static>() -> Self {
        Self {
            type_id: TypeId::of::<T>(),
            name: core::any::type_name::<T>(),
        }
    }

    /// Returns the Rust type name, useful for diagnostics and devtools.
    pub fn name(self) -> &'static str {
        self.name
    }
}

/// Immutable, cheaply cloneable properties of an element.
///
/// Widget state must not be stored here; use [`crate::StateSlots`] on the
/// retained node instead. Properties are shared, never mutated in place.
#[derive(Clone)]
pub struct Props(Arc<dyn Any + Send + Sync>);

impl Props {
    /// Wraps a property value.
    pub fn new<T: Any + Send + Sync>(value: T) -> Self {
        Self(Arc::new(value))
    }

    /// Borrows the value if it has the expected type.
    pub fn downcast_ref<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.0.downcast_ref::<T>()
    }
}

impl fmt::Debug for Props {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Props(<opaque>)")
    }
}

/// A description of one element and its children.
///
/// Specs are values: they can be rebuilt every frame by immediate-mode code or
/// cached and updated incrementally by retained-mode code. The reconciler
/// treats both identically.
#[derive(Debug, Clone)]
pub struct ElementSpec {
    /// Sibling key. Unkeyed children use their positional index.
    pub key: Key,
    /// Component type identity.
    pub kind: ElementKind,
    /// Layout style of this element.
    pub style: LayoutStyle,
    /// Opaque properties, if any.
    pub props: Option<Props>,
    /// Whether this element can own keyboard focus.
    pub focusable: bool,
    /// Whether pointer hit testing may target this element.
    pub interactive: bool,
    /// Ordered children.
    pub children: Vec<ElementSpec>,
}

impl ElementSpec {
    /// Creates a spec for component type `T` with default style and no props.
    pub fn new<T: 'static>() -> Self {
        Self {
            key: Key::Index(0),
            kind: ElementKind::of::<T>(),
            style: LayoutStyle::default(),
            props: None,
            focusable: false,
            interactive: true,
            children: Vec::new(),
        }
    }

    /// Declares whether this element can own keyboard focus.
    pub fn with_focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }

    /// Declares whether pointer hit testing may target this element.
    ///
    /// Children of a non-interactive element can still be hit; the parent
    /// remains part of their event path.
    pub fn with_interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// Sets the sibling key.
    pub fn with_key(mut self, key: impl Into<Key>) -> Self {
        self.key = key.into();
        self
    }

    /// Sets the layout style.
    pub fn with_style(mut self, style: LayoutStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets the properties payload.
    pub fn with_props<T: Any + Send + Sync>(mut self, props: T) -> Self {
        self.props = Some(Props::new(props));
        self
    }

    /// Replaces the children.
    pub fn with_children(mut self, children: Vec<ElementSpec>) -> Self {
        self.children = children;
        self
    }

    /// Appends one child.
    pub fn child(mut self, child: ElementSpec) -> Self {
        self.children.push(child);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Button;

    #[test]
    fn kinds_are_type_safe() {
        struct Other;
        assert_eq!(ElementKind::of::<Button>(), ElementKind::of::<Button>());
        assert_ne!(ElementKind::of::<Button>(), ElementKind::of::<Other>());
    }

    #[test]
    fn interaction_metadata_defaults_and_builders() {
        let spec = ElementSpec::new::<Button>();
        assert!(!spec.focusable);
        assert!(spec.interactive);
        let spec = spec.with_focusable(true).with_interactive(false);
        assert!(spec.focusable);
        assert!(!spec.interactive);
    }

    #[test]
    fn props_downcast() {
        let props = Props::new(String::from("hello"));
        let spec = ElementSpec::new::<Button>().with_props(String::from("hello"));
        assert_eq!(
            spec.props.unwrap().downcast_ref::<String>().unwrap(),
            "hello"
        );
        assert!(props.downcast_ref::<u32>().is_none());
    }
}
