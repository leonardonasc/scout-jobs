use serde::Serialize;
use sqlx::Row;
use sqlx::{QueryBuilder, Sqlite};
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
    pub employment_type: Option<String>,
    pub country_code: Option<String>,
    pub first_seen_at: i64,
    pub published_at: Option<i64>,
    pub source_names: String,
    pub source_urls: String,
    /// Compatibilidade 0–100; `None` quando nada pôde ser avaliado.
    pub match_score: Option<i64>,
    pub match_coverage: Option<i64>,
    pub match_classification: Option<String>,
    pub match_incomplete: bool,
    pub match_eligibility: Option<String>,
    /// Direcionamento de carreira com a maior nota (quando há mais de um).
    pub match_best_direction: Option<String>,
    /// Por que a análise ficou incompleta (dica ao passar o mouse).
    pub match_missing_in_job: Vec<String>,
    pub match_missing_in_profile: Vec<String>,
    pub match_evaluated_criteria: Option<i64>,
    pub match_total_criteria: Option<i64>,
    /// Cargo-alvo que mais combina com o título da vaga.
    pub match_best_role: Option<String>,
}

/// Lista JSON de textos gravada no resultado do matching (vazia se ausente).
fn json_strings(value: Option<String>) -> Vec<String> {
    value
        .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
        .unwrap_or_default()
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
#[allow(clippy::too_many_arguments)] // Flat IPC arguments keep the existing frontend invoke contract.
pub async fn add_job_source(
    state: State<'_, AppState>,
    name: String,
    adapter: String,
    board_url: String,
    desired_roles: Vec<String>,
    seniorities: Vec<String>,
    region: String,
    remote_brazil: bool,
) -> Result<JobSource, IpcError> {
    let name = name.trim();
    let adapter = adapter.trim().to_ascii_lowercase();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(invalid_input("Informe um nome de até 100 caracteres."));
    }
    let (_, _, board_url) =
        crate::collection_commands::canonical_board_url(&adapter, board_url.trim())
            .map_err(invalid_input)?;
    const ALLOWED_SENIORITIES: &[&str] = &[
        "internship",
        "trainee",
        "junior",
        "mid",
        "senior",
        "lead",
        "unknown",
    ];
    let desired_roles = desired_roles
        .into_iter()
        .map(|role| role.trim().chars().take(80).collect::<String>())
        .filter(|role| !role.is_empty())
        .collect::<Vec<_>>();
    let seniorities = seniorities
        .into_iter()
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>();
    if desired_roles.is_empty()
        || desired_roles.len() > 10
        || seniorities.len() > ALLOWED_SENIORITIES.len()
        || seniorities
            .iter()
            .any(|value| !ALLOWED_SENIORITIES.contains(&value.as_str()))
        || region.chars().count() > 100
    {
        return Err(invalid_input(
            "Revise os cargos, senioridades e região dos filtros.",
        ));
    }
    let source_filter = crate::collectors::SourceFilter {
        desired_roles,
        seniorities,
        region: region.trim().to_owned(),
        remote_brazil,
    };
    let config_json = serde_json::json!({"filters": source_filter}).to_string();

    crate::bootstrap::ensure_growth_room(&state.app_data_dir, 64 * 1024)
        .await
        .map_err(|_| IpcError {
            code: "insufficient_space",
            message: "A cota local ou o espaço livre não comporta esta operação.",
            retryable: false,
        })?;

    let _writer = state.writer.lock().await;
    let mut transaction = state.database.begin().await.map_err(|_| database_error())?;
    let already_registered: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM job_sources WHERE adapter = ? AND url = ?)",
    )
    .bind(&adapter)
    .bind(&board_url)
    .fetch_one(&mut *transaction)
    .await
    .map_err(|_| database_error())?;
    if already_registered {
        return Err(invalid_input(
            "Este board já está cadastrado para esse adapter.",
        ));
    }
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
        "INSERT INTO source_configs (source_id, schema_version, config_json) VALUES (?, 1, ?)",
    )
    .bind(inserted.last_insert_rowid())
    .bind(config_json)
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

/// Filtros da lista de vagas, já validados.
#[derive(Debug, Clone, Default)]
pub struct JobFilters {
    pub query: String,
    pub seniorities: Vec<String>,
    pub workplace: Option<String>,
    pub location: String,
    pub min_score: i64,
    /// "Somente Brasil (estrito)": só vagas classificadas como do Brasil
    /// (vagas importadas à mão sempre aparecem).
    pub brazil_only: bool,
}

/// Ordem da lista. Desempate estável pela data de descoberta e pelo id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JobSort {
    #[default]
    ScoreDesc,
    ScoreAsc,
    Recent,
    Company,
}

