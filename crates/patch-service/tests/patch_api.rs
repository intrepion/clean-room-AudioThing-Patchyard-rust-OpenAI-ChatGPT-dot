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

#[test]
fn local_first_sync_never_overwrites_both_changed_copies() {
    use signalweft_patch_service::sync::{Action, plan};
    let store = MemoryStore::default();
    let original = patch("Original").to_string();
    let local = patch("Local edit").to_string();
    let remote = patch("Remote edit").to_string();
    assert_eq!(plan(&store, "one", 0, &local).unwrap().action, Action::Push);
    assert_eq!(
        plan(&store, "one", 1, &local).unwrap().action,
        Action::Conflict
    );
    store.put("one", 0, &original).unwrap();
    assert_eq!(
        plan(&store, "one", 0, &local).unwrap().action,
        Action::Conflict
    );
    assert_eq!(plan(&store, "one", 1, &local).unwrap().action, Action::Push);
    store.put("one", 1, &remote).unwrap();
    assert_eq!(
        plan(&store, "one", 1, &original).unwrap().action,
        Action::Pull
    );
    assert_eq!(
        plan(&store, "one", 1, &remote).unwrap().action,
        Action::InSync
    );
    assert_eq!(
        plan(&store, "one", 1, &local).unwrap().action,
        Action::Conflict
    );
    assert_eq!(store.get("one").unwrap().document, remote);
    store.put("one", 2, &original).unwrap();
    let proposal = plan(&store, "one", 1, &local).unwrap();
    assert_eq!(proposal.action, Action::Push);
    assert_eq!(proposal.remote_revision, 3);
    store.put("one", 3, &remote).unwrap();
    assert_eq!(
        store.put("one", proposal.remote_revision, &local),
        Err(StoreError::Conflict)
    );
    for revision in 4..12 {
        store.put("one", revision, &remote).unwrap();
    }
    assert_eq!(
        plan(&store, "one", 1, &local).unwrap().action,
        Action::Conflict
    );
    assert_eq!(
        plan(&store, "one", 99, &remote).unwrap().action,
        Action::Conflict
    );
}
#[tokio::test]
async fn read_only_credential_and_sync_plan() {
    let owner = "0".repeat(64);
    let reader = "1".repeat(64);
    let store = Arc::new(MemoryStore::default());
    assert!(
        PatchApi::new(store.clone(), &owner)
            .unwrap()
            .with_reader(&owner)
            .is_err()
    );
    let service = app(PatchApi::new(store.clone(), &owner)
        .unwrap()
        .with_reader(&reader)
        .unwrap());
    let request =
        json!({"id":"one","expectedRevision":"0","documentJson":patch("Initial").to_string()});
    assert_eq!(
        rpc(service.clone(), "PutPatch", request.clone(), Some(&reader))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        rpc(service.clone(), "PutPatch", request.clone(), Some(&owner))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        rpc(
            service.clone(),
            "GetPatch",
            json!({"id":"one"}),
            Some(&reader)
        )
        .await
        .0,
        StatusCode::OK
    );
    let (status, body) = rpc(
        service.clone(),
        "PlanSync",
        json!({"id":"one","baseRevision":"1","localDocumentJson":patch("Local edit").to_string()}),
        Some(&reader),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["action"], "push");
    assert_eq!(body["remoteRevision"], "1");
    assert_eq!(store.get("one").unwrap().revision, 1);
    assert_eq!(
        rpc(service, "ListVersions", json!({"id":"one"}), None)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
}

#[test]
fn new_oscillator_controls_and_macro_ranges_are_validated() {
    for (kind, param, low, high) in [
        (ModuleKind::Wavetable, 12, 0.0, 1.0),
        (ModuleKind::FrequencyModulation, 13, 0.0, 2000.0),
        (ModuleKind::PhaseModulation, 14, -1.0, 1.0),
        (ModuleKind::PhaseModulation, 15, 0.0, 4.0),
        (ModuleKind::Additive, 16, 1.0, 16.0),
        (ModuleKind::Sub, 20, 1.0, 3.0),
        (ModuleKind::Unison, 22, 1.0, 7.0),
        (ModuleKind::Unison, 23, 0.0, 100.0),
    ] {
        let mut p = patch("Oscillator controls");
        p["patch"]["nodes"][0]["code"] = json!(code(kind));
        p["patch"]["nodes"][0]["controls"] = json!({param.to_string(): high});
        p["patch"]["macros"][0]["mappings"] =
            json!([{"id":1,"parameter":param,"from":low,"to":high}]);
        assert!(validate(&p.to_string()).is_ok());
        p["patch"]["nodes"][0]["controls"][param.to_string()] = json!(high + 1.0);
        assert!(validate(&p.to_string()).is_err());
        p["patch"]["nodes"][0]["controls"][param.to_string()] = json!(low);
        p["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::Sine));
        assert!(validate(&p.to_string()).is_err());
    }
}

#[test]
fn oversampling_quality_is_boolean_and_restart_only() {
    for kind in [ModuleKind::Waveshape, ModuleKind::Wavefold] {
        let mut p = patch("Oversampling");
        p["patch"]["nodes"][0]["code"] = json!(code(kind));
        p["patch"]["nodes"][0].as_object_mut().unwrap().remove("hz");
        p["patch"]["nodes"][0]["controls"] = json!({"17":1,"18":4,"19":0.5});
        assert!(validate(&p.to_string()).is_ok());
        p["patch"]["nodes"][0]["controls"]["17"] = json!(0.5);
        assert!(validate(&p.to_string()).is_err());
        p["patch"]["nodes"][0]["controls"]["17"] = json!(0);
        p["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":17,"from":0,"to":1}]);
        assert!(validate(&p.to_string()).is_err());
    }
}

#[test]
fn phase_reset_control_is_optional_and_limited_to_resettable_oscillators() {
    let mut p = patch("Reset");
    p["patch"]["nodes"][0]["controls"] = json!({"21":0.75});
    p["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":21,"from":0,"to":1}]);
    for kind in [ModuleKind::Sine, ModuleKind::Sub, ModuleKind::Additive] {
        p["patch"]["nodes"][0]["code"] = json!(code(kind));
        assert!(validate(&p.to_string()).is_ok());
    }
    p["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::HardSync));
    assert!(validate(&p.to_string()).is_err());
}

#[test]
fn random_controls_validate_integer_seed_and_forbid_seed_automation() {
    for kind in [
        ModuleKind::RandomStep,
        ModuleKind::RandomSmooth,
        ModuleKind::RandomTrigger,
    ] {
        let mut p = patch("Seeded source");
        p["patch"]["nodes"][0]["code"] = json!(code(kind));
        p["patch"]["nodes"][0].as_object_mut().unwrap().remove("hz");
        p["patch"]["nodes"][0]["controls"] = json!({"28":12.5,"29":65535});
        assert!(validate(&p.to_string()).is_ok());
        p["patch"]["nodes"][0]["controls"]["29"] = json!(1.5);
        assert!(validate(&p.to_string()).is_err());
        p["patch"]["nodes"][0]["controls"]["29"] = json!(123);
        p["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":29,"from":0,"to":65535}]);
        assert!(validate(&p.to_string()).is_err());
    }
}

