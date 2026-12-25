//! Focus ownership and keyboard focus traversal.

use zpui_core::id::ElementId;
use zpui_core::style::is_visible;
use zpui_element::ElementNode;
use zpui_input::Event;

use crate::Ui;

/// Reasons a focus request can be rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FocusError {
    /// The id is not present in the current element tree.
    #[error("element {0:?} is not in the current tree")]
    UnknownElement(ElementId),
    /// The element exists but does not declare focusability.
    #[error("element {0:?} is not focusable")]
    NotFocusable(ElementId),
}

/// Focus ownership record. `instance` distinguishes a replacement element
/// that reuses the same key path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FocusRecord {
    pub(crate) id: ElementId,
    pub(crate) instance: u64,
}

/// Appends focusable element ids in document order.
pub(crate) fn collect_focusable(node: &ElementNode, out: &mut Vec<ElementId>) {
    if !is_visible(&node.style) {
        return;
    }
    if node.focusable {
        out.push(node.id);
    }
    for child in &node.children {
        collect_focusable(child, out);
    }
}

impl Ui {
    /// Returns the currently focused element, if any.
    pub fn focused(&self) -> Option<ElementId> {
        self.focus.map(|record| record.id)
    }

    /// Requests focus for an element.
    ///
    /// Emits `FocusOut` for the previous owner and `FocusIn` for the new one.
    /// Repeated requests for the same live element are no-ops.
    pub fn request_focus(&mut self, id: ElementId) -> Result<(), FocusError> {
        let Some(node) = self.tree.get(id) else {
            return Err(FocusError::UnknownElement(id));
        };
        if !node.focusable {
            return Err(FocusError::NotFocusable(id));
        }
        let record = FocusRecord {
            id,
            instance: node.instance,
        };
        if self.focus == Some(record) {
            return Ok(());
        }
        let previous = self.focus.replace(record);
        if let Some(previous) = previous {
            self.dispatch_to(&Event::focus_out(previous.id), previous.id);
        }
        self.dispatch_to(&Event::focus_in(id), id);
        Ok(())
    }

    /// Clears focus and emits `FocusOut` for the previous owner.
    pub fn clear_focus(&mut self) {
        if let Some(previous) = self.focus.take() {
            self.dispatch_to(&Event::focus_out(previous.id), previous.id);
        }
    }

    /// Moves focus to the next focusable element in document order, wrapping.
    ///
    /// Returns `Ok(None)` when no focusable element exists.
    pub fn focus_next(&mut self) -> Result<Option<ElementId>, FocusError> {
        let mut ids = core::mem::take(&mut self.focus_buf);
        ids.clear();
        collect_focusable(&self.tree.root, &mut ids);
        let chosen = if ids.is_empty() {
            None
        } else {
            let index = self
                .focus
                .and_then(|record| ids.iter().position(|&id| id == record.id))
                .map_or(0, |index| index + 1);
            Some(ids[index % ids.len()])
        };
        self.focus_buf = ids;
        match chosen {
            Some(id) => {
                self.request_focus(id)?;
                Ok(Some(id))
            }
            None => Ok(None),
        }
    }

    /// Moves focus to the previous focusable element in document order,
    /// wrapping. Returns `Ok(None)` when no focusable element exists.
    pub fn focus_previous(&mut self) -> Result<Option<ElementId>, FocusError> {
        let mut ids = core::mem::take(&mut self.focus_buf);
        ids.clear();
        collect_focusable(&self.tree.root, &mut ids);
        let chosen = if ids.is_empty() {
            None
        } else {
            let index = match self
                .focus
                .and_then(|record| ids.iter().position(|&id| id == record.id))
            {
                Some(0) => ids.len() - 1,
                Some(index) => index - 1,
                None => ids.len() - 1,
            };
            Some(ids[index])
        };
        self.focus_buf = ids;
        match chosen {
            Some(id) => {
                self.request_focus(id)?;
                Ok(Some(id))
            }
            None => Ok(None),
        }
    }

    /// Drops focus and hover state that no longer name live elements.
    ///
    /// Called after reconciliation. A focused element survives when its node
    /// was updated in place; replacing the occupant of a key path invalidates
    /// focus even though its `ElementId` is unchanged.
    pub(crate) fn invalidate_focus(&mut self) {
        let focus_is_valid = match self.focus {
            Some(record) => self
                .tree
                .get(record.id)
                .is_some_and(|node| node.instance == record.instance && node.focusable),
            None => true,
        };
        if !focus_is_valid {
            self.clear_focus();
        }
        if self.hover.is_some_and(|id| self.tree.get(id).is_none()) {
            self.hover = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zpui_core::id::Key;

    // FocusError formatting is part of the public error surface.
    #[test]
    fn focus_errors_are_descriptive() {
        let id = ElementId::ROOT.child(&Key::from("absent"));
        assert!(format!("{}", FocusError::UnknownElement(id)).contains("not in the current tree"));
        assert!(format!("{}", FocusError::NotFocusable(id)).contains("not focusable"));
    }
}