impl JobSort {
    fn parse(value: Option<&str>) -> Result<Self, IpcError> {
        match value.unwrap_or("score_desc") {
            "score_desc" => Ok(Self::ScoreDesc),
            "score_asc" => Ok(Self::ScoreAsc),
            "recent" => Ok(Self::Recent),
            "company" => Ok(Self::Company),
            _ => Err(invalid_input("Ordenação inválida.")),
        }
    }

    fn order_by(self) -> &'static str {
        match self {
            // Sem nota vai para o fim nas duas ordens de compatibilidade.
            Self::ScoreDesc => {
                " ORDER BY m.score IS NULL, m.score DESC, j.first_seen_at DESC, j.id DESC"
            }
            Self::ScoreAsc => {
                " ORDER BY m.score IS NULL, m.score ASC, j.first_seen_at DESC, j.id DESC"
            }
            Self::Recent => " ORDER BY j.first_seen_at DESC, j.id DESC",
            Self::Company => {
                " ORDER BY c.name IS NULL, c.name COLLATE NOCASE, j.first_seen_at DESC, j.id DESC"
            }
        }
    }
}

fn job_filters(
    query: Option<String>,
    seniorities: Vec<String>,
    workplace: Option<String>,
    location: Option<String>,
    min_score: Option<i64>,
) -> Result<JobFilters, IpcError> {
    let min_score = min_score.unwrap_or(0);
    if !(0..=100).contains(&min_score) {
        return Err(invalid_input("Compatibilidade mínima inválida."));
    }
    let clip = |value: Option<String>| {
        value
            .unwrap_or_default()
            .trim()
            .chars()
            .take(100)
            .collect::<String>()
            .to_lowercase()
    };
    Ok(JobFilters {
        query: clip(query),
        seniorities: normalize_seniority_filters(seniorities)?,
        workplace: normalize_job_filter(workplace, &["remote", "hybrid", "onsite", "unknown"])?,
        location: clip(location),
        min_score,
        brazil_only: false,
    })
}

/// Filtros de texto, senioridade, modalidade e local (sem a compatibilidade).
/// Termina com `WHERE (...)` aberto para o chamador acrescentar condições.
fn push_base_filters(builder: &mut QueryBuilder<'_, Sqlite>, filters: &JobFilters) {
    builder.push(" WHERE (");
    if filters.query.chars().count() >= 3 {
        // Índice de trigramas: sem varrer descrições, ignora acentos.
        builder
            .push("j.id IN (SELECT rowid FROM jobs_fts WHERE jobs_fts MATCH ")
            .push_bind(fts_phrase(&filters.query))
            .push("))");
    } else {
        builder
            .push_bind(filters.query.clone())
            .push(" = '' OR instr(lower(j.title || ' ' || COALESCE(c.name, '') || ' ' || COALESCE(j.description_plain, '')), ")
            .push_bind(filters.query.clone())
            .push(") > 0)");
    }
    builder.push(" AND (");
    if filters.seniorities.is_empty() {
        builder.push("1 = 1");
    } else {
        builder.push("COALESCE(j.seniority, 'unknown') IN (");
        let mut separated = builder.separated(", ");
        for value in &filters.seniorities {
            separated.push_bind(value.clone());
        }
        separated.push_unseparated(")");
    }
    builder
        .push(") AND (")
        .push_bind(filters.workplace.clone())
        .push(" IS NULL OR (")
        .push_bind(filters.workplace.clone())
        .push(" = 'unknown' AND j.workplace IS NULL) OR j.workplace = ")
        .push_bind(filters.workplace.clone())
        .push(")");
    builder
        .push(" AND (")
        .push_bind(filters.location.clone())
        .push(" = '' OR instr(lower(COALESCE(j.location_text, '')), ")
        .push_bind(filters.location.clone())
        .push(") > 0)");
    if filters.brazil_only {
        builder.push(BRAZIL_PASS);
    }
}

const BRAZIL_PASS: &str =
    " AND (j.brazil_scope = 'br' OR j.id IN (SELECT job_id FROM manual_job_entries))";

/// A vaga passa no corte de compatibilidade: nota calculada, no mínimo
/// pedido e não inelegível. O corte vale sempre, inclusive para análise
/// incompleta (antes ela nunca era escondida e aparecia abaixo do corte).
fn push_score_pass(builder: &mut QueryBuilder<'_, Sqlite>, min_score: i64) {
    builder
        .push("(")
        .push_bind(min_score)
        .push(" = 0 OR (m.score IS NOT NULL AND m.score >= ")
        .push_bind(min_score)
        .push(" AND m.eligibility <> 'ineligible'))");
}

const JOB_FROM: &str = " FROM jobs j LEFT JOIN companies c ON c.id = j.company_id LEFT JOIN job_matches m ON m.job_id = j.id";

