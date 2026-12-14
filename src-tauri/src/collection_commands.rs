use std::{collections::HashSet, time::Duration};

use reqwest::Url;
use serde::Serialize;
use sqlx::SqlitePool;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    app_state::AppState,
    bootstrap::ensure_growth_room,
    collectors::{fetch_public_source, filter_job, CollectionResult, SourceAdapter, SourceFilter},
    http_client::SafeHttpClient,
    pipeline::{persist_collection, ScanCounts},
};

const RUN_RESERVE_BYTES: u64 = 64 * 1024;
const COLLECTION_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationPreview {
    pub run_id: String,
    pub complete: bool,
    pub received_count: usize,
    pub matching_count: usize,
    pub sample_titles: Vec<String>,
    pub warning: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionSummary {
    pub run_id: String,
    pub state: String,
    pub complete: bool,
    pub counts: ScanCounts,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanHistoryItem {
    pub run_id: String,
    pub source_name: String,
    pub state: String,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub complete: bool,
    pub pages_scanned: i64,
    pub counts_json: String,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub trigger: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobDetail {
    pub public_id: String,
    pub title: String,
    pub company: Option<String>,
    pub description: Option<String>,
    pub location: Option<String>,
    pub seniority: Option<String>,
    pub workplace: Option<String>,
    pub employment_type: Option<String>,
    pub country_code: Option<String>,
    pub first_seen_at: i64,
    pub last_seen_at: i64,
    pub published_at: Option<i64>,
    pub sources: Vec<JobOrigin>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobOrigin {
    pub source_name: String,
    pub url: String,
    pub first_seen_at: i64,
    pub last_seen_at: i64,
}

#[derive(Debug, sqlx::FromRow)]
struct SourceRecord {
    id: i64,
    public_id: String,
    url: String,
    adapter: String,
    status: String,
    enabled: i64,
    next_run_at: Option<i64>,
    scope_revision: i64,
    policy_reviewed_at: Option<i64>,
    config_json: String,
}

#[derive(Debug, serde::Deserialize)]
struct GreenhouseConfig {
    #[serde(default)]
    filters: Option<SourceFilter>,
}

#[tauri::command]
pub async fn save_source_filters(
    state: State<'_, AppState>,
    public_id: String,
    desired_roles: Vec<String>,
    seniorities: Vec<String>,
    region: String,
    remote_brazil: bool,
) -> Result<(), IpcError> {
    let desired_roles = normalize_list(desired_roles, 10, 80)?;
    let seniorities = normalize_seniority_filters(seniorities)?;
    let region = region.trim().chars().take(100).collect::<String>();
    if desired_roles.is_empty() {
        return Err(IpcError::invalid(
            "Adicione ao menos um cargo desejado antes de testar a fonte.",
        ));
    }
    let filter = SourceFilter {
        desired_roles,
        seniorities,
        region,
        remote_brazil,
    };
    let config = serde_json::json!({"filters": filter});
    ensure_growth_room(&state.app_data_dir, RUN_RESERVE_BYTES)
        .await
        .map_err(|_| IpcError::storage())?;
    let source_id: Option<i64> =
        sqlx::query_scalar("SELECT id FROM job_sources WHERE public_id = ?")
            .bind(&public_id)
            .fetch_optional(&state.database)
            .await
            .map_err(|_| IpcError::database())?;
    let source_id = source_id.ok_or_else(IpcError::not_found)?;
    let _lease = SourceLease::acquire(&state, source_id)?;
    let _writer = state.writer.lock().await;
    let mut tx = state
        .database
        .begin()
        .await
        .map_err(|_| IpcError::database())?;
    sqlx::query("UPDATE source_configs SET config_json = ? WHERE source_id = ?")
        .bind(config.to_string())
        .bind(source_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| IpcError::database())?;
    sqlx::query("UPDATE source_configs SET policy_reviewed_at = NULL WHERE source_id = ?")
        .bind(source_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| IpcError::database())?;
    sqlx::query("UPDATE job_sources SET status = 'draft', enabled = 0, scope_revision = scope_revision + 1, updated_at = ? WHERE id = ?")
        .bind(now_millis()).bind(source_id).execute(&mut *tx).await.map_err(|_| IpcError::database())?;
    tx.commit().await.map_err(|_| IpcError::database())?;
    Ok(())
}

fn normalize_seniority_filters(values: Vec<String>) -> Result<Vec<String>, IpcError> {
    const ALLOWED: &[&str] = &[
        "internship",
        "trainee",
        "junior",
        "mid",
        "senior",
        "lead",
        "unknown",
    ];
    let values = normalize_list(values, ALLOWED.len(), 32)?;
    if values
        .iter()
        .any(|value| !ALLOWED.contains(&value.to_ascii_lowercase().as_str()))
    {
        return Err(IpcError::invalid(
            "A lista contém uma senioridade desconhecida.",
        ));
    }
    Ok(values
        .into_iter()
        .map(|value| value.to_ascii_lowercase())
        .collect())
}

#[tauri::command]
pub async fn get_source_filters(
    state: State<'_, AppState>,
    public_id: String,
) -> Result<SourceFilter, IpcError> {
    let source = load_source(&state.database, &public_id).await?;
    source_filter(&source)
}

#[tauri::command]
pub async fn deactivate_source(
    state: State<'_, AppState>,
    public_id: String,
) -> Result<(), IpcError> {
    let source_id = source_id_by_public_id(&state.database, &public_id).await?;
    let _lease = SourceLease::acquire(&state, source_id)?;
    let _writer = state.writer.lock().await;
    let mut tx = state
        .database
        .begin()
        .await
        .map_err(|_| IpcError::database())?;
    sqlx::query("UPDATE job_sources SET enabled = 0, status = 'paused', pause_reason = 'manual', updated_at = ? WHERE id = ?")
        .bind(now_millis())
        .bind(source_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| IpcError::database())?;
    tx.commit().await.map_err(|_| IpcError::database())
}

#[tauri::command]
pub async fn validate_source(
    app: AppHandle,
    state: State<'_, AppState>,
    public_id: String,
    confirm_access: bool,
) -> Result<ValidationPreview, IpcError> {
    if !confirm_access {
        return Err(IpcError::invalid(
            "Confirme que você tem autorização e revisou as condições de acesso deste board.",
        ));
    }
    let source_id = source_id_by_public_id(&state.database, &public_id).await?;
    let _lease = SourceLease::acquire(&state, source_id)?;
    let source = load_source(&state.database, &public_id).await?;
    let (adapter, board_slug) = source_identity(&source)?;
    let filter = source_filter(&source)?;
    let _domain_permit = state
        .public_boards_domain
        .acquire()
        .await
        .map_err(|_| IpcError::busy())?;
    ensure_domain_cooldown_elapsed(&state.database, &source, adapter).await?;
    ensure_growth_room(&state.app_data_dir, RUN_RESERVE_BYTES)
        .await
        .map_err(|_| IpcError::storage())?;
    let run = begin_scan(&state.database, &source, "manual").await?;
    sqlx::query("UPDATE source_configs SET policy_reviewed_at = ? WHERE source_id = ?")
        .bind(now_millis())
        .bind(source.id)
        .execute(&state.database)
        .await
        .map_err(|_| IpcError::database())?;

    let fetched = fetch_with_timeout(adapter, &board_slug, &filter.desired_roles).await;
    match fetched {
        Ok(collection) => {
            let matching = collection
                .jobs
                .iter()
                .filter(|job| filter_job((*job).clone(), &filter).is_some())
                .collect::<Vec<_>>();
            let state_value = if collection.complete {
                "succeeded"
            } else {
                "partial"
            };
            let counts = serde_json::json!({"received":collection.jobs.len(),"matching":matching.len(),"mode":"validation"}).to_string();
            finish_scan(
                &state.database,
                &source,
                &run,
                ScanOutcome {
                    state: state_value,
                    complete: collection.complete,
                    pages: collection.pages_scanned,
                    counts_json: &counts,
                    validation: true,
                },
            )
            .await?;
            emit_updated(&app, &source.public_id, &run.public_id);
            Ok(ValidationPreview {
                run_id: run.public_id,
                complete: collection.complete,
                received_count: collection.jobs.len(),
                matching_count: matching.len(),
                sample_titles: matching
                    .iter()
                    .take(5)
                    .map(|job| job.title.clone())
                    .collect(),
                warning: if collection.complete {
                    None
                } else {
                    Some(
                        "A fonte retornou uma lista parcial; a amostra não habilita a fonte."
                            .into(),
                    )
                },
            })
        }
        Err(error) => {
            fail_scan(&state.database, &source, &run, &error).await?;
            Err(IpcError::collector(&error))
        }
    }
}

#[tauri::command]
pub async fn activate_source(
    state: State<'_, AppState>,
    public_id: String,
) -> Result<(), IpcError> {
    let source_id = source_id_by_public_id(&state.database, &public_id).await?;
    let _lease = SourceLease::acquire(&state, source_id)?;
    let _writer = state.writer.lock().await;
    let source = load_source(&state.database, &public_id).await?;
    if source.status != "ready" || source.policy_reviewed_at.is_none() {
        return Err(IpcError::invalid(
            "Valide a amostra autorizada antes de ativar a fonte.",
        ));
    }
    ensure_growth_room(&state.app_data_dir, RUN_RESERVE_BYTES)
        .await
        .map_err(|_| IpcError::storage())?;
    sqlx::query(
        "UPDATE job_sources SET status = 'active', enabled = 1, updated_at = ? WHERE id = ?",
    )
    .bind(now_millis())
    .bind(source.id)
    .execute(&state.database)
    .await
    .map_err(|_| IpcError::database())?;
    Ok(())
}

#[tauri::command]
pub async fn collect_source(
    app: AppHandle,
    state: State<'_, AppState>,
    public_id: String,
) -> Result<CollectionSummary, IpcError> {
    run_collection(&app, &state, &public_id, "manual").await
}

/// Uma coleta completa de uma fonte, usada pelo botão e pelo agendador.
/// `trigger` é `manual`, `startup` ou `scheduled`.
pub(crate) async fn run_collection(
    app: &AppHandle,
    state: &AppState,
    public_id: &str,
    trigger: &'static str,
) -> Result<CollectionSummary, IpcError> {
    let source_id = source_id_by_public_id(&state.database, public_id).await?;
    let _lease = SourceLease::acquire(state, source_id)?;
    let source = load_source(&state.database, public_id).await?;
    let (adapter, board_slug) = source_identity(&source)?;
    if source.status != "active" || source.enabled != 1 || source.policy_reviewed_at.is_none() {
        return Err(IpcError::invalid(
            "A fonte precisa estar validada e ativada antes da coleta manual.",
        ));
    }
    let filter = source_filter(&source)?;
    let _domain_permit = state
        .public_boards_domain
        .acquire()
        .await
        .map_err(|_| IpcError::busy())?;
    ensure_domain_cooldown_elapsed(&state.database, &source, adapter).await?;
    ensure_growth_room(&state.app_data_dir, RUN_RESERVE_BYTES)
        .await
        .map_err(|_| IpcError::storage())?;
    let run = begin_scan(&state.database, &source, trigger).await?;
    let collection = match fetch_with_timeout(adapter, &board_slug, &filter.desired_roles).await {
        Ok(collection) => collection,
        Err(error) => {
            fail_scan(&state.database, &source, &run, &error).await?;
            emit_updated(app, &source.public_id, &run.public_id);
            return Err(IpcError::collector(&error));
        }
    };
    let estimated_growth =
        estimate_collection_growth(&collection).saturating_add(RUN_RESERVE_BYTES);
    if ensure_growth_room(&state.app_data_dir, estimated_growth)
        .await
        .is_err()
    {
        let error = crate::collectors::CollectorError::StorageUnavailable;
        let _ = fail_scan(&state.database, &source, &run, &error).await;
        emit_updated(app, &source.public_id, &run.public_id);
        return Err(IpcError::storage());
    }
    let counts = match persist_scan(state, &source, &run, &collection, &filter).await {
        Ok(counts) => counts,
        Err(error) => {
            let failure = crate::collectors::CollectorError::PersistenceFailure;
            let _ = fail_scan(&state.database, &source, &run, &failure).await;
            emit_updated(app, &source.public_id, &run.public_id);
            return Err(error);
        }
    };
    let state_value = if collection.complete {
        "succeeded"
    } else {
        "partial"
    };
    // Vagas novas ou alteradas já saem com compatibilidade calculada.
    let _ = crate::matching::store::refresh_matches(state).await;
    let _ = app.emit(
        "jobs:changed",
        serde_json::json!({"sourceId":source.public_id,"runId":run.public_id}),
    );
    let _ = app.emit(
        "scan:updated",
        serde_json::json!({"runId":run.public_id,"state":state_value}),
    );
    Ok(CollectionSummary {
        run_id: run.public_id,
        state: state_value.into(),
        complete: collection.complete,
        counts,
    })
}

#[tauri::command]
pub async fn list_scan_history(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<ScanHistoryItem>, IpcError> {
    let limit = limit.unwrap_or(20).clamp(1, 100);
    sqlx::query_as::<_, (String, String, String, i64, Option<i64>, i64, i64, String, Option<String>, Option<String>, String)>(
        "SELECT r.public_id, s.name, sr.state, sr.started_at, sr.finished_at, sr.complete, sr.pages_scanned, sr.counts_json, e.code, e.sanitized_message, r.trigger FROM scan_source_runs sr JOIN scan_runs r ON r.id = sr.scan_run_id JOIN job_sources s ON s.id = sr.source_id LEFT JOIN scan_errors e ON e.source_run_id = sr.id ORDER BY sr.started_at DESC, sr.id DESC LIMIT ?",
    ).bind(limit).fetch_all(&state.database).await.map(|rows| rows.into_iter().map(|r| ScanHistoryItem { run_id:r.0, source_name:r.1, state:r.2, started_at:r.3, finished_at:r.4, complete:r.5 == 1, pages_scanned:r.6, counts_json:r.7, error_code:r.8, error_message:r.9, trigger:r.10 }).collect()).map_err(|_| IpcError::database())
}

#[tauri::command]
pub async fn get_job(state: State<'_, AppState>, public_id: String) -> Result<JobDetail, IpcError> {
    let row = sqlx::query_as::<_, (i64, String, Option<String>, String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, i64, i64, Option<i64>)>(
        "SELECT j.id, j.public_id, c.name, j.title, j.description_plain, j.location_text, j.seniority, j.workplace, j.employment_type, j.country_code, j.first_seen_at, j.last_seen_at, j.published_at FROM jobs j LEFT JOIN companies c ON c.id = j.company_id WHERE j.public_id = ?",
    ).bind(&public_id).fetch_optional(&state.database).await.map_err(|_| IpcError::database())?.ok_or_else(IpcError::not_found)?;
    let origins = sqlx::query_as::<_, (String, String, i64, i64)>(
        "SELECT s.name, e.original_url, e.first_seen_at, e.last_seen_at FROM job_source_entries e JOIN job_sources s ON s.id = e.source_id WHERE e.job_id = ?
         UNION ALL SELECT 'Importada manualmente', COALESCE(m.url, ''), m.imported_at, m.imported_at FROM manual_job_entries m WHERE m.job_id = ? ORDER BY 3",
    ).bind(row.0).bind(row.0).fetch_all(&state.database).await.map_err(|_| IpcError::database())?;
    Ok(JobDetail {
        public_id: row.1,
        company: row.2,
        title: row.3,
        description: row.4,
        location: row.5,
        seniority: row.6,
        workplace: row.7,
        employment_type: row.8,
        country_code: row.9,
        first_seen_at: row.10,
        last_seen_at: row.11,
        published_at: row.12,
        sources: origins
            .into_iter()
            .map(|r| JobOrigin {
                source_name: r.0,
                url: r.1,
                first_seen_at: r.2,
                last_seen_at: r.3,
            })
            .collect(),
    })
}

#[tauri::command]
pub async fn open_job_url(
    app: AppHandle,
    state: State<'_, AppState>,
    public_id: String,
) -> Result<(), IpcError> {
    let value: Option<String> = sqlx::query_scalar(
        "SELECT url FROM (SELECT e.original_url AS url, 0 AS rank, e.id AS ord FROM jobs j JOIN job_source_entries e ON e.job_id = j.id WHERE j.public_id = ?1
         UNION ALL SELECT m.url, 1, 0 FROM jobs j JOIN manual_job_entries m ON m.job_id = j.id WHERE j.public_id = ?1 AND m.url IS NOT NULL) ORDER BY rank, ord LIMIT 1",
    )
    .bind(public_id)
    .fetch_optional(&state.database)
    .await
    .map_err(|_| IpcError::database())?;
    let value = value.ok_or_else(IpcError::not_found)?;
    let url = Url::parse(&value).map_err(|_| IpcError::invalid("O link da vaga não é válido."))?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some_and(|port| !matches!(port, 80 | 443))
    {
        return Err(IpcError::invalid(
            "O link da vaga foi bloqueado por segurança.",
        ));
    }
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|_| IpcError::invalid("Não foi possível abrir o link no navegador padrão."))
}

struct ScanRef {
    id: i64,
    source_run_id: i64,
    public_id: String,
}

struct SourceLease<'a> {
    active: &'a std::sync::Mutex<HashSet<i64>>,
    source_id: i64,
}

impl<'a> SourceLease<'a> {
    fn acquire(state: &'a AppState, source_id: i64) -> Result<Self, IpcError> {
        let mut active = state
            .collecting_sources
            .lock()
            .map_err(|_| IpcError::busy())?;
        if !active.insert(source_id) {
            return Err(IpcError::busy());
        }
        Ok(Self {
            active: &state.collecting_sources,
            source_id,
        })
    }
}

impl Drop for SourceLease<'_> {
    fn drop(&mut self) {
        if let Ok(mut active) = self.active.lock() {
            active.remove(&self.source_id);
        }
    }
}

async fn load_source(pool: &SqlitePool, public_id: &str) -> Result<SourceRecord, IpcError> {
    sqlx::query_as::<_, SourceRecord>(
        "SELECT s.id, s.public_id, s.url, s.adapter, s.status, s.enabled, s.next_run_at, s.scope_revision, c.policy_reviewed_at, c.config_json FROM job_sources s JOIN source_configs c ON c.source_id = s.id WHERE s.public_id = ?",
    ).bind(public_id).fetch_optional(pool).await.map_err(|_| IpcError::database())?.ok_or_else(IpcError::not_found)
}

async fn source_id_by_public_id(pool: &SqlitePool, public_id: &str) -> Result<i64, IpcError> {
    sqlx::query_scalar("SELECT id FROM job_sources WHERE public_id = ?")
        .bind(public_id)
        .fetch_optional(pool)
        .await
        .map_err(|_| IpcError::database())?
        .ok_or_else(IpcError::not_found)
}

fn source_filter(source: &SourceRecord) -> Result<SourceFilter, IpcError> {
    let config: GreenhouseConfig = serde_json::from_str(&source.config_json)
        .map_err(|_| IpcError::invalid("A configuração salva da fonte está inválida."))?;
    let filter = config.filters.ok_or_else(|| {
        IpcError::invalid("Configure os cargos e preferências antes de validar a fonte.")
    })?;
    if filter.desired_roles.is_empty() {
        return Err(IpcError::invalid("Adicione ao menos um cargo desejado."));
    }
    Ok(filter)
}

pub(crate) fn canonical_board_url(
    adapter: &str,
    value: &str,
) -> Result<(SourceAdapter, String, String), &'static str> {
    if let Some(source) = crate::collectors_api::api_source(adapter) {
        let expected = crate::collectors_api::canonical_url(source);
        if value.trim_end_matches('/') != expected {
            return Err("Use o endereço oficial da API pública.");
        }
        return Ok((
            SourceAdapter::Api(source),
            String::new(),
            expected.to_owned(),
        ));
    }
    let url = Url::parse(value).map_err(|_| "URL do board inválida.")?;
    let segments = url
        .path_segments()
        .ok_or("URL do board inválida.")?
        .collect::<Vec<_>>();
    let segments = segments
        .into_iter()
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>();
    let (source_adapter, allowed_hosts): (SourceAdapter, &[&str]) = match adapter {
        "greenhouse" => (
            SourceAdapter::Greenhouse,
            &["boards.greenhouse.io", "job-boards.greenhouse.io"],
        ),
        "lever" => (
            SourceAdapter::Lever {
                eu: url.host_str() == Some("jobs.eu.lever.co"),
            },
            &["jobs.lever.co", "jobs.eu.lever.co"],
        ),
        "ashby" => (SourceAdapter::Ashby, &["jobs.ashbyhq.com"]),
        "gupy" => {
            let slug = url
                .host_str()
                .and_then(|host| host.strip_suffix(".gupy.io"))
                .unwrap_or_default();
            if url.scheme() != "https"
                || !segments.is_empty()
                || url.port().is_some()
                || url.query().is_some()
                || url.fragment().is_some()
                || !url.username().is_empty()
                || url.password().is_some()
                || !crate::collectors_gupy::is_known_company(slug)
            {
                return Err("Use a página de uma empresa do catálogo da Gupy.");
            }
            return Ok((
                SourceAdapter::Gupy,
                slug.to_owned(),
                crate::collectors_gupy::canonical_url(slug),
            ));
        }
        _ => return Err("Adapter de vagas inválido."),
    };
    let token = segments.first().copied().unwrap_or_default();
    if url.scheme() != "https"
        || !url
            .host_str()
            .is_some_and(|host| allowed_hosts.contains(&host))
        || url.port().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || segments.len() != 1
        || token.is_empty()
        || token.len() > 100
        || !token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err("Use a URL HTTPS raiz do board público compatível com o adapter.");
    }
    let host = url.host_str().ok_or("URL do board inválida.")?;
    let host = if adapter == "greenhouse" {
        "boards.greenhouse.io"
    } else {
        host
    };
    Ok((
        source_adapter,
        token.to_owned(),
        format!("https://{host}/{token}"),
    ))
}