#[test]
fn authored_envelope_gates_and_secondary_controls_are_bounded_and_restart_only() {
    let mut p = patch("Envelope controls");
    p["patch"]["nodes"][0].as_object_mut().unwrap().remove("hz");
    p["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::DualEnvelope));
    p["patch"]["nodes"][0]["controls"] =
        json!({"43":0.5,"51":0.1,"55":0.7,"56":0.2,"57":0.8,"58":0.4});
    assert!(validate(&p.to_string()).is_ok());
    p["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::Adsr));
    assert!(validate(&p.to_string()).is_err());
    p["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::SegmentEnvelope));
    p["patch"]["nodes"][0]["controls"] =
        json!({"32":2,"33":0.1,"34":1,"41":1,"42":2,"55":0.7,"56":0.2});
    assert!(validate(&p.to_string()).is_ok());
    p["patch"]["nodes"][0]["controls"]["42"] = json!(1.5);
    assert!(validate(&p.to_string()).is_err());
    p["patch"]["nodes"][0]["controls"]["42"] = json!(1);
    p["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":55,"from":0.01,"to":1}]);
    assert!(validate(&p.to_string()).is_err());
}

#[test]
fn granular_room_spring_and_linked_compressor_controls_validate_patch_and_macro_policy() {
    for (kind, id, low, high, macro_allowed, invalid) in [
        (ModuleKind::Granular, 152, 5., 200., false, 201.),
        (ModuleKind::Granular, 153, -12., 12., true, 13.),
        (ModuleKind::Granular, 155, 0., 2., false, 0.5),
        (ModuleKind::Granular, 156, 0., 1., false, 0.5),
        (ModuleKind::Reverb, 160, 0.1, 30., false, 31.),
        (ModuleKind::Reverb, 164, 0., 4., true, 4.1),
        (ModuleKind::Reverb, 170, 0., 1., false, 0.5),
        (ModuleKind::Spring, 166, 0., 0.8, true, 0.81),
        (ModuleKind::Spring, 169, 0., 1., true, 1.01),
        (ModuleKind::StereoCompressor, 171, 0.001, 1., false, 0.),
        (ModuleKind::StereoCompressor, 176, 0., 1., false, 0.5),
    ] {
        let mut p = patch("Effect controls");
        p["patch"]["nodes"][0]["code"] = json!(code(kind));
        p["patch"]["nodes"][0].as_object_mut().unwrap().remove("hz");
        p["patch"]["nodes"][0]["controls"] = json!({id.to_string(): high});
        assert!(validate(&p.to_string()).is_ok(), "{kind:?} {id}");
        p["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":id,"from":low,"to":high}]);
        assert_eq!(
            validate(&p.to_string()).is_ok(),
            macro_allowed,
            "{kind:?} {id}"
        );
        p["patch"]["macros"][0]["mappings"] = json!([]);
        p["patch"]["nodes"][0]["controls"][id.to_string()] = json!(invalid);
        assert!(validate(&p.to_string()).is_err(), "{kind:?} {id}");
    }
}

#[test]
fn limiter_gate_balance_and_sample_controls_validate_ranges_and_automation() {
    for (kind, id, low, high, allowed, invalid) in [
        (ModuleKind::MultibandLimiter, 177, 20., 800., true, 801.),
        (ModuleKind::MultibandLimiter, 182, 0.01, 1., false, 0.),
        (ModuleKind::MultibandLimiter, 184, 0., 1., false, 0.5),
        (ModuleKind::NoiseGate, 186, 0., 0.95, true, 1.),
        (ModuleKind::NoiseGate, 187, 0., 1., false, 1.1),
        (ModuleKind::StereoBalance, 191, -1., 1., true, 1.1),
        (ModuleKind::StereoBalance, 193, 0., 1., true, -0.1),
        (ModuleKind::SamplePlayer, 194, 0., 1., false, 0.5),
        (ModuleKind::SamplePlayer, 197, 0., 0.25, false, 0.26),
        (ModuleKind::SamplePlayer, 198, 0., 1., false, 0.5),
        (ModuleKind::SamplePlayer, 199, 0., 2., false, 1.5),
    ] {
        let mut p = patch("Dynamics and sample controls");
        p["patch"]["nodes"][0]["code"] = json!(code(kind));
        p["patch"]["nodes"][0].as_object_mut().unwrap().remove("hz");
        p["patch"]["nodes"][0]["controls"] = json!({id.to_string():high});
        assert!(validate(&p.to_string()).is_ok(), "{kind:?} {id}");
        p["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":id,"from":low,"to":high}]);
        assert_eq!(validate(&p.to_string()).is_ok(), allowed);
        p["patch"]["macros"][0]["mappings"] = json!([]);
        p["patch"]["nodes"][0]["controls"][id.to_string()] = json!(invalid);
        assert!(validate(&p.to_string()).is_err());
    }
}

