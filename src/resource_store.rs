//! Bounded in-memory store for typed document resources.
use std::collections::BTreeMap;
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResourceId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    RasterImage,
    VectorImage,
    Font,
    EmbeddedDocument,
    Other,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub id: ResourceId,
    pub kind: ResourceKind,
    pub mime_type: String,
    pub bytes: Vec<u8>,
    pub revision: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceError {
    InvalidMetadata,
    CapacityExceeded,
    MissingResource,
    RevisionConflict,
    SizeOverflow,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ResourceStore {
    items: BTreeMap<ResourceId, Resource>,
    next_id: u64,
    total_bytes: usize,
    max_bytes: usize,
}
impl ResourceStore {
    pub fn new(max_bytes: usize) -> Option<Self> {
        (max_bytes > 0).then_some(Self {
            items: BTreeMap::new(),
            next_id: 1,
            total_bytes: 0,
            max_bytes,
        })
    }
    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn get(&self, id: ResourceId) -> Option<&Resource> {
        self.items.get(&id)
    }
    pub fn insert(
        &mut self,
        kind: ResourceKind,
        mime_type: impl Into<String>,
        bytes: Vec<u8>,
    ) -> Result<ResourceId, ResourceError> {
        let mime = mime_type.into();
        if mime.trim().is_empty() || bytes.is_empty() {
            return Err(ResourceError::InvalidMetadata);
        }
        let total = self
            .total_bytes
            .checked_add(bytes.len())
            .ok_or(ResourceError::SizeOverflow)?;
        if total > self.max_bytes {
            return Err(ResourceError::CapacityExceeded);
        }
        let id = ResourceId(self.next_id);
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or(ResourceError::SizeOverflow)?;
        self.items.insert(
            id,
            Resource {
                id,
                kind,
                mime_type: mime,
                bytes,
                revision: 1,
            },
        );
        self.total_bytes = total;
        Ok(id)
    }
    pub fn replace(
        &mut self,
        id: ResourceId,
        expected_revision: u64,
        bytes: Vec<u8>,
    ) -> Result<u64, ResourceError> {
        if bytes.is_empty() {
            return Err(ResourceError::InvalidMetadata);
        }
        let old = self.items.get(&id).ok_or(ResourceError::MissingResource)?;
        if old.revision != expected_revision {
            return Err(ResourceError::RevisionConflict);
        }
        let total = self
            .total_bytes
            .checked_sub(old.bytes.len())
            .and_then(|v| v.checked_add(bytes.len()))
            .ok_or(ResourceError::SizeOverflow)?;
        if total > self.max_bytes {
            return Err(ResourceError::CapacityExceeded);
        }
        let item = self
            .items
            .get_mut(&id)
            .ok_or(ResourceError::MissingResource)?;
        item.bytes = bytes;
        item.revision = item
            .revision
            .checked_add(1)
            .ok_or(ResourceError::SizeOverflow)?;
        self.total_bytes = total;
        Ok(item.revision)
    }
    pub fn remove(&mut self, id: ResourceId) -> Result<Resource, ResourceError> {
        let item = self
            .items
            .remove(&id)
            .ok_or(ResourceError::MissingResource)?;
        self.total_bytes -= item.bytes.len();
        Ok(item)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enforces_budget_and_revision_checks() {
        let mut s = ResourceStore::new(5).unwrap();
        let id = s
            .insert(ResourceKind::RasterImage, "image/test", vec![1, 2, 3])
            .unwrap();
        assert_eq!(
            s.replace(id, 0, vec![4]),
            Err(ResourceError::RevisionConflict)
        );
        assert_eq!(
            s.replace(id, 1, vec![4, 5, 6, 7]),
            Err(ResourceError::CapacityExceeded)
        );
        assert_eq!(s.total_bytes(), 3);
        assert_eq!(s.replace(id, 1, vec![9, 8]).unwrap(), 2);
        assert_eq!(s.total_bytes(), 2);
        s.remove(id).unwrap();
        assert!(s.is_empty());
    }
}
pub fn replace(
    &mut self,
    id: ResourceId,
    expected_revision: u64,
    bytes: Vec<u8>,
) -> Result<u64, ResourceError> {
    if bytes.is_empty() {
        return Err(ResourceError::InvalidMetadata);
    }
    let old = self.items.get(&id).ok_or(ResourceError::MissingResource)?;
    if old.revision != expected_revision {
        return Err(ResourceError::RevisionConflict);
    }
    let next_revision = old
        .revision
        .checked_add(1)
        .ok_or(ResourceError::SizeOverflow)?;
    let total = self
        .total_bytes
        .checked_sub(old.bytes.len())
        .and_then(|value| value.checked_add(bytes.len()))
        .ok_or(ResourceError::SizeOverflow)?;
    if total > self.max_bytes {
        return Err(ResourceError::CapacityExceeded);
    }
    let item = self
        .items
        .get_mut(&id)
        .ok_or(ResourceError::MissingResource)?;
    item.bytes = bytes;
    item.revision = next_revision;
    self.total_bytes = total;
    Ok(next_revision)
}
