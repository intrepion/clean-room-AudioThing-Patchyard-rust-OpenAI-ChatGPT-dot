use crate::document::{Metadata, validate};
use std::{collections::BTreeMap, sync::Mutex};

pub const MAX_PATCHES: usize = 128;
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
    fn get(&self, id: &str) -> Result<Record, StoreError>;
    fn list(&self) -> Result<Vec<Summary>, StoreError>;
}
#[derive(Default)]
pub struct MemoryStore {
    records: Mutex<BTreeMap<String, Record>>,
}
impl Store for MemoryStore {
    fn put(&self, id: &str, expected: u64, document: &str) -> Result<Record, StoreError> {
        valid_id(id)?;
        let metadata = validate(document).map_err(StoreError::Invalid)?;
        let mut records = self.records.lock().map_err(|_| StoreError::Internal)?;
        let revision = records.get(id).map_or(0, |r| r.revision);
        if revision != expected {
            return Err(StoreError::Conflict);
        }
        if revision == 0 && records.len() >= MAX_PATCHES {
            return Err(StoreError::Full);
        }
        let record = Record {
            id: id.into(),
            revision: revision.checked_add(1).ok_or(StoreError::Full)?,
            document: document.into(),
            metadata,
        };
        records.insert(id.into(), record.clone());
        Ok(record)
    }
    fn get(&self, id: &str) -> Result<Record, StoreError> {
        valid_id(id)?;
        self.records
            .lock()
            .map_err(|_| StoreError::Internal)?
            .get(id)
            .cloned()
            .ok_or(StoreError::NotFound)
    }
    fn list(&self) -> Result<Vec<Summary>, StoreError> {
        Ok(self
            .records
            .lock()
            .map_err(|_| StoreError::Internal)?
            .values()
            .map(Summary::from)
            .collect())
    }
}
