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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobSource {
    pub public_id: String,
    pub name: String,
    pub url: String,
    pub adapter: String,
    pub status: String,
    pub enabled: bool,
    pub last_attempt_at: Option<i64>,
    pub last_success_at: Option<i64>,
    pub consecutive_failures: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobListItem {
    pub public_id: String,
    pub title: String,
    pub company: Option<String>,
    pub description: Option<String>,
    pub location: Option<String>,
    pub seniority: Option<String>,
    pub workplace: Option<String>,
    pub first_seen_at: i64,
    pub published_at: Option<i64>,
    pub source_names: String,
    pub source_urls: String,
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

#[tauri::command]
pub async fn list_sources(state: State<'_, AppState>) -> Result<Vec<JobSource>, IpcError> {
    sqlx::query_as::<_, (String, String, String, String, i64, String, Option<i64>, Option<i64>, i64)>(
        "SELECT public_id, name, url, adapter, enabled, status, last_attempt_at, last_success_at, consecutive_failures FROM job_sources ORDER BY created_at DESC, id DESC",
    )
    .fetch_all(&state.database)
    .await
    .map(|rows| {
        rows.into_iter()
            .map(|(public_id, name, url, adapter, enabled, status, last_attempt_at, last_success_at, consecutive_failures)| JobSource {
                public_id,
                name,
                url,
                adapter,
                status,
                enabled: enabled == 1,
                last_attempt_at,
                last_success_at,
                consecutive_failures,
            })
            .collect()
    })
    .map_err(|_| database_error())
}

#[tauri::command]
pub async fn add_job_source(
    state: State<'_, AppState>,
    name: String,
    adapter: String,
    board_url: String,
) -> Result<JobSource, IpcError> {
    let name = name.trim();
    let adapter = adapter.trim().to_ascii_lowercase();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(invalid_input("Informe um nome de até 100 caracteres."));
    }
    let (_, _, board_url) =
        crate::collection_commands::canonical_board_url(&adapter, board_url.trim())
            .map_err(invalid_input)?;

    crate::bootstrap::ensure_growth_room(&state.app_data_dir, 64 * 1024)
        .await
        .map_err(|_| IpcError {
            code: "insufficient_space",
            message: "A cota local ou o espaço livre não comporta esta operação.",
            retryable: false,
        })?;

    let _writer = state.writer.lock().await;
    let mut transaction = state.database.begin().await.map_err(|_| database_error())?;
    let inserted = sqlx::query(
        "INSERT INTO job_sources (name, url, adapter, status, created_at, updated_at) VALUES (?, ?, ?, 'draft', ?, ?)",
    )
    .bind(name)
    .bind(&board_url)
    .bind(&adapter)
    .bind(now_millis())
    .bind(now_millis())
    .execute(&mut *transaction)
    .await
    .map_err(|_| database_error())?;
    sqlx::query(
        "INSERT INTO source_configs (source_id, schema_version, config_json) VALUES (?, 1, '{}')",
    )
    .bind(inserted.last_insert_rowid())
    .execute(&mut *transaction)
    .await
    .map_err(|_| database_error())?;
    transaction.commit().await.map_err(|_| database_error())?;

    Ok(JobSource {
        public_id: sqlx::query_scalar("SELECT public_id FROM job_sources WHERE id = ?")
            .bind(inserted.last_insert_rowid())
            .fetch_one(&state.database)
            .await
            .map_err(|_| database_error())?,
        name: name.to_owned(),
        url: board_url,
        adapter,
        status: "draft".into(),
        enabled: false,
        last_attempt_at: None,
        last_success_at: None,
        consecutive_failures: 0,
    })
}

#[tauri::command]
pub async fn list_jobs(
    state: State<'_, AppState>,
    query: Option<String>,
    offset: Option<i64>,
    seniority: Option<String>,
    workplace: Option<String>,
    location: Option<String>,
) -> Result<Vec<JobListItem>, IpcError> {
    let query = query
        .unwrap_or_default()
        .trim()
        .chars()
        .take(100)
        .collect::<String>()
        .to_lowercase();
    let offset = offset.unwrap_or(0).clamp(0, i64::MAX - 100);
    let seniority = normalize_job_filter(
        seniority,
        &["internship", "junior", "mid", "senior", "lead", "unknown"],
    )?;
    let workplace = normalize_job_filter(workplace, &["remote", "hybrid", "onsite", "unknown"])?;
    let location = location
        .unwrap_or_default()
        .trim()
        .chars()
        .take(100)
        .collect::<String>()
        .to_lowercase();
    let rows = sqlx::query_as::<_, (String, String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, i64, Option<i64>, String, String)>(
        "SELECT j.public_id, j.title, c.name, j.description_plain, j.location_text, j.seniority, j.workplace, j.first_seen_at, j.published_at, COALESCE(group_concat(DISTINCT s.name), ''), COALESCE(group_concat(DISTINCT e.original_url), '') FROM jobs j LEFT JOIN companies c ON c.id = j.company_id LEFT JOIN job_source_entries e ON e.job_id = j.id LEFT JOIN job_sources s ON s.id = e.source_id WHERE (? = '' OR instr(lower(j.title || ' ' || COALESCE(c.name, '') || ' ' || COALESCE(j.description_plain, '')), ?) > 0) AND (? IS NULL OR (? = 'unknown' AND j.seniority IS NULL) OR j.seniority = ?) AND (? IS NULL OR (? = 'unknown' AND j.workplace IS NULL) OR j.workplace = ?) AND (? = '' OR instr(lower(COALESCE(j.location_text, '')), ?) > 0) GROUP BY j.id ORDER BY j.first_seen_at DESC, j.id DESC LIMIT 50 OFFSET ?",
    )
    .bind(&query)
    .bind(&query)
    .bind(&seniority)
    .bind(&seniority)
    .bind(&seniority)
    .bind(&workplace)
    .bind(&workplace)
    .bind(&workplace)
    .bind(&location)
    .bind(&location)
    .bind(offset)
    .fetch_all(&state.database)
    .await
    .map_err(|_| database_error())?;

    Ok(rows
        .into_iter()
        .map(|row| JobListItem {
            public_id: row.0,
            title: row.1,
            company: row.2,
            description: row.3,
            location: row.4,
            seniority: row.5,
            workplace: row.6,
            first_seen_at: row.7,
            published_at: row.8,
            source_names: row.9,
            source_urls: row.10,
        })
        .collect())
}

fn normalize_job_filter(
    value: Option<String>,
    allowed: &[&str],
) -> Result<Option<String>, IpcError> {
    let Some(value) = value.filter(|value| !value.trim().is_empty()) else {
        return Ok(None);
    };
    let value = value.trim().to_ascii_lowercase();
    if !allowed.contains(&value.as_str()) {
        return Err(invalid_input("Filtro de vaga inválido."));
    }
    Ok(Some(value))
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

fn invalid_input(message: &'static str) -> IpcError {
    IpcError {
        code: "invalid_input",
        message,
        retryable: false,
    }
}

fn database_error() -> IpcError {
    IpcError {
        code: "database_error",
        message: "Não foi possível concluir a operação no banco local.",
        retryable: true,
    }
}