#[test]
fn sample_fingerprint_metadata_and_polyphonic_controls_are_strict() {
    let mut p = patch("Pinned sample");
    p["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::PolySample));
    p["patch"]["nodes"][0].as_object_mut().unwrap().remove("hz");
    p["patch"]["nodes"][0]["controls"] = json!({"200":4,"202":8,"203":12,"204":0.5});
    p["patch"]["nodes"][0]["asset"] = json!({"sha256":"a".repeat(64),"bytes":2048});
    assert!(validate(&p.to_string()).is_ok());
    for bad in [
        json!({"sha256":"A".repeat(64),"bytes":2048}),
        json!({"sha256":"a".repeat(63),"bytes":2048}),
        json!({"sha256":"a".repeat(64),"bytes":2097153}),
        json!({"sha256":"a".repeat(64),"bytes":2048,"file":"audio.wav"}),
        json!(null),
    ] {
        let mut wrong = p.clone();
        wrong["patch"]["nodes"][0]["asset"] = bad;
        assert!(validate(&wrong.to_string()).is_err());
    }
    let mut wrong = p.clone();
    wrong["patch"]["nodes"][0]["controls"]["202"] = json!(2.5);
    assert!(validate(&wrong.to_string()).is_err());
    let mut wrong = p.clone();
    wrong["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("controls");
    wrong["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::Sine));
    assert!(validate(&wrong.to_string()).is_err());
}

#[test]
fn authored_pattern_and_cellular_control_ranges_and_macro_policy() {
    for (kind, id, value, invalid) in [
        (ModuleKind::PatternSequencer, 205, 4., 4.5),
        (ModuleKind::PatternSequencer, 214, 0.5, 1.1),
        (ModuleKind::PatternSequencer, 222, 0.05, 0.),
        (ModuleKind::PatternSequencer, 230, 1., 2.1),
        (ModuleKind::PatternSequencer, 238, 4., 4.5),
        (ModuleKind::PatternSequencer, 246, 75., 101.),
        (ModuleKind::PatternSequencer, 254, 4., 5.),
        (ModuleKind::PatternSequencer, 262, 42., 65536.),
        (ModuleKind::PatternSequencer, 263, 3., 9.),
        (ModuleKind::PatternSequencer, 264, 3., 0.),
        (ModuleKind::PatternSequencer, 267, 2., 2.5),
        (ModuleKind::PatternSequencer, 270, -0.5, -4.1),
        (ModuleKind::PatternSequencer, 302, 4., 2.5),
        (ModuleKind::PatternSequencer, 318, 4., 5.),
        (ModuleKind::Cellular, 326, 131., 1.5),
        (ModuleKind::Cellular, 334, 7., 8.),
        (ModuleKind::Cellular, 336, 1., 0.5),
    ] {
        let mut p = patch("Pattern controls");
        p["patch"]["nodes"][0]["code"] = json!(code(kind));
        p["patch"]["nodes"][0].as_object_mut().unwrap().remove("hz");
        p["patch"]["nodes"][0]["controls"] = json!({id.to_string():value});
        assert!(validate(&p.to_string()).is_ok(), "{kind:?} {id}");
        p["patch"]["macros"][0]["mappings"] =
            json!([{"id":1,"parameter":id,"from":value,"to":value}]);
        assert!(validate(&p.to_string()).is_err());
        p["patch"]["macros"][0]["mappings"] = json!([]);
        p["patch"]["nodes"][0]["controls"][id.to_string()] = json!(invalid);
        assert!(validate(&p.to_string()).is_err(), "{kind:?} {id}");
    }
}

#[test]
fn transport_and_midi_expression_timeline_schema_and_routes_are_strict() {
    let mut p = patch("MIDI timeline");
    p["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::MidiMono));
    p["patch"]["nodes"][0].as_object_mut().unwrap().remove("hz");
    p["patch"]["nodes"][0]["controls"] =
        json!({"341":8,"342":0,"343":0,"344":0.5,"345":19,"346":60,"347":80});
    p["patch"]["transport"] =
        json!({"bpm":120.0,"playing":true,"changes":[{"ms":100,"bpm":180.0}]});
    p["patch"]["midi"] = json!([{"id":1,"ms":10,"status":147,"a":69,"b":100,"length":3},{"id":1,"ms":10,"status":163,"a":69,"b":127,"length":3},{"id":1,"ms":20,"status":176,"a":123,"b":0,"length":3},{"id":1,"ms":30,"status":176,"a":120,"b":0,"length":3}]);
    assert!(validate(&p.to_string()).is_ok());
    for (key, bad) in [
        (
            "transport",
            json!({"bpm":120,"playing":true,"changes":[{"ms":100,"bpm":120},{"ms":100,"bpm":160}]}),
        ),
        ("transport", json!({"bpm":301,"playing":true,"changes":[]})),
        (
            "midi",
            json!([{"id":2,"ms":10,"status":147,"a":69,"b":100,"length":3}]),
        ),
        (
            "midi",
            json!([{"id":1,"ms":10,"status":248,"a":0,"b":0,"length":2}]),
        ),
        (
            "midi",
            json!([{"id":1,"ms":10,"status":176,"a":123,"b":1,"length":3}]),
        ),
        (
            "midi",
            json!([{"id":1,"ms":10,"status":176,"a":120,"b":1,"length":3}]),
        ),
        (
            "midi",
            json!([{"id":1,"ms":10,"status":176,"a":122,"b":0,"length":3}]),
        ),
    ] {
        let mut bad_patch = p.clone();
        bad_patch["patch"][key] = bad;
        assert!(validate(&bad_patch.to_string()).is_err(), "{key}");
    }
    p["patch"]["nodes"][0]["controls"]["342"] = json!(2.5);
    assert!(validate(&p.to_string()).is_err());
}

#[test]
fn cable_presentation_metadata_is_optional_and_bounded() {
    let mut p = patch("Cable labels");
    p["patch"]["cables"][0]["color"] = json!("mint");
    p["patch"]["cables"][0]["label"] = json!("Pitch CV 演算");
    assert!(validate(&p.to_string()).is_ok());
    for (field, value) in [
        ("color", json!("url(#x)")),
        ("color", json!(null)),
        ("color", json!(["mint"])),
        ("label", json!("")),
        ("label", json!("a".repeat(65))),
        ("label", json!("bad\nline")),
        ("label", json!("a\u{202e}b")),
        ("label", json!(null)),
    ] {
        let mut bad = p.clone();
        bad["patch"]["cables"][0][field] = value;
        assert!(validate(&bad.to_string()).is_err(), "{field}");
    }
}

#[test]
fn subrack_metadata_rejects_overlaps_unknowns_and_invalid_shapes() {
    let mut p = patch("Subrack");
    p["patch"]["groups"] = json!([{"name":"Signal chain","nodes":[1,2],"collapsed":true}]);
    assert!(validate(&p.to_string()).is_ok());
    p["patch"]["groups"][0]["collapsed"] = json!(false);
    assert!(validate(&p.to_string()).is_ok());
    for bad in [
        json!(null),
        json!([{"name":"bad","nodes":[1],"collapsed":false}]),
        json!([{"name":"bad","nodes":[1,3],"collapsed":false}]),
        json!([{"name":"bad","nodes":[1,1],"collapsed":false}]),
        json!([{"name":"bad","nodes":[1,2],"collapsed":0}]),
        json!([{"name":"bad","nodes":[1,2],"collapsed":true},{"name":"other","nodes":[1,2],"collapsed":false}]),
    ] {
        p["patch"]["groups"] = bad;
        assert!(validate(&p.to_string()).is_err());
    }
}

#[test]
fn bypass_metadata_accepts_only_dry_processors() {
    let mut p = patch("Bypass");
    p["patch"]["nodes"][0].as_object_mut().unwrap().remove("hz");
    p["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::Gain));
    p["patch"]["nodes"][0]["bypassed"] = json!(true);
    assert!(validate(&p.to_string()).is_ok());
    p["patch"]["nodes"][0]["bypassed"] = json!(false);
    assert!(validate(&p.to_string()).is_ok());
    for invalid in [json!(null), json!(1), json!("true")] {
        p["patch"]["nodes"][0]["bypassed"] = invalid;
        assert!(validate(&p.to_string()).is_err());
    }
    p["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::UnitDelay));
    p["patch"]["nodes"][0]["bypassed"] = json!(true);
    assert!(validate(&p.to_string()).is_err());
}

#[test]
fn macro_response_curves_and_inversion_are_strict_optional_fields() {
    let mut p = patch("Macro curves");
    p["patch"]["macros"][0]["mappings"] =
        json!([{"id":1,"parameter":0,"from":220.0,"to":440.0,"curve":"smoothstep","invert":true}]);
    assert!(validate(&p.to_string()).is_ok());
    for curve in ["linear", "ease-in", "ease-out", "smoothstep"] {
        p["patch"]["macros"][0]["mappings"][0]["curve"] = json!(curve);
        assert!(validate(&p.to_string()).is_ok());
    }
    for (key, value) in [
        ("curve", json!("log")),
        ("curve", json!(null)),
        ("invert", json!(1)),
        ("invert", json!(null)),
    ] {
        let mut bad = p.clone();
        bad["patch"]["macros"][0]["mappings"][0][key] = value;
        assert!(validate(&bad.to_string()).is_err());
    }
}

#[test]
fn calibration_controls_are_bounded_and_not_macro_targets() {
    let mut p = patch("Calibration probe");
    let n = &mut p["patch"]["nodes"][0];
    n.as_object_mut().unwrap().remove("hz");
    n["code"] = json!(code(ModuleKind::Calibration));
    n["controls"] = json!({"350":1,"351":20000,"352":0.1,"353":3});
    p["patch"]["cables"][1]["out"] = json!(1);
    assert!(validate(&p.to_string()).is_ok());
    for (id, invalid) in [("350", 0.5), ("351", 20001.), ("352", 1.1), ("353", 2.5)] {
        let mut bad = p.clone();
        bad["patch"]["nodes"][0]["controls"][id] = json!(invalid);
        assert!(validate(&bad.to_string()).is_err(), "{id}");
    }
    p["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":352,"from":0,"to":1}]);
    assert!(validate(&p.to_string()).is_err());
}

#[test]
fn portable_transfer_preserves_exact_bytes_and_requires_destination_revision_on_both_stores() {
    use signalweft_patch_service::{portable, sqlite::SqliteStore};
    let dir = tempfile::tempdir().unwrap();
    let memory = MemoryStore::default();
    let sqlite = SqliteStore::open(&dir.path().join("patch.sqlite")).unwrap();
    for store in [&memory as &dyn Store, &sqlite as &dyn Store] {
        let source = serde_json::to_string_pretty(&patch("Source")).unwrap();
        store.put("original", 0, &source).unwrap();
        let transfer = portable::export(store, "original", 1).unwrap();
        let parsed: Value = serde_json::from_str(&transfer).unwrap();
        assert_eq!(parsed["sourceRevision"], "1");
        assert_eq!(parsed["sourceId"], "original");
        let imported = portable::import(store, "copy", 0, &transfer).unwrap();
        assert_eq!(imported.document, source);
        assert_eq!(imported.revision, 1);
        let newer = patch("Newer").to_string();
        store.put("copy", 1, &newer).unwrap();
        assert_eq!(
            portable::import(store, "copy", 1, &transfer),
            Err(StoreError::Conflict)
        );
        assert_eq!(store.get("copy").unwrap().document, newer);
        for (field, bad) in [
            ("schema", json!("other")),
            ("version", json!(2)),
            ("sourceId", json!("../bad")),
            ("sourceRevision", json!("01")),
            ("sourceRevision", json!("0")),
            ("sourceRevision", json!(1)),
            ("documentJson", json!("{}")),
            ("token", json!("never included")),
        ] {
            let mut hostile = parsed.clone();
            hostile[field] = bad;
            assert!(portable::import(store, "copy", 2, &hostile.to_string()).is_err());
        }
        assert!(
            portable::import(
                store,
                "copy",
                2,
                &" ".repeat(portable::MAX_TRANSFER_BYTES + 1)
            )
            .is_err()
        );
        assert_eq!(store.get("copy").unwrap().revision, 2);
        assert_eq!(
            portable::import(store, "copy", 2, &transfer)
                .unwrap()
                .revision,
            3
        );
    }
}
#[tokio::test]
async fn portable_connect_rpc_owner_import_reader_export_and_stale_write() {
    let owner = "0".repeat(64);
    let reader = "1".repeat(64);
    let store = Arc::new(MemoryStore::default());
    store
        .put("original", 0, &patch("Portable").to_string())
        .unwrap();
    let service = app(PatchApi::new(store.clone(), &owner)
        .unwrap()
        .with_reader(&reader)
        .unwrap());
    let export = json!({"id":"original","revision":"1"});
    assert_eq!(
        rpc(service.clone(), "ExportPatch", export.clone(), None)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    let (status, body) = rpc(service.clone(), "ExportPatch", export, Some(&reader)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let transfer = body["transferJson"].clone();
    assert!(transfer.is_string());
    let import = json!({"id":"new","expectedRevision":"0","transferJson":transfer});
    assert_eq!(
        rpc(
            service.clone(),
            "ImportPatch",
            import.clone(),
            Some(&reader)
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        rpc(service.clone(), "ImportPatch", import.clone(), Some(&owner))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        rpc(service, "ImportPatch", import, Some(&owner)).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        store.get("new").unwrap().document,
        store.get("original").unwrap().document
    );
}

#[test]
fn generated_duplicate_and_corrupt_patch_documents_are_rejected_before_store_mutation() {
    let store = MemoryStore::default();
    let mut baseline = patch("Strict");
    baseline["patch"]["nodes"][0]["controls"] = json!({"0":220});
    let valid = baseline.to_string();
    store.put("strict", 0, &valid).unwrap();
    for bad in [
        valid.replace("\"0\":220", "\"0\":220,\"\\u0030\":330"),
        valid.replace("\"version\":1", "\"version\":1,\"version\":1"),
        valid.replace("\"controls\":{", "\"controls\":null,\"controls\":{"),
    ] {
        assert_ne!(bad, valid);
        assert!(store.put("strict", 1, &bad).is_err());
        assert_eq!(store.get("strict").unwrap().document, valid);
    }
    for i in (1..valid.len()).step_by(13) {
        assert!(validate(&valid[..i]).is_err());
    }
}

#[test]
fn stereo_expander_controls_validate_and_cannot_be_automated() {
    let mut base = patch("Expander test");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoExpander));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"354":-20,"355":2,"356":12,"357":0,"358":0.1,"359":40,"360":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, value) in [
        ("354", json!(-81)),
        ("355", json!(0.99)),
        ("356", json!(25)),
        ("357", json!(-1)),
        ("358", json!(3)),
        ("359", json!(81)),
        ("360", json!(0.5)),
        ("361", json!(1)),
    ] {
        let mut bad = base.clone();
        bad["patch"]["nodes"][0]["controls"][id] = value;
        assert!(validate(&bad.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":354,"from":-80,"to":0}]);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn deesser_controls_are_bounded_and_preparation_only() {
    let mut base = patch("De-esser test");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoDeEsser));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"361":6000,"362":-24,"363":4,"364":0.002,"365":0.05,"366":12});
    assert!(validate(&base.to_string()).is_ok());
    for (id, value) in [
        ("361", 499.),
        ("362", -81.),
        ("363", 0.),
        ("364", -1.),
        ("365", 3.),
        ("366", 37.),
    ] {
        let mut bad = base.clone();
        bad["patch"]["nodes"][0]["controls"][id] = json!(value);
        assert!(validate(&bad.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":362,"from":-80,"to":0}]);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn dynamic_eq_signed_depth_and_preparation_controls_validate() {
    let mut base = patch("Dynamic EQ test");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::DynamicEq));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"367":1000,"368":2,"369":-24,"370":12,"371":-6,"372":0.01,"373":0.1});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"]["371"] = json!(18);
    assert!(validate(&base.to_string()).is_ok());
    for (id, value) in [
        ("367", 19.),
        ("368", 13.),
        ("369", 1.),
        ("370", 0.),
        ("371", -19.),
        ("372", -1.),
        ("373", 3.),
    ] {
        let mut bad = base.clone();
        bad["patch"]["nodes"][0]["controls"][id] = json!(value);
        assert!(validate(&bad.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":371,"from":-18,"to":18}]);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn diffusion_requires_integral_stage_count_and_bounded_controls() {
    let mut base = patch("Diffusion");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoDiffusion));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"374":2,"375":-0.85,"376":4,"377":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, value) in [
        ("374", 2.1),
        ("375", 0.86),
        ("376", 2.5),
        ("376", 5.),
        ("377", -0.01),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(value);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
}

#[test]
fn plucked_string_controls_include_integral_seed_and_safe_ranges() {
    let mut base = patch("String test");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::PluckedString));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"378":220,"379":1.5,"380":0.5,"381":0.2,"382":0,"642":0.25,"643":0.75,"644":0.8});
    assert!(validate(&base.to_string()).is_ok());
    for (id, value) in [
        ("378", 19.),
        ("379", 11.),
        ("380", 1.),
        ("381", -0.1),
        ("382", 0.5),
        ("382", 65536.),
        ("642", 0.),
        ("643", 1.1),
        ("644", 0.96),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(value);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
}

