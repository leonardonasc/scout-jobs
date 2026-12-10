use serde::Serialize;
use tauri::State;

use crate::app_state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    status: &'static str,
    app_version: &'static str,
    database: &'static str,
    schema_version: i64,
    data_directory: String,
    database_file: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    code: &'static str,
    message: &'static str,
    retryable: bool,
}

#[tauri::command]
pub async fn health(state: State<'_, AppState>) -> Result<HealthResponse, IpcError> {
    let schema_version = sqlx::query_scalar::<_, i64>(
        "SELECT CAST(value AS INTEGER) FROM app_metadata WHERE key = ?",
    )
    .bind("schema_epoch")
    .fetch_one(&state.database)
    .await
    .map_err(|_| IpcError {
        code: "database_unavailable",
        message: "Não foi possível consultar o banco local.",
        retryable: true,
    })?;

    Ok(HealthResponse {
        status: "ok",
        app_version: env!("CARGO_PKG_VERSION"),
        database: "ready",
        schema_version,
        data_directory: state.app_data_dir.to_string_lossy().into_owned(),
        database_file: state.database_path.to_string_lossy().into_owned(),
    })
}
