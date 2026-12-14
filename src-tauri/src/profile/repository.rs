//! Persistência SQLite do perfil. Todas as escritas acontecem dentro da
//! transação recebida e verificam a revisão esperada antes de alterar dados.

use std::collections::{HashMap, HashSet};

use serde::de::DeserializeOwned;
use sqlx::SqliteConnection;

use super::domain::{
    normalize_key, CareerDirection, Certification, Education, Experience, JobPreferences, Language,
    PersonalVisibility, ProfileBasics, ProfileDocument, ProfileLinks, ProfileSection, Project,
    Skill, SkillEvidence,
};

const PROFILE_ID: i64 = 1;

#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("revisão do perfil divergente (atual {current})")]
    Conflict { current: i64 },
    #[error("item em uso: {field}")]
    InUse { field: String, message: String },
    #[error("referência desconhecida: {field}")]
    UnknownReference { field: String, message: String },
    #[error("dados do perfil ilegíveis")]
    Corrupt,
    #[error("falha no banco local")]
    Database(#[from] sqlx::Error),
}

type Result<T> = std::result::Result<T, RepositoryError>;

fn decode<T: DeserializeOwned>(value: &str) -> Result<T> {
    serde_json::from_str(value).map_err(|_| RepositoryError::Corrupt)
}

fn encode<T: serde::Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|_| RepositoryError::Corrupt)
}

// ---------------------------------------------------------------------------
// Leitura
// ---------------------------------------------------------------------------

type ProfileRow = (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
    Option<String>,
    Option<String>,
    String,
    i64,
    i64,
);

pub async fn load_profile(conn: &mut SqliteConnection) -> Result<ProfileDocument> {
    let row: Option<ProfileRow> = sqlx::query_as(
        "SELECT full_name, headline, summary, email, phone, city, region, country_code, links_json, seniority, free_context, visibility_json, revision, updated_at FROM profiles WHERE id = ?",
    )
    .bind(PROFILE_ID)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(row) = row else {
        return Ok(ProfileDocument::default());
    };
    let basics = ProfileBasics {
        full_name: row.0,
        headline: row.1,
        summary: row.2,
        email: row.3,
        phone: row.4,
        city: row.5,
        region: row.6,
        country_code: row.7,
        links: decode::<ProfileLinks>(&row.8)?,
        seniority: row.9,
        free_context: row.10,
        visibility: decode::<PersonalVisibility>(&row.11)?,
    };
    Ok(ProfileDocument {
        revision: row.12,
        updated_at: Some(row.13),
        basics,
        preferences: load_preferences(conn).await?,
        directions: load_directions(conn).await?,
        experiences: load_experiences(conn).await?,
        projects: load_projects(conn).await?,
        educations: load_educations(conn).await?,
        certifications: load_certifications(conn).await?,
        languages: load_languages(conn).await?,
        skills: load_skills(conn).await?,
    })
}

type PreferencesRow = (
    String,
    String,
    String,
    i64,
    String,
    Option<i64>,
    Option<i64>,
    Option<String>,
    Option<String>,
    String,
);

async fn load_preferences(conn: &mut SqliteConnection) -> Result<JobPreferences> {
    let row: Option<PreferencesRow> = sqlx::query_as(
        "SELECT workplaces_json, seniorities_json, regions_json, remote_brazil, contract_types_json, salary_min, salary_max, salary_currency, salary_period, exclusions_json FROM job_preferences WHERE profile_id = ?",
    )
    .bind(PROFILE_ID)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(row) = row else {
        return Ok(JobPreferences::default());
    };
    Ok(JobPreferences {
        workplaces: decode(&row.0)?,
        seniorities: decode(&row.1)?,
        regions: decode(&row.2)?,
        remote_brazil: row.3 == 1,
        contract_types: decode(&row.4)?,
        salary_min: row.5,
        salary_max: row.6,
        salary_currency: row.7,
        salary_period: row.8,
        exclusions: decode(&row.9)?,
    })
}