#[test]
fn driven_waveguide_controls_require_bounded_reflection_and_binary_polarity() {
    let mut base = patch("Waveguide");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::DrivenWaveguide));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"383":220,"384":0.9,"385":0.25,"386":3,"387":0.5,"388":1,"645":10});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("383", 19.),
        ("384", 0.99),
        ("385", 1.),
        ("386", 0.),
        ("387", 1.1),
        ("388", 0.5),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
}

#[test]
fn modal_percussion_has_independent_bounded_mode_controls() {
    let mut base = patch("Modal percussion");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::ModalPercussion));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"389":220,"390":1,"391":1.47,"392":2.31,"393":3.72,"394":0.8,"395":0.6,"396":0.3,"397":0.15,"398":0.8,"399":0.5,"400":0.35,"401":0.2,"402":0.5});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("389", 19.),
        ("393", 12.1),
        ("396", 0.),
        ("400", 1.1),
        ("402", -0.1),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
}

#[test]
fn exciter_controls_require_binary_matching_and_bounded_harmonic_controls() {
    let mut base = patch("Exciter");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoExciter));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"403":1200,"404":3,"405":0.4,"406":0.25,"407":1,"408":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("403", 79.),
        ("404", 8.1),
        ("405", 1.1),
        ("406", -0.1),
        ("407", 0.5),
        ("408", 2.),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
}