pub async fn query_jobs(
    pool: &sqlx::SqlitePool,
    filters: &JobFilters,
    sort: JobSort,
    offset: i64,
) -> Result<Vec<JobListItem>, sqlx::Error> {
    let mut builder = QueryBuilder::<Sqlite>::new(
        "SELECT j.public_id, j.title, c.name, j.description_plain, j.location_text, j.seniority, j.workplace, j.employment_type, j.country_code, j.first_seen_at, j.published_at, COALESCE(NULLIF(group_concat(DISTINCT s.name), ''), CASE WHEN mj.job_id IS NOT NULL THEN 'Importada manualmente' END, ''), COALESCE(NULLIF(group_concat(DISTINCT e.original_url), ''), mj.url, ''), m.score, m.coverage, m.classification, COALESCE(m.incomplete, 1), m.eligibility, json_extract(m.result_json, '$.bestDirection'), json_extract(m.result_json, '$.missingInJob'), json_extract(m.result_json, '$.missingInProfile'), json_extract(m.result_json, '$.evaluatedCriteria'), json_extract(m.result_json, '$.totalCriteria'), json_extract(m.result_json, '$.bestRole')",
    );
    builder.push(JOB_FROM).push(
        " LEFT JOIN job_source_entries e ON e.job_id = j.id LEFT JOIN job_sources s ON s.id = e.source_id LEFT JOIN manual_job_entries mj ON mj.job_id = j.id",
    );
    push_base_filters(&mut builder, filters);
    builder.push(" AND ");
    push_score_pass(&mut builder, filters.min_score);
    builder.push(" GROUP BY j.id");
    builder.push(sort.order_by());
    builder.push(" LIMIT 50 OFFSET ");
    builder.push_bind(offset);
    let rows = builder.build().fetch_all(pool).await?;
    rows.iter()
        .map(|row| -> Result<JobListItem, sqlx::Error> {
            Ok(JobListItem {
                public_id: row.try_get(0)?,
                title: row.try_get(1)?,
                company: row.try_get(2)?,
                description: row.try_get(3)?,
                location: row.try_get(4)?,
                seniority: row.try_get(5)?,
                workplace: row.try_get(6)?,
                employment_type: row.try_get(7)?,
                country_code: row.try_get(8)?,
                first_seen_at: row.try_get(9)?,
                published_at: row.try_get(10)?,
                source_names: row.try_get(11)?,
                source_urls: row.try_get(12)?,
                match_score: row.try_get(13)?,
                match_coverage: row.try_get(14)?,
                match_classification: row.try_get(15)?,
                match_incomplete: row.try_get::<i64, _>(16)? != 0,
                match_eligibility: row.try_get(17)?,
                match_best_direction: row.try_get(18)?,
                match_missing_in_job: json_strings(row.try_get(19)?),
                match_missing_in_profile: json_strings(row.try_get(20)?),
                match_evaluated_criteria: row.try_get(21)?,
                match_total_criteria: row.try_get(22)?,
                match_best_role: row.try_get(23)?,
            })
        })
        .collect()
}

/// Vagas que os outros filtros mostrariam, mas o corte de compatibilidade
/// escondeu; e quantas delas têm análise incompleta.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HiddenJobs {
    pub hidden: i64,
    pub incomplete: i64,
    /// Vagas escondidas só por não serem do Brasil (com os demais filtros e
    /// o corte de compatibilidade aplicados).
    pub outside_brazil: i64,
}