#[cfg(test)]
mod board_url_tests {
    use super::*;

    #[test]
    fn board_urls_accept_current_aliases_and_trailing_slashes() {
        let (adapter, slug, canonical) =
            canonical_board_url("greenhouse", "https://job-boards.greenhouse.io/vtex/")
                .expect("Greenhouse current host");
        assert_eq!(adapter, SourceAdapter::Greenhouse);
        assert_eq!(slug, "vtex");
        assert_eq!(canonical, "https://boards.greenhouse.io/vtex");

        let (adapter, slug, canonical) =
            canonical_board_url("lever", "https://jobs.eu.lever.co/example/")
                .expect("Lever EU host");
        assert_eq!(adapter, SourceAdapter::Lever { eu: true });
        assert_eq!(slug, "example");
        assert_eq!(canonical, "https://jobs.eu.lever.co/example");
    }

    #[test]
    fn board_urls_still_reject_untrusted_hosts_and_non_root_paths() {
        assert!(canonical_board_url("greenhouse", "https://evil.example/vtex").is_err());
        assert!(
            canonical_board_url("greenhouse", "https://boards.greenhouse.io/vtex/jobs").is_err()
        );
        assert!(canonical_board_url("lever", "http://jobs.eu.lever.co/example").is_err());
    }

    #[tokio::test]
    async fn host_cooldown_applies_to_sibling_boards_and_survives_reopen() {
        let directory = tempfile::tempdir().expect("temporary test directory");
        let path = directory.path().join("cooldown.db");
        let options = || {
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true)
        };
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options())
            .await
            .expect("open temporary database");
        sqlx::query(
            "CREATE TABLE job_sources (id INTEGER PRIMARY KEY, adapter TEXT NOT NULL, url TEXT NOT NULL, next_run_at INTEGER)",
        )
        .execute(&pool)
        .await
        .expect("create minimal sources table");
        let cooldown_until = now_millis() + 60_000;
        sqlx::query("INSERT INTO job_sources (id, adapter, url, next_run_at) VALUES (1, 'greenhouse', 'https://boards.greenhouse.io/first', ?), (2, 'greenhouse', 'https://boards.greenhouse.io/second', NULL), (3, 'lever', 'https://jobs.eu.lever.co/other', NULL)")
            .bind(cooldown_until)
            .execute(&pool)
            .await
            .expect("insert separate boards");
        let sibling = SourceRecord {
            id: 2,
            public_id: "second".into(),
            url: "https://boards.greenhouse.io/second".into(),
            adapter: "greenhouse".into(),
            status: "active".into(),
            enabled: 1,
            next_run_at: None,
            scope_revision: 1,
            policy_reviewed_at: Some(1),
            config_json: "{}".into(),
        };
        let blocked = ensure_domain_cooldown_elapsed(&pool, &sibling, SourceAdapter::Greenhouse)
            .await
            .expect_err("sibling board shares Greenhouse host cooldown");
        assert_eq!(blocked.code, "source_cooldown");
        pool.close().await;

        let reopened = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options())
            .await
            .expect("reopen temporary database");
        assert!(
            ensure_domain_cooldown_elapsed(&reopened, &sibling, SourceAdapter::Greenhouse)
                .await
                .is_err()
        );
        assert!(ensure_domain_cooldown_elapsed(
            &reopened,
            &sibling,
            SourceAdapter::Lever { eu: true }
        )
        .await
        .is_ok());
    }
}