#[test]
fn crusher_controls_require_integral_bits_hold_and_seed() {
    let mut base = patch("Reducer");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::Crusher));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"409":8,"410":4,"411":1,"412":1,"413":42,"414":0.8});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("409", 2.5),
        ("410", 1.5),
        ("411", 1.1),
        ("412", 0.5),
        ("413", 0.5),
        ("414", 1.1),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
}

#[test]
fn subharmonic_divider_validates_integral_division_and_timeout() {
    let mut base = patch("Divider");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::SubharmonicDivider));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"415":5,"416":0.05,"417":0.2,"418":0.5});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("415", 2.5),
        ("415", 17.),
        ("416", 0.),
        ("417", 0.),
        ("418", 1.1),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
}

#[test]
fn quadrature_controls_validate_frequency_reset_and_amplitude() {
    let mut base = patch("Quadrature");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::QuadratureOscillator));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"419":220,"420":0.25,"421":0.5});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("419", 19.), ("420", 1.1), ("421", -0.1)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
}

#[test]
fn fm_signed_offset_and_fourth_reset_socket_validate_without_relaxing_other_nodes() {
    let mut base = patch("FM offset");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::FrequencyModulation));
    base["patch"]["nodes"][0]["controls"] = json!({"422":-1000,"21":0.25});
    base["patch"]["next"] = json!(4);
    base["patch"]["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":3,"code":code(ModuleKind::Constant),"x":0,"y":120,"controls":{"4":1}}));
    base["patch"]["cables"]
        .as_array_mut()
        .unwrap()
        .push(json!({"from":3,"out":0,"to":1,"in":3}));
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["macros"][0]["mappings"] =
        json!([{"id":1,"parameter":422,"from":-1000,"to":1000}]);
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::Sine));
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn wavetable_accepts_only_existing_bounded_asset_reference_schema() {
    let mut base = patch("Bank");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::Wavetable));
    base["patch"]["nodes"][0]["asset"] = json!({"sha256":"a".repeat(64),"bytes":2092});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["asset"]["bytes"] = json!(2 * 1024 * 1024 + 1);
    assert!(validate(&base.to_string()).is_err());
    base["patch"]["nodes"][0]["asset"]["bytes"] = json!(2092);
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::Sine));
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn continuous_analytic_morph_supports_bounded_live_mapping() {
    let mut base = patch("Morph");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::AnalyticMorph));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"423":220,"424":1.25,"425":0.5,"426":0.25,"427":0.5});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":424,"from":0,"to":3}]);
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("423", 19.),
        ("424", 3.1),
        ("425", 0.),
        ("426", -0.01),
        ("427", 1.1),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
}

#[test]
fn ducking_delay_controls_bound_time_feedback_and_external_sidechain() {
    let mut base = patch("Ducking delay");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::DuckingStereoDelay));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"428":250,"429":375,"430":0.4,"431":0.2,"432":0.5,"433":-24,"434":18,"435":0.01,"436":0.2,"437":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("428", 0.),
        ("429", 2001.),
        ("430", 1.),
        ("431", 1.),
        ("432", 1.1),
        ("433", -81.),
        ("434", 61.),
        ("435", -1.),
        ("436", 3.),
        ("437", 0.5),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
}

