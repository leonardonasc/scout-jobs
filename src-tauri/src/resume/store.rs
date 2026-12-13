//! Persistência de currículos: versões imutáveis com cópia do perfil e da
//! vaga usados. Nada é apagado automaticamente.

use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{Row, SqlitePool};

use super::build::{JobContext, TEMPLATE_KEY, TEMPLATE_VERSION};
use super::document::ResumeDocument;
use crate::profile::repository::load_profile;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database")]
    Database(#[from] sqlx::Error),
    #[error("profile")]
    Profile,
    #[error("json")]
    Json(#[from] serde_json::Error),
}

pub struct JobRecord {
    pub id: i64,
    pub context: JobContext,
    pub content_hash: String,
}

pub async fn load_job(pool: &SqlitePool, public_id: &str) -> Result<Option<JobRecord>, StoreError> {
    let row = sqlx::query(
        "SELECT j.id, j.title, c.name, j.description_plain, j.content_hash
         FROM jobs j LEFT JOIN companies c ON c.id = j.company_id WHERE j.public_id = ?",
    )
    .bind(public_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|row| JobRecord {
        id: row.get(0),
        context: JobContext {
            title: row.get(1),
            company: row.get(2),
            description: row.get::<Option<String>, _>(3).unwrap_or_default(),
        },
        content_hash: row.get(4),
    }))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionSummary {
    pub id: i64,
    pub version_no: i64,
    pub generator: String,
    pub language: String,
    pub page_count: i64,
    pub profile_revision: i64,
    pub created_at: i64,
    pub exports: i64,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// Cópia do perfil atual (deduplicada pelo hash). Devolve id e revisão.
pub async fn snapshot_profile(
    tx: &mut sqlx::SqliteConnection,
    now: i64,
) -> Result<(i64, i64), StoreError> {
    let profile = load_profile(tx).await.map_err(|_| StoreError::Profile)?;
    let content = serde_json::to_string(&profile)?;
    let hash = sha256_hex(content.as_bytes());
    sqlx::query(
        "INSERT INTO profile_snapshots (revision, content_json, content_hash, created_at)
         VALUES (?, ?, ?, ?) ON CONFLICT(content_hash) DO NOTHING",
    )
    .bind(profile.revision)
    .bind(&content)
    .bind(&hash)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    Ok(
        sqlx::query_as("SELECT id, revision FROM profile_snapshots WHERE content_hash = ?")
            .bind(&hash)
            .fetch_one(&mut *tx)
            .await?,
    )
}

pub struct NewVersion<'a> {
    pub job: &'a JobRecord,
    pub document: &'a ResumeDocument,
    pub generator: &'a str,
    pub page_count: usize,
    pub now: i64,
}

/// Salva uma nova versão com a cópia do perfil atual, tudo numa transação.
pub async fn save_version(
    pool: &SqlitePool,
    new: NewVersion<'_>,
) -> Result<VersionSummary, StoreError> {
    let mut tx = pool.begin().await?;
    let (snapshot_id, revision) = snapshot_profile(&mut tx, new.now).await?;

    let title = match &new.job.context.company {
        Some(company) => format!("{} — {company}", new.job.context.title),
        None => new.job.context.title.clone(),
    };
    sqlx::query(
        "INSERT INTO resumes (job_id, title, created_at, updated_at) VALUES (?, ?, ?, ?)
         ON CONFLICT(job_id) DO UPDATE SET title = excluded.title, updated_at = excluded.updated_at",
    )
    .bind(new.job.id)
    .bind(&title)
    .bind(new.now)
    .bind(new.now)
    .execute(&mut *tx)
    .await?;
    let resume_id: i64 = sqlx::query_scalar("SELECT id FROM resumes WHERE job_id = ?")
        .bind(new.job.id)
        .fetch_one(&mut *tx)
        .await?;
    let version_no: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(version_no), 0) + 1 FROM resume_versions WHERE resume_id = ?",
    )
    .bind(resume_id)
    .fetch_one(&mut *tx)
    .await?;
    let job_snapshot = serde_json::json!({
        "title": new.job.context.title,
        "company": new.job.context.company,
        "description": new.job.context.description,
        "contentHash": new.job.content_hash,
    });
    let page_count = i64::try_from(new.page_count).unwrap_or(i64::MAX);
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO resume_versions (resume_id, version_no, profile_snapshot_id, job_snapshot_json,
            template_key, template_version, language, generator, document_json, page_count, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(resume_id)
    .bind(version_no)
    .bind(snapshot_id)
    .bind(job_snapshot.to_string())
    .bind(TEMPLATE_KEY)
    .bind(TEMPLATE_VERSION)
    .bind(&new.document.language)
    .bind(new.generator)
    .bind(serde_json::to_string(new.document)?)
    .bind(page_count)
    .bind(new.now)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(VersionSummary {
        id,
        version_no,
        generator: new.generator.to_string(),
        language: new.document.language.clone(),
        page_count,
        profile_revision: revision,
        created_at: new.now,
        exports: 0,
    })
}

