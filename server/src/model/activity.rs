//! Read-only snapshots for the live BYOK activity dashboard.
use super::CallModel;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ActivitySnapshot {
    pub sampled_at_ms: i64,
    pub window_start_ms: i64,
    pub running: i64,
    pub requests_last_minute: i64,
    pub completed: i64,
    pub failed: i64,
    pub output_tokens: i64,
    pub buckets: Vec<ActivityBucket>,
    pub models: Vec<ActivityModel>,
    pub recent_calls: Vec<ActivityCall>,
}

#[derive(Debug, Serialize)]
pub struct ActivityBucket {
    pub start_ms: i64,
    pub requests: i64,
}

#[derive(Debug, Serialize)]
pub struct ActivityModel {
    #[serde(flatten)]
    pub model: CallModel,
    pub running: i64,
    pub requests: i64,
}

#[derive(Debug, Serialize)]
pub struct ActivityCall {
    pub call_id: String,
    #[serde(flatten)]
    pub model: CallModel,
    pub status: String,
    pub created_at_ms: i64,
    pub duration_ms: Option<i64>,
    pub output_tokens: Option<i64>,
}