#[test]
fn cross_feedback_delay_freeze_is_binary_and_other_bounds_are_strict() {
    let mut base = patch("Cross delay");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::CrossFeedbackDelay));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"438":250,"439":375,"440":0.45,"441":0.5,"442":0.2,"443":0.5,"444":0.5,"445":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("438", 0.),
        ("439", 2001.),
        ("440", 1.),
        ("441", 1.1),
        ("442", 1.),
        ("443", 0.9),
        ("444", -0.1),
        ("445", 0.5),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":445,"from":0,"to":1}]);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn stereo_chorus_has_bounded_live_controls_and_macro_mapping() {
    let mut base = patch("Stereo chorus");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoChorus));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"446":0.35,"447":15,"448":3,"449":0.5,"450":0,"451":0.5});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":449,"from":0,"to":1}]);
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("446", 0.),
        ("447", 12.),
        ("448", 13.),
        ("449", 1.1),
        ("450", 0.81),
        ("451", -0.1),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
}

#[test]
fn tremolo_pan_validates_boolean_mode_and_integral_tempo_shape() {
    let mut base = patch("Tremolo");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoTremoloPan));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"452":1,"453":2,"454":0.5,"455":1,"456":3,"457":0.25});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("452", 0.5),
        ("453", 0.),
        ("454", 1.1),
        ("455", 0.5),
        ("456", 3.5),
        ("457", 1.1),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":454,"from":0,"to":1}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn tuned_comb_accepts_signed_coefficients_and_rejects_unbounded_feedback() {
    let mut base = patch("Tuned comb");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::TunedComb));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"458":440,"459":-1,"460":-0.95,"461":0.1,"462":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("458", 19.),
        ("459", 1.1),
        ("460", 1.),
        ("461", 1.),
        ("462", -0.1),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":459,"from":-1,"to":1}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn stereo_phaser_controls_and_live_macro_range_are_bounded() {
    let mut base = patch("Stereo phaser");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoPhaser));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"463":0.3,"464":1000,"465":1.4,"466":0.5,"467":0.2,"468":0.5});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("463", 0.),
        ("464", 99.),
        ("465", 3.1),
        ("466", 1.1),
        ("467", 0.9),
        ("468", -0.1),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":466,"from":0,"to":1}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn variable_slope_filter_controls_and_mapping_respect_response_ranges() {
    let mut base = patch("Slope filter");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoFilterMorph));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"469":1000,"470":0.7,"471":0.5,"472":1,"473":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("469", 19.),
        ("470", 4.1),
        ("471", 1.1),
        ("472", -0.1),
        ("473", 2.),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":472,"from":0,"to":1}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn stereo_tilt_eq_accepts_signed_live_shelf_difference() {
    let mut base = patch("Tilt EQ");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoTiltEq));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"474":1000,"475":-12,"476":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("474", 19.), ("475", 24.1), ("476", 1.1)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":475,"from":-24,"to":24}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn linked_transient_shaper_has_separate_time_bounds_and_sidechain_toggle() {
    let mut base = patch("Stereo transient");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoTransientShaper));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"477":0.8,"478":-0.6,"479":0.75,"480":2,"481":50,"482":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("477", 1.1),
        ("478", -1.1),
        ("479", 1.1),
        ("480", 0.),
        ("481", 14.),
        ("482", 0.5),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":477,"from":-1,"to":1}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn stereo_rms_gate_has_bounded_envelope_time_hold_floor_and_toggle() {
    let mut base = patch("Stereo RMS gate");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoRmsGate));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"483":-30,"484":6,"485":10,"486":5,"487":50,"488":100,"489":0,"490":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("483", -81.),
        ("484", 25.),
        ("485", 0.),
        ("486", -1.),
        ("487", 1001.),
        ("488", 2001.),
        ("489", 1.1),
        ("490", 0.5),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":489,"from":0,"to":1}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn window_comparator_validates_bounds_and_live_macros() {
    let mut base = patch("Window comparator");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::WindowComparator));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"491":0.25,"492":0.125,"493":0.25});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("491", 10.1), ("492", -0.01), ("493", 2.01)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":493,"from":0,"to":2}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn asymmetric_curve_slew_controls_validate_times_mode_and_macros() {
    let mut base = patch("Curve slew");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::AsymmetricSlew));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"494":0.1,"495":0.2,"496":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("494", -0.01), ("495", 10.01), ("496", 0.5)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":494,"from":0,"to":10}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn stereo_crossfade_validates_live_blend_and_law() {
    let mut base = patch("Stereo crossfader");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoCrossfade));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"497":0.5,"498":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("497", -0.01), ("498", 1.01)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":497,"from":0,"to":1}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn dual_hold_presets_validate_shared_mode_and_initial_values() {
    let mut base = patch("Dual sample and hold");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::DualSampleHold));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"499":1,"500":0.5,"501":-0.5});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("499", 0.5), ("500", -16.1), ("501", 16.1)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":499,"from":0,"to":1}]);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn random_scale_step_has_nonempty_mask_bounded_seed_and_integer_root_span() {
    let mut base = patch("Clocked random scale step");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::RandomScaleStep));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"502":77,"503":145,"504":-12,"505":2});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("502", 65536.),
        ("503", 0.),
        ("503", 1.5),
        ("504", -25.),
        ("505", 4.01),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":502,"from":0,"to":1}]);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn clock_multiplier_validates_integer_factor_timeout_and_disallows_live_macro() {
    let mut base = patch("Clock multiplier");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::ClockMultiplier));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"506":3,"507":2});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("506", 0.), ("506", 2.5), ("507", 9.)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":506,"from":1,"to":8}]);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn bipolar_logic_operation_and_hysteresis_controls_validate() {
    let mut base = patch("Bipolar logic");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::BipolarLogic));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"508":2,"509":0.25,"510":0.125});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("508", 1.5), ("508", 4.), ("509", 10.1), ("510", -0.1)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":509,"from":-1,"to":1}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn stereo_peak_rms_follower_validates_independent_times_and_source() {
    let mut base = patch("Stereo peak RMS follower");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoPeakRms));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"511":2,"512":80,"513":60,"514":3});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("511", -1.), ("512", 2001.), ("513", 0.), ("514", 1.5)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":513,"from":1,"to":2000}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn trigger_burst_validates_count_spacing_retrigger() {
    let mut base = patch("Pulse burst");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::TriggerBurst));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"515":3,"516":20,"517":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("515", 3.5), ("515", 0.), ("516", 1001.), ("517", 0.5)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":515,"from":1,"to":16}]);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn queued_trigger_delay_requires_bounded_prepare_only_time() {
    let mut base = patch("Trigger delay");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::TriggerDelay));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"518":100});
    assert!(validate(&base.to_string()).is_ok());
    for v in [-1., 2001.] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"]["518"] = json!(v);
        assert!(validate(&invalid.to_string()).is_err());
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":518,"from":0,"to":100}]);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn pulse_measurement_timeout_and_duty_toggle_are_bounded_prepare_only() {
    let mut base = patch("Pulse measurement");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::PulseMeasurement));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"519":0.5,"520":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("519", 0.), ("519", 10.1), ("520", 0.5)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":519,"from":0.01,"to":10}]);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn voltage_selector_address_hysteresis_and_smoothing_validate() {
    let mut base = patch("CV selector");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::VoltageSelector));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"521":0.05,"522":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("521", -0.01), ("521", 0.11), ("522", 0.5)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":521,"from":0,"to":0.1}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn sequential_switch_validates_direction_smoothing_initial_lane() {
    let mut base = patch("Sequential switch");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::SequentialSwitch));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"523":1,"524":0,"525":2});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("523", 0.5), ("524", -1.), ("525", 1.5), ("525", 3.)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":525,"from":0,"to":2}]);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn ahr_envelope_validates_times_curve_gate_and_retrigger() {
    let mut base = patch("AHR envelope");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::AhrEnvelope));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"526":0.001,"527":0.1,"528":0.2,"529":2,"530":1,"531":2});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("526", -1.),
        ("528", 31.),
        ("529", 0.1),
        ("530", 0.5),
        ("531", 1.5),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":529,"from":0.25,"to":4}]);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn random_walk_rate_amount_slew_and_seed_bounds_validate() {
    let mut base = patch("Random walk");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::RandomWalk));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"532":40,"533":0.5,"534":0.1,"535":42});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("532", 0.), ("533", 1.1), ("534", 10.1), ("535", 1.5)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":533,"from":0,"to":1}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn stereo_precedence_delay_signed_offset_and_live_anchor_validate() {
    let mut base = patch("Stereo precedence");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoPrecedence));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"536":-10,"537":0.5,"538":0.2});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("536", -40.1), ("537", 1.1), ("538", -0.1)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":536,"from":-40,"to":40}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn stereo_flanger_relative_depth_and_external_sweep_bounds() {
    let mut base = patch("Stereo comb flanger");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoFlanger));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"539":0.25,"540":2,"541":0.5,"542":0.5,"543":-0.5,"544":1,"545":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("539", 0.),
        ("540", 0.4),
        ("541", 0.8),
        ("542", 1.1),
        ("543", -1.),
        ("544", 1.1),
        ("545", 0.5),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":543,"from":-0.9,"to":0.9}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn stereo_band_notch_morph_control_bounds_and_live_mapping() {
    let mut base = patch("Band notch");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoBandNotch));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"546":1000,"547":2,"548":0.5,"549":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("546", 19.), ("547", 8.1), ("548", -0.1), ("549", 1.1)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":548,"from":0,"to":1}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn stereo_parametric_peak_eq_gain_frequency_q_and_mix_validate() {
    let mut base = patch("Peak EQ");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoPeakingEq));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"550":1000,"551":2,"552":-12,"553":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("550", 19.), ("551", 8.1), ("552", -18.1), ("553", 1.1)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":552,"from":-18,"to":18}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn stereo_dual_shelf_frequency_gain_and_mix_bounds() {
    let mut base = patch("Dual shelf EQ");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoDualShelf));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"554":250,"555":2000,"556":12,"557":-6,"558":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("554", 19.),
        ("555", 16001.),
        ("556", -18.1),
        ("557", 18.1),
        ("558", 1.1),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":557,"from":-18,"to":18}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn stereo_waveshaper_drive_bias_mix_curve_quality_bounds() {
    let mut base = patch("Stereo waveshaper");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoWaveshaper));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"559":4,"560":0.75,"561":0.2,"562":3,"563":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("559", 0.),
        ("560", 1.1),
        ("561", 1.1),
        ("562", 1.5),
        ("563", 0.5),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":559,"from":0.1,"to":20}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn stereo_dc_removal_independent_cutoffs_and_mode_validate() {
    let mut base = patch("Stereo DC removal");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoDcRemoval));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"564":5,"565":20,"566":1,"567":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("564", 0.), ("565", 100.1), ("566", 1.5), ("567", 1.1)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":564,"from":1,"to":100}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn frequency_width_crossover_independent_side_gains_validate() {
    let mut base = patch("Frequency width");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::FrequencyWidth));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"568":250,"569":0,"570":1.5,"571":1});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [("568", 19.), ("569", -0.1), ("570", 2.1), ("571", 1.1)] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":569,"from":0,"to":2}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn stereo_agc_bounded_target_gain_timing_and_sidechain_controls() {
    let mut base = patch("Stereo AGC");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoAgc));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"572":-20,"573":12,"574":12,"575":100,"576":20,"577":500,"578":1,"579":0});
    assert!(validate(&base.to_string()).is_ok());
    for (id, v) in [
        ("572", -41.),
        ("573", 25.),
        ("574", -1.),
        ("575", 0.),
        ("576", -1.),
        ("577", 2001.),
        ("578", 1.1),
        ("579", 0.5),
    ] {
        let mut invalid = base.clone();
        invalid["patch"]["nodes"][0]["controls"][id] = json!(v);
        assert!(validate(&invalid.to_string()).is_err(), "{id}");
    }
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":578,"from":0,"to":1}]);
    assert!(validate(&base.to_string()).is_ok());
}

