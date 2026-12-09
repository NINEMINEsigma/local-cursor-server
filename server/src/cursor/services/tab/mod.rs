//! Routes Cursor Tab to an external service or the configured local model.
mod completion;
mod config;
mod context;
mod edit;
mod protocol;

use crate::{
    api::cursor::proxy, cursor::transport::TransportRegistry, store::TabMode, Error, Result,
};
use axum::{
    body::{to_bytes, Body},
    extract::{Extension, State},
    http::{Request, Response},
    routing::post,
    Router,
};

const MAX_REQUEST_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Default)]
struct TabService {
    context: context::ContextCache,
    requests: completion::ActiveRequests,
}

pub const TAB_PATHS: [&str; 16] = [
    "/aiserver.v1.AiService/StreamCpp",
    "/aiserver.v1.AiService/StreamNextCursorPrediction",
    "/aiserver.v1.AiService/GetCppEditClassification",
    "/aiserver.v1.AiService/RefreshTabContext",
    "/aiserver.v1.AiService/CppConfig",
    "/aiserver.v1.AiService/CppEditHistoryStatus",
    "/aiserver.v1.AiService/CppAppend",
    "/aiserver.v1.AiService/CppEditHistoryAppend",
    "/aiserver.v1.AiService/ReportAiCodeChangeMetrics",
    "/aiserver.v1.AiService/WriteGitBranchName",
    "/aiserver.v1.CppService/AvailableModels",
    "/aiserver.v1.CppService/RecordCppFate",
    "/aiserver.v1.FileSyncService/FSSyncFile",
    "/aiserver.v1.FileSyncService/FSIsEnabledForUser",
    "/aiserver.v1.FileSyncService/FSConfig",
    "/aiserver.v1.FileSyncService/FSUploadFile",
];

pub fn is_tab_path(path: &str) -> bool {
    TAB_PATHS.contains(&path)
}

pub fn router() -> Router<TransportRegistry> {
    TAB_PATHS
        .into_iter()
        .fold(Router::new(), |router, path| {
            router.route(path, post(handle))
        })
        .layer(Extension(TabService::default()))
}

async fn handle(
    State(registry): State<TransportRegistry>,
    Extension(upstream): Extension<proxy::CursorProxy>,
    Extension(service): Extension<TabService>,
    request: Request<Body>,
) -> Result<Response<Body>> {
    let settings = registry.store().tab_settings().await?;
    match settings.mode {
        TabMode::Direct => proxy::forward(Extension(upstream), request).await,
        TabMode::Custom => proxy::forward_to_service(&upstream, request, &settings.address).await,
        TabMode::Builtin => {
            let model = settings
                .model_id
                .ok_or_else(|| Error::Config("no built-in TAB model selected".into()))?;
            let (parts, body) = request.into_parts();
            let body = to_bytes(body, MAX_REQUEST_BYTES)
                .await
                .map_err(|error| Error::Protocol(format!("invalid TAB request body: {error}")))?;
            match parts.uri.path().rsplit('/').next().unwrap_or_default() {
                "StreamCpp" => completion::complete(registry, service, model, parts.headers, &body),
                "StreamNextCursorPrediction" => {
                    completion::predict(registry, service, model, parts.headers, &body)
                }
                method => config::handle(&service, method, &parts.headers, &body),
            }
        }
    }
}
