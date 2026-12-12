//! Cache persistido dos matches: recalcula só o que ficou desatualizado.

use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use tokio::sync::Mutex;

use super::{evaluate, Eligibility, JobInput, ProfileFacts, Today, Weights};
use super::{ALGORITHM_VERSION, MIN_COVERAGE};
use crate::app_state::AppState;
use crate::profile::repository;

/// Um recálculo por vez (lista de vagas, perfil salvo e coleta podem pedir juntos).
static REFRESH: Mutex<()> = Mutex::const_new(());

#[derive(Debug)]
pub enum StoreError {
    Database,
}

impl From<sqlx::Error> for StoreError {
    fn from(_: sqlx::Error) -> Self {
        Self::Database
    }
}

impl From<repository::RepositoryError> for StoreError {
    fn from(_: repository::RepositoryError) -> Self {
        Self::Database
    }
}

pub fn today() -> Today {
    let now = time::OffsetDateTime::now_utc();
    Today {
        year: now.year(),
        month: u32::from(u8::from(now.month())),
    }
}

/// Parte da chave que depende do perfil, das regras e do mês corrente.
pub fn profile_key(facts: &ProfileFacts, weights: &Weights) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!(
        "a{ALGORITHM_VERSION}|d{}|{weights:?}|{}",
        super::dictionary::DICTIONARY_VERSION,
        facts.fingerprint()
    ));
    hex(&hasher.finalize())
}

fn job_key(profile_key: &str, job: &JobRow) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!(
        "{profile_key}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{}",
        job.input.title,
        job.input.company,
        job.input.seniority,
        job.input.workplace,
        job.input.location,
        job.input.country_code,
        job.content_hash
    ));
    hex(&hasher.finalize())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

struct JobRow {
    id: i64,
    input: JobInput,
    content_hash: String,
    stored_key: Option<String>,
}

struct Computed {
    job_id: i64,
    key: String,
    score: Option<u8>,
    coverage: u8,
    eligibility: &'static str,
    incomplete: bool,
    classification: Option<&'static str>,
    json: String,
}

