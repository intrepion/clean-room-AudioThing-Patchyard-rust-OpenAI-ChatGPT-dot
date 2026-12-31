//! Explicitly selected SQLite database; no default location, network, or audio.
//! Transactions serialize compare-and-swap across independent connections.
use crate::{
    document::{Metadata, validate},
    store::*,
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::{path::Path, sync::Mutex, time::Duration};

pub struct SqliteStore {
    connection: Mutex<Connection>,
}
fn database_error(_: rusqlite::Error) -> StoreError {
    StoreError::Internal
}
impl SqliteStore {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let mut connection = Connection::open(path).map_err(database_error)?;
        connection
            .busy_timeout(Duration::from_secs(2))
            .map_err(database_error)?;
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(database_error)?;
        let version: u32 = tx
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(database_error)?;
        let application_id: i64 = tx
            .pragma_query_value(None, "application_id", |r| r.get(0))
            .map_err(database_error)?;
        if version == 0 && application_id == 0 {
            let tables: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
                    [],
                    |r| r.get(0),
                )
                .map_err(database_error)?;
            if tables != 0 {
                return Err(StoreError::Invalid(
                    "database is not a Signalweft patch database",
                ));
            }
            tx.execute_batch(
                "CREATE TABLE patch_versions (
              id TEXT NOT NULL,
              revision INTEGER NOT NULL CHECK(revision>0),
              document TEXT NOT NULL CHECK(length(CAST(document AS BLOB))<=524288),
              name TEXT NOT NULL,
              tags TEXT NOT NULL,
              PRIMARY KEY(id,revision)
              ) STRICT, WITHOUT ROWID;
              PRAGMA application_id=1397315398; PRAGMA user_version=1;",
            )
            .map_err(database_error)?;
        } else if version != 1 || application_id != 1397315398 {
            return Err(StoreError::Invalid("unsupported database schema"));
        }
        // Reject unrelated version-one databases without changing their schema.
        tx.prepare("SELECT id,revision,document,name,tags FROM patch_versions LIMIT 0")
            .map_err(database_error)?;
        tx.commit().map_err(database_error)?;
        // Bound the database to roughly 640 MiB (including retained history),
        // based on the actual page size. The file is never compacted automatically.
        let page_size: i64 = connection
            .pragma_query_value(None, "page_size", |r| r.get(0))
            .map_err(database_error)?;
        connection
            .pragma_update(None, "max_page_count", (640_i64 * 1024 * 1024) / page_size)
            .map_err(database_error)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }
}
fn metadata(row: &rusqlite::Row<'_>, name: usize, tags: usize) -> rusqlite::Result<Metadata> {
    let value: String = row.get(tags)?;
    let tags = serde_json::from_str(&value).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(tags, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(Metadata {
        name: row.get(name)?,
        tags,
    })
}
fn read_revision(row: &rusqlite::Row<'_>) -> rusqlite::Result<u64> {
    let revision: i64 = row.get(1)?;
    u64::try_from(revision).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Integer, Box::new(e))
    })
}
fn record(row: &rusqlite::Row<'_>) -> rusqlite::Result<Record> {
    Ok(Record {
        id: row.get(0)?,
        revision: read_revision(row)?,
        document: row.get(2)?,
        metadata: metadata(row, 3, 4)?,
    })
}
fn summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<Summary> {
    Ok(Summary {
        id: row.get(0)?,
        revision: read_revision(row)?,
        metadata: metadata(row, 2, 3)?,
    })
}
impl Store for SqliteStore {
    fn put(&self, id: &str, expected: u64, document: &str) -> Result<Record, StoreError> {
        valid_id(id)?;
        let metadata = validate(document).map_err(StoreError::Invalid)?;
        let tags = serde_json::to_string(&metadata.tags).map_err(|_| StoreError::Internal)?;
        let mut db = self.connection.lock().map_err(|_| StoreError::Internal)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(database_error)?;
        let revision: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(revision),0) FROM patch_versions WHERE id=?1",
                [id],
                |r| r.get(0),
            )
            .map_err(database_error)?;
        if u64::try_from(revision).ok() != Some(expected) {
            return Err(StoreError::Conflict);
        }
        if revision == i64::MAX {
            return Err(StoreError::Full);
        }
        if revision == 0 {
            let count: i64 = tx
                .query_row("SELECT COUNT(DISTINCT id) FROM patch_versions", [], |r| {
                    r.get(0)
                })
                .map_err(database_error)?;
            if count >= MAX_PATCHES as i64 {
                return Err(StoreError::Full);
            }
        }
        let next = revision + 1;
        tx.execute(
            "INSERT INTO patch_versions(id,revision,document,name,tags) VALUES(?1,?2,?3,?4,?5)",
            params![id, next, document, metadata.name, tags],
        )
        .map_err(database_error)?;
        tx.execute(
            "DELETE FROM patch_versions WHERE id=?1 AND revision<=?2",
            params![id, next.saturating_sub(MAX_VERSIONS as i64)],
        )
        .map_err(database_error)?;
        tx.commit().map_err(database_error)?;
        Ok(Record {
            id: id.into(),
            revision: next as u64,
            document: document.into(),
            metadata,
        })
    }
    fn get_version(&self, id: &str, revision: u64) -> Result<Record, StoreError> {
        valid_id(id)?;
        if revision > MAX_REVISION {
            return Err(StoreError::NotFound);
        }
        let db = self.connection.lock().map_err(|_| StoreError::Internal)?;
        db.query_row(
            "SELECT id,revision,document,name,tags FROM patch_versions
            WHERE id=?1 AND (?2=0 OR revision=?2) ORDER BY revision DESC LIMIT 1",
            params![id, revision as i64],
            record,
        )
        .optional()
        .map_err(database_error)?
        .ok_or(StoreError::NotFound)
    }
    fn list(&self) -> Result<Vec<Summary>, StoreError> {
        let db = self.connection.lock().map_err(|_| StoreError::Internal)?;
        let mut statement = db
            .prepare(
                "SELECT p.id,p.revision,p.name,p.tags FROM patch_versions p
            JOIN (SELECT id,MAX(revision) revision FROM patch_versions GROUP BY id) latest
            ON p.id=latest.id AND p.revision=latest.revision ORDER BY p.id",
            )
            .map_err(database_error)?;
        statement
            .query_map([], summary)
            .map_err(database_error)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(database_error)
    }
    fn versions(&self, id: &str) -> Result<Vec<Summary>, StoreError> {
        valid_id(id)?;
        let db = self.connection.lock().map_err(|_| StoreError::Internal)?;
        let mut statement=db.prepare("SELECT id,revision,name,tags FROM patch_versions WHERE id=?1 ORDER BY revision DESC").map_err(database_error)?;
        let list = statement
            .query_map([id], summary)
            .map_err(database_error)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(database_error)?;
        if list.is_empty() {
            Err(StoreError::NotFound)
        } else {
            Ok(list)
        }
    }
}
