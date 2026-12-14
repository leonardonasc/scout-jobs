//! Catálogo embutido de fontes (Fase 8): APIs públicas de vagas e páginas
//! públicas de empresas, conferidas antes de entrar no arquivo
//! `catalog/sources.json`. Vem cadastrado no app, mas nada é consultado até a
//! pessoa confirmar no assistente "Encontrar vagas para o seu perfil"; a
//! confirmação ativa as fontes escolhidas com os cargos do perfil e pede a
//! primeira coleta ao agendador.

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::{AppHandle, Manager, State};

use crate::app_state::AppState;
use crate::collection_commands::IpcError;
use crate::collectors::SourceFilter;
use crate::profile::domain::ProfileDocument;

const CATALOG_JSON: &str = include_str!("../catalog/sources.json");
const MAX_ROLES: usize = 10;
const MAX_ROLE_CHARS: usize = 80;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub version: u32,
    pub checked_at: String,
    pub sources: Vec<CatalogEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    pub key: String,
    pub name: String,
    /// `api` (agregador público) ou `company` (página de uma empresa).
    pub kind: String,
    pub adapter: String,
    pub url: String,
    pub interval_seconds: i64,
    pub description: String,
    #[serde(default)]
    pub terms: Option<String>,
}

pub fn catalog() -> Result<Catalog, IpcError> {
    serde_json::from_str(CATALOG_JSON)
        .map_err(|_| IpcError::invalid("O catálogo de fontes embutido está inválido."))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogView {
    pub version: u32,
    pub checked_at: String,
    /// Cargos do perfil usados no filtro e na busca.
    pub roles: Vec<String>,
    /// Termos enviados às APIs com busca (em inglês).
    pub search_terms: Vec<String>,
    /// Habilidades principais (usadas para ordenar por compatibilidade).
    pub skills: Vec<String>,
    /// Senioridade do perfil (topo de "Meu contexto").
    pub seniority: Option<String>,
    /// Senioridades aceitas pelo filtro das fontes do catálogo.
    pub seniorities: Vec<String>,
    pub entries: Vec<CatalogEntryView>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntryView {
    pub key: String,
    pub name: String,
    pub kind: String,
    pub url: String,
    pub description: String,
    pub terms: Option<String>,
    pub interval_seconds: i64,
    /// Já existe uma fonte com o mesmo endereço.
    pub registered: bool,
    pub active: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivationResult {
    pub activated: usize,
    pub created: usize,
}

/// Cargos desejados: direções de carreira (por prioridade); sem direções, os
/// cargos das experiências, mais recente primeiro. Sem repetição.
pub fn profile_roles(profile: &ProfileDocument) -> Vec<String> {
    let mut directions = profile.directions.iter().collect::<Vec<_>>();
    directions.sort_by_key(|direction| direction.priority);
    let mut candidates = directions
        .iter()
        .flat_map(|direction| direction.roles.iter().cloned())
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        let mut experiences = profile.experiences.iter().collect::<Vec<_>>();
        experiences.sort_by(|a, b| {
            b.is_current
                .cmp(&a.is_current)
                .then_with(|| b.start_date.cmp(&a.start_date))
        });
        candidates = experiences.iter().map(|exp| exp.role.clone()).collect();
    }
    let mut roles: Vec<String> = Vec::new();
    for role in candidates {
        let role = role.trim().chars().take(MAX_ROLE_CHARS).collect::<String>();
        if !role.is_empty() && !roles.iter().any(|r| r.eq_ignore_ascii_case(&role)) {
            roles.push(role);
        }
        if roles.len() == MAX_ROLES {
            break;
        }
    }
    roles
}

/// Habilidades principais: as das direções primeiro, depois as do perfil.
pub fn profile_skills(profile: &ProfileDocument, limit: usize) -> Vec<String> {
    let mut directions = profile.directions.iter().collect::<Vec<_>>();
    directions.sort_by_key(|direction| direction.priority);
    let mut skills: Vec<String> = Vec::new();
    let candidates = directions
        .iter()
        .flat_map(|direction| direction.focus_skills.iter().cloned())
        .chain(profile.skills.iter().map(|skill| skill.name.clone()));
    for skill in candidates {
        let skill = skill.trim().to_owned();
        if !skill.is_empty() && !skills.iter().any(|s| s.eq_ignore_ascii_case(&skill)) {
            skills.push(skill);
        }
        if skills.len() == limit {
            break;
        }
    }
    skills
}

/// Senioridades aceitas pelo filtro: as preferências, se houver; senão a
/// senioridade do topo de "Meu contexto" e as vizinhas (o matching dá nota
/// parcial a um nível de distância). Vazio = não filtra.
pub fn wanted_seniorities(profile: &ProfileDocument) -> Vec<String> {
    use crate::profile::domain::SENIORITIES;
    if !profile.preferences.seniorities.is_empty() {
        return profile.preferences.seniorities.clone();
    }
    let Some(level) = profile
        .basics
        .seniority
        .as_deref()
        .and_then(|value| SENIORITIES.iter().position(|item| *item == value))
    else {
        return Vec::new();
    };
    SENIORITIES[level.saturating_sub(1)..(level + 2).min(SENIORITIES.len())]
        .iter()
        .map(|value| (*value).to_owned())
        .collect()
}

/// Filtro das fontes do catálogo a partir do perfil. Remoto no Brasil fica
/// liberado (a maioria das vagas das APIs é remota); senioridade só filtra se
/// o perfil disser qual é, mantendo títulos sem senioridade.
pub fn profile_filter(profile: &ProfileDocument, roles: Vec<String>) -> SourceFilter {
    let mut seniorities = wanted_seniorities(profile);
    if !seniorities.is_empty() {
        seniorities.push("unknown".into());
    }
    let region = profile
        .preferences
        .regions
        .first()
        .cloned()
        .or_else(|| profile.basics.region.clone())
        .unwrap_or_default()
        .chars()
        .take(100)
        .collect();
    SourceFilter {
        desired_roles: roles,
        seniorities,
        region,
        remote_brazil: true,
    }
}

async fn load_profile(pool: &SqlitePool) -> Result<ProfileDocument, IpcError> {
    let mut conn = pool.acquire().await.map_err(|_| IpcError::database())?;
    crate::profile::repository::load_profile(&mut conn)
        .await
        .map_err(|_| IpcError::database())
}

#[tauri::command]
pub async fn get_source_catalog(state: State<'_, AppState>) -> Result<CatalogView, IpcError> {
    let catalog = catalog()?;
    let profile = load_profile(&state.database).await?;
    let roles = profile_roles(&profile);
    let registered: Vec<(String, String, String, i64)> =
        sqlx::query_as("SELECT adapter, url, status, enabled FROM job_sources")
            .fetch_all(&state.database)
            .await
            .map_err(|_| IpcError::database())?;
    let entries = catalog
        .sources
        .into_iter()
        .map(|entry| {
            let found = registered
                .iter()
                .find(|(adapter, url, _, _)| *adapter == entry.adapter && *url == entry.url);
            CatalogEntryView {
                registered: found.is_some(),
                active: found
                    .is_some_and(|(_, _, status, enabled)| status == "active" && *enabled == 1),
                key: entry.key,
                name: entry.name,
                kind: entry.kind,
                url: entry.url,
                description: entry.description,
                terms: entry.terms,
                interval_seconds: entry.interval_seconds,
            }
        })
        .collect();
    Ok(CatalogView {
        version: catalog.version,
        checked_at: catalog.checked_at,
        search_terms: crate::collectors_api::search_terms(&roles),
        skills: profile_skills(&profile, 8),
        seniority: profile.basics.seniority.clone(),
        seniorities: wanted_seniorities(&profile),
        roles,
        entries,
    })
}

/// Ativa as fontes escolhidas no assistente e pede a primeira coleta. A
/// confirmação da pessoa na tela (com o resumo do que será consultado e os
/// termos de cada API) é o aceite que a validação manual pedia.
#[tauri::command]
pub async fn activate_catalog_sources(
    app: AppHandle,
    state: State<'_, AppState>,
    keys: Vec<String>,
) -> Result<ActivationResult, IpcError> {
    let catalog = catalog()?;
    if keys.is_empty() || keys.len() > catalog.sources.len() {
        return Err(IpcError::invalid("Escolha ao menos uma fonte."));
    }
    let chosen = keys
        .iter()
        .map(|key| {
            catalog
                .sources
                .iter()
                .find(|entry| entry.key == *key)
                .ok_or_else(|| IpcError::invalid("Uma das fontes escolhidas não está no catálogo."))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let profile = load_profile(&state.database).await?;
    let roles = profile_roles(&profile);
    if roles.is_empty() {
        return Err(IpcError::invalid(
            "Importe o currículo ou informe ao menos um cargo no Perfil antes de buscar vagas.",
        ));
    }
    let filter = profile_filter(&profile, roles);
    crate::bootstrap::ensure_growth_room(&state.app_data_dir, 64 * 1024)
        .await
        .map_err(|_| {
            IpcError::invalid("A cota local ou o espaço livre não comporta esta operação.")
        })?;
    let result = {
        let _writer = state.writer.lock().await;
        activate(&state.database, &chosen, &filter, now_millis()).await?
    };
    if let Some(scheduler) = app.try_state::<crate::scheduler::Scheduler>() {
        scheduler.collect_all_now();
    }
    Ok(result)
}

pub async fn activate(
    pool: &SqlitePool,
    chosen: &[&CatalogEntry],
    filter: &SourceFilter,
    now: i64,
) -> Result<ActivationResult, IpcError> {
    let config = serde_json::json!({"filters": filter, "catalog": true}).to_string();
    let mut tx = pool.begin().await.map_err(|_| IpcError::database())?;
    let mut created = 0;
    for entry in chosen {
        // Confere o endereço com as mesmas regras do cadastro manual.
        crate::collection_commands::canonical_board_url(&entry.adapter, &entry.url)
            .map_err(IpcError::invalid)?;
        let existing: Option<(i64, String)> = sqlx::query_as(
            "SELECT s.id, c.config_json FROM job_sources s JOIN source_configs c ON c.source_id = s.id WHERE s.adapter = ? AND s.url = ?",
        )
        .bind(&entry.adapter)
        .bind(&entry.url)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| IpcError::database())?;
        match existing {
            None => {
                let id: i64 = sqlx::query_scalar(
                    "INSERT INTO job_sources (name, url, adapter, status, enabled, interval_seconds, created_at, updated_at) VALUES (?, ?, ?, 'active', 1, ?, ?, ?) RETURNING id",
                )
                .bind(&entry.name)
                .bind(&entry.url)
                .bind(&entry.adapter)
                .bind(entry.interval_seconds.max(3600))
                .bind(now)
                .bind(now)
                .fetch_one(&mut *tx)
                .await
                .map_err(|_| IpcError::database())?;
                sqlx::query(
                    "INSERT INTO source_configs (source_id, schema_version, config_json, policy_reviewed_at) VALUES (?, 1, ?, ?)",
                )
                .bind(id)
                .bind(&config)
                .bind(now)
                .execute(&mut *tx)
                .await
                .map_err(|_| IpcError::database())?;
                created += 1;
            }
            Some((id, current)) => {
                // Filtros feitos à mão numa fonte já cadastrada são mantidos;
                // os do catálogo (ou nenhum) seguem o perfil atual.
                let value: serde_json::Value =
                    serde_json::from_str(&current).unwrap_or(serde_json::Value::Null);
                let managed = value.get("catalog").and_then(serde_json::Value::as_bool)
                    == Some(true)
                    || value.get("filters").is_none_or(serde_json::Value::is_null);
                if managed && current != config {
                    sqlx::query("UPDATE source_configs SET config_json = ? WHERE source_id = ?")
                        .bind(&config)
                        .bind(id)
                        .execute(&mut *tx)
                        .await
                        .map_err(|_| IpcError::database())?;
                    sqlx::query(
                        "UPDATE job_sources SET scope_revision = scope_revision + 1 WHERE id = ?",
                    )
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|_| IpcError::database())?;
                }
                sqlx::query(
                    "UPDATE source_configs SET policy_reviewed_at = COALESCE(policy_reviewed_at, ?) WHERE source_id = ?",
                )
                .bind(now)
                .bind(id)
                .execute(&mut *tx)
                .await
                .map_err(|_| IpcError::database())?;
                sqlx::query(
                    "UPDATE job_sources SET status = 'active', enabled = 1, updated_at = ? WHERE id = ?",
                )
                .bind(now)
                .bind(id)
                .execute(&mut *tx)
                .await
                .map_err(|_| IpcError::database())?;
            }
        }
    }
    tx.commit().await.map_err(|_| IpcError::database())?;
    Ok(ActivationResult {
        activated: chosen.len(),
        created,
    })
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| i64::try_from(value.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::domain::{CareerDirection, Experience};

    #[test]
    fn embedded_catalog_is_valid_and_unique() {
        let catalog = catalog().expect("catálogo");
        assert!(catalog.version >= 1);
        let mut keys = std::collections::HashSet::new();
        let mut addresses = std::collections::HashSet::new();
        for entry in &catalog.sources {
            assert!(
                keys.insert(entry.key.clone()),
                "chave repetida {}",
                entry.key
            );
            assert!(addresses.insert((entry.adapter.clone(), entry.url.clone())));
            let (_, _, canonical) =
                crate::collection_commands::canonical_board_url(&entry.adapter, &entry.url)
                    .unwrap_or_else(|_| panic!("endereço inválido {}", entry.key));
            assert_eq!(
                canonical, entry.url,
                "use o endereço canônico em {}",
                entry.key
            );
            assert!(matches!(entry.kind.as_str(), "api" | "company"));
            assert!(entry.interval_seconds >= 3600);
            if entry.kind == "api" {
                assert!(
                    entry.terms.is_some(),
                    "API sem termos registrados: {}",
                    entry.key
                );
            }
        }
        // Remotive: no máximo 4 consultas por dia.
        let remotive = catalog
            .sources
            .iter()
            .find(|e| e.key == "remotive")
            .expect("remotive");
        assert!(remotive.interval_seconds >= 6 * 3600);
    }

    fn profile_with(
        directions: Vec<CareerDirection>,
        experiences: Vec<Experience>,
    ) -> ProfileDocument {
        ProfileDocument {
            directions,
            experiences,
            ..ProfileDocument::default()
        }
    }

    #[test]
    fn roles_come_from_directions_then_experiences() {
        let profile = profile_with(
            vec![
                CareerDirection {
                    name: "B".into(),
                    priority: 2,
                    roles: vec!["Analista de Dados".into()],
                    ..CareerDirection::default()
                },
                CareerDirection {
                    name: "A".into(),
                    priority: 1,
                    roles: vec![
                        "Desenvolvedor Full Stack".into(),
                        "desenvolvedor full stack".into(),
                    ],
                    focus_skills: vec!["React".into()],
                    ..CareerDirection::default()
                },
            ],
            vec![],
        );
        assert_eq!(
            profile_roles(&profile),
            ["Desenvolvedor Full Stack", "Analista de Dados"]
        );
        assert_eq!(profile_skills(&profile, 8), ["React"]);

        let profile = profile_with(
            vec![],
            vec![
                Experience {
                    role: "Estagiário de Suporte".into(),
                    start_date: "2022-01".into(),
                    ..Experience::default()
                },
                Experience {
                    role: "Desenvolvedor Front-end".into(),
                    start_date: "2024-03".into(),
                    is_current: true,
                    ..Experience::default()
                },
            ],
        );
        assert_eq!(
            profile_roles(&profile),
            ["Desenvolvedor Front-end", "Estagiário de Suporte"]
        );
        assert!(profile_roles(&ProfileDocument::default()).is_empty());
    }

    #[test]
    fn filter_keeps_titles_without_seniority() {
        let mut profile = ProfileDocument::default();
        assert!(profile_filter(&profile, vec!["Dev".into()])
            .seniorities
            .is_empty());
        profile.preferences.seniorities = vec!["junior".into()];
        profile.preferences.regions = vec!["São Paulo".into()];
        let filter = profile_filter(&profile, vec!["Dev".into()]);
        assert_eq!(filter.seniorities, ["junior", "unknown"]);
        assert_eq!(filter.region, "São Paulo");
        assert!(filter.remote_brazil);

        // Sem preferências: a senioridade do perfil e as vizinhas.
        let mut profile = ProfileDocument::default();
        profile.basics.seniority = Some("junior".into());
        assert_eq!(
            profile_filter(&profile, vec!["Dev".into()]).seniorities,
            ["trainee", "junior", "mid", "unknown"]
        );
        profile.basics.seniority = Some("internship".into());
        assert_eq!(wanted_seniorities(&profile), ["internship", "trainee"]);
        profile.basics.seniority = Some("lead".into());
        assert_eq!(wanted_seniorities(&profile), ["senior", "lead"]);
    }

    #[tokio::test]
    async fn activation_creates_once_and_keeps_manual_filters() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("pool");
        crate::bootstrap::MIGRATOR
            .run(&pool)
            .await
            .expect("migrations");
        let catalog = catalog().expect("catálogo");
        let pick = |key: &str| {
            catalog
                .sources
                .iter()
                .find(|e| e.key == key)
                .expect("entrada")
        };
        let filter = SourceFilter {
            desired_roles: vec!["Desenvolvedor".into()],
            seniorities: vec![],
            region: String::new(),
            remote_brazil: true,
        };
        // Uma fonte já cadastrada à mão, com filtro próprio.
        sqlx::query("INSERT INTO job_sources (id, name, url, adapter, status, created_at, updated_at) VALUES (7, 'VTEX', 'https://boards.greenhouse.io/vtex', 'greenhouse', 'draft', 1, 1)")
            .execute(&pool).await.expect("fonte");
        sqlx::query("INSERT INTO source_configs (source_id, schema_version, config_json) VALUES (7, 1, '{\"filters\":{\"desiredRoles\":[\"QA\"],\"seniorities\":[],\"region\":\"\",\"remoteBrazil\":false}}')")
            .execute(&pool).await.expect("config");

        let chosen = [pick("himalayas"), pick("remotive"), pick("gh-vtex")];
        let result = activate(&pool, &chosen, &filter, 10).await.expect("ativa");
        assert_eq!((result.activated, result.created), (3, 2));
        let again = activate(&pool, &chosen, &filter, 20)
            .await
            .expect("ativa de novo");
        assert_eq!(again.created, 0);

        let rows: Vec<(String, String, i64, i64)> = sqlx::query_as(
            "SELECT adapter, status, enabled, interval_seconds FROM job_sources ORDER BY id",
        )
        .fetch_all(&pool)
        .await
        .expect("fontes");
        assert_eq!(rows.len(), 3);
        assert!(rows
            .iter()
            .all(|(_, status, enabled, _)| status == "active" && *enabled == 1));
        assert!(rows
            .iter()
            .any(|(adapter, _, _, interval)| adapter == "remotive" && *interval == 21600));
        let vtex: String =
            sqlx::query_scalar("SELECT config_json FROM source_configs WHERE source_id = 7")
                .fetch_one(&pool)
                .await
                .expect("config vtex");
        assert!(vtex.contains("QA"), "filtro manual preservado");
        let reviewed: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM source_configs WHERE policy_reviewed_at IS NOT NULL",
        )
        .fetch_one(&pool)
        .await
        .expect("revisão");
        assert_eq!(reviewed, 3);
    }
}
