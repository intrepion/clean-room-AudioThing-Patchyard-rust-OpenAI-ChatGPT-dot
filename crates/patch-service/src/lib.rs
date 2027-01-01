pub mod document;
pub mod portable;
pub mod sqlite;
pub mod store;
pub mod sync;
pub mod proto {
    connectrpc::include_generated!();
}
use axum::{Router, routing::get};
use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult};
use proto::signalweft::patch::v1::*;
use std::sync::Arc;
use store::{Record, Store, StoreError};
use subtle::ConstantTimeEq;

pub struct PatchApi {
    store: Arc<dyn Store>,
    token: [u8; 64],
    reader: Option<[u8; 64]>,
    slots: Arc<tokio::sync::Semaphore>,
}
impl PatchApi {
    pub fn new(store: Arc<dyn Store>, token: &str) -> Result<Self, &'static str> {
        if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("64 hexadecimal token characters required");
        }
        let mut bytes = [0; 64];
        bytes.copy_from_slice(token.as_bytes());
        Ok(Self {
            store,
            token: bytes,
            reader: None,
            slots: Arc::new(tokio::sync::Semaphore::new(4)),
        })
    }
    async fn work<T: Send + 'static>(
        &self,
        action: impl FnOnce(Arc<dyn Store>) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, ConnectError> {
        let permit = self
            .slots
            .clone()
            .try_acquire_owned()
            .map_err(|_| ConnectError::resource_exhausted("local service busy"))?;
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            action(store)
        })
        .await
        .map_err(|_| ConnectError::internal("patch store unavailable"))?
        .map_err(error)
    }
    pub fn with_reader(mut self, token: &str) -> Result<Self, &'static str> {
        if token.len() != 64
            || !token.bytes().all(|b| b.is_ascii_hexdigit())
            || bool::from(token.as_bytes().ct_eq(&self.token))
        {
            return Err("read credential must be a distinct 64-character hexadecimal token");
        }
        let mut bytes = [0; 64];
        bytes.copy_from_slice(token.as_bytes());
        self.reader = Some(bytes);
        Ok(self)
    }
    fn authorize(&self, ctx: &RequestContext, write: bool) -> Result<(), ConnectError> {
        let mut headers = ctx.headers().get_all("authorization").iter();
        let supplied = headers
            .next()
            .and_then(|h| h.as_bytes().strip_prefix(b"Bearer "));
        if headers.next().is_some() {
            return Err(ConnectError::unauthenticated("authorization required"));
        }
        if let Some(value) = supplied.filter(|s| s.len() == 64) {
            let owner = bool::from(value.ct_eq(&self.token));
            let reader = self.reader.is_some_and(|key| bool::from(value.ct_eq(&key)));
            if owner {
                return Ok(());
            }
            if reader {
                return if write {
                    Err(ConnectError::permission_denied("read-only credential"))
                } else {
                    Ok(())
                };
            }
        }
        Err(ConnectError::unauthenticated("authorization required"))
    }
}
fn error(error: StoreError) -> ConnectError {
    match error {
        StoreError::Invalid(msg) => ConnectError::invalid_argument(msg),
        StoreError::NotFound => ConnectError::not_found("patch not found"),
        StoreError::Conflict => {
            ConnectError::aborted("revision changed; fetch latest before retrying")
        }
        StoreError::Full => ConnectError::resource_exhausted("patch store limit reached"),
        StoreError::Internal => ConnectError::internal("patch store unavailable"),
    }
}
fn message(r: Record) -> PatchRecord {
    PatchRecord {
        id: r.id,
        revision: r.revision,
        document_json: r.document,
        ..Default::default()
    }
}
impl PatchService for PatchApi {
    async fn put_patch<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, PutPatchRequest>,
    ) -> ServiceResult<impl connectrpc::Encodable<PatchRecord> + Send + use<'a>> {
        self.authorize(&ctx, true)?;
        let id = request.id.to_owned();
        let expected = request.expected_revision;
        let document = request.document_json.to_owned();
        Response::ok(message(
            self.work(move |store| store.put(&id, expected, &document))
                .await?,
        ))
    }
    async fn get_patch<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, GetPatchRequest>,
    ) -> ServiceResult<impl connectrpc::Encodable<PatchRecord> + Send + use<'a>> {
        self.authorize(&ctx, false)?;
        let id = request.id.to_owned();
        let revision = request.revision;
        Response::ok(message(
            self.work(move |store| store.get_version(&id, revision))
                .await?,
        ))
    }
    async fn list_patches<'a>(
        &'a self,
        ctx: RequestContext,
        _request: ServiceRequest<'_, ListPatchesRequest>,
    ) -> ServiceResult<impl connectrpc::Encodable<ListPatchesResponse> + Send + use<'a>> {
        self.authorize(&ctx, false)?;
        let patches = self
            .work(|store| store.list())
            .await?
            .into_iter()
            .map(|s| PatchSummary {
                id: s.id,
                revision: s.revision,
                name: s.metadata.name,
                tags: s.metadata.tags,
                ..Default::default()
            })
            .collect();
        Response::ok(ListPatchesResponse {
            patches,
            ..Default::default()
        })
    }
    async fn list_versions<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListVersionsRequest>,
    ) -> ServiceResult<impl connectrpc::Encodable<ListVersionsResponse> + Send + use<'a>> {
        self.authorize(&ctx, false)?;
        let id = request.id.to_owned();
        let versions = self
            .work(move |store| store.versions(&id))
            .await?
            .into_iter()
            .map(|s| PatchSummary {
                id: s.id,
                revision: s.revision,
                name: s.metadata.name,
                tags: s.metadata.tags,
                ..Default::default()
            })
            .collect();
        Response::ok(ListVersionsResponse {
            versions,
            ..Default::default()
        })
    }
    async fn plan_sync<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, PlanSyncRequest>,
    ) -> ServiceResult<impl connectrpc::Encodable<PlanSyncResponse> + Send + use<'a>> {
        self.authorize(&ctx, false)?;
        let id = request.id.to_owned();
        let base = request.base_revision;
        let document = request.local_document_json.to_owned();
        let proposal = self
            .work(move |store| sync::plan(store.as_ref(), &id, base, &document))
            .await?;
        Response::ok(PlanSyncResponse {
            action: proposal.action.label().into(),
            remote_revision: proposal.remote_revision,
            ..Default::default()
        })
    }
    async fn export_patch<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ExportPatchRequest>,
    ) -> ServiceResult<impl connectrpc::Encodable<ExportPatchResponse> + Send + use<'a>> {
        self.authorize(&ctx, false)?;
        let id = request.id.to_owned();
        let revision = request.revision;
        let transfer_json = self
            .work(move |store| portable::export(store.as_ref(), &id, revision))
            .await?;
        Response::ok(ExportPatchResponse {
            transfer_json,
            ..Default::default()
        })
    }
    async fn import_patch<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ImportPatchRequest>,
    ) -> ServiceResult<impl connectrpc::Encodable<PatchRecord> + Send + use<'a>> {
        self.authorize(&ctx, true)?;
        let id = request.id.to_owned();
        let expected = request.expected_revision;
        let transfer = request.transfer_json.to_owned();
        Response::ok(message(
            self.work(move |store| portable::import(store.as_ref(), &id, expected, &transfer))
                .await?,
        ))
    }
}
pub fn app(api: PatchApi) -> Router {
    let service = connectrpc::Router::new().add_service(Arc::new(api));
    let limits = connectrpc::Limits::default()
        .with_max_request_body_size(3 * 1024 * 1024)
        .with_max_message_size(3 * 1024 * 1024);
    let service = service
        .with_route_limits("signalweft.patch.v1.PatchService/PutPatch", limits)
        .with_route_limits(
            "signalweft.patch.v1.PatchService/GetPatch",
            connectrpc::Limits::default()
                .with_max_request_body_size(4096)
                .with_max_message_size(4096),
        )
        .with_route_limits(
            "signalweft.patch.v1.PatchService/ListPatches",
            connectrpc::Limits::default()
                .with_max_request_body_size(4096)
                .with_max_message_size(4096),
        );
    let service = service.with_route_limits(
        "signalweft.patch.v1.PatchService/ListVersions",
        connectrpc::Limits::default()
            .with_max_request_body_size(4096)
            .with_max_message_size(4096),
    );
    let service = service
        .with_route_limits("signalweft.patch.v1.PatchService/PlanSync", limits)
        .with_route_limits("signalweft.patch.v1.PatchService/ImportPatch", limits)
        .with_route_limits(
            "signalweft.patch.v1.PatchService/ExportPatch",
            connectrpc::Limits::default()
                .with_max_request_body_size(4096)
                .with_max_message_size(4096),
        );
    Router::new()
        .route("/health", get(|| async { "OK" }))
        .fallback_service(service.into_axum_service())
}