async fn load_directions(conn: &mut SqliteConnection) -> Result<Vec<CareerDirection>> {
    let rows: Vec<(i64, String, Option<String>, i64, String, String)> = sqlx::query_as(
        "SELECT id, name, objective, priority, roles_json, focus_skills_json FROM career_directions WHERE profile_id = ? ORDER BY sort_order, id",
    )
    .bind(PROFILE_ID)
    .fetch_all(&mut *conn)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(CareerDirection {
                id: Some(row.0),
                name: row.1,
                objective: row.2,
                priority: row.3,
                roles: decode(&row.4)?,
                focus_skills: decode(&row.5)?,
            })
        })
        .collect()
}

async fn load_stacks(
    conn: &mut SqliteConnection,
    link_table: &str,
    owner_column: &str,
    owner_table: &str,
) -> Result<HashMap<i64, Vec<String>>> {
    // Nomes de tabela/coluna são constantes internas, nunca entrada do usuário.
    let sql = format!(
        "SELECT l.{owner_column}, s.name FROM {link_table} l JOIN skills s ON s.id = l.skill_id JOIN {owner_table} o ON o.id = l.{owner_column} WHERE o.profile_id = ? ORDER BY l.{owner_column}, l.sort_order"
    );
    let rows: Vec<(i64, String)> = sqlx::query_as(&sql)
        .bind(PROFILE_ID)
        .fetch_all(&mut *conn)
        .await?;
    let mut stacks: HashMap<i64, Vec<String>> = HashMap::new();
    for (owner, name) in rows {
        stacks.entry(owner).or_default().push(name);
    }
    Ok(stacks)
}

type ExperienceRow = (
    i64,
    String,
    String,
    Option<String>,
    Option<String>,
    String,
    Option<String>,
    i64,
    Option<String>,
    String,
    String,
);

async fn load_experiences(conn: &mut SqliteConnection) -> Result<Vec<Experience>> {
    let rows: Vec<ExperienceRow> = sqlx::query_as(
        "SELECT id, company, role, employment_type, location, start_date, end_date, is_current, description, achievements_json, visibility FROM experiences WHERE profile_id = ? ORDER BY sort_order, id",
    )
    .bind(PROFILE_ID)
    .fetch_all(&mut *conn)
    .await?;
    let mut stacks = load_stacks(conn, "experience_skills", "experience_id", "experiences").await?;
    rows.into_iter()
        .map(|row| {
            Ok(Experience {
                id: Some(row.0),
                company: row.1,
                role: row.2,
                employment_type: row.3,
                location: row.4,
                start_date: row.5,
                end_date: row.6,
                is_current: row.7 == 1,
                description: row.8,
                achievements: decode(&row.9)?,
                stacks: stacks.remove(&row.0).unwrap_or_default(),
                visibility: row.10,
            })
        })
        .collect()
}

type ProjectRow = (
    i64,
    String,
    String,
    Option<String>,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
);

async fn load_projects(conn: &mut SqliteConnection) -> Result<Vec<Project>> {
    let rows: Vec<ProjectRow> = sqlx::query_as(
        "SELECT id, name, kind, description, features_json, repo_url, demo_url, start_date, end_date, visibility FROM projects WHERE profile_id = ? ORDER BY sort_order, id",
    )
    .bind(PROFILE_ID)
    .fetch_all(&mut *conn)
    .await?;
    let mut stacks = load_stacks(conn, "project_skills", "project_id", "projects").await?;
    rows.into_iter()
        .map(|row| {
            Ok(Project {
                id: Some(row.0),
                name: row.1,
                kind: row.2,
                description: row.3,
                features: decode(&row.4)?,
                repo_url: row.5,
                demo_url: row.6,
                start_date: row.7,
                end_date: row.8,
                stacks: stacks.remove(&row.0).unwrap_or_default(),
                visibility: row.9,
            })
        })
        .collect()
}

type EducationRow = (
    i64,
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<i64>,
    String,
);

async fn load_educations(conn: &mut SqliteConnection) -> Result<Vec<Education>> {
    let rows: Vec<EducationRow> = sqlx::query_as(
        "SELECT id, kind, institution, course, status, start_date, end_date, workload_hours, visibility FROM educations WHERE profile_id = ? ORDER BY sort_order, id",
    )
    .bind(PROFILE_ID)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Education {
            id: Some(row.0),
            kind: row.1,
            institution: row.2,
            course: row.3,
            status: row.4,
            start_date: row.5,
            end_date: row.6,
            workload_hours: row.7,
            visibility: row.8,
        })
        .collect())
}

