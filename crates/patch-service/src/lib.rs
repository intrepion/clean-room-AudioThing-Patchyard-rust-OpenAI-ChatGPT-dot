pub mod document;
pub mod store;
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
        })
    }
    fn authorize(&self, ctx: &RequestContext) -> Result<(), ConnectError> {
        let mut headers = ctx.headers().get_all("authorization").iter();
        let supplied = headers
            .next()
            .and_then(|h| h.as_bytes().strip_prefix(b"Bearer "));
        if headers.next().is_none()
            && supplied.is_some_and(|s| s.len() == 64 && bool::from(s.ct_eq(&self.token)))
        {
            Ok(())
        } else {
            Err(ConnectError::unauthenticated("authorization required"))
        }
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
        self.authorize(&ctx)?;
        Response::ok(message(
            self.store
                .put(request.id, request.expected_revision, request.document_json)
                .map_err(error)?,
        ))
    }
    async fn get_patch<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, GetPatchRequest>,
    ) -> ServiceResult<impl connectrpc::Encodable<PatchRecord> + Send + use<'a>> {
        self.authorize(&ctx)?;
        Response::ok(message(self.store.get(request.id).map_err(error)?))
    }
    async fn list_patches<'a>(
        &'a self,
        ctx: RequestContext,
        _request: ServiceRequest<'_, ListPatchesRequest>,
    ) -> ServiceResult<impl connectrpc::Encodable<ListPatchesResponse> + Send + use<'a>> {
        self.authorize(&ctx)?;
        let patches = self
            .store
            .list()
            .map_err(error)?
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
    Router::new()
        .route("/health", get(|| async { "OK" }))
        .fallback_service(service.into_axum_service())
}