fn source_identity(source: &SourceRecord) -> Result<(SourceAdapter, String), IpcError> {
    let (adapter, slug, _) =
        canonical_board_url(&source.adapter, &source.url).map_err(IpcError::invalid)?;
    Ok((adapter, slug))
}

async fn fetch_with_timeout(
    adapter: SourceAdapter,
    board_slug: &str,
    roles: &[String],
) -> Result<CollectionResult, crate::collectors::CollectorError> {
    // Gupy: uma empresa por vez; a espera pela vez não conta no tempo limite.
    let _gupy_turn = if adapter == SourceAdapter::Gupy {
        Some(crate::collectors_gupy::GUPY_LOCK.lock().await)
    } else {
        None
    };
    match tokio::time::timeout(COLLECTION_TIMEOUT, async {
        let client = if adapter == SourceAdapter::Gupy {
            SafeHttpClient::for_gupy(board_slug).await
        } else {
            SafeHttpClient::for_api_host(adapter.api_host()).await
        }
        .map_err(crate::http_client::map_http_error)?;
        fetch_public_source(adapter, board_slug, roles, &client).await
    })
    .await
    {
        Ok(result) => result,
        Err(_) => Err(crate::collectors::CollectorError::NetworkFailure),
    }
}

async fn begin_scan(
    pool: &SqlitePool,
    source: &SourceRecord,
    trigger: &str,
) -> Result<ScanRef, IpcError> {
    let mut transaction = pool.begin().await.map_err(|_| IpcError::database())?;
    let now = now_millis();
    let run_id: i64 = sqlx::query_scalar(
        "INSERT INTO scan_runs (trigger, state, started_at) VALUES (?, 'running', ?) RETURNING id",
    )
    .bind(trigger)
    .bind(now)
    .fetch_one(&mut *transaction)
    .await
    .map_err(|_| IpcError::database())?;
    let public_id: String = sqlx::query_scalar("SELECT public_id FROM scan_runs WHERE id = ?")
        .bind(run_id)
        .fetch_one(&mut *transaction)
        .await
        .map_err(|_| IpcError::database())?;
    let source_run_id: i64 = sqlx::query_scalar("INSERT INTO scan_source_runs (scan_run_id, source_id, state, started_at, scope_revision) VALUES (?, ?, 'running', ?, ?) RETURNING id")
        .bind(run_id).bind(source.id).bind(now).bind(source.scope_revision).fetch_one(&mut *transaction).await.map_err(|_| IpcError::database())?;
    sqlx::query("UPDATE job_sources SET last_attempt_at = ?, updated_at = ? WHERE id = ?")
        .bind(now)
        .bind(now)
        .bind(source.id)
        .execute(&mut *transaction)
        .await
        .map_err(|_| IpcError::database())?;
    transaction
        .commit()
        .await
        .map_err(|_| IpcError::database())?;
    Ok(ScanRef {
        id: run_id,
        source_run_id,
        public_id,
    })
}