type CertificationRow = (
    i64,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
);

async fn load_certifications(conn: &mut SqliteConnection) -> Result<Vec<Certification>> {
    let rows: Vec<CertificationRow> = sqlx::query_as(
        "SELECT id, title, issuer, issued_at, expires_at, credential_url, visibility FROM certifications WHERE profile_id = ? ORDER BY sort_order, id",
    )
    .bind(PROFILE_ID)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Certification {
            id: Some(row.0),
            title: row.1,
            issuer: row.2,
            issued_at: row.3,
            expires_at: row.4,
            credential_url: row.5,
            visibility: row.6,
        })
        .collect())
}

async fn load_languages(conn: &mut SqliteConnection) -> Result<Vec<Language>> {
    let rows: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT id, language, level, visibility FROM languages WHERE profile_id = ? ORDER BY sort_order, id",
    )
    .bind(PROFILE_ID)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Language {
            id: Some(row.0),
            language: row.1,
            level: row.2,
            visibility: row.3,
        })
        .collect())
}

type SkillRow = (
    i64,
    String,
    Option<String>,
    Option<String>,
    Option<f64>,
    Option<String>,
    String,
);

type EvidenceRow = (i64, Option<i64>, Option<i64>, Option<String>);

async fn load_skills(conn: &mut SqliteConnection) -> Result<Vec<Skill>> {
    let rows: Vec<SkillRow> = sqlx::query_as(
        "SELECT ps.id, s.name, ps.category, ps.level, ps.years_experience, ps.context, ps.visibility FROM profile_skills ps JOIN skills s ON s.id = ps.skill_id WHERE ps.profile_id = ? ORDER BY ps.sort_order, ps.id",
    )
    .bind(PROFILE_ID)
    .fetch_all(&mut *conn)
    .await?;
    let evidence_rows: Vec<EvidenceRow> = sqlx::query_as(
        "SELECT e.profile_skill_id, e.experience_id, e.project_id, e.description FROM skill_evidence e JOIN profile_skills ps ON ps.id = e.profile_skill_id WHERE ps.profile_id = ? ORDER BY e.profile_skill_id, e.sort_order, e.id",
    )
    .bind(PROFILE_ID)
    .fetch_all(&mut *conn)
    .await?;
    let mut evidence: HashMap<i64, Vec<SkillEvidence>> = HashMap::new();
    for (skill_id, experience_id, project_id, description) in evidence_rows {
        evidence.entry(skill_id).or_default().push(SkillEvidence {
            experience_id,
            project_id,
            description,
        });
    }
    Ok(rows
        .into_iter()
        .map(|row| Skill {
            id: Some(row.0),
            name: row.1,
            category: row.2,
            level: row.3,
            years_experience: row.4,
            context: row.5,
            visibility: row.6,
            evidence: evidence.remove(&row.0).unwrap_or_default(),
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Escrita
// ---------------------------------------------------------------------------

/// Confere a revisão esperada e avança a revisão, criando o perfil se preciso.
/// Retorna a nova revisão.
async fn bump_revision(conn: &mut SqliteConnection, expected: i64, now: i64) -> Result<i64> {
    let current: Option<i64> = sqlx::query_scalar("SELECT revision FROM profiles WHERE id = ?")
        .bind(PROFILE_ID)
        .fetch_optional(&mut *conn)
        .await?;
    let current_value = current.unwrap_or(0);
    if current_value != expected {
        return Err(RepositoryError::Conflict {
            current: current_value,
        });
    }
    if current.is_none() {
        sqlx::query(
            "INSERT INTO profiles (id, visibility_json, revision, created_at, updated_at) VALUES (?, ?, 1, ?, ?)",
        )
        .bind(PROFILE_ID)
        .bind(encode(&PersonalVisibility::default())?)
        .bind(now)
        .bind(now)
        .execute(&mut *conn)
        .await?;
        return Ok(1);
    }
    sqlx::query(
        "UPDATE profiles SET revision = revision + 1, updated_at = ? WHERE id = ? AND revision = ?",
    )
    .bind(now)
    .bind(PROFILE_ID)
    .bind(expected)
    .execute(&mut *conn)
    .await?;
    Ok(expected + 1)
}

pub async fn save_basics(
    conn: &mut SqliteConnection,
    expected: i64,
    basics: &ProfileBasics,
    now: i64,
) -> Result<i64> {
    let revision = bump_revision(conn, expected, now).await?;
    apply_basics(conn, basics).await?;
    apply_seniority(conn, basics.seniority.as_deref()).await?;
    Ok(revision)
}

async fn apply_basics(conn: &mut SqliteConnection, basics: &ProfileBasics) -> Result<()> {
    sqlx::query(
        "UPDATE profiles SET full_name = ?, headline = ?, summary = ?, email = ?, phone = ?, city = ?, region = ?, country_code = ?, links_json = ?, free_context = ?, visibility_json = ? WHERE id = ?",
    )
    .bind(&basics.full_name)
    .bind(&basics.headline)
    .bind(&basics.summary)
    .bind(&basics.email)
    .bind(&basics.phone)
    .bind(&basics.city)
    .bind(&basics.region)
    .bind(&basics.country_code)
    .bind(encode(&basics.links)?)
    .bind(&basics.free_context)
    .bind(encode(&basics.visibility)?)
    .bind(PROFILE_ID)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn apply_seniority(conn: &mut SqliteConnection, seniority: Option<&str>) -> Result<()> {
    sqlx::query("UPDATE profiles SET seniority = ? WHERE id = ?")
        .bind(seniority)
        .bind(PROFILE_ID)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub async fn save_preferences(
    conn: &mut SqliteConnection,
    expected: i64,
    preferences: &JobPreferences,
    now: i64,
) -> Result<i64> {
    let revision = bump_revision(conn, expected, now).await?;
    apply_preferences(conn, preferences, now).await?;
    Ok(revision)
}

async fn apply_preferences(
    conn: &mut SqliteConnection,
    preferences: &JobPreferences,
    now: i64,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO job_preferences (profile_id, workplaces_json, seniorities_json, regions_json, remote_brazil, contract_types_json, salary_min, salary_max, salary_currency, salary_period, exclusions_json, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(profile_id) DO UPDATE SET workplaces_json = excluded.workplaces_json, seniorities_json = excluded.seniorities_json, regions_json = excluded.regions_json, remote_brazil = excluded.remote_brazil, contract_types_json = excluded.contract_types_json, salary_min = excluded.salary_min, salary_max = excluded.salary_max, salary_currency = excluded.salary_currency, salary_period = excluded.salary_period, exclusions_json = excluded.exclusions_json, updated_at = excluded.updated_at",
    )
    .bind(PROFILE_ID)
    .bind(encode(&preferences.workplaces)?)
    .bind(encode(&preferences.seniorities)?)
    .bind(encode(&preferences.regions)?)
    .bind(i64::from(preferences.remote_brazil))
    .bind(encode(&preferences.contract_types)?)
    .bind(preferences.salary_min)
    .bind(preferences.salary_max)
    .bind(&preferences.salary_currency)
    .bind(&preferences.salary_period)
    .bind(encode(&preferences.exclusions)?)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn save_section(
    conn: &mut SqliteConnection,
    expected: i64,
    section: &ProfileSection,
    now: i64,
) -> Result<i64> {
    let revision = bump_revision(conn, expected, now).await?;
    apply_section(conn, section, now).await?;
    Ok(revision)
}

async fn apply_section(
    conn: &mut SqliteConnection,
    section: &ProfileSection,
    now: i64,
) -> Result<()> {
    match section {
        ProfileSection::Directions(items) => save_directions(conn, items, now).await?,
        ProfileSection::Experiences(items) => save_experiences(conn, items, now).await?,
        ProfileSection::Projects(items) => save_projects(conn, items, now).await?,
        ProfileSection::Educations(items) => save_educations(conn, items, now).await?,
        ProfileSection::Certifications(items) => save_certifications(conn, items, now).await?,
        ProfileSection::Languages(items) => save_languages(conn, items, now).await?,
        ProfileSection::Skills(items) => save_skills(conn, items, now).await?,
    }
    Ok(())
}

/// Grava várias partes do perfil com uma única revisão. As seções entram na
/// ordem em que chegam (o comando já as ordena: experiências e projetos antes
/// das competências, cujas evidências podem apontar para eles).
pub async fn save_bundle(
    conn: &mut SqliteConnection,
    expected: i64,
    basics: Option<&ProfileBasics>,
    seniority: Option<Option<&str>>,
    preferences: Option<&JobPreferences>,
    sections: &[ProfileSection],
    now: i64,
) -> Result<i64> {
    let revision = bump_revision(conn, expected, now).await?;
    if let Some(basics) = basics {
        apply_basics(conn, basics).await?;
    }
    if let Some(seniority) = seniority {
        apply_seniority(conn, seniority).await?;
    }
    if let Some(preferences) = preferences {
        apply_preferences(conn, preferences, now).await?;
    }
    for section in sections {
        apply_section(conn, section, now).await?;
    }
    Ok(revision)
}

/// Garante que ids enviados pertencem ao perfil e devolve os ids a remover.
async fn reconcile_ids(
    conn: &mut SqliteConnection,
    table: &str,
    section: &str,
    incoming: impl Iterator<Item = Option<i64>>,
) -> Result<Vec<i64>> {
    let sql = format!("SELECT id FROM {table} WHERE profile_id = ?");
    let existing: HashSet<i64> = sqlx::query_scalar::<_, i64>(&sql)
        .bind(PROFILE_ID)
        .fetch_all(&mut *conn)
        .await?
        .into_iter()
        .collect();
    let mut kept = HashSet::new();
    for (index, id) in incoming.enumerate() {
        if let Some(id) = id {
            if !existing.contains(&id) {
                return Err(RepositoryError::UnknownReference {
                    field: format!("{section}[{index}].id"),
                    message: "Este item não existe mais. Recarregue o perfil.".into(),
                });
            }
            kept.insert(id);
        }
    }
    let mut removed: Vec<i64> = existing.difference(&kept).copied().collect();
    removed.sort_unstable();
    Ok(removed)
}

async fn delete_ids(conn: &mut SqliteConnection, table: &str, ids: &[i64]) -> Result<()> {
    let sql = format!("DELETE FROM {table} WHERE id = ? AND profile_id = ?");
    for id in ids {
        sqlx::query(&sql)
            .bind(id)
            .bind(PROFILE_ID)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// Bloqueia a remoção de experiências/projetos usados como evidência.
async fn ensure_not_evidence(
    conn: &mut SqliteConnection,
    column: &str,
    ids: &[i64],
    section: &str,
    label: &str,
) -> Result<()> {
    let sql = format!(
        "SELECT s.name FROM skill_evidence e JOIN profile_skills ps ON ps.id = e.profile_skill_id JOIN skills s ON s.id = ps.skill_id WHERE e.{column} = ? LIMIT 1"
    );
    for id in ids {
        let skill: Option<String> = sqlx::query_scalar(&sql)
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?;
        if let Some(skill) = skill {
            return Err(RepositoryError::InUse {
                field: section.to_owned(),
                message: format!(
                    "{label} removido(a) é evidência da competência \"{skill}\". Remova a evidência antes."
                ),
            });
        }
    }
    Ok(())
}

async fn skill_id(conn: &mut SqliteConnection, name: &str, now: i64) -> Result<i64> {
    let key = normalize_key(name);
    sqlx::query(
        "INSERT INTO skills (name, normalized_key, created_at) VALUES (?, ?, ?) ON CONFLICT(normalized_key) DO NOTHING",
    )
    .bind(name)
    .bind(&key)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    Ok(
        sqlx::query_scalar("SELECT id FROM skills WHERE normalized_key = ?")
            .bind(&key)
            .fetch_one(&mut *conn)
            .await?,
    )
}

async fn replace_stacks(
    conn: &mut SqliteConnection,
    link_table: &str,
    owner_column: &str,
    owner_id: i64,
    stacks: &[String],
    now: i64,
) -> Result<()> {
    let delete = format!("DELETE FROM {link_table} WHERE {owner_column} = ?");
    sqlx::query(&delete)
        .bind(owner_id)
        .execute(&mut *conn)
        .await?;
    let insert =
        format!("INSERT INTO {link_table} ({owner_column}, skill_id, sort_order) VALUES (?, ?, ?)");
    for (order, name) in stacks.iter().enumerate() {
        let skill = skill_id(conn, name, now).await?;
        sqlx::query(&insert)
            .bind(owner_id)
            .bind(skill)
            .bind(order as i64)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

async fn save_directions(
    conn: &mut SqliteConnection,
    items: &[CareerDirection],
    now: i64,
) -> Result<()> {
    let removed = reconcile_ids(
        conn,
        "career_directions",
        "directions",
        items.iter().map(|i| i.id),
    )
    .await?;
    delete_ids(conn, "career_directions", &removed).await?;
    for (order, item) in items.iter().enumerate() {
        let roles = encode(&item.roles)?;
        let focus = encode(&item.focus_skills)?;
        match item.id {
            Some(id) => {
                sqlx::query("UPDATE career_directions SET name = ?, objective = ?, priority = ?, roles_json = ?, focus_skills_json = ?, sort_order = ?, updated_at = ? WHERE id = ? AND profile_id = ?")
                    .bind(&item.name).bind(&item.objective).bind(item.priority).bind(roles).bind(focus)
                    .bind(order as i64).bind(now).bind(id).bind(PROFILE_ID)
                    .execute(&mut *conn).await?;
            }
            None => {
                sqlx::query("INSERT INTO career_directions (profile_id, name, objective, priority, roles_json, focus_skills_json, sort_order, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)")
                    .bind(PROFILE_ID).bind(&item.name).bind(&item.objective).bind(item.priority).bind(roles).bind(focus)
                    .bind(order as i64).bind(now).bind(now)
                    .execute(&mut *conn).await?;
            }
        }
    }
    Ok(())
}

async fn save_experiences(
    conn: &mut SqliteConnection,
    items: &[Experience],
    now: i64,
) -> Result<()> {
    let removed = reconcile_ids(
        conn,
        "experiences",
        "experiences",
        items.iter().map(|i| i.id),
    )
    .await?;
    ensure_not_evidence(
        conn,
        "experience_id",
        &removed,
        "experiences",
        "Experiência",
    )
    .await?;
    delete_ids(conn, "experiences", &removed).await?;
    for (order, item) in items.iter().enumerate() {
        let achievements = encode(&item.achievements)?;
        let id = match item.id {
            Some(id) => {
                sqlx::query("UPDATE experiences SET company = ?, role = ?, employment_type = ?, location = ?, start_date = ?, end_date = ?, is_current = ?, description = ?, achievements_json = ?, visibility = ?, sort_order = ?, updated_at = ? WHERE id = ? AND profile_id = ?")
                    .bind(&item.company).bind(&item.role).bind(&item.employment_type).bind(&item.location)
                    .bind(&item.start_date).bind(&item.end_date).bind(i64::from(item.is_current)).bind(&item.description)
                    .bind(achievements).bind(&item.visibility).bind(order as i64).bind(now).bind(id).bind(PROFILE_ID)
                    .execute(&mut *conn).await?;
                id
            }
            None => sqlx::query("INSERT INTO experiences (profile_id, company, role, employment_type, location, start_date, end_date, is_current, description, achievements_json, visibility, sort_order, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
                .bind(PROFILE_ID).bind(&item.company).bind(&item.role).bind(&item.employment_type).bind(&item.location)
                .bind(&item.start_date).bind(&item.end_date).bind(i64::from(item.is_current)).bind(&item.description)
                .bind(achievements).bind(&item.visibility).bind(order as i64).bind(now).bind(now)
                .execute(&mut *conn).await?.last_insert_rowid(),
        };
        replace_stacks(
            conn,
            "experience_skills",
            "experience_id",
            id,
            &item.stacks,
            now,
        )
        .await?;
    }
    Ok(())
}

async fn save_projects(conn: &mut SqliteConnection, items: &[Project], now: i64) -> Result<()> {
    let removed = reconcile_ids(conn, "projects", "projects", items.iter().map(|i| i.id)).await?;
    ensure_not_evidence(conn, "project_id", &removed, "projects", "Projeto").await?;
    delete_ids(conn, "projects", &removed).await?;
    for (order, item) in items.iter().enumerate() {
        let features = encode(&item.features)?;
        let id = match item.id {
            Some(id) => {
                sqlx::query("UPDATE projects SET name = ?, kind = ?, description = ?, features_json = ?, repo_url = ?, demo_url = ?, start_date = ?, end_date = ?, visibility = ?, sort_order = ?, updated_at = ? WHERE id = ? AND profile_id = ?")
                    .bind(&item.name).bind(&item.kind).bind(&item.description).bind(features).bind(&item.repo_url)
                    .bind(&item.demo_url).bind(&item.start_date).bind(&item.end_date).bind(&item.visibility)
                    .bind(order as i64).bind(now).bind(id).bind(PROFILE_ID)
                    .execute(&mut *conn).await?;
                id
            }
            None => sqlx::query("INSERT INTO projects (profile_id, name, kind, description, features_json, repo_url, demo_url, start_date, end_date, visibility, sort_order, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
                .bind(PROFILE_ID).bind(&item.name).bind(&item.kind).bind(&item.description).bind(features)
                .bind(&item.repo_url).bind(&item.demo_url).bind(&item.start_date).bind(&item.end_date)
                .bind(&item.visibility).bind(order as i64).bind(now).bind(now)
                .execute(&mut *conn).await?.last_insert_rowid(),
        };
        replace_stacks(conn, "project_skills", "project_id", id, &item.stacks, now).await?;
    }
    Ok(())
}

async fn save_educations(conn: &mut SqliteConnection, items: &[Education], now: i64) -> Result<()> {
    let removed =
        reconcile_ids(conn, "educations", "educations", items.iter().map(|i| i.id)).await?;
    delete_ids(conn, "educations", &removed).await?;
    for (order, item) in items.iter().enumerate() {
        match item.id {
            Some(id) => {
                sqlx::query("UPDATE educations SET kind = ?, institution = ?, course = ?, status = ?, start_date = ?, end_date = ?, workload_hours = ?, visibility = ?, sort_order = ?, updated_at = ? WHERE id = ? AND profile_id = ?")
                    .bind(&item.kind).bind(&item.institution).bind(&item.course).bind(&item.status)
                    .bind(&item.start_date).bind(&item.end_date).bind(item.workload_hours).bind(&item.visibility)
                    .bind(order as i64).bind(now).bind(id).bind(PROFILE_ID)
                    .execute(&mut *conn).await?;
            }
            None => {
                sqlx::query("INSERT INTO educations (profile_id, kind, institution, course, status, start_date, end_date, workload_hours, visibility, sort_order, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
                    .bind(PROFILE_ID).bind(&item.kind).bind(&item.institution).bind(&item.course).bind(&item.status)
                    .bind(&item.start_date).bind(&item.end_date).bind(item.workload_hours).bind(&item.visibility)
                    .bind(order as i64).bind(now).bind(now)
                    .execute(&mut *conn).await?;
            }
        }
    }
    Ok(())
}

async fn save_certifications(
    conn: &mut SqliteConnection,
    items: &[Certification],
    now: i64,
) -> Result<()> {
    let removed = reconcile_ids(
        conn,
        "certifications",
        "certifications",
        items.iter().map(|i| i.id),
    )
    .await?;
    delete_ids(conn, "certifications", &removed).await?;
    for (order, item) in items.iter().enumerate() {
        match item.id {
            Some(id) => {
                sqlx::query("UPDATE certifications SET title = ?, issuer = ?, issued_at = ?, expires_at = ?, credential_url = ?, visibility = ?, sort_order = ?, updated_at = ? WHERE id = ? AND profile_id = ?")
                    .bind(&item.title).bind(&item.issuer).bind(&item.issued_at).bind(&item.expires_at)
                    .bind(&item.credential_url).bind(&item.visibility).bind(order as i64).bind(now).bind(id).bind(PROFILE_ID)
                    .execute(&mut *conn).await?;
            }
            None => {
                sqlx::query("INSERT INTO certifications (profile_id, title, issuer, issued_at, expires_at, credential_url, visibility, sort_order, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
                    .bind(PROFILE_ID).bind(&item.title).bind(&item.issuer).bind(&item.issued_at).bind(&item.expires_at)
                    .bind(&item.credential_url).bind(&item.visibility).bind(order as i64).bind(now).bind(now)
                    .execute(&mut *conn).await?;
            }
        }
    }
    Ok(())
}

/// Idiomas não são referenciados por outras tabelas: a lista é substituída
/// inteira, evitando conflito de UNIQUE ao trocar nomes entre linhas.
async fn save_languages(conn: &mut SqliteConnection, items: &[Language], now: i64) -> Result<()> {
    reconcile_ids(conn, "languages", "languages", items.iter().map(|i| i.id)).await?;
    sqlx::query("DELETE FROM languages WHERE profile_id = ?")
        .bind(PROFILE_ID)
        .execute(&mut *conn)
        .await?;
    for (order, item) in items.iter().enumerate() {
        sqlx::query("INSERT INTO languages (profile_id, language, normalized_key, level, visibility, sort_order, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(PROFILE_ID).bind(&item.language).bind(normalize_key(&item.language)).bind(&item.level)
            .bind(&item.visibility).bind(order as i64).bind(now).bind(now)
            .execute(&mut *conn).await?;
    }
    Ok(())
}

/// Competências do perfil são substituídas inteiras (evidências em cascata);
/// o catálogo `skills` é preservado para o dicionário do matching.
async fn save_skills(conn: &mut SqliteConnection, items: &[Skill], now: i64) -> Result<()> {
    reconcile_ids(conn, "profile_skills", "skills", items.iter().map(|i| i.id)).await?;
    let experiences: HashSet<i64> =
        sqlx::query_scalar::<_, i64>("SELECT id FROM experiences WHERE profile_id = ?")
            .bind(PROFILE_ID)
            .fetch_all(&mut *conn)
            .await?
            .into_iter()
            .collect();
    let projects: HashSet<i64> =
        sqlx::query_scalar::<_, i64>("SELECT id FROM projects WHERE profile_id = ?")
            .bind(PROFILE_ID)
            .fetch_all(&mut *conn)
            .await?
            .into_iter()
            .collect();
    for (index, item) in items.iter().enumerate() {
        for (evidence_index, evidence) in item.evidence.iter().enumerate() {
            let field = format!("skills[{index}].evidence[{evidence_index}]");
            if matches!(evidence.experience_id, Some(id) if !experiences.contains(&id)) {
                return Err(RepositoryError::UnknownReference {
                    field: format!("{field}.experienceId"),
                    message: "A experiência vinculada não existe. Salve as experiências antes."
                        .into(),
                });
            }
            if matches!(evidence.project_id, Some(id) if !projects.contains(&id)) {
                return Err(RepositoryError::UnknownReference {
                    field: format!("{field}.projectId"),
                    message: "O projeto vinculado não existe. Salve os projetos antes.".into(),
                });
            }
        }
    }
    sqlx::query("DELETE FROM profile_skills WHERE profile_id = ?")
        .bind(PROFILE_ID)
        .execute(&mut *conn)
        .await?;
    for (order, item) in items.iter().enumerate() {
        let skill = skill_id(conn, &item.name, now).await?;
        let profile_skill = sqlx::query("INSERT INTO profile_skills (profile_id, skill_id, category, level, years_experience, context, visibility, sort_order, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(PROFILE_ID).bind(skill).bind(&item.category).bind(&item.level).bind(item.years_experience)
            .bind(&item.context).bind(&item.visibility).bind(order as i64).bind(now).bind(now)
            .execute(&mut *conn).await?.last_insert_rowid();
        for (evidence_order, evidence) in item.evidence.iter().enumerate() {
            sqlx::query("INSERT INTO skill_evidence (profile_skill_id, experience_id, project_id, description, sort_order) VALUES (?, ?, ?, ?, ?)")
                .bind(profile_skill).bind(evidence.experience_id).bind(evidence.project_id)
                .bind(&evidence.description).bind(evidence_order as i64)
                .execute(&mut *conn).await?;
        }
    }
    Ok(())
}