pub async fn list_versions(
    pool: &SqlitePool,
    job_id: i64,
) -> Result<Vec<VersionSummary>, StoreError> {
    let rows = sqlx::query(
        "SELECT v.id, v.version_no, v.generator, v.language, v.page_count, s.revision, v.created_at,
                (SELECT COUNT(*) FROM resume_exports e WHERE e.version_id = v.id)
         FROM resume_versions v
         JOIN resumes r ON r.id = v.resume_id
         JOIN profile_snapshots s ON s.id = v.profile_snapshot_id
         WHERE r.job_id = ? ORDER BY v.version_no DESC",
    )
    .bind(job_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| VersionSummary {
            id: row.get(0),
            version_no: row.get(1),
            generator: row.get(2),
            language: row.get(3),
            page_count: row.get(4),
            profile_revision: row.get(5),
            created_at: row.get(6),
            exports: row.get(7),
        })
        .collect())
}

/// Documento de uma versão da vaga indicada.
pub async fn version_document(
    pool: &SqlitePool,
    job_id: i64,
    version_id: i64,
) -> Result<Option<(i64, ResumeDocument)>, StoreError> {
    let row: Option<(i64, String)> = sqlx::query_as(
        "SELECT v.version_no, v.document_json FROM resume_versions v
         JOIN resumes r ON r.id = v.resume_id WHERE r.job_id = ? AND v.id = ?",
    )
    .bind(job_id)
    .bind(version_id)
    .fetch_optional(pool)
    .await?;
    match row {
        Some((number, json)) => Ok(Some((number, serde_json::from_str(&json)?))),
        None => Ok(None),
    }
}

pub async fn record_export(
    pool: &SqlitePool,
    version_id: i64,
    format: &str,
    file_name: &str,
    sha256: &str,
    now: i64,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO resume_exports (version_id, format, file_name, sha256, created_at)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(version_id)
    .bind(format)
    .bind(file_name)
    .bind(sha256)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumeListItem {
    pub job_id: String,
    pub job_title: String,
    pub company: Option<String>,
    pub job_status: String,
    pub versions: i64,
    pub latest_version_no: i64,
    pub latest_generator: String,
    pub updated_at: i64,
    pub exports: i64,
}

/// Currículos salvos, um por vaga, do mais recente para o mais antigo.
pub async fn list_resumes(pool: &SqlitePool) -> Result<Vec<ResumeListItem>, StoreError> {
    let rows = sqlx::query(
        "SELECT j.public_id, j.title, c.name, j.status,
                (SELECT COUNT(*) FROM resume_versions v WHERE v.resume_id = r.id),
                v.version_no, v.generator, v.created_at,
                (SELECT COUNT(*) FROM resume_exports e JOIN resume_versions x ON x.id = e.version_id WHERE x.resume_id = r.id)
         FROM resumes r
         JOIN jobs j ON j.id = r.job_id
         LEFT JOIN companies c ON c.id = j.company_id
         JOIN resume_versions v ON v.resume_id = r.id
              AND v.version_no = (SELECT MAX(version_no) FROM resume_versions WHERE resume_id = r.id)
         ORDER BY v.created_at DESC, r.id DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| ResumeListItem {
            job_id: row.get(0),
            job_title: row.get(1),
            company: row.get(2),
            job_status: row.get(3),
            versions: row.get(4),
            latest_version_no: row.get(5),
            latest_generator: row.get(6),
            updated_at: row.get(7),
            exports: row.get(8),
        })
        .collect())
}