#[test]
fn optional_sample_cubic_control_is_boolean_and_non_macro() {
    for (kind, id) in [
        (ModuleKind::SamplePlayer, 580),
        (ModuleKind::PolySample, 581),
    ] {
        let mut base = patch("Cubic sample");
        base["patch"]["nodes"][0]["code"] = json!(code(kind));
        base["patch"]["nodes"][0]
            .as_object_mut()
            .unwrap()
            .remove("hz");
        base["patch"]["nodes"][0]["controls"] = json!({(id.to_string()):1});
        assert!(validate(&base.to_string()).is_ok());
        base["patch"]["nodes"][0]["controls"] = json!({(id.to_string()):0.5});
        assert!(validate(&base.to_string()).is_err());
    }
}

#[test]
fn playback_pitch_accepts_fractional_semitones_and_rejects_macro() {
    let mut base = patch("Playback pitch");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::SamplePlayer));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"582":-12.5});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["macros"][0]["mappings"] = json!([{"id":1,"parameter":582,"from":-24,"to":24}]);
    assert!(validate(&base.to_string()).is_err());
    base["patch"]["macros"][0]["mappings"] = json!([]);
    base["patch"]["nodes"][0]["controls"] = json!({"582":25});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn ping_pong_mode_is_discrete_and_sample_player_only() {
    let mut base = patch("Ping-pong");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::SamplePlayer));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"583":1});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"583":0.5});
    assert!(validate(&base.to_string()).is_err());
    base["patch"]["nodes"][0]["controls"] = json!({"583":1});
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::PolySample));
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn sample_gated_release_validates_boolean_and_bounded_duration() {
    let mut base = patch("Gate release");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::SamplePlayer));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"584":1,"585":250});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"584":0.5,"585":250});
    assert!(validate(&base.to_string()).is_err());
    base["patch"]["nodes"][0]["controls"] = json!({"584":1,"585":2001});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn scrub_module_controls_and_asset_types_validate() {
    let mut base = patch("Sample scrub");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::SampleScrub));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"586":0.25,"587":-1,"588":0.2,"589":0.8,"590":0.5,"591":1});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"591":0.5});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn sample_voice_envelope_times_are_bounded_and_restart_only() {
    let mut base = patch("Sample envelope");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::PolySample));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"592":250,"593":500});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"592":2001,"593":500});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn poly_sample_velocity_port_is_scoped_to_sampler_and_curve_bounded() {
    let mut base = patch("Sample velocity");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::PolySample));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"594":2});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"594":0});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn poly_sample_voice_pan_and_spread_bounds() {
    let mut base = patch("Sample stereo spread");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::PolySample));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"595":-0.5,"596":0.75});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"595":0,"596":1.1});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn granular_sample_cloud_controls_are_bounded_and_seed_discrete() {
    let mut base = patch("Granular sample");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::SampleCloud));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"597":12,"598":50,"599":0.5,"600":0.1,"601":-5,"602":1,"603":42});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"603":42.5});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn stereo_spectral_band_validates_range_mode_and_wet_mix() {
    let mut base = patch("Spectral band");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoSpectralBand));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"604":500,"605":1100,"606":50,"607":1,"608":0.5});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"607":0.5});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn spectral_gate_controls_validate_and_only_mix_is_macro_eligible() {
    let mut base = patch("Spectral gate");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoSpectralGate));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"609":-30,"610":-40,"611":10,"612":100,"613":0.5});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"610":1});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn spectral_morph_discrete_phase_reference_and_continuous_mix_validate() {
    let mut base = patch("Spectral morph");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoSpectralMorph));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"614":0.5,"615":1,"616":0.75});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"615":0.5});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn vocoder_validates_bands_ranges_and_discrete_count() {
    let mut base = patch("Vocoder");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoVocoder));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"617":1,"618":100,"619":5000,"620":4,"621":10,"622":100,"623":0.5});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"617":0.5});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn selective_spectral_hold_bounds_and_live_mix_validate() {
    let mut base = patch("Selective spectral hold");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoSpectralHold));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"624":500,"625":1000,"626":100,"627":0.5});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"626":0});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn spectral_bin_shift_requires_integer_bounded_displacement() {
    let mut base = patch("Spectral shift");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoSpectralShift));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"628":5,"629":0.5});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"628":5.5});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn spectral_delay_rejects_fractional_hops_and_unbounded_feedback() {
    let mut base = patch("Spectral delay");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoSpectralDelay));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"632":2,"633":4,"634":8,"635":0.5,"636":-0.25,"637":0,"638":0.5});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"632":1.5});
    assert!(validate(&base.to_string()).is_err());
    base["patch"]["nodes"][0]["controls"] = json!({"635":1});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn spectral_flux_detector_threshold_and_retrigger_bounds() {
    let mut base = patch("Spectral flux");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::SpectralFlux));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"639":0.1,"640":100});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"639":0});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn coupled_string_controls_validate_bounded_coupling() {
    let mut base = patch("Coupled strings");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::CoupledStrings));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] =
        json!({"646":220,"647":330,"648":1.5,"649":0.5,"650":0.25});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"]["649"] = json!(0.51);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn coupled_strings_cross_polarity_is_binary() {
    let mut base = patch("Coupling polarity");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::CoupledStrings));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"651":1});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"]["651"] = json!(0.5);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn coupled_strings_right_decay_and_damping_ranges_validate() {
    let mut base = patch("Coupling decay");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::CoupledStrings));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"652":2,"653":-0.25});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"]["652"] = json!(4.1);
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn pattern_directions_are_bounded_integer_restart_controls() {
    let mut base = patch("Pattern direction");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::PatternSequencer));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"700":2,"701":1});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"700":1.5});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn rational_clock_swing_controls_require_integer_bounded_configuration() {
    let mut base = patch("Swing clock");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::ClockDivision));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"720":2,"721":1,"722":625});
    assert!(validate(&base.to_string()).is_ok());
    base["patch"]["nodes"][0]["controls"] = json!({"722":499});
    assert!(validate(&base.to_string()).is_err());
}