async fn ensure_domain_cooldown_elapsed(
    pool: &SqlitePool,
    source: &SourceRecord,
    adapter: SourceAdapter,
) -> Result<(), IpcError> {
    let now = now_millis();
    if source.next_run_at.is_some_and(|at| at > now) {
        return Err(source_cooldown_error());
    }
    let domain = adapter.api_host();
    let api_key = match adapter {
        SourceAdapter::Api(source) => crate::collectors_api::adapter_key(source),
        _ => "",
    };
    let domain_next_run_at: Option<i64> = sqlx::query_scalar(
        "SELECT MAX(next_run_at) FROM job_sources WHERE (adapter = ? AND adapter IN ('himalayas', 'remotive', 'jobicy', 'remoteok')) OR (adapter = 'greenhouse' AND ? = 'boards-api.greenhouse.io') OR (adapter = 'ashby' AND ? = 'api.ashbyhq.com') OR (adapter = 'gupy' AND ? = 'gupy.io') OR (adapter = 'lever' AND ((url LIKE 'https://jobs.eu.lever.co/%' AND ? = 'api.eu.lever.co') OR (url NOT LIKE 'https://jobs.eu.lever.co/%' AND ? = 'api.lever.co')))"
    )
    .bind(api_key)
    .bind(domain)
    .bind(domain)
    .bind(domain)
    .bind(domain)
    .bind(domain)
    .fetch_one(pool)
    .await
    .map_err(|_| IpcError::database())?;
    if domain_next_run_at.is_some_and(|at| at > now) {
        return Err(source_cooldown_error());
    }
    Ok(())
}

