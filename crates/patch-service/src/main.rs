use signalweft_patch_service::{
    PatchApi, app,
    sqlite::SqliteStore,
    store::{MemoryStore, Store},
};
use std::{path::Path, sync::Arc};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let token =
        std::env::var("SIGNALWEFT_PATCH_TOKEN").map_err(|_| "SIGNALWEFT_PATCH_TOKEN required")?;
    // Validate the credential before opening a user-selected database.
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("64 hexadecimal token characters required".into());
    }
    let store: Arc<dyn Store> = match args.as_slice() {
        [flag] if flag == "--serve-local" => Arc::new(MemoryStore::default()),
        [flag, db, path] if flag == "--serve-local" && db == "--database" => Arc::new(
            SqliteStore::open(Path::new(path)).map_err(|_| "could not open Signalweft database")?,
        ),
        _ => {
            return Err(
                "explicit --serve-local required; optional --database PATH; no server started"
                    .into(),
            );
        }
    };
    let api = PatchApi::new(store, &token)?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    println!(
        "Local patch service listening on {}",
        listener.local_addr()?
    );
    axum::serve(listener, app(api)).await?;
    Ok(())
}