#[test]
fn independent_transport_bar_counter_accepts_only_bounded_integer_meter() {
    let mut base = patch("Bar counter");
    base["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::TransportBar));
    base["patch"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("hz");
    base["patch"]["nodes"][0]["controls"] = json!({"724":3});
    assert!(validate(&base.to_string()).is_ok());
    for v in [0., 3.5, 33.] {
        base["patch"]["nodes"][0]["controls"] = json!({"724":v});
        assert!(validate(&base.to_string()).is_err());
    }
}

#[test]
fn authored_scale_is_optional_bounded_and_restricted_to_midi_nodes() {
    let mut p = patch("Numeric scale");
    p["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::MidiMono));
    p["patch"]["nodes"][0].as_object_mut().unwrap().remove("hz");
    assert!(validate(&p.to_string()).is_ok());
    p["patch"]["nodes"][0]["tuning"] = json!("Fixture\n2\n700.0\n2");
    assert!(validate(&p.to_string()).is_ok());
    p["patch"]["nodes"][0]["tuning"] = json!("Fixture\n1\n0/1");
    assert!(validate(&p.to_string()).is_err());
    p["patch"]["nodes"][0]["tuning"] = json!("a".repeat(4097));
    assert!(validate(&p.to_string()).is_err());
    p["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::StereoOutput));
    p["patch"]["nodes"][0]["tuning"] = json!("Fixture\n1\n2");
    assert!(validate(&p.to_string()).is_err());
}

#[test]
fn portable_sparse_map_is_validated_against_the_authored_scale() {
    let mut p = patch("Mapped");
    p["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::MidiMono));
    p["patch"]["nodes"][0].as_object_mut().unwrap().remove("hz");
    p["patch"]["nodes"][0]["tuning"] = json!("Fixture\n2\n700.0\n2");
    p["patch"]["nodes"][0]["keyMap"] = json!("0 x 1");
    assert!(validate(&p.to_string()).is_ok());
    p["patch"]["nodes"][0]["keyMap"] = json!("0 2");
    assert!(validate(&p.to_string()).is_err());
}

#[test]
fn exact_midi_timestamp_is_bounded_and_sorted_against_legacy_milliseconds() {
    let mut p = patch("Rational");
    p["patch"]["nodes"][0]["code"] = json!(code(ModuleKind::MidiMono));
    p["patch"]["nodes"][0].as_object_mut().unwrap().remove("hz");
    p["patch"]["midi"] = json!([{"id":1,"ms":133,"status":176,"a":7,"b":0,"length":3},{"id":1,"ms":133,"status":176,"a":7,"b":1,"length":3,"time":{"numerator":64000000,"ppq":480}}]);
    assert!(validate(&p.to_string()).is_ok());
    p["patch"]["midi"].as_array_mut().unwrap().swap(0, 1);
    assert!(validate(&p.to_string()).is_err());
    p["patch"]["midi"].as_array_mut().unwrap().swap(0, 1);
    p["patch"]["midi"][1]["time"]["ppq"] = json!(0);
    assert!(validate(&p.to_string()).is_err());
}
