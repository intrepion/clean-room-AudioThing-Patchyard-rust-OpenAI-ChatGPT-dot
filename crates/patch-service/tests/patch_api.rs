use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use signalweft_dsp::rack::ModuleKind;
use signalweft_patch_service::{
    PatchApi, app,
    document::validate,
    store::{MemoryStore, Store, StoreError},
};
use std::sync::{Arc, Barrier};
use tower::ServiceExt;

fn code(kind: ModuleKind) -> usize {
    ModuleKind::ALL.iter().position(|k| *k == kind).unwrap()
}
fn patch(name: &str) -> Value {
    json!({"schema":"signalweft.patch","version":1,"metadata":{"name":name,"tags":[" Test ","test"]},
        "patch":{"next":3,"nodes":[{"id":1,"code":code(ModuleKind::Sine),"x":0,"y":0,"hz":220.0},
            {"id":2,"code":code(ModuleKind::StereoOutput),"x":120,"y":0}],
            "cables":[{"from":1,"out":0,"to":2,"in":0},{"from":1,"out":0,"to":2,"in":1}],
            "macros":[{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]}],
            "automation":[]}})
}
#[test]
fn document_roundtrip_and_bad_shapes() {
    let base = patch("  Test patch ");
    let md = validate(&base.to_string()).unwrap();
    assert_eq!(md.name, "Test patch");
    assert_eq!(md.tags, ["test"]);
    for (pointer, bad) in [
        ("/schema", json!("other")),
        ("/version", json!(2)),
        ("/metadata/name", json!("")),
        ("/patch/nodes/0/id", json!(2)),
        ("/patch/nodes/0/code", json!(999)),
        ("/patch/nodes/0/hz", json!(9999)),
        ("/patch/cables/0/in", json!(255)),
        ("/patch/cables/0/from", json!(2)),
        ("/patch/macros/0/value", json!(2)),
        (
            "/patch/automation",
            json!([{"slot":5,"seconds":0,"value":0}]),
        ),
    ] {
        let mut bad_patch = base.clone();
        *bad_patch.pointer_mut(pointer).unwrap() = bad;
        assert!(validate(&bad_patch.to_string()).is_err(), "{pointer}");
    }
    let mut mapped = base.clone();
    mapped["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":0,"from":40,"to":2000}]);
    assert!(validate(&mapped.to_string()).is_ok());
    mapped["patch"]["macros"][1]["mappings"] = mapped["patch"]["macros"][0]["mappings"].clone();
    assert!(validate(&mapped.to_string()).is_err());
    assert!(validate(&" ".repeat(512 * 1024 + 1)).is_err());
}
#[test]
fn memory_store_atomic_revision_race() {
    let store = Arc::new(MemoryStore::default());
    let document = patch("Initial").to_string();
    assert_eq!(store.put("id", 0, &document).unwrap().revision, 1);
    assert_eq!(store.put("id", 0, &document), Err(StoreError::Conflict));
    assert_eq!(
        store.get("../secret"),
        Err(StoreError::Invalid("invalid patch ID"))
    );
    let barrier = Arc::new(Barrier::new(3));
    let threads = (0..2)
        .map(|i| {
            let store = store.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let doc = patch(&format!("Update {i}")).to_string();
                barrier.wait();
                store.put("id", 1, &doc)
            })
        })
        .collect::<Vec<_>>();
    barrier.wait();
    let results = threads
        .into_iter()
        .map(|t| t.join().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Err(StoreError::Conflict))
            .count(),
        1
    );
    assert_eq!(store.get("id").unwrap().revision, 2);
    assert_eq!(store.list().unwrap().len(), 1);
}
async fn rpc(
    router: axum::Router,
    method: &str,
    body: Value,
    token: Option<&str>,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method("POST")
        .uri(format!("/signalweft.patch.v1.PatchService/{method}"))
        .header("content-type", "application/json")
        .header("connect-protocol-version", "1");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let response = router
        .oneshot(request.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or(json!(null)))
}
#[tokio::test]
async fn actual_connect_protocol_authorization_and_revision() {
    let token = "0".repeat(64); // synthetic test credential, never used outside the fixture
    let service = app(PatchApi::new(Arc::new(MemoryStore::default()), &token).unwrap());
    let request =
        json!({"id":"one","expectedRevision":"0","documentJson":patch("Test").to_string()});
    let (status, _) = rpc(service.clone(), "PutPatch", request.clone(), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = rpc(
        service.clone(),
        "GetPatch",
        json!({"id":"one"}),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, response) = rpc(service.clone(), "PutPatch", request.clone(), Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "{response}");
    assert_eq!(response["revision"], "1");
    let (status, response) = rpc(
        service.clone(),
        "GetPatch",
        json!({"id":"one"}),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(response["documentJson"], request["documentJson"]);
    let (status, response) = rpc(service.clone(), "ListPatches", json!({}), Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(response["patches"][0]["name"], "Test");
    assert!(response["patches"][0].get("documentJson").is_none());
    let (status, _) = rpc(service.clone(), "PutPatch", request.clone(), Some(&token)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = rpc(service, "ListPatches", json!({}), Some(&"1".repeat(64))).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[test]
fn sqlite_restart_retention_and_independent_writers() {
    use signalweft_patch_service::sqlite::SqliteStore;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("patches.sqlite3");
    let first = Arc::new(SqliteStore::open(&path).unwrap());
    let other = Arc::new(SqliteStore::open(&path).unwrap());
    let initial = patch("Initial").to_string();
    assert_eq!(first.put("one", 0, &initial).unwrap().revision, 1);
    assert_eq!(other.get("one").unwrap().document, initial);
    let barrier = Arc::new(Barrier::new(3));
    let tasks = [first.clone(), other.clone()]
        .into_iter()
        .enumerate()
        .map(|(i, db)| {
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let doc = patch(&format!("Writer {i}")).to_string();
                barrier.wait();
                db.put("one", 1, &doc)
            })
        })
        .collect::<Vec<_>>();
    barrier.wait();
    let results = tasks
        .into_iter()
        .map(|x| x.join().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(results.iter().filter(|x| x.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|x| **x == Err(StoreError::Conflict))
            .count(),
        1
    );
    for revision in 2..10 {
        first
            .put(
                "one",
                revision,
                &patch(&format!("Revision {}", revision + 1)).to_string(),
            )
            .unwrap();
    }
    assert_eq!(other.get_version("one", 1), Err(StoreError::NotFound));
    assert_eq!(other.get_version("one", 2), Err(StoreError::NotFound));
    assert_eq!(other.get_version("one", 3).unwrap().revision, 3);
    assert_eq!(
        other
            .versions("one")
            .unwrap()
            .iter()
            .map(|x| x.revision)
            .collect::<Vec<_>>(),
        (3..=10).rev().collect::<Vec<_>>()
    );
    drop(first);
    drop(other);
    let db = SqliteStore::open(&path).unwrap();
    assert_eq!(db.get("one").unwrap().revision, 10);
    assert_eq!(db.list().unwrap()[0].metadata.name, "Revision 10");
    assert_eq!(db.put("one", 1, &initial), Err(StoreError::Conflict));
    assert_eq!(db.get_version("one", u64::MAX), Err(StoreError::NotFound));
    let foreign = dir.path().join("unrelated.sqlite3");
    let conn = rusqlite::Connection::open(&foreign).unwrap();
    conn.execute_batch("CREATE TABLE other (value TEXT); INSERT INTO other VALUES ('preserve');")
        .unwrap();
    assert!(SqliteStore::open(&foreign).is_err());
    assert_eq!(
        conn.query_row("SELECT value FROM other", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "preserve"
    );
}
