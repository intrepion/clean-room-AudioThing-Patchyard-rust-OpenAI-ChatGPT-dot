use crate::document::{Metadata, validate};
use std::{collections::BTreeMap, sync::Mutex};

pub const MAX_PATCHES: usize = 128;
pub const MAX_VERSIONS: usize = 8;
// SQLite uses signed 64-bit integers; both implementations share the bound.
pub const MAX_REVISION: u64 = i64::MAX as u64;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub id: String,
    pub revision: u64,
    pub document: String,
    pub metadata: Metadata,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub id: String,
    pub revision: u64,
    pub metadata: Metadata,
}
impl From<&Record> for Summary {
    fn from(r: &Record) -> Self {
        Self {
            id: r.id.clone(),
            revision: r.revision,
            metadata: r.metadata.clone(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    Invalid(&'static str),
    NotFound,
    Conflict,
    Full,
    Internal,
}
pub fn valid_id(id: &str) -> Result<(), StoreError> {
    if id.is_empty()
        || id.len() > 64
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        Err(StoreError::Invalid("invalid patch ID"))
    } else {
        Ok(())
    }
}
pub trait Store: Send + Sync {
    fn put(&self, id: &str, expected: u64, document: &str) -> Result<Record, StoreError>;
    fn get_version(&self, id: &str, revision: u64) -> Result<Record, StoreError>;
    fn get(&self, id: &str) -> Result<Record, StoreError> {
        self.get_version(id, 0)
    }
    fn list(&self) -> Result<Vec<Summary>, StoreError>;
    fn versions(&self, id: &str) -> Result<Vec<Summary>, StoreError>;
}
#[derive(Default)]
pub struct MemoryStore {
    records: Mutex<BTreeMap<String, Vec<Record>>>,
}
impl Store for MemoryStore {
    fn put(&self, id: &str, expected: u64, document: &str) -> Result<Record, StoreError> {
        valid_id(id)?;
        let metadata = validate(document).map_err(StoreError::Invalid)?;
        let mut records = self.records.lock().map_err(|_| StoreError::Internal)?;
        let revision = records
            .get(id)
            .and_then(|h| h.last())
            .map_or(0, |r| r.revision);
        if revision != expected {
            return Err(StoreError::Conflict);
        }
        if revision == MAX_REVISION || (revision == 0 && records.len() >= MAX_PATCHES) {
            return Err(StoreError::Full);
        }
        let record = Record {
            id: id.into(),
            revision: revision + 1,
            document: document.into(),
            metadata,
        };
        let history = records.entry(id.into()).or_default();
        history.push(record.clone());
        if history.len() > MAX_VERSIONS {
            history.remove(0);
        }
        Ok(record)
    }
    fn get_version(&self, id: &str, revision: u64) -> Result<Record, StoreError> {
        valid_id(id)?;
        let records = self.records.lock().map_err(|_| StoreError::Internal)?;
        let history = records.get(id).ok_or(StoreError::NotFound)?;
        if revision == 0 {
            history.last()
        } else {
            history.iter().find(|r| r.revision == revision)
        }
        .cloned()
        .ok_or(StoreError::NotFound)
    }
    fn list(&self) -> Result<Vec<Summary>, StoreError> {
        Ok(self
            .records
            .lock()
            .map_err(|_| StoreError::Internal)?
            .values()
            .filter_map(|h| h.last())
            .map(Summary::from)
            .collect())
    }
    fn versions(&self, id: &str) -> Result<Vec<Summary>, StoreError> {
        valid_id(id)?;
        let records = self.records.lock().map_err(|_| StoreError::Internal)?;
        Ok(records
            .get(id)
            .ok_or(StoreError::NotFound)?
            .iter()
            .rev()
            .map(Summary::from)
            .collect())
    }
}
