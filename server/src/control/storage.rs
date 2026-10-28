//! Exposes data-root configuration without moving live database files.
use std::path::PathBuf;

use axum::{extract::State, Json};
use serde::Deserialize;

use crate::{config::storage, Error, Result};

use super::ControlService;

pub async fn get_location(
    State(_service): State<ControlService>,
) -> Result<Json<storage::StorageLocation>> {
    // Filesystem access is isolated from the async request executor.
    tokio::task::spawn_blocking(storage::storage_location)
        .await
        .map_err(|error| Error::Config(format!("read storage location: {error}")))?
        .map(Json)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocationInput {
    path: PathBuf,
}

pub async fn set_location(
    State(_service): State<ControlService>,
    Json(input): Json<LocationInput>,
) -> Result<Json<storage::StorageLocation>> {
    tokio::task::spawn_blocking(move || storage::set_storage_location(&input.path))
        .await
        .map_err(|error| Error::Config(format!("save storage location: {error}")))?
        .map(Json)
}
