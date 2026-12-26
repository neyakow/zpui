//! Mapping between runtime input events and text interaction primitives.
//!
//! The geometry APIs in [`crate::geometry`] are pure; this module connects
//! them to the platform-neutral event vocabulary of `zpui-input`. It is
//! deliberately *not* a text input widget: per ADR-0012 the runtime routes
//! `KeyDown` and `TextInput` events to the focused element and pointer
//! presses request focus, so a future text widget only has to hold a
//! [`crate::Selection`] and apply these primitives while focused. Pointer
//! events always carry a position the caller must translate into layout
//! space with the element origin.

use zpui_core::geometry::Point;
use zpui_input::{Event, Key, NamedKey};

use crate::geometry::TextMotion;
use crate::layout::TextLayout;
use crate::position::TextPosition;

impl TextMotion {
    /// Maps a key and modifier state to a navigation motion.
    ///
    /// Arrow keys map to **visual** motions (correct for bidirectional
    /// text); Home/End map to visual row start/end. Ctrl (or the platform
    /// meta key) turns horizontal motions into word motions, which are
    /// logical source-order motions — visual word motion is not implemented.
    /// All other keys, including characters and PageUp/PageDown, map to
    /// `None`.
    pub fn from_key(key: Key, meta: zpui_input::Modifiers) -> Option<Self> {
        let Key::Named(named) = key else {
            return None;
        };
        let word = meta.is_control() || meta.is_meta();
        Some(match named {
            NamedKey::ArrowLeft => {
                if word {
                    Self::WordPrevious
                } else {
                    Self::VisualLeft
                }
            }
            NamedKey::ArrowRight => {
                if word {
                    Self::WordNext
                } else {
                    Self::VisualRight
                }
            }
            NamedKey::ArrowUp => Self::VisualUp,
            NamedKey::ArrowDown => Self::VisualDown,
            NamedKey::Home => Self::RowStart,
            NamedKey::End => Self::RowEnd,
            _ => return None,
        })
    }
}

impl TextLayout {
    /// Maps a pointer event to a text position, interpreting the event's
    /// point relative to `origin` (the position where this layout is
    /// rendered).
    ///
    /// Returns `None` for events without a position (`KeyDown`, `TextInput`,
    /// focus notifications). Pointer buttons are not filtered: callers
    /// decide which buttons start selections or update carets.
    pub fn position_for_pointer(&self, event: &Event, origin: Point) -> Option<TextPosition> {
        let point = event.point()?;
        Some(self.hit_test(Point::new(point.x - origin.x, point.y - origin.y)))
    }
}
