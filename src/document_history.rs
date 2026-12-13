//! In-memory immutable document snapshots and structural version comparison.
use crate::editor::{Document, ObjectId};
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VersionId(pub u64);
#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    pub id: VersionId,
    pub document: Document,
}
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DocumentDiff {
    pub added: Vec<ObjectId>,
    pub removed: Vec<ObjectId>,
    pub changed: Vec<ObjectId>,
    pub dimensions_changed: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryError {
    InvalidDocument,
    MissingVersion,
    VersionOverflow,
}
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentHistory {
    versions: Vec<Version>,
    cursor: usize,
    next_id: u64,
}
impl Default for DocumentHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl DocumentHistory {
    pub fn new() -> Self {
        Self {
            versions: Vec::new(),
            cursor: 0,
            next_id: 1,
        }
    }
    pub fn record(&mut self, document: &Document) -> Result<VersionId, HistoryError> {
        if !document.validate() {
            return Err(HistoryError::InvalidDocument);
        }
        let id = VersionId(self.next_id);
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or(HistoryError::VersionOverflow)?;
        if !self.versions.is_empty() {
            self.versions.truncate(self.cursor + 1)
        }
        self.versions.push(Version {
            id,
            document: document.clone(),
        });
        self.cursor = self.versions.len() - 1;
        Ok(id)
    }
    pub fn current(&self) -> Option<&Version> {
        self.versions.get(self.cursor)
    }
    pub fn get(&self, id: VersionId) -> Option<&Version> {
        self.versions.iter().find(|v| v.id == id)
    }
    pub fn restore(&self, id: VersionId) -> Result<Document, HistoryError> {
        Ok(self
            .get(id)
            .ok_or(HistoryError::MissingVersion)?
            .document
            .clone())
    }
    pub fn diff(&self, a: VersionId, b: VersionId) -> Result<DocumentDiff, HistoryError> {
        let left = &self.get(a).ok_or(HistoryError::MissingVersion)?.document;
        let right = &self.get(b).ok_or(HistoryError::MissingVersion)?.document;
        let mut d = DocumentDiff {
            dimensions_changed: left.width != right.width || left.height != right.height,
            ..DocumentDiff::default()
        };
        for x in &right.objects {
            match left.get(x.id) {
                None => d.added.push(x.id),
                Some(old) if old != x => d.changed.push(x.id),
                _ => {}
            }
        }
        for x in &left.objects {
            if right.get(x.id).is_none() {
                d.removed.push(x.id)
            }
        }
        d.added.sort();
        d.removed.sort();
        d.changed.sort();
        Ok(d)
    }
    pub fn can_undo(&self) -> bool {
        !self.versions.is_empty() && self.cursor > 0
    }
    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.versions.len()
    }
    pub fn undo(&mut self) -> Option<&Version> {
        if self.can_undo() {
            self.cursor -= 1
        }
        self.current()
    }
    pub fn redo(&mut self) -> Option<&Version> {
        if self.can_redo() {
            self.cursor += 1
        }
        self.current()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        editor::{Geometry, GraphicObject},
        geometry::Rect,
        math::Vec2,
    };
    #[test]
    fn snapshots_restore_and_diff() {
        let mut d = Document::new(10, 10).unwrap();
        let mut h = DocumentHistory::new();
        let a = h.record(&d).unwrap();
        let id = d.allocate_id();
        d.objects.push(
            GraphicObject::new(
                id,
                "box",
                Geometry::Rectangle(Rect::from_origin_size(Vec2::ZERO, Vec2::new(2., 2.)).unwrap()),
            )
            .unwrap(),
        );
        let b = h.record(&d).unwrap();
        assert_eq!(h.diff(a, b).unwrap().added, vec![id]);
        assert_eq!(h.restore(a).unwrap().objects.len(), 0);
        assert!(h.can_undo());
        h.undo();
        assert!(h.can_redo());
    }
}
