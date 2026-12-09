//! Request-scoped inference, cancellation and Cursor editing responses.
use super::{
    context::client_id,
    edit::EditContext,
    protocol::{self as wire},
    TabService, MAX_REQUEST_BYTES,
};
use crate::{
    cursor::{protocol::connect, transport::TransportRegistry},
    model::{
        ContentPart, ModelInvocation, ModelRequest, ModelSpec, ProjectedContent, ProjectedMessage,
        PromptSpec, Role,
    },
    provider::{FinishReason, ModelEvent},
    store::TabMode,
    Error, Result,
};
use axum::{
    body::Body,
    http::{HeaderMap, Response},
};
use bytes::Bytes;
use futures_util::StreamExt;
use parking_lot::Mutex;
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Default)]
pub(super) struct ActiveRequests(Arc<Mutex<HashMap<String, Active>>>);

struct Active {
    id: String,
    version: i32,
    cancellation: CancellationToken,
}

struct RequestGuard {
    requests: ActiveRequests,
    key: String,
    id: String,
    cancellation: CancellationToken,
}

impl Drop for RequestGuard {
    fn drop(&mut self) {
        self.cancellation.cancel();
        let mut active = self.requests.0.lock();
        if active
            .get(&self.key)
            .is_some_and(|request| request.id == self.id)
        {
            active.remove(&self.key);
        }
    }
}

impl ActiveRequests {
    fn begin(&self, key: String, version: i32) -> RequestGuard {
        let id = uuid::Uuid::new_v4().to_string();
        let cancellation = CancellationToken::new();
        let mut active = self.0.lock();
        if active.get(&key).is_some_and(|old| old.version > version) {
            cancellation.cancel();
        } else {
            if let Some(old) = active.remove(&key) {
                old.cancellation.cancel();
            }
            active.insert(
                key.clone(),
                Active {
                    id: id.clone(),
                    version,
                    cancellation: cancellation.clone(),
                },
            );
        }
        RequestGuard {
            requests: self.clone(),
            key,
            id,
            cancellation,
        }
    }
}

pub(super) fn complete(
    registry: TransportRegistry,
    service: TabService,
    model: String,
    headers: HeaderMap,
    body: &[u8],
) -> Result<Response<Body>> {
    let request = connect::decode_stream_request(body, &headers, MAX_REQUEST_BYTES)?;
    respond(registry, service, model, headers, request, None)
}

pub(super) fn predict(
    registry: TransportRegistry,
    service: TabService,
    model: String,
    headers: HeaderMap,
    body: &[u8],
) -> Result<Response<Body>> {
    let request: wire::PredictionRequest =
        connect::decode_stream_request(body, &headers, MAX_REQUEST_BYTES)?;
    let visibility = request.file_visible_ranges;
    let request = wire::CompletionRequest {
        current_file: request.current_file,
        diff_history: request.diff_history,
        linter_errors: request.linter_errors,
        file_diff_histories: request.file_diff_histories,
        context_items: request.context_items,
        workspace_id: request.workspace_id,
        filesync_updates: request.file_sync_updates,
        ..Default::default()
    };
    respond(registry, service, model, headers, request, Some(visibility))
}

fn respond(
    registry: TransportRegistry,
    service: TabService,
    model: String,
    headers: HeaderMap,
    request: wire::CompletionRequest,
    visibility: Option<Vec<wire::FileVisibleRange>>,
) -> Result<Response<Body>> {
    let prediction = visibility.is_some();
    let client = client_id(&headers);
    let file = request
        .current_file
        .as_ref()
        .ok_or_else(|| Error::Protocol("TAB current_file is required".into()))?;
    let Some(snapshot) =
        service
            .context
            .resolve(client.as_deref(), file, &request.filesync_updates)
    else {
        return Ok(wire::missing_file());
    };
    let context = EditContext::new(&request, &snapshot, prediction)?;
    let path = file.relative_workspace_path.clone();
    let key = serde_json::to_string(&(
        client
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
        &file.workspace_root_path,
        &request.workspace_id,
        &path,
        prediction,
    ))?;
    let guard = service.requests.begin(key, snapshot.version);
    let timeout = headers
        .get("connect-timeout-ms")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .map(Duration::from_millis)
        .unwrap_or(Duration::from_secs(15))
        .min(Duration::from_secs(15))
        .saturating_sub(Duration::from_millis(50));
    let call_id = format!("tab-{}", guard.id);
    tracing::debug!(%call_id, %model, prediction, version = snapshot.version, "built-in TAB inference started");
    let stream = async_stream::try_stream! {
        // The guard belongs to the response stream. Closing the editor request
        // drops it and cancels the upstream call, including during generation.
        let guard = guard;
        if !prediction {
            yield connect::encode_message(&wire::CompletionResponse {
                model_info: Some(wire::ModelInfo { is_fused_cursor_prediction_model: true, is_multidiff_model: true }),
                ..Default::default()
            })?;
        }
        let result: Result<Vec<Bytes>> = async {
            let cancellation = guard.cancellation.clone();
            if cancellation.is_cancelled() { return Err(Error::Cancelled) }
            let generated = tokio::select! {
                biased;
                _ = cancellation.cancelled() => return Err(Error::Cancelled),
                result = tokio::time::timeout(timeout, generate(&registry, &model, &call_id, &context.input, cancellation.clone())) => {
                    result.map_err(|_| Error::Provider("TAB generation timed out".into()))??
                }
            };
            if cancellation.is_cancelled() || !service.context.is_current(client.as_deref(), &path, &snapshot) { return Err(Error::Cancelled) }
            let current = registry.store().tab_settings().await?;
            if current.mode != TabMode::Builtin || current.model_id.as_deref() != Some(model.as_str()) { return Err(Error::Cancelled) }
            if let Some(visibility) = &visibility {
                prediction_frames(&context, &generated, &path, visibility)
            } else {
                edit_frames(&context, &generated, &call_id, &path)
            }
        }.await;
        match result {
            Ok(frames) => {
                let mut cancelled = false;
                for frame in frames {
                    if guard.cancellation.is_cancelled() || !service.context.is_current(client.as_deref(), &path, &snapshot) {
                        yield wire::failure(&Error::Cancelled)?;
                        cancelled = true;
                        break;
                    }
                    yield frame;
                }
                if !cancelled { yield connect::encode_end_stream(); }
            }
            Err(error) => yield wire::failure(&error)?,
        }
    };
    let stream: std::pin::Pin<Box<dyn futures_util::Stream<Item = Result<Bytes>> + Send>> =
        Box::pin(stream);
    Ok(wire::response(
        Body::from_stream(stream),
        "application/connect+proto",
    ))
}

