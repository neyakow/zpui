//! Strongly typed, platform-neutral UI events.

use core::time::Duration;

use zpui_core::geometry::Point;
use zpui_core::id::ElementId;

const SHIFT_BIT: u8 = 1;
const CONTROL_BIT: u8 = 2;
const ALT_BIT: u8 = 4;
const META_BIT: u8 = 8;

/// Keyboard modifier state attached to an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Modifiers(u8);

impl Modifiers {
    /// No modifiers pressed.
    pub const NONE: Self = Self(0);

    /// Adds the Shift modifier.
    pub const fn shift(self) -> Self {
        Self(self.0 | SHIFT_BIT)
    }

    /// Adds the Control modifier.
    pub const fn control(self) -> Self {
        Self(self.0 | CONTROL_BIT)
    }

    /// Adds the Alt modifier.
    pub const fn alt(self) -> Self {
        Self(self.0 | ALT_BIT)
    }

    /// Adds the platform meta (Command/Windows) modifier.
    pub const fn meta(self) -> Self {
        Self(self.0 | META_BIT)
    }

    /// Returns whether Shift is pressed.
    pub const fn is_shift(self) -> bool {
        self.0 & SHIFT_BIT != 0
    }

    /// Returns whether Control is pressed.
    pub const fn is_control(self) -> bool {
        self.0 & CONTROL_BIT != 0
    }

    /// Returns whether Alt is pressed.
    pub const fn is_alt(self) -> bool {
        self.0 & ALT_BIT != 0
    }

    /// Returns whether the meta key is pressed.
    pub const fn is_meta(self) -> bool {
        self.0 & META_BIT != 0
    }
}

/// Common metadata carried by every event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventMeta {
    /// Monotonic timestamp relative to an application-defined epoch.
    ///
    /// Platform adapters choose the epoch. The runtime never interprets it;
    /// synthetic events default to [`Duration::ZERO`].
    pub timestamp: Duration,
    /// Modifier state at the time of the event.
    pub modifiers: Modifiers,
}

impl EventMeta {
    /// Creates metadata from a timestamp and modifier state.
    pub const fn new(timestamp: Duration, modifiers: Modifiers) -> Self {
        Self {
            timestamp,
            modifiers,
        }
    }
}

impl Default for EventMeta {
    fn default() -> Self {
        Self::new(Duration::ZERO, Modifiers::NONE)
    }
}

/// Which pointer button an event refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerButton {
    /// Primary (usually left) button or main touch contact.
    Primary,
    /// Secondary (usually right) button.
    Secondary,
    /// Auxiliary (usually middle) button.
    Auxiliary,
}

/// Named keys that are not plain characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedKey {
    /// Enter or Return.
    Enter,
    /// Space bar.
    Space,
    /// Tab.
    Tab,
    /// Escape.
    Escape,
    /// Left arrow.
    ArrowLeft,
    /// Right arrow.
    ArrowRight,
    /// Up arrow.
    ArrowUp,
    /// Down arrow.
    ArrowDown,
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// Backspace.
    Backspace,
    /// Delete.
    Delete,
}

/// A keyboard key independent of physical layout or platform key codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A printable character already resolved by the platform adapter.
    Character(char),
    /// A non-printable key.
    Named(NamedKey),
}

