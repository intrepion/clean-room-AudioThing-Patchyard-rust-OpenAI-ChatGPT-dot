//! Portable single-patch transfer, with the exact authored document as a string.
//! An explicit target ID and compare-and-swap revision are always required.
use crate::{
    document::validate,
    store::{MAX_REVISION, Record, Store, StoreError, valid_id},
};
use serde::{Deserialize, Serialize};
pub const MAX_TRANSFER_BYTES: usize = 1_100_000;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Transfer {
    schema: String,
    version: u32,
    source_id: String,
    source_revision: String,
    document_json: String,
}
fn decode(text: &str) -> Result<Transfer, StoreError> {
    if text.len() > MAX_TRANSFER_BYTES {
        return Err(StoreError::Invalid("transfer too large"));
    }
    let transfer: Transfer =
        serde_json::from_str(text).map_err(|_| StoreError::Invalid("invalid patch transfer"))?;
    if transfer.schema != "signalweft.patch-transfer" || transfer.version != 1 {
        return Err(StoreError::Invalid("unsupported patch transfer"));
    }
    valid_id(&transfer.source_id)?;
    let revision =
        transfer.source_revision.parse::<u64>().ok().filter(|v| {
            (1..=MAX_REVISION).contains(v) && v.to_string() == transfer.source_revision
        });
    if revision.is_none() {
        return Err(StoreError::Invalid("invalid source revision"));
    }
    validate(&transfer.document_json).map_err(StoreError::Invalid)?;
    Ok(transfer)
}
pub fn export(store: &dyn Store, id: &str, revision: u64) -> Result<String, StoreError> {
    let record = store.get_version(id, revision)?;
    validate(&record.document).map_err(StoreError::Invalid)?;
    let transfer = Transfer {
        schema: "signalweft.patch-transfer".into(),
        version: 1,
        source_id: record.id,
        source_revision: record.revision.to_string(),
        document_json: record.document,
    };
    let text = serde_json::to_string(&transfer).map_err(|_| StoreError::Internal)?;
    if text.len() > MAX_TRANSFER_BYTES {
        return Err(StoreError::Full);
    }
    Ok(text)
}
pub fn import(
    store: &dyn Store,
    id: &str,
    expected: u64,
    text: &str,
) -> Result<Record, StoreError> {
    valid_id(id)?;
    let transfer = decode(text)?;
    // Source revision is provenance, never the destination's write authority.
    store.put(id, expected, &transfer.document_json)
}