fn source_cooldown_error() -> IpcError {
    IpcError {
        code: "source_cooldown",
        message: "A fonte pediu uma pausa antes de novas tentativas.",
        retryable: true,
    }
}

fn estimate_collection_growth(collection: &CollectionResult) -> u64 {
    collection.jobs.iter().fold(0_u64, |total, job| {
        let bytes = job.external_id.len()
            + job.title.len()
            + job.original_url.len()
            + job.description_plain.as_ref().map_or(0, String::len)
            + job.location_text.as_ref().map_or(0, String::len)
            + job.country_code.as_ref().map_or(0, String::len)
            + job.employment_type.as_ref().map_or(0, String::len);
        total.saturating_add((bytes as u64).saturating_mul(2).saturating_add(1024))
    })
}

struct ScanOutcome<'a> {
    state: &'a str,
    complete: bool,
    pages: u32,
    counts_json: &'a str,
    validation: bool,
}

async fn finish_scan(
    pool: &SqlitePool,
    source: &SourceRecord,
    run: &ScanRef,
    outcome: ScanOutcome<'_>,
) -> Result<(), IpcError> {
    let mut tx = pool.begin().await.map_err(|_| IpcError::database())?;
    let now = now_millis();
    sqlx::query("UPDATE scan_source_runs SET state = ?, finished_at = ?, complete = ?, pages_scanned = ?, counts_json = ? WHERE id = ?")
        .bind(outcome.state).bind(now).bind(i64::from(outcome.complete)).bind(i64::from(outcome.pages)).bind(outcome.counts_json).bind(run.source_run_id).execute(&mut *tx).await.map_err(|_| IpcError::database())?;
    sqlx::query(
        "UPDATE scan_runs SET state = ?, finished_at = ?, aggregate_counts_json = ? WHERE id = ?",
    )
    .bind(outcome.state)
    .bind(now)
    .bind(outcome.counts_json)
    .bind(run.id)
    .execute(&mut *tx)
    .await
    .map_err(|_| IpcError::database())?;
    sqlx::query("UPDATE job_sources SET last_success_at = CASE WHEN ? = 1 THEN ? ELSE last_success_at END, next_run_at = NULL, consecutive_failures = 0, status = CASE WHEN ? = 1 AND ? = 1 THEN 'ready' ELSE status END, enabled = CASE WHEN ? = 1 AND ? = 1 THEN 0 ELSE enabled END, pause_reason = NULL, updated_at = ? WHERE id = ?")
        .bind(i64::from(outcome.complete)).bind(now).bind(i64::from(outcome.validation)).bind(i64::from(outcome.complete)).bind(i64::from(outcome.validation)).bind(i64::from(outcome.complete)).bind(now).bind(source.id).execute(&mut *tx).await.map_err(|_| IpcError::database())?;
    tx.commit().await.map_err(|_| IpcError::database())
}