/// Recalcula os matches desatualizados. Devolve quantos foram gravados.
pub async fn refresh_matches(state: &AppState) -> Result<usize, StoreError> {
    let _guard = REFRESH.lock().await;
    let weights = Weights::default();
    let document = {
        let mut conn = state.database.acquire().await?;
        repository::load_profile(&mut conn).await?
    };
    let facts = ProfileFacts::from_document(&document, today());
    let profile_key = profile_key(&facts, &weights);
    let jobs = load_jobs(&state.database).await?;
    let stale: Vec<(JobRow, String)> = jobs
        .into_iter()
        .filter_map(|job| {
            let key = job_key(&profile_key, &job);
            (job.stored_key.as_deref() != Some(key.as_str())).then_some((job, key))
        })
        .collect();
    if stale.is_empty() {
        return Ok(0);
    }
    // Extração e pontuação são CPU puro: fora das threads de IO.
    let computed = tokio::task::spawn_blocking(move || {
        stale
            .into_iter()
            .map(|(job, key)| {
                let result = evaluate(&facts, &job.input, &weights);
                Computed {
                    job_id: job.id,
                    key,
                    score: result.score,
                    coverage: result.coverage,
                    eligibility: match result.eligibility {
                        Eligibility::Eligible => "eligible",
                        Eligibility::Ineligible => "ineligible",
                        Eligibility::Unknown => "unknown",
                    },
                    incomplete: result.incomplete,
                    classification: result.classification,
                    json: serde_json::to_string(&result).unwrap_or_else(|_| "{}".into()),
                }
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|_| StoreError::Database)?;

    let now = now_millis();
    let _writer = state.writer.lock().await;
    let mut transaction = state.database.begin().await?;
    for item in &computed {
        sqlx::query(
            "INSERT INTO job_matches (job_id, match_key, score, coverage, eligibility, incomplete, classification, result_json, computed_at)
             SELECT ?, ?, ?, ?, ?, ?, ?, ?, ? WHERE EXISTS (SELECT 1 FROM jobs WHERE id = ?)
             ON CONFLICT(job_id) DO UPDATE SET match_key = excluded.match_key, score = excluded.score, coverage = excluded.coverage, eligibility = excluded.eligibility, incomplete = excluded.incomplete, classification = excluded.classification, result_json = excluded.result_json, computed_at = excluded.computed_at",
        )
        .bind(item.job_id)
        .bind(&item.key)
        .bind(item.score.map(i64::from))
        .bind(i64::from(item.coverage))
        .bind(item.eligibility)
        .bind(i64::from(item.incomplete))
        .bind(item.classification)
        .bind(&item.json)
        .bind(now)
        .bind(item.job_id)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(computed.len())
}

async fn load_jobs(pool: &SqlitePool) -> Result<Vec<JobRow>, StoreError> {
    #[allow(clippy::type_complexity)]
    let rows: Vec<(
        i64,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
        Option<String>,
    )> = sqlx::query_as(
        "SELECT j.id, j.title, c.name, j.description_plain, j.seniority, j.workplace, j.location_text, j.country_code, j.content_hash, m.match_key
         FROM jobs j LEFT JOIN companies c ON c.id = j.company_id LEFT JOIN job_matches m ON m.job_id = j.id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| JobRow {
            id: row.0,
            input: JobInput {
                title: row.1,
                company: row.2,
                description: row.3,
                seniority: row.4,
                workplace: row.5,
                location: row.6,
                country_code: row.7,
            },
            content_hash: row.8,
            stored_key: row.9,
        })
        .collect())
}

/// Explicação completa guardada para uma vaga (JSON do `MatchResult`).
pub async fn match_detail(
    pool: &SqlitePool,
    public_id: &str,
) -> Result<Option<serde_json::Value>, StoreError> {
    let json: Option<String> = sqlx::query_scalar(
        "SELECT m.result_json FROM job_matches m JOIN jobs j ON j.id = m.job_id WHERE j.public_id = ?",
    )
    .bind(public_id)
    .fetch_optional(pool)
    .await?;
    Ok(json.and_then(|value| serde_json::from_str(&value).ok()))
}

/// Filtros do radar de estudos (já validados pelo comando).
#[derive(Debug, Default)]
pub struct RadarFilter {
    /// Vagas descobertas a partir deste instante (ms); `None` = todas.
    pub since: Option<i64>,
    pub seniorities: Vec<String>,
    pub workplace: Option<String>,
    /// Texto que o título deve conter (já em minúsculas).
    pub role: String,
}

/// Monta o radar a partir dos matches guardados das vagas filtradas.
/// Vagas inelegíveis (exclusões das suas preferências) ficam de fora.
pub async fn study_radar(
    state: &AppState,
    filter: &RadarFilter,
) -> Result<super::radar::StudyRadar, StoreError> {
    refresh_matches(state).await?;
    let mut builder = sqlx::QueryBuilder::<sqlx::Sqlite>::new(
        "SELECT m.result_json FROM job_matches m JOIN jobs j ON j.id = m.job_id WHERE m.eligibility <> 'ineligible' AND j.status <> 'closed'",
    );
    if let Some(since) = filter.since {
        builder.push(" AND j.first_seen_at >= ").push_bind(since);
    }
    if !filter.seniorities.is_empty() {
        builder.push(" AND COALESCE(j.seniority, 'unknown') IN (");
        let mut separated = builder.separated(", ");
        for value in &filter.seniorities {
            separated.push_bind(value);
        }
        separated.push_unseparated(")");
    }
    if let Some(workplace) = &filter.workplace {
        if workplace == "unknown" {
            builder.push(" AND j.workplace IS NULL");
        } else {
            builder.push(" AND j.workplace = ").push_bind(workplace);
        }
    }
    if !filter.role.is_empty() {
        builder
            .push(" AND instr(lower(j.title), ")
            .push_bind(&filter.role)
            .push(") > 0");
    }
    let rows: Vec<String> = builder
        .build_query_scalar()
        .fetch_all(&state.database)
        .await?;
    let jobs: Vec<Vec<super::radar::JobSkill>> = rows
        .iter()
        .map(|json| {
            let value: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
            value["requirements"]
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .filter(|item| item["kind"] == "skill")
                        .filter_map(|item| {
                            Some(super::radar::JobSkill {
                                name: item["name"].as_str()?.to_string(),
                                required: item["tier"] == "required",
                                met: item["status"] == "met",
                            })
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();
    Ok(super::radar::aggregate(&jobs))
}

/// Cobertura mínima para o filtro não esconder a vaga.
pub const FILTER_MIN_COVERAGE: i64 = MIN_COVERAGE as i64;

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::commands::{write_profile, Write};
    use crate::profile::domain::{ProfileSection, Skill};

    async fn insert_job(state: &AppState, title: &str, description: &str) -> i64 {
        sqlx::query_scalar(
            "INSERT INTO jobs (title, description_plain, seniority, workplace, first_seen_at, last_seen_at, content_hash, created_at, updated_at)
             VALUES (?, ?, 'mid', 'remote', 1, 1, ?, 1, 1) RETURNING id",
        )
        .bind(title)
        .bind(description)
        .bind(format!("hash-{title}"))
        .fetch_one(&state.database)
        .await
        .expect("insert job")
    }

    async fn stored(state: &AppState, job_id: i64) -> (Option<i64>, i64, String) {
        sqlx::query_as("SELECT score, coverage, match_key FROM job_matches WHERE job_id = ?")
            .bind(job_id)
            .fetch_one(&state.database)
            .await
            .expect("match row")
    }

    #[tokio::test]
    async fn caches_and_recalculates_when_the_profile_changes() {
        let root = tempfile::tempdir().expect("temp dir");
        let state = crate::bootstrap::initialize_at(root.path())
            .await
            .expect("start");
        let job = insert_job(
            &state,
            "Desenvolvedor Rust",
            "Requisitos:\n- Rust\n- PostgreSQL",
        )
        .await;

        assert_eq!(refresh_matches(&state).await.expect("refresh"), 1);
        let (score_before, _, key_before) = stored(&state, job).await;
        assert_eq!(
            refresh_matches(&state).await.expect("cached"),
            0,
            "nothing stale"
        );

        write_profile(
            &state,
            0,
            Write::Section(ProfileSection::Skills(vec![Skill {
                name: "rust".into(),
                visibility: "visible".into(),
                ..Skill::default()
            }])),
        )
        .await
        .expect("save skills");
        assert_eq!(refresh_matches(&state).await.expect("refresh"), 1);
        let (score_after, coverage, key_after) = stored(&state, job).await;
        assert_ne!(key_before, key_after);
        assert_ne!(score_before, score_after);
        assert!(coverage > 0);

        // Vaga removida leva o cache junto (ON DELETE CASCADE).
        sqlx::query("DELETE FROM jobs WHERE id = ?")
            .bind(job)
            .execute(&state.database)
            .await
            .expect("delete job");
        let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM job_matches")
            .fetch_one(&state.database)
            .await
            .expect("count");
        assert_eq!(left, 0);
        state.database.close().await;
    }

    #[tokio::test]
    async fn search_index_follows_jobs_and_ignores_accents() {
        let root = tempfile::tempdir().expect("temp dir");
        let state = crate::bootstrap::initialize_at(root.path())
            .await
            .expect("start");
        let job = insert_job(&state, "Desenvolvedor Back-end", "Atuação com integrações").await;
        let search = |term: &'static str| {
            let pool = state.database.clone();
            async move {
                sqlx::query_scalar::<_, i64>("SELECT rowid FROM jobs_fts WHERE jobs_fts MATCH ?")
                    .bind(format!("\"{term}\""))
                    .fetch_all(&pool)
                    .await
                    .expect("search")
            }
        };
        assert_eq!(
            search("integracoes").await,
            vec![job],
            "sem acento acha com acento"
        );
        assert_eq!(search("BACK-END").await, vec![job]);
        sqlx::query("UPDATE jobs SET title = 'Analista de Dados' WHERE id = ?")
            .bind(job)
            .execute(&state.database)
            .await
            .expect("update");
        assert!(
            search("back-end").await.is_empty(),
            "índice acompanha a edição"
        );
        assert_eq!(search("analista").await, vec![job]);
        sqlx::query("DELETE FROM jobs WHERE id = ?")
            .bind(job)
            .execute(&state.database)
            .await
            .expect("delete");
        assert!(search("analista").await.is_empty());
        state.database.close().await;
    }

    #[tokio::test]
    async fn radar_uses_stored_matches_and_skips_ineligible_jobs() {
        let root = tempfile::tempdir().expect("temp dir");
        let state = crate::bootstrap::initialize_at(root.path())
            .await
            .expect("start");
        write_profile(
            &state,
            0,
            Write::Section(ProfileSection::Skills(vec![Skill {
                name: "React".into(),
                visibility: "visible".into(),
                ..Skill::default()
            }])),
        )
        .await
        .expect("skills");
        insert_job(&state, "Dev A", "Requisitos:\n- React\n- Kubernetes").await;
        insert_job(&state, "Dev B", "Requisitos:\n- Kubernetes").await;
        let closed = insert_job(&state, "Dev C", "Requisitos:\n- AWS").await;
        sqlx::query("UPDATE jobs SET status = 'closed' WHERE id = ?")
            .bind(closed)
            .execute(&state.database)
            .await
            .expect("close");

        let radar = study_radar(&state, &RadarFilter::default())
            .await
            .expect("radar");
        assert_eq!(radar.sample_size, 2, "closed job is not in the sample");
        assert_eq!(radar.gaps[0].name, "Kubernetes");
        assert_eq!(radar.gaps[0].jobs, 2);
        assert_eq!(radar.strengths[0].name, "React");

        let filtered = study_radar(
            &state,
            &RadarFilter {
                role: "dev b".into(),
                ..RadarFilter::default()
            },
        )
        .await
        .expect("radar");
        assert_eq!(filtered.sample_size, 1);
        state.database.close().await;
    }
}
