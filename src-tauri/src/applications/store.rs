//! Persistência das candidaturas: etapas, candidaturas, histórico, notas e
//! contatos. Tudo em transação; nada é apagado (candidaturas são arquivadas).

use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, SqlitePool, Transaction};

use super::AppError;

const MAX_STAGES: usize = 20;
const MAX_NAME: usize = 40;
const MAX_TEXT: usize = 4_000;
const MAX_SHORT: usize = 300;
/// Sugestão de follow-up depois de marcar como enviada.
pub const FOLLOW_UP_MS: i64 = 7 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Stage {
    pub id: i64,
    pub name: String,
    pub sort_order: i64,
    pub terminal_kind: Option<String>,
    pub marks_applied: bool,
    pub active: bool,
    /// Candidaturas (inclusive arquivadas) nesta etapa.
    pub in_use: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StageInput {
    pub id: Option<i64>,
    pub name: String,
    pub terminal_kind: Option<String>,
    #[serde(default)]
    pub marks_applied: bool,
    #[serde(default = "yes")]
    pub active: bool,
}

/// id, título, empresa, link e fonte da vaga coletada.
type JobSnapshot = (i64, String, Option<String>, Option<String>, Option<String>);
/// título, empresa, link, envio, versão do currículo e carta.
type DetailsRow = (
    String,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
);
/// título, fonte, envio, versão do currículo e se houve retorno.
type StatsRow = (String, Option<String>, Option<i64>, Option<i64>, bool);

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationSummary {
    pub public_id: String,
    pub job_public_id: Option<String>,
    pub stage_id: i64,
    pub title: String,
    pub company: Option<String>,
    pub url: Option<String>,
    pub source: Option<String>,
    pub applied_at: Option<i64>,
    pub archived_at: Option<i64>,
    pub closure_reason: Option<String>,
    pub resume_version_no: Option<i64>,
    pub match_score: Option<i64>,
    pub next_event_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub id: i64,
    pub event_type: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub occurred_at: i64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: i64,
    pub text: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    #[serde(default)]
    pub id: i64,
    pub name: String,
    pub role: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub link: Option<String>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct DocumentOption {
    pub id: i64,
    pub label: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationDetail {
    pub summary: ApplicationSummary,
    pub resume_version_id: Option<i64>,
    pub cover_letter_id: Option<i64>,
    pub history: Vec<HistoryItem>,
    pub notes: Vec<Note>,
    pub contacts: Vec<Contact>,
    /// Versões de currículo salvas para a vaga (escolha da versão enviada).
    pub resume_versions: Vec<DocumentOption>,
    pub cover_letters: Vec<DocumentOption>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewApplication {
    pub job_id: Option<String>,
    pub title: Option<String>,
    pub company: Option<String>,
    pub url: Option<String>,
    pub stage_id: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetailsInput {
    pub title: String,
    pub company: Option<String>,
    pub url: Option<String>,
    pub applied_at: Option<i64>,
    pub resume_version_id: Option<i64>,
    pub cover_letter_id: Option<i64>,
}

pub fn clean(value: Option<String>, max: usize) -> Option<String> {
    value
        .map(|text| text.trim().chars().take(max).collect::<String>())
        .filter(|text| !text.is_empty() && !text.chars().any(|c| c.is_control() && c != '\n'))
}

fn safe_url(value: Option<String>) -> Result<Option<String>, AppError> {
    let Some(url) = clean(value, 2048) else {
        return Ok(None);
    };
    let parsed = reqwest::Url::parse(&url)
        .map_err(|_| AppError::invalid("Use um link http(s) válido para a vaga."))?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err(AppError::invalid("Use um link http(s) válido para a vaga."));
    }
    Ok(Some(url))
}

async fn event(
    tx: &mut Transaction<'_, Sqlite>,
    application_id: i64,
    event_type: &str,
    old_value: Option<&str>,
    new_value: Option<&str>,
    now: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO application_events (application_id, event_type, old_value, new_value, occurred_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(application_id)
    .bind(event_type)
    .bind(old_value)
    .bind(new_value)
    .bind(now)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

// ------------------------------------------------------------------ etapas

pub async fn list_stages(pool: &SqlitePool) -> Result<Vec<Stage>, AppError> {
    Ok(sqlx::query_as(
        "SELECT s.id, s.name, s.sort_order, s.terminal_kind, s.marks_applied, s.active,
                (SELECT COUNT(*) FROM applications a WHERE a.stage_id = s.id) AS in_use
         FROM application_stages s ORDER BY s.sort_order, s.id",
    )
    .fetch_all(pool)
    .await?)
}

/// Grava a lista de etapas na ordem recebida. Etapas existentes podem ser
/// renomeadas, reordenadas e desativadas (só se nenhuma candidatura estiver
/// nelas); nenhuma é apagada.
pub async fn save_stages(
    pool: &SqlitePool,
    inputs: Vec<StageInput>,
    now: i64,
) -> Result<Vec<Stage>, AppError> {
    if inputs.is_empty() || inputs.len() > MAX_STAGES {
        return Err(AppError::invalid("Use de 1 a 20 etapas."));
    }
    let existing = list_stages(pool).await?;
    let mut seen_ids = std::collections::HashSet::new();
    let mut names = std::collections::HashSet::new();
    for input in &inputs {
        let name = input.name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME {
            return Err(AppError::invalid(
                "Cada etapa precisa de um nome de até 40 letras.",
            ));
        }
        if !names.insert(name.to_lowercase()) {
            return Err(AppError::invalid("Há duas etapas com o mesmo nome."));
        }
        if input
            .terminal_kind
            .as_deref()
            .is_some_and(|kind| !matches!(kind, "hired" | "rejected" | "withdrawn"))
        {
            return Err(AppError::invalid("Tipo de encerramento desconhecido."));
        }
        if let Some(id) = input.id {
            let Some(stage) = existing.iter().find(|stage| stage.id == id) else {
                return Err(AppError::invalid(
                    "Uma das etapas não existe mais. Recarregue.",
                ));
            };
            if !seen_ids.insert(id) {
                return Err(AppError::invalid("Etapa repetida na lista."));
            }
            if !input.active && stage.in_use > 0 {
                return Err(AppError::invalid(
                    "Mova as candidaturas desta etapa antes de desativá-la.",
                ));
            }
        }
    }
    if let Some(missing) = existing.iter().find(|stage| !seen_ids.contains(&stage.id)) {
        // Etapas não são apagadas: a lista precisa trazer todas.
        let _ = missing;
        return Err(AppError::invalid(
            "A lista de etapas está incompleta. Recarregue.",
        ));
    }
    if !inputs
        .iter()
        .any(|input| input.active && input.terminal_kind.is_none())
    {
        return Err(AppError::invalid(
            "Mantenha ao menos uma etapa ativa em andamento.",
        ));
    }
    let mut tx = pool.begin().await?;
    for (index, input) in inputs.iter().enumerate() {
        let order = index as i64 + 1;
        match input.id {
            Some(id) => {
                sqlx::query(
                    "UPDATE application_stages SET name = ?, sort_order = ?, terminal_kind = ?, marks_applied = ?, active = ? WHERE id = ?",
                )
                .bind(input.name.trim())
                .bind(order)
                .bind(&input.terminal_kind)
                .bind(input.marks_applied)
                .bind(input.active)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            }
            None => {
                sqlx::query(
                    "INSERT INTO application_stages (name, sort_order, terminal_kind, marks_applied, active, created_at) VALUES (?, ?, ?, ?, ?, ?)",
                )
                .bind(input.name.trim())
                .bind(order)
                .bind(&input.terminal_kind)
                .bind(input.marks_applied)
                .bind(input.active)
                .bind(now)
                .execute(&mut *tx)
                .await?;
            }
        }
    }
    tx.commit().await?;
    list_stages(pool).await
}

async fn active_stage(
    tx: &mut Transaction<'_, Sqlite>,
    stage_id: i64,
) -> Result<(String, Option<String>, bool), AppError> {
    sqlx::query_as::<_, (String, Option<String>, bool)>(
        "SELECT name, terminal_kind, marks_applied FROM application_stages WHERE id = ? AND active = 1",
    )
    .bind(stage_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| AppError::invalid("Escolha uma etapa ativa."))
}

// ------------------------------------------------------------ candidaturas

const SUMMARY_SQL: &str = "SELECT a.public_id, j.public_id AS job_public_id, a.stage_id,
        a.title_snapshot AS title, a.company_snapshot AS company, a.url_snapshot AS url,
        a.source_snapshot AS source, a.applied_at, a.archived_at, a.closure_reason,
        rv.version_no AS resume_version_no, m.score AS match_score,
        (SELECT MIN(e.starts_at) FROM calendar_events e WHERE e.application_id = a.id
           AND e.cancelled_at IS NULL AND e.starts_at >= ?) AS next_event_at,
        a.created_at, a.updated_at
    FROM applications a
    LEFT JOIN jobs j ON j.id = a.job_id
    LEFT JOIN job_matches m ON m.job_id = a.job_id
    LEFT JOIN resume_versions rv ON rv.id = a.resume_version_id";

pub async fn list(
    pool: &SqlitePool,
    include_archived: bool,
    now: i64,
) -> Result<Vec<ApplicationSummary>, AppError> {
    let sql = format!(
        "{SUMMARY_SQL} WHERE (? = 1 OR a.archived_at IS NULL) ORDER BY a.updated_at DESC, a.id DESC LIMIT 1000"
    );
    Ok(sqlx::query_as(&sql)
        .bind(now)
        .bind(include_archived)
        .fetch_all(pool)
        .await?)
}

async fn internal_id(pool: &SqlitePool, public_id: &str) -> Result<(i64, Option<i64>), AppError> {
    sqlx::query_as("SELECT id, job_id FROM applications WHERE public_id = ?")
        .bind(public_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(AppError::not_found)
}

pub async fn get(
    pool: &SqlitePool,
    public_id: &str,
    now: i64,
) -> Result<ApplicationDetail, AppError> {
    let (id, job_id) = internal_id(pool, public_id).await?;
    let sql = format!("{SUMMARY_SQL} WHERE a.id = ?");
    let summary: ApplicationSummary = sqlx::query_as(&sql)
        .bind(now)
        .bind(id)
        .fetch_one(pool)
        .await?;
    let (resume_version_id, cover_letter_id): (Option<i64>, Option<i64>) =
        sqlx::query_as("SELECT resume_version_id, cover_letter_id FROM applications WHERE id = ?")
            .bind(id)
            .fetch_one(pool)
            .await?;
    let history = sqlx::query_as(
        "SELECT id, event_type, old_value, new_value, occurred_at FROM application_events WHERE application_id = ? ORDER BY occurred_at DESC, id DESC",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let notes = sqlx::query_as(
        "SELECT id, text, created_at FROM application_notes WHERE application_id = ? ORDER BY created_at DESC, id DESC",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let contacts = sqlx::query_as(
        "SELECT id, name, role, email, phone, link FROM application_contacts WHERE application_id = ? ORDER BY id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let (resume_versions, cover_letters) = match job_id {
        Some(job_id) => (
            sqlx::query_as(
                "SELECT v.id, 'Versão ' || v.version_no || ' (' || v.language || ')' AS label, v.created_at
                 FROM resume_versions v JOIN resumes r ON r.id = v.resume_id WHERE r.job_id = ? ORDER BY v.version_no DESC",
            )
            .bind(job_id)
            .fetch_all(pool)
            .await?,
            sqlx::query_as(
                "SELECT id, CASE kind WHEN 'letter' THEN 'Carta' ELSE 'Resposta' END || ' (' || language || ')' AS label, created_at
                 FROM cover_letters WHERE job_id = ? ORDER BY created_at DESC",
            )
            .bind(job_id)
            .fetch_all(pool)
            .await?,
        ),
        None => (Vec::new(), Vec::new()),
    };
    Ok(ApplicationDetail {
        summary,
        resume_version_id,
        cover_letter_id,
        history,
        notes,
        contacts,
        resume_versions,
        cover_letters,
    })
}

/// Registra uma candidatura. Abrir o link de uma vaga nunca chama isto: é
/// sempre um pedido explícito da pessoa.
pub async fn create(
    pool: &SqlitePool,
    input: NewApplication,
    now: i64,
) -> Result<String, AppError> {
    let mut tx = pool.begin().await?;
    let stage_id = match input.stage_id {
        Some(id) => id,
        None => sqlx::query_scalar(
            "SELECT id FROM application_stages WHERE active = 1 AND terminal_kind IS NULL ORDER BY sort_order LIMIT 1",
        )
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::invalid("Não há etapa ativa para começar."))?,
    };
    let (stage_name, _, marks_applied) = active_stage(&mut tx, stage_id).await?;
    let (job_id, title, company, url, source) = match &input.job_id {
        Some(job_public_id) => {
            let row: Option<JobSnapshot> =
                sqlx::query_as(
                    "SELECT j.id, j.title, c.name,
                        COALESCE((SELECT e.original_url FROM job_source_entries e WHERE e.job_id = j.id ORDER BY e.id LIMIT 1),
                                 (SELECT mj.url FROM manual_job_entries mj WHERE mj.job_id = j.id)),
                        COALESCE((SELECT s.name FROM job_source_entries e JOIN job_sources s ON s.id = e.source_id WHERE e.job_id = j.id ORDER BY e.id LIMIT 1),
                                 CASE WHEN EXISTS(SELECT 1 FROM manual_job_entries mj WHERE mj.job_id = j.id) THEN 'Importada manualmente' END)
                     FROM jobs j LEFT JOIN companies c ON c.id = j.company_id WHERE j.public_id = ?",
                )
                .bind(job_public_id)
                .fetch_optional(&mut *tx)
                .await?;
            let (job_id, title, company, url, source) = row.ok_or_else(AppError::not_found)?;
            let existing: Option<String> =
                sqlx::query_scalar("SELECT public_id FROM applications WHERE job_id = ?")
                    .bind(job_id)
                    .fetch_optional(&mut *tx)
                    .await?;
            if let Some(existing) = existing {
                return Err(AppError::duplicate(existing));
            }
            (Some(job_id), title, company, url, source)
        }
        None => {
            let title = clean(input.title, MAX_SHORT)
                .ok_or_else(|| AppError::invalid("Informe o cargo da candidatura."))?;
            (
                None,
                title,
                clean(input.company, MAX_SHORT),
                safe_url(input.url)?,
                Some("Externa".to_owned()),
            )
        }
    };
    let applied_at = marks_applied.then_some(now);
    let (id, public_id): (i64, String) = sqlx::query_as(
        "INSERT INTO applications (job_id, stage_id, title_snapshot, company_snapshot, url_snapshot, source_snapshot, applied_at, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id, public_id",
    )
    .bind(job_id)
    .bind(stage_id)
    .bind(&title)
    .bind(&company)
    .bind(&url)
    .bind(&source)
    .bind(applied_at)
    .bind(now)
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;
    event(&mut tx, id, "created", None, Some(&stage_name), now).await?;
    if marks_applied {
        suggest_follow_up(&mut tx, id, &title, now).await?;
    }
    tx.commit().await?;
    Ok(public_id)
}

async fn suggest_follow_up(
    tx: &mut Transaction<'_, Sqlite>,
    application_id: i64,
    title: &str,
    now: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT OR IGNORE INTO reminders (application_id, title, due_at, origin, dedup_key, created_at)
         VALUES (?, ?, ?, 'suggested', ?, ?)",
    )
    .bind(application_id)
    .bind(format!("Pedir retorno: {}", title.chars().take(120).collect::<String>()))
    .bind(now + FOLLOW_UP_MS)
    .bind(format!("followup:{application_id}"))
    .bind(now)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn move_to(
    pool: &SqlitePool,
    public_id: &str,
    stage_id: i64,
    now: i64,
) -> Result<(), AppError> {
    let (id, _) = internal_id(pool, public_id).await?;
    let mut tx = pool.begin().await?;
    let (current_stage, title, applied_at): (i64, String, Option<i64>) = sqlx::query_as(
        "SELECT stage_id, title_snapshot, applied_at FROM applications WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if current_stage == stage_id {
        return Ok(());
    }
    let old_name: String = sqlx::query_scalar("SELECT name FROM application_stages WHERE id = ?")
        .bind(current_stage)
        .fetch_one(&mut *tx)
        .await?;
    let (new_name, _, marks_applied) = active_stage(&mut tx, stage_id).await?;
    sqlx::query("UPDATE applications SET stage_id = ?, updated_at = ? WHERE id = ?")
        .bind(stage_id)
        .bind(now)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    event(&mut tx, id, "stage", Some(&old_name), Some(&new_name), now).await?;
    if marks_applied && applied_at.is_none() {
        sqlx::query("UPDATE applications SET applied_at = ? WHERE id = ?")
            .bind(now)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        event(&mut tx, id, "applied", None, Some(&now.to_string()), now).await?;
        suggest_follow_up(&mut tx, id, &title, now).await?;
    }
    // Saiu de "candidatado": o follow-up sugerido e ainda pendente perde o sentido.
    if !marks_applied {
        sqlx::query(
            "UPDATE reminders SET state = 'dismissed' WHERE dedup_key = ? AND state = 'pending' AND delivered_at IS NULL",
        )
        .bind(format!("followup:{id}"))
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn update_details(
    pool: &SqlitePool,
    public_id: &str,
    input: DetailsInput,
    now: i64,
) -> Result<(), AppError> {
    let (id, job_id) = internal_id(pool, public_id).await?;
    let title = clean(Some(input.title), MAX_SHORT)
        .ok_or_else(|| AppError::invalid("Informe o cargo da candidatura."))?;
    let company = clean(input.company, MAX_SHORT);
    let url = safe_url(input.url)?;
    if input
        .applied_at
        .is_some_and(|at| at <= 0 || at > now + 24 * 60 * 60 * 1000)
    {
        return Err(AppError::invalid(
            "A data de envio não pode estar no futuro.",
        ));
    }
    let mut tx = pool.begin().await?;
    // Documentos vinculados precisam ser da mesma vaga (versão exata enviada).
    if let Some(version) = input.resume_version_id {
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resume_versions v JOIN resumes r ON r.id = v.resume_id WHERE v.id = ? AND r.job_id IS ?)",
        )
        .bind(version)
        .bind(job_id)
        .fetch_one(&mut *tx)
        .await?;
        if !ok || job_id.is_none() {
            return Err(AppError::invalid(
                "Essa versão de currículo não é desta vaga.",
            ));
        }
    }
    if let Some(letter) = input.cover_letter_id {
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM cover_letters WHERE id = ? AND job_id IS ?)",
        )
        .bind(letter)
        .bind(job_id)
        .fetch_one(&mut *tx)
        .await?;
        if !ok || job_id.is_none() {
            return Err(AppError::invalid("Essa carta não é desta vaga."));
        }
    }
    let before: DetailsRow =
        sqlx::query_as(
            "SELECT title_snapshot, company_snapshot, url_snapshot, applied_at, resume_version_id, cover_letter_id FROM applications WHERE id = ?",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE applications SET title_snapshot = ?, company_snapshot = ?, url_snapshot = ?, applied_at = ?, resume_version_id = ?, cover_letter_id = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&title)
    .bind(&company)
    .bind(&url)
    .bind(input.applied_at)
    .bind(input.resume_version_id)
    .bind(input.cover_letter_id)
    .bind(now)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let as_text = |value: Option<i64>| value.map(|v| v.to_string());
    if before.3 != input.applied_at {
        event(
            &mut tx,
            id,
            "applied",
            as_text(before.3).as_deref(),
            as_text(input.applied_at).as_deref(),
            now,
        )
        .await?;
    }
    if before.4 != input.resume_version_id {
        event(
            &mut tx,
            id,
            "resume",
            as_text(before.4).as_deref(),
            as_text(input.resume_version_id).as_deref(),
            now,
        )
        .await?;
    }
    if before.5 != input.cover_letter_id {
        event(
            &mut tx,
            id,
            "letter",
            as_text(before.5).as_deref(),
            as_text(input.cover_letter_id).as_deref(),
            now,
        )
        .await?;
    }
    if before.0 != title || before.1 != company || before.2 != url {
        event(&mut tx, id, "details", None, None, now).await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn add_note(
    pool: &SqlitePool,
    public_id: &str,
    text: String,
    now: i64,
) -> Result<(), AppError> {
    let (id, _) = internal_id(pool, public_id).await?;
    let text = clean(Some(text), MAX_TEXT).ok_or_else(|| AppError::invalid("Escreva a nota."))?;
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO application_notes (application_id, text, created_at) VALUES (?, ?, ?)",
    )
    .bind(id)
    .bind(&text)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE applications SET updated_at = ? WHERE id = ?")
        .bind(now)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn add_contact(
    pool: &SqlitePool,
    public_id: &str,
    contact: Contact,
    now: i64,
) -> Result<(), AppError> {
    let (id, _) = internal_id(pool, public_id).await?;
    let name = clean(Some(contact.name), MAX_SHORT)
        .ok_or_else(|| AppError::invalid("Informe o nome do contato."))?;
    sqlx::query(
        "INSERT INTO application_contacts (application_id, name, role, email, phone, link, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(name)
    .bind(clean(contact.role, MAX_SHORT))
    .bind(clean(contact.email, MAX_SHORT))
    .bind(clean(contact.phone, 60))
    .bind(clean(contact.link, 2048))
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn set_archived(
    pool: &SqlitePool,
    public_id: &str,
    archived: bool,
    reason: Option<String>,
    now: i64,
) -> Result<(), AppError> {
    let (id, _) = internal_id(pool, public_id).await?;
    let reason = clean(reason, MAX_SHORT);
    let mut tx = pool.begin().await?;
    if archived {
        sqlx::query(
            "UPDATE applications SET archived_at = COALESCE(archived_at, ?), closure_reason = ?, updated_at = ? WHERE id = ?",
        )
        .bind(now)
        .bind(&reason)
        .bind(now)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        event(&mut tx, id, "archived", None, reason.as_deref(), now).await?;
    } else {
        sqlx::query("UPDATE applications SET archived_at = NULL, updated_at = ? WHERE id = ?")
            .bind(now)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        event(&mut tx, id, "unarchived", None, None, now).await?;
    }
    tx.commit().await?;
    Ok(())
}

// ------------------------------------------------------------ estatísticas

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Bucket {
    pub key: String,
    /// Candidaturas enviadas (com data de envio) neste grupo.
    pub applied: i64,
    /// Das enviadas, quantas tiveram retorno: passaram de uma etapa
    /// "candidatado" para qualquer outra depois do envio.
    pub responded: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub total: i64,
    pub active: i64,
    pub archived: i64,
    pub applied: i64,
    pub responded: i64,
    pub by_stage: Vec<(i64, i64)>,
    pub by_source: Vec<Bucket>,
    pub by_month: Vec<Bucket>,
    pub by_resume: Vec<Bucket>,
    pub by_role: Vec<Bucket>,
}

/// Cargo agrupado: título sem senioridade nem detalhes entre parênteses.
pub fn role_key(title: &str) -> String {
    let base = title
        .split(['(', '|', '[', '/'])
        .next()
        .unwrap_or(title)
        .split(" - ")
        .next()
        .unwrap_or(title);
    let words = crate::matching::text::fold(base)
        .split_whitespace()
        .filter(|word| {
            !matches!(
                *word,
                "jr" | "junior"
                    | "pleno"
                    | "senior"
                    | "sr"
                    | "estagio"
                    | "estagiario"
                    | "estagiaria"
                    | "trainee"
                    | "mid"
                    | "lead"
                    | "i"
                    | "ii"
                    | "iii"
            )
        })
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if words.is_empty() {
        "outros".into()
    } else {
        words.join(" ")
    }
}

pub async fn stats(pool: &SqlitePool) -> Result<Stats, AppError> {
    let (total, active, archived): (i64, i64, i64) = sqlx::query_as(
        "SELECT COUNT(*), COALESCE(SUM(archived_at IS NULL), 0), COALESCE(SUM(archived_at IS NOT NULL), 0) FROM applications",
    )
    .fetch_one(pool)
    .await?;
    let by_stage = sqlx::query_as("SELECT stage_id, COUNT(*) FROM applications GROUP BY stage_id")
        .fetch_all(pool)
        .await?;
    // Retorno: depois da data de envio, alguma mudança de etapa.
    let rows: Vec<StatsRow> = sqlx::query_as(
        "SELECT a.title_snapshot, a.source_snapshot, a.applied_at, a.resume_version_id,
                EXISTS(SELECT 1 FROM application_events e WHERE e.application_id = a.id
                       AND e.event_type = 'stage' AND e.occurred_at > a.applied_at) AS responded
         FROM applications a WHERE a.applied_at IS NOT NULL",
    )
    .fetch_all(pool)
    .await?;
    let mut buckets: [std::collections::BTreeMap<String, (i64, i64)>; 4] = Default::default();
    let mut responded_total = 0;
    for (title, source, applied_at, resume, responded) in &rows {
        responded_total += i64::from(*responded);
        let month = applied_at
            .and_then(|ms| time::OffsetDateTime::from_unix_timestamp(ms / 1000).ok())
            .map(|date| format!("{:04}-{:02}", date.year(), u8::from(date.month())))
            .unwrap_or_default();
        let keys = [
            source.clone().unwrap_or_else(|| "Sem fonte".into()),
            month,
            if resume.is_some() {
                "Com currículo do Scout"
            } else {
                "Sem currículo vinculado"
            }
            .to_owned(),
            role_key(title),
        ];
        for (map, key) in buckets.iter_mut().zip(keys) {
            let entry = map.entry(key).or_default();
            entry.0 += 1;
            entry.1 += i64::from(*responded);
        }
    }
    let to_vec = |map: &std::collections::BTreeMap<String, (i64, i64)>| {
        let mut list = map
            .iter()
            .map(|(key, (applied, responded))| Bucket {
                key: key.clone(),
                applied: *applied,
                responded: *responded,
            })
            .collect::<Vec<_>>();
        list.sort_by(|a, b| b.applied.cmp(&a.applied).then_with(|| a.key.cmp(&b.key)));
        list
    };
    let mut by_month = to_vec(&buckets[1]);
    by_month.sort_by(|a, b| b.key.cmp(&a.key));
    Ok(Stats {
        total,
        active,
        archived,
        applied: rows.len() as i64,
        responded: responded_total,
        by_stage,
        by_source: to_vec(&buckets[0]),
        by_month,
        by_resume: to_vec(&buckets[2]),
        by_role: to_vec(&buckets[3]).into_iter().take(10).collect(),
    })
}
