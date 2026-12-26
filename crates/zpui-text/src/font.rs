//! Font database with an implementation-neutral public surface.

use std::collections::HashMap;
use std::sync::Arc;

use crate::error::TextError;

/// ZPUI handle for one loaded font face.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FontId(u64);

impl FontId {
    /// Returns the raw handle value.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// In-memory font database shared by shaping and fallback resolution.
///
/// Font bytes are owned by the database. No global font registry is used.
#[derive(Clone)]
pub struct FontDatabase {
    pub(crate) db: fontdb::Database,
    pub(crate) ids: HashMap<fontdb::ID, FontId>,
    by_zpui: HashMap<FontId, fontdb::ID>,
    next: u64,
}

impl Default for FontDatabase {
    fn default() -> Self {
        Self::new()
    }
}

impl FontDatabase {
    /// Creates an empty database.
    pub fn new() -> Self {
        Self {
            db: fontdb::Database::new(),
            ids: HashMap::new(),
            by_zpui: HashMap::new(),
            next: 1,
        }
    }

    /// Loads fonts from the operating system.
    pub fn load_system_fonts(&mut self) {
        self.db.load_system_fonts();
        self.reindex();
    }

    /// Loads one font file from memory, returning its first face handle.
    pub fn load_font_bytes(&mut self, bytes: Vec<u8>) -> Result<FontId, TextError> {
        let before: Vec<fontdb::ID> = self.db.faces().map(|face| face.id).collect();
        let data: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(bytes);
        let loaded = self.db.load_font_source(fontdb::Source::Binary(data));
        let first = loaded
            .first()
            .copied()
            .or_else(|| {
                self.db
                    .faces()
                    .map(|face| face.id)
                    .find(|id| !before.contains(id))
            })
            .ok_or_else(|| TextError::InvalidFont("no faces found".into()))?;
        self.reindex();
        Ok(self.ids[&first])
    }

    /// Returns family names available in the database.
    pub fn family_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .db
            .faces()
            .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// Returns whether a named family is present.
    pub fn has_family(&self, name: &str) -> bool {
        self.db.faces().any(|face| {
            face.families
                .iter()
                .any(|(family, _)| family.eq_ignore_ascii_case(name))
        })
    }

    /// Resolves a primary family to a loaded face using fontdb's query rules.
    pub fn resolve_family(&self, name: &str) -> Option<FontId> {
        let family = fontdb::Family::Name(name);
        let id = self.db.query(&fontdb::Query {
            families: core::slice::from_ref(&family),
            ..Default::default()
        })?;
        self.ids.get(&id).copied()
    }

    /// Converts a shaping-engine font id to a ZPUI font handle.
    pub(crate) fn zpui_id(&self, id: fontdb::ID) -> FontId {
        self.ids[&id]
    }

    /// Converts a ZPUI font handle back to the shaping-engine id.
    pub(crate) fn fontdb_id(&self, id: FontId) -> Result<fontdb::ID, TextError> {
        self.by_zpui
            .get(&id)
            .copied()
            .ok_or_else(|| TextError::InvalidFont("font handle is not loaded".into()))
    }

    fn reindex(&mut self) {
        for face in self.db.faces() {
            if !self.ids.contains_key(&face.id) {
                let handle = FontId(self.next);
                self.ids.insert(face.id, handle);
                self.by_zpui.insert(handle, face.id);
                self.next += 1;
            }
        }
    }
}