/// A platform-neutral UI event.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Pointer position changed within the UI.
    PointerMoved {
        /// Position in logical pixels.
        point: Point,
        /// Stable platform pointer identifier.
        pointer_id: u32,
        /// Common metadata.
        meta: EventMeta,
    },
    /// A pointer button was pressed.
    PointerDown {
        /// Position in logical pixels.
        point: Point,
        /// Button that was pressed.
        button: PointerButton,
        /// Stable platform pointer identifier.
        pointer_id: u32,
        /// Common metadata.
        meta: EventMeta,
    },
    /// A pointer button was released.
    PointerUp {
        /// Position in logical pixels.
        point: Point,
        /// Button that was released.
        button: PointerButton,
        /// Stable platform pointer identifier.
        pointer_id: u32,
        /// Common metadata.
        meta: EventMeta,
    },
    /// Pointer entered an element.
    PointerEnter {
        /// Position in logical pixels.
        point: Point,
        /// Stable platform pointer identifier.
        pointer_id: u32,
        /// Common metadata.
        meta: EventMeta,
    },
    /// Pointer left an element.
    PointerLeave {
        /// Position in logical pixels.
        point: Point,
        /// Stable platform pointer identifier.
        pointer_id: u32,
        /// Common metadata.
        meta: EventMeta,
    },
    /// Pointer interaction was cancelled by the platform.
    PointerCancel {
        /// Last known position in logical pixels.
        point: Point,
        /// Stable platform pointer identifier.
        pointer_id: u32,
        /// Common metadata.
        meta: EventMeta,
    },
    /// A key was pressed.
    KeyDown {
        /// Resolved key.
        key: Key,
        /// Whether this is an auto-repeat.
        repeat: bool,
        /// Common metadata.
        meta: EventMeta,
    },
    /// A key was released.
    KeyUp {
        /// Resolved key.
        key: Key,
        /// Common metadata.
        meta: EventMeta,
    },
    /// Text was committed by the input method or platform.
    TextInput {
        /// Committed text.
        text: Box<str>,
        /// Common metadata.
        meta: EventMeta,
    },
    /// An element received keyboard focus.
    FocusIn {
        /// Newly focused element.
        id: ElementId,
        /// Common metadata.
        meta: EventMeta,
    },
    /// An element lost keyboard focus.
    FocusOut {
        /// Previously focused element.
        id: ElementId,
        /// Common metadata.
        meta: EventMeta,
    },
}

impl Event {
    /// Creates a pointer move event with default metadata.
    pub fn pointer_moved(point: Point) -> Self {
        Self::PointerMoved {
            point,
            pointer_id: 0,
            meta: EventMeta::default(),
        }
    }

    /// Creates a pointer down event with default metadata.
    pub fn pointer_down(point: Point, button: PointerButton) -> Self {
        Self::PointerDown {
            point,
            button,
            pointer_id: 0,
            meta: EventMeta::default(),
        }
    }

    /// Creates a pointer up event with default metadata.
    pub fn pointer_up(point: Point, button: PointerButton) -> Self {
        Self::PointerUp {
            point,
            button,
            pointer_id: 0,
            meta: EventMeta::default(),
        }
    }

    /// Creates a pointer enter event with default metadata.
    pub fn pointer_enter(point: Point) -> Self {
        Self::PointerEnter {
            point,
            pointer_id: 0,
            meta: EventMeta::default(),
        }
    }

    /// Creates a pointer leave event with default metadata.
    pub fn pointer_leave(point: Point) -> Self {
        Self::PointerLeave {
            point,
            pointer_id: 0,
            meta: EventMeta::default(),
        }
    }

    /// Creates a pointer cancel event with default metadata.
    pub fn pointer_cancel(point: Point) -> Self {
        Self::PointerCancel {
            point,
            pointer_id: 0,
            meta: EventMeta::default(),
        }
    }

    /// Creates a key down event with default metadata.
    pub fn key_down(key: Key) -> Self {
        Self::KeyDown {
            key,
            repeat: false,
            meta: EventMeta::default(),
        }
    }

    /// Creates a key up event with default metadata.
    pub fn key_up(key: Key) -> Self {
        Self::KeyUp {
            key,
            meta: EventMeta::default(),
        }
    }

    /// Creates a text input event with default metadata.
    pub fn text_input(text: impl Into<Box<str>>) -> Self {
        Self::TextInput {
            text: text.into(),
            meta: EventMeta::default(),
        }
    }

    /// Creates a focus notification for an element.
    pub fn focus_in(id: ElementId) -> Self {
        Self::FocusIn {
            id,
            meta: EventMeta::default(),
        }
    }

    /// Creates a focus loss notification for an element.
    pub fn focus_out(id: ElementId) -> Self {
        Self::FocusOut {
            id,
            meta: EventMeta::default(),
        }
    }

