//! Importação manual de vaga (JOB-06): a pessoa cola o texto ou indica a URL.
//! Por URL, uma única requisição iniciada por ela lê o JSON-LD `JobPosting`;
//! sites cujos termos proíbem acesso automatizado ficam só como link.
//! Nada é gravado sem revisão: os comandos de prévia não tocam no banco.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use tauri::{AppHandle, Emitter, State};

use crate::app_state::AppState;
use crate::collectors::{html_to_plain_text, infer_seniority};
use crate::http_client::SafeHttpClient;
use crate::matching::extract::{self, Tier};

const MAX_TITLE: usize = 300;
const MAX_COMPANY: usize = 200;
const MAX_DESCRIPTION: usize = 60_000;
const MAX_FIELD: usize = 200;
const MAX_URL: usize = 2_048;

/// Sites que proíbem robôs/crawlers nos termos (COLLECTORS.md) ou que ainda
/// não foram validados para leitura automática: a URL vira só link.
const LINK_ONLY_SITES: &[(&str, &str)] = &[
    ("linkedin.com", "LinkedIn"),
    ("indeed.com", "Indeed"),
    ("indeed.com.br", "Indeed"),
    ("glassdoor.com", "Glassdoor"),
    ("glassdoor.com.br", "Glassdoor"),
    ("infojobs.com.br", "InfoJobs"),
    ("gupy.io", "Gupy"),
    // Busca do Google (Google Jobs): robots.txt proíbe /search e os termos
    // proíbem acesso automatizado contra essas instruções (14/12/2026).
    ("google.com", "Google"),
    ("google.com.br", "Google"),
    // Sem API nem permissão explícita; termos proíbem uso do conteúdo da
    // plataforma sem consentimento (14/12/2026). Fica como link até decisão.
    ("trabalhabrasil.com.br", "Trabalha Brasil"),
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportError {
    code: &'static str,
    message: String,
    retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    field: Option<String>,
}

fn field_error(field: &str, message: &str) -> ImportError {
    ImportError {
        code: "invalid_input",
        message: message.into(),
        retryable: false,
        field: Some(field.into()),
    }
}

fn database_error() -> ImportError {
    ImportError {
        code: "database_error",
        message: "Não foi possível concluir a operação no banco local.".into(),
        retryable: true,
        field: None,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ManualJob {
    pub title: String,
    pub company: Option<String>,
    pub description: String,
    pub location: Option<String>,
    /// remote | hybrid | onsite
    pub workplace: Option<String>,
    pub seniority: Option<String>,
    pub employment_type: Option<String>,
    pub url: Option<String>,
    /// Data de publicação (ms desde a época), quando a página informa.
    pub published_at: Option<i64>,
}

fn clean(value: &str, max: usize, field: &str, multiline: bool) -> Result<String, ImportError> {
    if value
        .chars()
        .any(|c| c.is_control() && !(multiline && (c == '\n' || c == '\t' || c == '\r')))
    {
        return Err(field_error(field, "Contém caracteres inválidos."));
    }
    let value = value.replace("\r\n", "\n").trim().to_string();
    if value.chars().count() > max {
        return Err(field_error(field, "Texto longo demais."));
    }
    Ok(value)
}

fn optional(
    value: &Option<String>,
    max: usize,
    field: &str,
) -> Result<Option<String>, ImportError> {
    value
        .as_deref()
        .map(|text| clean(text, max, field, false))
        .transpose()
        .map(|text| text.filter(|text| !text.is_empty()))
}

/// URL da vaga: só http(s), sem credenciais.
pub fn parse_job_url(value: &str) -> Result<reqwest::Url, ImportError> {
    let value = value.trim();
    if value.len() > MAX_URL {
        return Err(field_error("url", "Link longo demais."));
    }
    let url = reqwest::Url::parse(value).map_err(|_| {
        field_error(
            "url",
            "Link inválido. Use o endereço completo, com https://.",
        )
    })?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(field_error(
            "url",
            "Link inválido. Use o endereço completo, com https://.",
        ));
    }
    Ok(url)
}

impl ManualJob {
    pub fn validated(self) -> Result<Self, ImportError> {
        let title = clean(&self.title, MAX_TITLE, "title", false)?;
        if title.is_empty() {
            return Err(field_error("title", "Informe o título da vaga."));
        }
        let description = clean(&self.description, MAX_DESCRIPTION, "description", true)?;
        if description.chars().count() < 30 {
            return Err(field_error(
                "description",
                "Cole a descrição da vaga (pelo menos algumas linhas).",
            ));
        }
        let workplace = match self.workplace.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(value @ ("remote" | "hybrid" | "onsite")) => Some(value.to_string()),
            Some(_) => return Err(field_error("workplace", "Modalidade inválida.")),
        };
        let seniority = match self.seniority.as_deref().map(str::trim) {
            None | Some("") => infer_seniority(&crate::matching::text::fold(&title)),
            Some(value @ ("internship" | "trainee" | "junior" | "mid" | "senior" | "lead")) => {
                Some(value.to_string())
            }
            Some(_) => return Err(field_error("seniority", "Senioridade inválida.")),
        };
        let url = match self
            .url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(value) => Some(parse_job_url(value)?.to_string()),
            None => None,
        };
        Ok(Self {
            title,
            company: optional(&self.company, MAX_COMPANY, "company")?,
            description,
            location: optional(&self.location, MAX_FIELD, "location")?,
            workplace,
            seniority,
            employment_type: optional(&self.employment_type, MAX_FIELD, "employmentType")?,
            url,
            published_at: self.published_at.filter(|value| *value > 0),
        })
    }
}

