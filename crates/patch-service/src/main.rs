use signalweft_patch_service::{PatchApi, app, store::MemoryStore};
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().skip(1).collect::<Vec<_>>() != ["--serve-local"] {
        return Err("explicit --serve-local required; no server started".into());
    }
    let token =
        std::env::var("SIGNALWEFT_PATCH_TOKEN").map_err(|_| "SIGNALWEFT_PATCH_TOKEN required")?;
    let api = PatchApi::new(Arc::new(MemoryStore::default()), &token)?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    println!(
        "Local patch service listening on {}",
        listener.local_addr()?
    );
    axum::serve(listener, app(api)).await?;
    Ok(())
}
