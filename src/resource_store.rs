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

    pub fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    pub fn resources(&self) -> impl Iterator<Item = &Resource> {
        self.items.values()
    }

    /// Restore a resource store while rechecking IDs, revisions and total byte budget.
    pub fn from_resources(
        max_bytes: usize,
        resources: Vec<Resource>,
    ) -> Result<Self, ResourceError> {
        if max_bytes == 0 {
            return Err(ResourceError::InvalidMetadata);
        }
        let mut items = BTreeMap::new();
        let mut total_bytes = 0usize;
        let mut next_id = 1u64;
        for resource in resources {
            if resource.mime_type.trim().is_empty()
                || resource.bytes.is_empty()
                || resource.revision == 0
            {
                return Err(ResourceError::InvalidMetadata);
            }
            if items.contains_key(&resource.id) {
                return Err(ResourceError::InvalidMetadata);
            }
            total_bytes = total_bytes
                .checked_add(resource.bytes.len())
                .ok_or(ResourceError::SizeOverflow)?;
            if total_bytes > max_bytes {
                return Err(ResourceError::CapacityExceeded);
            }
            next_id = next_id.max(
                resource
                    .id
                    .0
                    .checked_add(1)
                    .ok_or(ResourceError::SizeOverflow)?,
            );
            items.insert(resource.id, resource);
        }
        Ok(Self {
            items,
            next_id,
            total_bytes,
            max_bytes,
        })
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
        let next_id = self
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
        self.next_id = next_id;
        self.total_bytes = total;
        Ok(id)
    }

    /// Replace bytes only when the caller supplies the current revision.
    /// All validation is completed before mutating the stored resource.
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
    fn validated_snapshot_rebuilds_ids_and_byte_accounting() {
        let mut original = ResourceStore::new(32).unwrap();
        let first = original
            .insert(ResourceKind::Font, "font/otf", vec![1, 2, 3])
            .unwrap();
        original.replace(first, 1, vec![4, 5, 6, 7]).unwrap();
        let snapshot = original.resources().cloned().collect();
        let restored = ResourceStore::from_resources(32, snapshot).unwrap();
        assert_eq!(restored.total_bytes(), 4);
        assert_eq!(restored.get(first).unwrap().revision, 2);
        assert_eq!(restored.max_bytes(), 32);
    }

    #[test]
    fn rejects_duplicate_or_over_budget_restored_resources() {
        let resource = Resource {
            id: ResourceId(1),
            kind: ResourceKind::Other,
            mime_type: "application/octet-stream".into(),
            bytes: vec![1, 2],
            revision: 1,
        };
        assert_eq!(
            ResourceStore::from_resources(8, vec![resource.clone(), resource.clone()]),
            Err(ResourceError::InvalidMetadata)
        );
        assert_eq!(
            ResourceStore::from_resources(1, vec![resource]),
            Err(ResourceError::CapacityExceeded)
        );
    }

    #[test]
    fn enforces_budget_and_revision_checks() {
        let mut store = ResourceStore::new(5).unwrap();
        let id = store
            .insert(ResourceKind::RasterImage, "image/test", vec![1, 2, 3])
            .unwrap();
        assert_eq!(
            store.replace(id, 0, vec![4]),
            Err(ResourceError::RevisionConflict)
        );
        assert_eq!(
            store.replace(id, 1, vec![4, 5, 6, 7, 8, 9]),
            Err(ResourceError::CapacityExceeded)
        );
        assert_eq!(store.total_bytes(), 3);
        assert_eq!(store.replace(id, 1, vec![9, 8]).unwrap(), 2);
        assert_eq!(store.total_bytes(), 2);
        store.remove(id).unwrap();
        assert!(store.is_empty());
    }
}
