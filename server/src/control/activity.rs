//! Live activity HTTP endpoint.
use super::ControlService;
use crate::{model::ActivitySnapshot, Result};
use axum::{extract::State, Json};

pub async fn get(State(service): State<ControlService>) -> Result<Json<ActivitySnapshot>> {
    Ok(Json(service.activity().await?))
}