async fn fail_scan(
    pool: &SqlitePool,
    source: &SourceRecord,
    run: &ScanRef,
    error: &crate::collectors::CollectorError,
) -> Result<(), IpcError> {
    let now = now_millis();
    let (code, message) = safe_error(error);
    let mut tx = pool.begin().await.map_err(|_| IpcError::database())?;
    sqlx::query("UPDATE scan_source_runs SET state = 'failed', finished_at = ?, counts_json = '{}' WHERE id = ?").bind(now).bind(run.source_run_id).execute(&mut *tx).await.map_err(|_| IpcError::database())?;
    sqlx::query("UPDATE scan_runs SET state = 'failed', finished_at = ?, aggregate_counts_json = '{}' WHERE id = ?").bind(now).bind(run.id).execute(&mut *tx).await.map_err(|_| IpcError::database())?;
    sqlx::query("INSERT INTO scan_errors (source_run_id, code, sanitized_message, occurred_at) VALUES (?, ?, ?, ?)").bind(run.source_run_id).bind(code).bind(message).bind(now).execute(&mut *tx).await.map_err(|_| IpcError::database())?;
    let cooldown = match error {
        crate::collectors::CollectorError::RateLimited {
            retry_after_seconds,
        }
        | crate::collectors::CollectorError::RetryDeferred {
            retry_after_seconds,
        } => Some(
            now.saturating_add(
                retry_after_seconds
                    .saturating_mul(1000)
                    .min(i64::MAX as u64) as i64,
            ),
        ),
        _ => None,
    };
    sqlx::query("UPDATE job_sources SET next_run_at = COALESCE(?, next_run_at), consecutive_failures = consecutive_failures + 1, status = CASE WHEN ? = 'access_denied' THEN 'error' ELSE status END, enabled = CASE WHEN ? = 'access_denied' THEN 0 ELSE enabled END, pause_reason = CASE WHEN ? = 'access_denied' THEN ? ELSE pause_reason END, updated_at = ? WHERE id = ?")
        .bind(cooldown).bind(code).bind(code).bind(code).bind(message).bind(now).bind(source.id).execute(&mut *tx).await.map_err(|_| IpcError::database())?;
    tx.commit().await.map_err(|_| IpcError::database())
}