async fn generate(
    registry: &TransportRegistry,
    model: &str,
    call_id: &str,
    input: &str,
    cancellation: CancellationToken,
) -> Result<String> {
    let invocation = ModelInvocation {
        call_id: call_id.into(),
        run_id: call_id.into(),
        conversation_id: call_id.into(),
        provider_call_index: 0,
        request: ModelRequest {
            prompt: PromptSpec {
                instructions: include_str!("../../../../prompt/cursor/tab/edit.md").into(),
                tools: Vec::new(),
            },
            model: ModelSpec {
                max_output_tokens: Some(2048),
                ..ModelSpec::new(model)
            },
            history: vec![ProjectedMessage {
                message_id: "tab-context".into(),
                role: Role::User,
                content: ProjectedContent::Parts(vec![ContentPart::Text { text: input.into() }]),
            }],
        },
    };
    let mut stream = registry
        .conversations()
        .dependencies()
        .provider
        .stream(invocation, cancellation);
    let mut output = String::new();
    let mut complete = false;
    while let Some(event) = stream.next().await {
        match event? {
            ModelEvent::TextDelta(text) => {
                if output.len() + text.len() > 64_000 {
                    return Err(Error::Provider(
                        "TAB model output exceeded its limit".into(),
                    ));
                }
                output.push_str(&text);
            }
            ModelEvent::Done(FinishReason::Stop) => complete = true,
            ModelEvent::Done(_) | ModelEvent::ToolCallStart { .. } => {
                return Err(Error::Provider(
                    "TAB model did not finish a text edit".into(),
                ))
            }
            _ => {}
        }
    }
    if !complete {
        return Err(Error::Provider(
            "TAB model stream ended before completion".into(),
        ));
    }
    Ok(output)
}

fn edit_frames(
    context: &EditContext,
    generated: &str,
    call_id: &str,
    path: &str,
) -> Result<Vec<Bytes>> {
    let mut frames = Vec::new();
    if let Some(edit) = context.edit(generated)? {
        frames.push(connect::encode_message(&wire::CompletionResponse {
            range_to_replace: Some(wire::LineRange {
                start_line_number: edit.start_line,
                end_line_number_inclusive: edit.end_line,
            }),
            binding_id: Some(call_id.into()),
            should_remove_leading_eol: Some(true),
            ..Default::default()
        })?);
        // Cursor ignores text in frames carrying range_to_replace or model_info.
        frames.push(connect::encode_message(&wire::CompletionResponse {
            // Cursor's multidiff reader requires this flag and removes one
            // leading LF before reconstructing the line-based replacement.
            text: format!("\n{}", edit.text),
            ..Default::default()
        })?);
        frames.push(connect::encode_message(&wire::CompletionResponse {
            done_edit: Some(true),
            ..Default::default()
        })?);
    }
    if let Some(target) = context.jump(generated, path)? {
        frames.push(connect::encode_message(&wire::CompletionResponse {
            cursor_prediction_target: Some(target),
            binding_id: Some(call_id.into()),
            ..Default::default()
        })?);
    }
    frames.push(connect::encode_message(&wire::CompletionResponse {
        done_stream: Some(true),
        ..Default::default()
    })?);
    Ok(frames)
}

fn prediction_frames(
    context: &EditContext,
    generated: &str,
    path: &str,
    visibility: &[wire::FileVisibleRange],
) -> Result<Vec<Bytes>> {
    use wire::prediction_response::Response as Prediction;
    let mut frames = Vec::new();
    if let Some(line) = context.prediction(generated)? {
        let outside = !visibility
            .iter()
            .filter(|file| file.filename == path)
            .flat_map(|file| &file.visible_ranges)
            .any(|range| {
                line >= range.start_line_number_inclusive && line < range.end_line_number_exclusive
            });
        for response in [
            Prediction::FileName(path.into()),
            Prediction::LineNumber(line),
            Prediction::IsNotInRange(outside),
        ] {
            frames.push(connect::encode_message(&wire::PredictionResponse {
                response: Some(response),
            })?);
        }
    }
    Ok(frames)
}