/// Site da URL que só aceita importação por texto, se for o caso.
pub fn link_only_site(url: &reqwest::Url) -> Option<&'static str> {
    let host = url.host_str()?.to_ascii_lowercase();
    LINK_ONLY_SITES
        .iter()
        .find(|(domain, _)| host == *domain || host.ends_with(&format!(".{domain}")))
        .map(|(_, name)| *name)
}

// ------------------------------------------------------------- JSON-LD

fn is_job_posting(value: &Value) -> bool {
    match &value["@type"] {
        Value::String(kind) => kind == "JobPosting",
        Value::Array(kinds) => kinds.iter().any(|kind| kind == "JobPosting"),
        _ => false,
    }
}

fn find_posting(value: &Value) -> Option<&Value> {
    if is_job_posting(value) {
        return Some(value);
    }
    match value {
        Value::Array(items) => items.iter().find_map(find_posting),
        Value::Object(map) => map.get("@graph").and_then(find_posting),
        _ => None,
    }
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.trim().to_string()).filter(|text| !text.is_empty()),
        Value::Object(map) => map.get("name").and_then(text),
        Value::Array(items) => items.iter().find_map(text),
        _ => None,
    }
}

fn location(posting: &Value) -> Option<String> {
    let place = match &posting["jobLocation"] {
        Value::Array(items) => items.first().cloned().unwrap_or(Value::Null),
        other => other.clone(),
    };
    let address = &place["address"];
    if let Some(text) = address.as_str() {
        return Some(text.trim().to_string()).filter(|text| !text.is_empty());
    }
    let parts: Vec<String> = ["addressLocality", "addressRegion", "addressCountry"]
        .iter()
        .filter_map(|key| text(&address[*key]))
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

fn published_at(value: &Value) -> Option<i64> {
    let raw = value.as_str()?.trim();
    let date_part = raw.get(..10)?;
    let mut parts = date_part.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u8 = parts.next()?.parse().ok()?;
    let day: u8 = parts.next()?.parse().ok()?;
    let date =
        time::Date::from_calendar_date(year, time::Month::try_from(month).ok()?, day).ok()?;
    let millis = date
        .midnight()
        .assume_utc()
        .unix_timestamp()
        .checked_mul(1000)?;
    Some(millis)
}

/// Lê o primeiro `JobPosting` dos blocos JSON-LD da página.
pub fn parse_job_posting(html: &str) -> Option<ManualJob> {
    let document = dom_query::Document::from(html);
    let scripts = document.select(r#"script[type="application/ld+json"]"#);
    for script in scripts.iter() {
        let raw = script.text();
        let Ok(value) = serde_json::from_str::<Value>(raw.trim()) else {
            continue;
        };
        let Some(posting) = find_posting(&value) else {
            continue;
        };
        let title = text(&posting["title"]).unwrap_or_default();
        let description = posting["description"]
            .as_str()
            .map(html_to_plain_text)
            .unwrap_or_default();
        let remote = match &posting["jobLocationType"] {
            Value::String(kind) => kind.eq_ignore_ascii_case("TELECOMMUTE"),
            Value::Array(kinds) => kinds.iter().any(|kind| {
                kind.as_str()
                    .is_some_and(|k| k.eq_ignore_ascii_case("TELECOMMUTE"))
            }),
            _ => false,
        };
        let employment_type = match &posting["employmentType"] {
            Value::Array(items) => {
                let joined: Vec<String> = items.iter().filter_map(text).collect();
                (!joined.is_empty()).then(|| joined.join(", "))
            }
            other => text(other),
        };
        return Some(ManualJob {
            seniority: infer_seniority(&crate::matching::text::fold(&title)),
            title: title.chars().take(MAX_TITLE).collect(),
            company: text(&posting["hiringOrganization"])
                .map(|name| name.chars().take(MAX_COMPANY).collect()),
            description: description.chars().take(MAX_DESCRIPTION).collect(),
            location: location(posting).map(|value| value.chars().take(MAX_FIELD).collect()),
            workplace: remote.then(|| "remote".to_string()),
            employment_type: employment_type.map(|value| value.chars().take(MAX_FIELD).collect()),
            url: None,
            published_at: published_at(&posting["datePosted"]),
        });
    }
    None
}

// ------------------------------------------------------------- prévia

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedSkill {
    pub name: String,
    pub required: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualPreview {
    pub job: ManualJob,
    pub skills: Vec<DetectedSkill>,
    pub min_years: Option<u32>,
    pub languages: Vec<String>,
    /// Vaga já existente com a mesma URL ou o mesmo conteúdo.
    pub duplicate_of: Option<String>,
}

fn content_hash(job: &ManualJob) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!(
        "manual|{}|{}|{}",
        job.title,
        job.company.as_deref().unwrap_or_default(),
        job.description
    ));
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

async fn duplicate_of(pool: &SqlitePool, job: &ManualJob) -> Result<Option<String>, ImportError> {
    let found: Option<String> = sqlx::query_scalar(
        "SELECT j.public_id FROM jobs j
         LEFT JOIN manual_job_entries m ON m.job_id = j.id
         LEFT JOIN job_source_entries e ON e.job_id = j.id
         WHERE j.content_hash = ? OR (? IS NOT NULL AND (m.url = ? OR e.original_url = ? OR e.canonical_url = ?))
         LIMIT 1",
    )
    .bind(content_hash(job))
    .bind(&job.url)
    .bind(&job.url)
    .bind(&job.url)
    .bind(&job.url)
    .fetch_optional(pool)
    .await
    .map_err(|_| database_error())?;
    Ok(found)
}

async fn preview(pool: &SqlitePool, job: ManualJob) -> Result<ManualPreview, ImportError> {
    let requirements = extract::extract(&job.title, &job.description);
    let duplicate_of = duplicate_of(pool, &job).await?;
    Ok(ManualPreview {
        skills: requirements
            .skills
            .iter()
            .map(|skill| DetectedSkill {
                name: skill.name.to_string(),
                required: skill.tier == Tier::Required,
            })
            .collect(),
        min_years: requirements.min_years,
        languages: requirements
            .languages
            .iter()
            .map(|language| language.label.to_string())
            .collect(),
        duplicate_of,
        job,
    })
}

/// Prévia do que será gravado (nada é salvo aqui).
#[tauri::command]
pub async fn preview_manual_job(
    state: State<'_, AppState>,
    job: ManualJob,
) -> Result<ManualPreview, ImportError> {
    preview(&state.database, job.validated()?).await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UrlReading {
    /// Campos lidos da página (vazios quando não houve leitura).
    pub job: ManualJob,
    /// A página foi lida e tinha `JobPosting`.
    pub found: bool,
    pub notice: Option<String>,
}

fn http_message(error: &crate::http_client::HttpClientError) -> &'static str {
    use crate::http_client::HttpClientError::*;
    match error {
        EndpointDenied | UnsafeDns => "Esse endereço não pode ser lido pelo app.",
        RedirectDenied => "A página redireciona para outro endereço; cole o texto da vaga.",
        ResponseTooLarge => "A página é grande demais para ler.",
        UnsupportedEncoding => "A página veio num formato que o app não lê.",
        RequestFailed => "Não consegui abrir a página agora.",
    }
}

/// Uma leitura da URL indicada, para preencher o formulário de revisão.
#[tauri::command]
pub async fn read_manual_job_url(url: String) -> Result<UrlReading, ImportError> {
    let parsed = parse_job_url(&url)?;
    let link_job = ManualJob {
        url: Some(parsed.to_string()),
        ..ManualJob::default()
    };
    if let Some(site) = link_only_site(&parsed) {
        return Ok(UrlReading {
            job: link_job,
            found: false,
            notice: Some(format!(
                "Os termos do {site} não permitem leitura automática. Guardei o link; cole o texto da vaga."
            )),
        });
    }
    if parsed.scheme() != "https" {
        return Ok(UrlReading {
            job: link_job,
            found: false,
            notice: Some(
                "Só leio páginas com https://. Guardei o link; cole o texto da vaga.".into(),
            ),
        });
    }
    let host = parsed.host_str().unwrap_or_default().to_string();
    let response = match SafeHttpClient::for_user_page(&host).await {
        Ok(client) => client.get_page(&parsed).await,
        Err(problem) => Err(problem),
    };
    let notice = |message: &str| UrlReading {
        job: ManualJob {
            url: Some(parsed.to_string()),
            ..ManualJob::default()
        },
        found: false,
        notice: Some(format!("{message} Guardei o link; cole o texto da vaga.")),
    };
    let response = match response {
        Ok(response) => response,
        Err(problem) => return Ok(notice(http_message(&problem))),
    };
    if response.status.as_u16() == 401 || response.status.as_u16() == 403 {
        return Ok(notice(
            "A página exige login ou bloqueia leitura automática.",
        ));
    }
    if !response.status.is_success() {
        return Ok(notice("A página não respondeu com a vaga."));
    }
    match parse_job_posting(&response.body) {
        Some(mut job) => {
            job.url = Some(parsed.to_string());
            Ok(UrlReading {
                job,
                found: true,
                notice: None,
            })
        }
        None => Ok(notice(
            "A página não traz os dados estruturados da vaga (JobPosting).",
        )),
    }
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

fn normalized(name: &str) -> String {
    crate::matching::text::fold(name)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Grava a vaga revisada. Devolve o id público.
pub async fn save(pool: &SqlitePool, job: &ManualJob, now: i64) -> Result<String, ImportError> {
    if let Some(existing) = duplicate_of(pool, job).await? {
        return Err(ImportError {
            code: "duplicate",
            message: "Essa vaga já está na sua lista.".into(),
            retryable: false,
            field: Some(existing),
        });
    }
    let mut tx = pool.begin().await.map_err(|_| database_error())?;
    let company_id: Option<i64> = match &job.company {
        None => None,
        Some(name) => {
            let key = normalized(name);
            let existing: Option<i64> = sqlx::query_scalar(
                "SELECT id FROM companies WHERE normalized_name = ? ORDER BY canonical_domain IS NOT NULL, id LIMIT 1",
            )
            .bind(&key)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| database_error())?;
            match existing {
                Some(id) => Some(id),
                None => Some(
                    sqlx::query_scalar(
                        "INSERT INTO companies (name, normalized_name, created_at, updated_at) VALUES (?, ?, ?, ?) RETURNING id",
                    )
                    .bind(name)
                    .bind(&key)
                    .bind(now)
                    .bind(now)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(|_| database_error())?,
                ),
            }
        }
    };
    let (id, public_id): (i64, String) = sqlx::query_as(
        "INSERT INTO jobs (company_id, title, description_plain, seniority, workplace, employment_type, location_text, country_code, published_at, first_seen_at, last_seen_at, content_hash, status, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'active', ?, ?) RETURNING id, public_id",
    )
    .bind(company_id)
    .bind(&job.title)
    .bind(&job.description)
    .bind(&job.seniority)
    .bind(&job.workplace)
    .bind(&job.employment_type)
    .bind(&job.location)
    .bind(None::<String>)
    .bind(job.published_at)
    .bind(now)
    .bind(now)
    .bind(content_hash(job))
    .bind(now)
    .bind(now)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| database_error())?;
    sqlx::query(
        "INSERT INTO manual_job_entries (job_id, origin, url, imported_at) VALUES (?, ?, ?, ?)",
    )
    .bind(id)
    .bind(if job.url.is_some() { "url" } else { "text" })
    .bind(&job.url)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|_| database_error())?;
    tx.commit().await.map_err(|_| database_error())?;
    Ok(public_id)
}

/// Grava a vaga revisada e recalcula a compatibilidade.
#[tauri::command]
pub async fn save_manual_job(
    app: AppHandle,
    state: State<'_, AppState>,
    job: ManualJob,
) -> Result<String, ImportError> {
    let job = job.validated()?;
    let public_id = {
        let _writer = state.writer.lock().await;
        save(&state.database, &job, now_millis()).await?
    };
    let _ = crate::matching::store::refresh_matches(&state).await;
    let _ = app.emit("jobs:changed", serde_json::json!({ "manual": public_id }));
    Ok(public_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"<html><head>
      <script type="application/ld+json">{"@context":"https://schema.org","@type":"Organization","name":"X"}</script>
      <script type="application/ld+json">{"@context":"https://schema.org","@graph":[{"@type":"WebPage"},{
        "@type":"JobPosting","title":"Pessoa Desenvolvedora Sênior React",
        "description":"<p>Sobre a vaga</p><h3>Requisitos</h3><ul><li>React e TypeScript</li><li>Inglês avançado</li></ul><script>alert(1)<\/script>",
        "hiringOrganization":{"@type":"Organization","name":"Acme Brasil"},
        "jobLocationType":"TELECOMMUTE",
        "jobLocation":{"@type":"Place","address":{"addressLocality":"São Paulo","addressRegion":"SP","addressCountry":"BR"}},
        "employmentType":["FULL_TIME","CONTRACTOR"],
        "datePosted":"2026-12-01T10:00:00-03:00"}]}</script>
    </head><body>ignorado</body></html>"#;

    #[test]
    fn reads_job_posting_from_json_ld() {
        let job = parse_job_posting(PAGE).expect("posting");
        assert_eq!(job.title, "Pessoa Desenvolvedora Sênior React");
        assert_eq!(job.company.as_deref(), Some("Acme Brasil"));
        assert_eq!(job.workplace.as_deref(), Some("remote"));
        assert_eq!(job.seniority.as_deref(), Some("senior"));
        assert_eq!(job.location.as_deref(), Some("São Paulo, SP, BR"));
        assert_eq!(
            job.employment_type.as_deref(),
            Some("FULL_TIME, CONTRACTOR")
        );
        assert!(job.description.contains("React e TypeScript"));
        assert!(
            !job.description.contains("alert"),
            "scripts in description are dropped"
        );
        assert!(
            job.description.contains('\n'),
            "keeps lines for the requirement parser"
        );
        assert_eq!(job.published_at, Some(1_796_083_200_000));
        assert!(parse_job_posting("<html><body>sem dados</body></html>").is_none());
    }

    #[test]
    fn prohibited_sites_are_link_only() {
        for url in [
            "https://www.linkedin.com/jobs/view/123",
            "https://br.indeed.com/viewjob?jk=1",
            "https://www.glassdoor.com.br/job-listing/x",
            "https://www.infojobs.com.br/vaga-x.aspx",
            "https://acme.gupy.io/jobs/1",
            "https://www.google.com/search?q=vagas&ibp=htl;jobs",
            "https://www.trabalhabrasil.com.br/vaga-emprego/x",
        ] {
            assert!(
                link_only_site(&parse_job_url(url).unwrap()).is_some(),
                "{url}"
            );
        }
        assert!(
            link_only_site(&parse_job_url("https://careers.acme.com/jobs/1").unwrap()).is_none()
        );
        assert!(link_only_site(&parse_job_url("https://notlinkedin.com/x").unwrap()).is_none());
    }

    #[test]
    fn urls_and_fields_are_validated() {
        assert!(parse_job_url("javascript:alert(1)").is_err());
        assert!(parse_job_url("https://user:pass@acme.com/x").is_err());
        assert!(parse_job_url("acme.com/vaga").is_err());
        let short = ManualJob {
            title: "Dev".into(),
            description: "curta".into(),
            ..ManualJob::default()
        };
        assert!(short.validated().is_err());
        let bad_workplace = ManualJob {
            title: "Dev".into(),
            description: "Descrição longa o bastante para passar na validação.".into(),
            workplace: Some("mars".into()),
            ..ManualJob::default()
        };
        assert!(bad_workplace.validated().is_err());
    }

    #[tokio::test]
    async fn local_or_ip_hosts_are_refused_for_page_reading() {
        assert!(SafeHttpClient::for_user_page("127.0.0.1").await.is_err());
        assert!(SafeHttpClient::for_user_page("localhost").await.is_err());
        let reading = read_manual_job_url("http://acme.example/vaga".into())
            .await
            .unwrap();
        assert!(!reading.found, "plain http is never fetched");
        assert_eq!(reading.job.url.as_deref(), Some("http://acme.example/vaga"));
    }

    #[tokio::test]
    async fn saves_once_and_shows_in_job_tables() {
        let root = tempfile::tempdir().expect("temp dir");
        let state = crate::bootstrap::initialize_at(root.path())
            .await
            .expect("start");
        let job = ManualJob {
            title: "Desenvolvedora Backend Pleno".into(),
            company: Some("Acme".into()),
            description: "Requisitos:\n- Rust\n- PostgreSQL\n\nDiferenciais:\n- Docker".into(),
            url: Some("https://careers.acme.com/jobs/1".into()),
            ..ManualJob::default()
        }
        .validated()
        .unwrap();
        assert_eq!(job.seniority.as_deref(), Some("mid"), "inferred from title");
        let preview = preview(&state.database, job.clone()).await.unwrap();
        assert!(preview
            .skills
            .iter()
            .any(|skill| skill.name == "Rust" && skill.required));
        assert!(preview.duplicate_of.is_none());
        let public_id = save(&state.database, &job, 10).await.unwrap();
        let (title, company, status): (String, String, String) = sqlx::query_as(
            "SELECT j.title, c.name, j.status FROM jobs j JOIN companies c ON c.id = j.company_id WHERE j.public_id = ?",
        )
        .bind(&public_id)
        .fetch_one(&state.database)
        .await
        .unwrap();
        assert_eq!(
            (title.as_str(), company.as_str(), status.as_str()),
            ("Desenvolvedora Backend Pleno", "Acme", "active")
        );
        let again = save(&state.database, &job, 20).await.unwrap_err();
        assert_eq!(again.code, "duplicate");
        assert_eq!(again.field.as_deref(), Some(public_id.as_str()));
        assert!(
            crate::matching::store::refresh_matches(&state)
                .await
                .unwrap()
                >= 1
        );
    }
}