async fn persist_scan(
    state: &AppState,
    source: &SourceRecord,
    run: &ScanRef,
    collection: &CollectionResult,
    filter: &SourceFilter,
) -> Result<ScanCounts, IpcError> {
    let _writer = state.writer.lock().await;
    let estimated_growth = estimate_collection_growth(collection).saturating_add(RUN_RESERVE_BYTES);
    ensure_growth_room(&state.app_data_dir, estimated_growth)
        .await
        .map_err(|_| IpcError::storage())?;
    let mut tx = state
        .database
        .begin()
        .await
        .map_err(|_| IpcError::database())?;
    let counts = persist_collection(
        &mut tx,
        source.id,
        source.scope_revision,
        run.source_run_id,
        collection,
        filter,
        now_millis(),
    )
    .await
    .map_err(|_| IpcError::database())?;
    let state_value = if collection.complete {
        "succeeded"
    } else {
        "partial"
    };
    let counts_json = serde_json::to_string(&counts).unwrap_or_else(|_| "{}".into());
    let now = now_millis();
    sqlx::query("UPDATE scan_source_runs SET state = ?, finished_at = ?, complete = ?, pages_scanned = ?, counts_json = ? WHERE id = ?")
        .bind(state_value).bind(now).bind(i64::from(collection.complete)).bind(i64::from(collection.pages_scanned)).bind(&counts_json).bind(run.source_run_id).execute(&mut *tx).await.map_err(|_| IpcError::database())?;
    sqlx::query(
        "UPDATE scan_runs SET state = ?, finished_at = ?, aggregate_counts_json = ? WHERE id = ?",
    )
    .bind(state_value)
    .bind(now)
    .bind(&counts_json)
    .bind(run.id)
    .execute(&mut *tx)
    .await
    .map_err(|_| IpcError::database())?;
    sqlx::query("UPDATE job_sources SET last_success_at = CASE WHEN ? = 1 THEN ? ELSE last_success_at END, next_run_at = NULL, consecutive_failures = 0, updated_at = ? WHERE id = ?").bind(i64::from(collection.complete)).bind(now).bind(now).bind(source.id).execute(&mut *tx).await.map_err(|_| IpcError::database())?;
    tx.commit().await.map_err(|_| IpcError::database())?;
    Ok(counts)
}

