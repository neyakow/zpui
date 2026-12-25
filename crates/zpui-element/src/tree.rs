//! The retained element tree and its reconciliation rules.

use std::collections::{HashMap, HashSet};

use zpui_core::id::{ElementId, Key};
use zpui_core::style::LayoutStyle;

use crate::spec::{ElementKind, ElementSpec, Props};
use crate::state::StateSlots;

/// Errors detected while applying an element description.
#[derive(Debug, thiserror::Error)]
pub enum ReconcileError {
    /// Two children of the same parent used the same named key.
    #[error("duplicate sibling key: {0:?}")]
    DuplicateKey(Key),
}

/// Result type for element tree operations.
pub type Result<T> = core::result::Result<T, ReconcileError>;

/// One live node of the retained UI tree.
#[derive(Debug)]
pub struct ElementNode {
    /// Stable identity derived from the path of sibling keys.
    pub id: ElementId,
    /// Increments whenever a new occupant is created for this key path.
    ///
    /// Focus ownership records this value so a replaced element cannot keep
    /// focus merely because its key path is unchanged.
    pub instance: u64,
    /// Key relative to the parent.
    pub key: Key,
    /// Component type occupying this node.
    pub kind: ElementKind,
    /// Current layout style; replaced, never accumulated, on update.
    pub style: LayoutStyle,
    /// Current properties; replaced on update.
    pub props: Option<Props>,
    /// Whether this node may own keyboard focus.
    pub focusable: bool,
    /// Whether pointer hit testing may target this node.
    pub interactive: bool,
    /// State owned by the live node.
    pub state: StateSlots,
    /// Ordered child nodes.
    pub children: Vec<ElementNode>,
}

/// A persistent tree of elements, updated by reconciling specs.
#[derive(Debug)]
pub struct ElementTree {
    /// The root node, whose identity is always [`ElementId::ROOT`].
    pub root: ElementNode,
    generation: u64,
    next_instance: u64,
}

impl ElementTree {
    /// Builds a tree from an initial description.
    pub fn new(spec: ElementSpec) -> Result<Self> {
        let mut next_instance = 1;
        let root = Self::build(ElementId::ROOT, spec, &mut next_instance)?;
        Ok(Self {
            root,
            generation: 1,
            next_instance,
        })
    }

    /// Applies a new description over the existing tree.
    ///
    /// Nodes keep their state when their kind and key are unchanged. A node
    /// whose kind changes is replaced together with its whole subtree: the key
    /// path still names the same slot, but its state is fresh.
    pub fn reconcile(&mut self, spec: ElementSpec) -> Result<()> {
        if self.root.kind == spec.kind {
            Self::update(
                &mut self.root,
                ElementId::ROOT,
                spec,
                &mut self.next_instance,
            )?;
        } else {
            self.root = Self::build(ElementId::ROOT, spec, &mut self.next_instance)?;
        }
        self.generation += 1;
        Ok(())
    }

    /// Returns the number of descriptions applied so far, starting at one.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Writes the path of element ids from the root to `id` into `out`.
    ///
    /// `out` is cleared first and reused across calls so event dispatch does
    /// not allocate in the steady state. Returns `false` and leaves `out`
    /// empty when the id is not in the tree.
    pub fn path_to_into(&self, id: ElementId, out: &mut Vec<ElementId>) -> bool {
        out.clear();
        Self::find_path(&self.root, id, out)
    }

    fn find_path(node: &ElementNode, id: ElementId, out: &mut Vec<ElementId>) -> bool {
        out.push(node.id);
        if node.id == id {
            return true;
        }
        for child in &node.children {
            if Self::find_path(child, id, out) {
                return true;
            }
        }
        out.pop();
        false
    }

    /// Finds a node by stable identity.
    pub fn get(&self, id: ElementId) -> Option<&ElementNode> {
        Self::find(&self.root, id)
    }

    /// Mutably finds a node by stable identity.
    pub fn get_mut(&mut self, id: ElementId) -> Option<&mut ElementNode> {
        Self::find_mut(&mut self.root, id)
    }

    fn find(node: &ElementNode, id: ElementId) -> Option<&ElementNode> {
        if node.id == id {
            return Some(node);
        }
        node.children.iter().find_map(|child| Self::find(child, id))
    }

    fn find_mut(node: &mut ElementNode, id: ElementId) -> Option<&mut ElementNode> {
        if node.id == id {
            return Some(node);
        }
        node.children
            .iter_mut()
            .find_map(|child| Self::find_mut(child, id))
    }

    fn build(id: ElementId, spec: ElementSpec, next_instance: &mut u64) -> Result<ElementNode> {
        let instance = *next_instance;
        *next_instance += 1;
        let mut node = ElementNode {
            id,
            instance,
            key: spec.key.clone(),
            kind: spec.kind,
            style: spec.style,
            props: spec.props,
            focusable: spec.focusable,
            interactive: spec.interactive,
            state: StateSlots::new(),
            children: Vec::new(),
        };
        Self::reconcile_children(id, &mut node.children, spec.children, next_instance)?;
        Ok(node)
    }