    /// Returns the event's common metadata.
    pub fn meta(&self) -> &EventMeta {
        match self {
            Self::PointerMoved { meta, .. }
            | Self::PointerDown { meta, .. }
            | Self::PointerUp { meta, .. }
            | Self::PointerEnter { meta, .. }
            | Self::PointerLeave { meta, .. }
            | Self::PointerCancel { meta, .. }
            | Self::KeyDown { meta, .. }
            | Self::KeyUp { meta, .. }
            | Self::TextInput { meta, .. }
            | Self::FocusIn { meta, .. }
            | Self::FocusOut { meta, .. } => meta,
        }
    }

    /// Replaces the event's common metadata.
    pub fn with_meta(mut self, meta: EventMeta) -> Self {
        *self.meta_mut() = meta;
        self
    }

    /// Mutably borrows the event's common metadata.
    pub fn meta_mut(&mut self) -> &mut EventMeta {
        match self {
            Self::PointerMoved { meta, .. }
            | Self::PointerDown { meta, .. }
            | Self::PointerUp { meta, .. }
            | Self::PointerEnter { meta, .. }
            | Self::PointerLeave { meta, .. }
            | Self::PointerCancel { meta, .. }
            | Self::KeyDown { meta, .. }
            | Self::KeyUp { meta, .. }
            | Self::TextInput { meta, .. }
            | Self::FocusIn { meta, .. }
            | Self::FocusOut { meta, .. } => meta,
        }
    }

    /// Returns the pointer position for pointer events.
    pub fn point(&self) -> Option<Point> {
        match self {
            Self::PointerMoved { point, .. }
            | Self::PointerDown { point, .. }
            | Self::PointerUp { point, .. }
            | Self::PointerEnter { point, .. }
            | Self::PointerLeave { point, .. }
            | Self::PointerCancel { point, .. } => Some(*point),
            _ => None,
        }
    }
}

/// Phase of event delivery for a node in the element path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Top-down, before the target.
    Capture,
    /// Delivery to the hit-tested or focused element.
    Target,
    /// Bottom-up, after the target.
    Bubble,
}

/// One handler invocation.
#[derive(Debug, Clone, Copy)]
pub struct Dispatch<'a> {
    /// The event being delivered, borrowed from the submitter.
    pub event: &'a Event,
    /// Current delivery phase.
    pub phase: Phase,
    /// Original target of the event.
    pub target: ElementId,
    /// Element whose path position is being visited.
    pub current: ElementId,
}

/// Mutable control state for one dispatch.
#[derive(Debug, Default, Clone, Copy)]
pub struct EventContext {
    stopped: bool,
}

impl EventContext {
    /// Stops propagation after the current handler returns.
    pub fn stop_propagation(&mut self) {
        self.stopped = true;
    }

    /// Returns whether propagation has been stopped.
    pub fn is_stopped(self) -> bool {
        self.stopped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_are_value_objects() {
        let modifiers = Modifiers::NONE.shift().control().alt().meta();
        assert!(modifiers.is_shift());
        assert!(modifiers.is_control());
        assert!(modifiers.is_alt());
        assert!(modifiers.is_meta());
        assert!(!Modifiers::NONE.shift().is_control());
    }

    #[test]
    fn metadata_can_be_replaced() {
        let meta = EventMeta::new(Duration::from_millis(17), Modifiers::NONE.shift());
        let event = Event::key_down(Key::Named(NamedKey::Tab)).with_meta(meta);
        assert_eq!(*event.meta(), meta);
        assert_eq!(event.meta().timestamp, Duration::from_millis(17));
    }

    #[test]
    fn pointer_events_expose_positions() {
        let event = Event::pointer_down(Point::new(3.0, 4.0), PointerButton::Primary);
        assert_eq!(event.point(), Some(Point::new(3.0, 4.0)));
        assert_eq!(Event::key_down(Key::Character('a')).point(), None);
    }

    #[test]
    fn text_input_roundtrip() {
        let event = Event::text_input("héllo");
        assert!(matches!(event, Event::TextInput { .. }));
        if let Event::TextInput { text, .. } = event {
            assert_eq!(&*text, "héllo");
        }
    }
}