pub async fn count_hidden(
    pool: &sqlx::SqlitePool,
    filters: &JobFilters,
) -> Result<HiddenJobs, sqlx::Error> {
    let mut result = HiddenJobs::default();
    if filters.brazil_only {
        let mut builder = QueryBuilder::<Sqlite>::new("SELECT COUNT(*)");
        builder.push(JOB_FROM);
        let mut without = filters.clone();
        without.brazil_only = false;
        push_base_filters(&mut builder, &without);
        builder.push(" AND ");
        push_score_pass(&mut builder, filters.min_score);
        builder.push(" AND NOT").push(&BRAZIL_PASS[4..]);
        result.outside_brazil = builder.build_query_scalar().fetch_one(pool).await?;
    }
    if filters.min_score == 0 {
        return Ok(result);
    }
    let mut builder = QueryBuilder::<Sqlite>::new(
        "SELECT COUNT(*), COALESCE(SUM(m.job_id IS NULL OR m.score IS NULL OR m.incomplete = 1 OR m.coverage < ",
    );
    builder
        .push_bind(crate::matching::store::FILTER_MIN_COVERAGE)
        .push("), 0)");
    builder.push(JOB_FROM);
    push_base_filters(&mut builder, filters);
    builder.push(" AND NOT ");
    push_score_pass(&mut builder, filters.min_score);
    let (hidden, incomplete): (i64, i64) = builder.build_query_as().fetch_one(pool).await?;
    result.hidden = hidden;
    result.incomplete = incomplete;
    Ok(result)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn list_jobs(
    state: State<'_, AppState>,
    query: Option<String>,
    offset: Option<i64>,
    seniorities: Vec<String>,
    workplace: Option<String>,
    location: Option<String>,
    min_score: Option<i64>,
    sort: Option<String>,
) -> Result<Vec<JobListItem>, IpcError> {
    // Cache desatualizado (perfil, vaga ou regra mudou) é recalculado antes de
    // listar; falha no matching não impede ver as vagas.
    let _ = crate::matching::store::refresh_matches(&state).await;
    let mut filters = job_filters(query, seniorities, workplace, location, min_score)?;
    filters.brazil_only = crate::brazil::brazil_only(&state.database).await;
    let sort = JobSort::parse(sort.as_deref())?;
    let offset = offset.unwrap_or(0).clamp(0, i64::MAX - 100);
    query_jobs(&state.database, &filters, sort, offset)
        .await
        .map_err(|_| database_error())
}

#[tauri::command]
pub async fn count_hidden_jobs(
    state: State<'_, AppState>,
    query: Option<String>,
    seniorities: Vec<String>,
    workplace: Option<String>,
    location: Option<String>,
    min_score: Option<i64>,
) -> Result<HiddenJobs, IpcError> {
    let mut filters = job_filters(query, seniorities, workplace, location, min_score)?;
    filters.brazil_only = crate::brazil::brazil_only(&state.database).await;
    count_hidden(&state.database, &filters)
        .await
        .map_err(|_| database_error())
}

#[tauri::command]
pub async fn get_brazil_only(state: State<'_, AppState>) -> Result<bool, IpcError> {
    Ok(crate::brazil::brazil_only(&state.database).await)
}

#[tauri::command]
pub async fn set_brazil_only(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<bool, IpcError> {
    sqlx::query(
        "INSERT INTO app_metadata (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(crate::brazil::BRAZIL_ONLY_KEY)
    .bind(if enabled { "1" } else { "0" })
    .execute(&state.database)
    .await
    .map_err(|_| database_error())?;
    let _ = tauri::Emitter::emit(&app, "jobs:changed", serde_json::Value::Null);
    Ok(enabled)
}

/// Texto da busca como frase FTS5 literal (sem operadores do usuário).
fn fts_phrase(query: &str) -> String {
    format!("\"{}\"", query.replace('"', "\"\""))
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
    if values.len() > ALLOWED.len() {
        return Err(invalid_input("Filtro de senioridade inválido."));
    }
    let mut normalized = Vec::new();
    for value in values {
        let value = value.trim().to_ascii_lowercase();
        if value.is_empty() {
            continue;
        }
        if !ALLOWED.contains(&value.as_str()) {
            return Err(invalid_input("Filtro de senioridade inválido."));
        }
        if !normalized.contains(&value) {
            normalized.push(value);
        }
    }
    Ok(normalized)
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

/// Explicação do matching de uma vaga: critérios, requisitos atendidos e
/// ausentes, cobertura e motivos de análise incompleta.
#[tauri::command]
pub async fn get_job_match(
    state: State<'_, AppState>,
    public_id: String,
) -> Result<Option<serde_json::Value>, IpcError> {
    let public_id = public_id.trim();
    if public_id.is_empty() || public_id.len() > 64 {
        return Err(invalid_input("Vaga inválida."));
    }
    let _ = crate::matching::store::refresh_matches(&state).await;
    crate::matching::store::match_detail(&state.database, public_id)
        .await
        .map_err(|_| database_error())
}

/// Radar de estudos sobre as vagas coletadas, com filtros de período (dias),
/// senioridade, modalidade e cargo. Diz o tamanho da amostra usada.
#[tauri::command]
pub async fn study_radar(
    state: State<'_, AppState>,
    days: Option<i64>,
    seniorities: Vec<String>,
    workplace: Option<String>,
    role: Option<String>,
) -> Result<crate::matching::radar::StudyRadar, IpcError> {
    let since = match days {
        None | Some(0) => None,
        Some(days) if (1..=3650).contains(&days) => Some(now_millis() - days * 86_400_000),
        Some(_) => return Err(invalid_input("Período inválido.")),
    };
    let filter = crate::matching::store::RadarFilter {
        since,
        seniorities: normalize_seniority_filters(seniorities)?,
        workplace: normalize_job_filter(workplace, &["remote", "hybrid", "onsite", "unknown"])?,
        role: role
            .unwrap_or_default()
            .trim()
            .chars()
            .take(100)
            .collect::<String>()
            .to_lowercase(),
    };
    crate::matching::store::study_radar(&state, &filter)
        .await
        .map_err(|_| database_error())
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
