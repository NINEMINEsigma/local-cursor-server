//! Advertises implemented Tab capabilities and handles file synchronization.
use super::{
    context::{client_id, MAX_FILE_BYTES},
    protocol::{self as wire, unary},
    TabService,
};
use crate::{cursor::protocol::connect, Error, Result};
use axum::{
    body::Body,
    http::{HeaderMap, Response},
};

pub fn handle(
    service: &TabService,
    method: &str,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<Response<Body>> {
    Ok(match method {
        "CppConfig" => unary(&wire::CppConfig {
            above_radius: Some(40),
            below_radius: Some(40),
            is_on: Some(true),
            is_ghost_text: Some(true),
            should_let_user_enable_cpp_even_if_not_pro: Some(true),
            global_debounce_duration_millis: 150,
            client_debounce_duration_millis: 150,
            use_whitespace_diff_history: true,
            check_filesync_hash_percent: 1.0,
            include_unchanged_lines: true,
            is_fused_cursor_prediction_model: true,
            ..Default::default()
        }),
        // This is a client-facing capability name. The model is selected only
        // in the BYOK settings, never overridden by Cursor's model_name field.
        "AvailableModels" => unary(&wire::AvailableModels {
            models: vec!["cursor-byok-tab".into()],
            default_model: Some("cursor-byok-tab".into()),
        }),
        "FSIsEnabledForUser" => unary(&wire::Enabled { enabled: true }),
        "FSConfig" => unary(&wire::FsConfig {
            check_filesync_hash_percent: 1.0,
            max_recent_updates_stored: Some(100),
            max_model_version_cache_size: Some(3),
            max_file_size_to_sync_bytes: Some(MAX_FILE_BYTES as i32),
            successive_syncs_required_for_reliance: Some(3),
            last_n_updates_to_send: Some(20),
            file_sync_status_ttl_ms: Some(60_000),
            sync_debounce_ms: Some(100),
        }),
        "FSUploadFile" => {
            let request = connect::decode_unary::<wire::UploadFile>(body)?;
            let error =
                client_id(headers).map_or(1, |client| service.context.upload(&client, request));
            unary(&wire::SyncResult { error })
        }
        "FSSyncFile" => {
            let request = connect::decode_unary::<wire::SyncFile>(body)?;
            let error =
                client_id(headers).map_or(1, |client| service.context.sync(&client, request));
            unary(&wire::SyncResult { error })
        }
        // Each inference consumes the histories in its own request. We do not
        // advertise the independent telemetry-based edit history upload service.
        "CppEditHistoryStatus" => unary(&wire::HistoryStatus {
            on: false,
            only_if_explicit: true,
        }),
        "CppAppend" | "CppEditHistoryAppend" => unary(&wire::Success { success: false }),
        "RefreshTabContext" => {
            let _request = connect::decode_unary::<wire::RefreshContext>(body)?;
            // No server-side retrieval results; request-provided files and
            // histories are consumed directly by the inference path.
            unary(&wire::Empty {})
        }
        "GetCppEditClassification" => unary(&wire::Classification {
            should_noop: Some(false),
        }),
        "RecordCppFate" | "ReportAiCodeChangeMetrics" | "WriteGitBranchName" => {
            unary(&wire::Empty {})
        }
        _ => {
            return Err(Error::Protocol(format!(
                "unsupported built-in TAB method: {method}"
            )))
        }
    })
}