    fn update(
        node: &mut ElementNode,
        id: ElementId,
        spec: ElementSpec,
        next_instance: &mut u64,
    ) -> Result<()> {
        node.style = spec.style;
        node.props = spec.props;
        node.focusable = spec.focusable;
        node.interactive = spec.interactive;
        Self::reconcile_children(id, &mut node.children, spec.children, next_instance)
    }

    fn reconcile_children(
        parent_id: ElementId,
        old: &mut Vec<ElementNode>,
        children: Vec<ElementSpec>,
        next_instance: &mut u64,
    ) -> Result<()> {
        // Unkeyed children are identified by position. Named keys are kept.
        let mut specs = Vec::with_capacity(children.len());
        for (index, spec) in children.into_iter().enumerate() {
            let mut spec = spec;
            if matches!(spec.key, Key::Index(_)) {
                spec.key = Key::Index(index as u32);
            }
            specs.push(spec);
        }

        let mut seen = HashSet::with_capacity(specs.len());
        for spec in &specs {
            if !seen.insert(spec.key.clone()) {
                return Err(ReconcileError::DuplicateKey(spec.key.clone()));
            }
        }

        let mut reusable: HashMap<Key, ElementNode> =
            old.drain(..).map(|node| (node.key.clone(), node)).collect();
        let mut result = Vec::with_capacity(specs.len());
        for spec in specs {
            let child_id = parent_id.child(&spec.key);
            let node = match reusable.remove(&spec.key) {
                Some(mut existing) if existing.kind == spec.kind => {
                    existing.id = child_id;
                    Self::update(&mut existing, child_id, spec, next_instance)?;
                    existing
                }
                // A different kind at the same key is a different element:
                // dropping it also drops its state and its subtree.
                _ => Self::build(child_id, spec, next_instance)?,
            };
            result.push(node);
        }
        // Keys still in `reusable` belonged to removed children. Dropping the
        // map drops their state; that is the intended lifecycle boundary.
        *old = result;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zpui_core::style::LayoutStyleExt;

    #[derive(PartialEq, Debug)]
    struct Counter(u32);

    struct Button;
    struct Label;
    struct Panel;

    fn panel(children: Vec<ElementSpec>) -> ElementSpec {
        ElementSpec::new::<Panel>().with_children(children)
    }

    fn button(key: &'static str, width: f32) -> ElementSpec {
        ElementSpec::new::<Button>()
            .with_key(key)
            .with_style(LayoutStyle::fixed(width, 10.0))
    }

    fn child_id(tree: &ElementTree, key: &str) -> ElementId {
        tree.root
            .children
            .iter()
            .find(|node| node.key == Key::from(key))
            .expect("child must exist")
            .id
    }

    #[test]
    fn update_preserves_node_identity_and_state() {
        let mut tree = ElementTree::new(panel(vec![button("ok", 10.0)])).unwrap();
        let id = child_id(&tree, "ok");
        tree.get_mut(id).unwrap().state.get_or_init(|| Counter(0)).0 = 7;
        tree.get_mut(id)
            .unwrap()
            .state
            .get_mut::<Counter>()
            .unwrap()
            .0 += 1;

        tree.reconcile(panel(vec![button("ok", 20.0)])).unwrap();
        assert_eq!(tree.generation(), 2);
        assert_eq!(tree.root.children.len(), 1);
        let node = tree.get(id).expect("id must survive update");
        assert_eq!(node.state.get::<Counter>(), Some(&Counter(8)));
        assert_eq!(node.style.size.width, zpui_core::style::length(20.0));
    }

    #[test]
    fn keyed_reorder_preserves_each_nodes_state() {
        let mut tree = ElementTree::new(panel(vec![button("a", 10.0), button("b", 10.0)])).unwrap();
        let a_id = child_id(&tree, "a");
        let b_id = child_id(&tree, "b");
        tree.get_mut(a_id).unwrap().state.get_or_init(|| Counter(1));
        tree.get_mut(b_id).unwrap().state.get_or_init(|| Counter(2));

        tree.reconcile(panel(vec![button("b", 10.0), button("a", 10.0)]))
            .unwrap();
        assert_eq!(tree.root.children[0].id, b_id);
        assert_eq!(tree.root.children[1].id, a_id);
        assert_eq!(
            tree.get(a_id).unwrap().state.get::<Counter>(),
            Some(&Counter(1))
        );
        assert_eq!(
            tree.get(b_id).unwrap().state.get::<Counter>(),
            Some(&Counter(2))
        );
    }

    #[test]
    fn kind_change_resets_state_and_subtree() {
        let mut tree = ElementTree::new(panel(vec![button("slot", 10.0)])).unwrap();
        let old_id = child_id(&tree, "slot");
        tree.get_mut(old_id)
            .unwrap()
            .state
            .get_or_init(|| Counter(3));

        let replacement = ElementSpec::new::<Label>()
            .with_key("slot")
            .child(button("nested", 1.0));
        tree.reconcile(panel(vec![replacement])).unwrap();
        // The key path still names the same slot, but its occupant is new.
        assert_eq!(tree.get(old_id).unwrap().key, Key::from("slot"));
        let new_node = &tree.root.children[0];
        assert_eq!(new_node.kind, ElementKind::of::<Label>());
        assert!(new_node.state.is_empty());
        assert_eq!(new_node.children.len(), 1);
    }

    #[test]
    fn removed_children_are_dropped() {
        let mut tree = ElementTree::new(panel(vec![button("a", 1.0), button("b", 1.0)])).unwrap();
        let removed = child_id(&tree, "b");
        tree.reconcile(panel(vec![button("a", 1.0)])).unwrap();
        assert_eq!(tree.root.children.len(), 1);
        assert!(tree.get(removed).is_none());
    }

    #[test]
    fn unkeyed_children_use_their_position() {
        let tree = ElementTree::new(panel(vec![
            ElementSpec::new::<Button>(),
            ElementSpec::new::<Button>(),
        ]))
        .unwrap();
        assert_eq!(tree.root.children[0].key, Key::Index(0));
        assert_eq!(tree.root.children[1].key, Key::Index(1));
        assert_ne!(tree.root.children[0].id, tree.root.children[1].id);
    }

    #[test]
    fn duplicate_named_keys_are_rejected_without_mutating() {
        let mut tree = ElementTree::new(panel(vec![button("a", 1.0)])).unwrap();
        let before = tree.generation();
        let result = tree.reconcile(panel(vec![button("dup", 1.0), button("dup", 2.0)]));
        assert!(matches!(result, Err(ReconcileError::DuplicateKey(_))));
        assert_eq!(tree.generation(), before);
        assert_eq!(tree.root.children.len(), 1);
    }

    #[test]
    fn path_to_into_returns_document_path_and_reuses_buffer() {
        let nested = ElementSpec::new::<Panel>()
            .with_key("outer")
            .child(button("inner", 10.0));
        let tree = ElementTree::new(panel(vec![nested])).unwrap();
        let target = tree.root.children[0].children[0].id;
        let mut buffer = vec![ElementId::ROOT];
        assert!(tree.path_to_into(target, &mut buffer));
        assert_eq!(buffer.len(), 3);
        assert_eq!(buffer[0], ElementId::ROOT);
        assert_eq!(buffer[1], tree.root.children[0].id);
        assert_eq!(buffer[2], target);

        assert!(!tree.path_to_into(ElementId::ROOT.child(&Key::from("absent")), &mut buffer));
        assert!(buffer.is_empty());
    }

    #[test]
    fn instance_survives_update_and_changes_on_replacement() {
        let mut tree = ElementTree::new(panel(vec![button("slot", 10.0)])).unwrap();
        let original = tree.root.children[0].instance;
        tree.reconcile(panel(vec![button("slot", 20.0)])).unwrap();
        assert_eq!(tree.root.children[0].instance, original);

        let replacement = ElementSpec::new::<Label>().with_key("slot");
        tree.reconcile(panel(vec![replacement])).unwrap();
        assert_ne!(tree.root.children[0].instance, original);
    }

    #[test]
    fn interaction_metadata_is_reconciled() {
        let mut tree = ElementTree::new(panel(vec![button("slot", 10.0)])).unwrap();
        assert!(tree.root.children[0].interactive);
        assert!(!tree.root.children[0].focusable);
        let mut spec = button("slot", 10.0);
        spec = spec.with_focusable(true).with_interactive(false);
        tree.reconcile(panel(vec![spec])).unwrap();
        assert!(tree.root.children[0].focusable);
        assert!(!tree.root.children[0].interactive);
    }

    #[test]
    fn immediate_recompose_converges_to_same_tree() {
        let compose = |generation: u32| {
            panel(vec![
                button("left", 10.0 + generation as f32),
                ElementSpec::new::<Label>()
                    .with_key("status")
                    .with_props(generation),
            ])
        };
        let mut tree = ElementTree::new(compose(0)).unwrap();
        let label_id = child_id(&tree, "status");
        tree.get_mut(label_id)
            .unwrap()
            .state
            .get_or_init(|| Counter(99));
        for generation in 1..5 {
            tree.reconcile(compose(generation)).unwrap();
        }
        assert_eq!(tree.generation(), 5);
        assert_eq!(
            tree.get(label_id).unwrap().state.get::<Counter>(),
            Some(&Counter(99))
        );
        assert_eq!(
            tree.get(label_id)
                .unwrap()
                .props
                .as_ref()
                .unwrap()
                .downcast_ref::<u32>(),
            Some(&4)
        );
    }
}