fn normalize_list(
    values: Vec<String>,
    max_items: usize,
    max_chars: usize,
) -> Result<Vec<String>, IpcError> {
    if values.len() > max_items {
        return Err(IpcError::invalid("A lista de filtros excede o limite."));
    }
    let mut output = Vec::new();
    for value in values {
        let value = value.trim().chars().take(max_chars).collect::<String>();
        if !value.is_empty()
            && !output
                .iter()
                .any(|existing: &String| existing.eq_ignore_ascii_case(&value))
        {
            output.push(value);
        }
    }
    Ok(output)
}

fn safe_error(error: &crate::collectors::CollectorError) -> (&'static str, &'static str) {
    use crate::collectors::CollectorError as E;
    match error {
        E::InvalidSource => ("invalid_source", "A configuração da fonte é inválida."),
        E::InvalidJson | E::InvalidPayload => (
            "invalid_response",
            "A fonte retornou dados em formato inválido.",
        ),
        E::UnsafeDestination => (
            "unsafe_destination",
            "O destino de rede foi bloqueado pela política local.",
        ),
        E::ResponseTooLarge => (
            "response_too_large",
            "A resposta excedeu o limite de tamanho.",
        ),
        E::UnsupportedResponse => (
            "unsupported_response",
            "A resposta usa um formato não suportado.",
        ),
        E::NetworkFailure => (
            "network_failure",
            "A conexão falhou ou excedeu o tempo limite.",
        ),
        E::RateLimited { .. } => (
            "rate_limited",
            "A fonte limitou as requisições; tente mais tarde.",
        ),
        E::RetryDeferred { .. } => (
            "retry_deferred",
            "A fonte pediu uma pausa antes de nova tentativa.",
        ),
        E::AccessDenied => (
            "access_denied",
            "A fonte recusou o acesso. Verifique a autorização do board.",
        ),
        E::RemoteFailure => ("remote_failure", "A fonte retornou um erro temporário."),
        E::PersistenceFailure => (
            "persistence_failure",
            "Não foi possível persistir a coleta no banco local.",
        ),
        E::StorageUnavailable => (
            "insufficient_space",
            "A cota local ou o espaço livre não comporta esta operação.",
        ),
    }
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

fn emit_updated(app: &AppHandle, source_id: &str, run_id: &str) {
    let _ = app.emit(
        "scan:updated",
        serde_json::json!({"runId":run_id,"sourceId":source_id}),
    );
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    code: &'static str,
    message: &'static str,
    retryable: bool,
}

impl IpcError {
    pub(crate) fn code(&self) -> &'static str {
        self.code
    }

    pub(crate) fn system(message: &'static str) -> Self {
        Self {
            code: "system_error",
            message,
            retryable: true,
        }
    }

    pub(crate) fn invalid(message: &'static str) -> Self {
        Self {
            code: "invalid_input",
            message,
            retryable: false,
        }
    }
    fn not_found() -> Self {
        Self {
            code: "not_found",
            message: "Fonte ou vaga não encontrada.",
            retryable: false,
        }
    }
    fn busy() -> Self {
        Self {
            code: "source_busy",
            message: "Esta fonte já tem uma operação em andamento.",
            retryable: true,
        }
    }
    pub(crate) fn database() -> Self {
        Self {
            code: "database_error",
            message: "Não foi possível concluir a operação no banco local.",
            retryable: true,
        }
    }
    fn storage() -> Self {
        Self {
            code: "insufficient_space",
            message: "A cota local ou o espaço livre não comporta esta operação.",
            retryable: false,
        }
    }
    fn collector(error: &crate::collectors::CollectorError) -> Self {
        let (code, message) = safe_error(error);
        Self {
            code,
            message,
            retryable: matches!(
                error,
                crate::collectors::CollectorError::NetworkFailure
                    | crate::collectors::CollectorError::RateLimited { .. }
                    | crate::collectors::CollectorError::RetryDeferred { .. }
                    | crate::collectors::CollectorError::RemoteFailure
            ),
        }
    }
}
