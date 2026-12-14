//! Gupy: páginas públicas de carreira de uma lista curta de empresas
//! brasileiras. Não há API oficial gratuita; o usuário decidiu em 14/12/2026
//! ler estas páginas aceitando o risco (DECISIONS.md). Regras:
//! - só subdomínios de [`COMPANIES`], só `/robots.txt`, `/` e `/jobs/{id}`;
//! - confere o robots.txt a cada coleta e para se ele proibir;
//! - uma requisição por vez para toda a Gupy, com intervalo entre elas;
//! - 429 ou 403 encerram a coleta com pausa longa, sem novas tentativas;
//! - só dados que a própria página pública expõe, com link de volta.

use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

use reqwest::{StatusCode, Url};
use serde::Deserialize;
use serde_json::Value;

use crate::collectors::{
    html_to_plain_text, normalize_text, role_matches_any, CollectedJob, CollectionResult,
    CollectorError, HttpTransport,
};

/// Desliga a fonte inteira (coleta e catálogo) sem mexer no resto.
pub const ENABLED: bool = true;

/// Empresas validadas por requisição real em 14/12/2026: página pública da
/// Gupy com vagas e robots.txt sem bloqueio para a listagem.
pub const COMPANIES: &[(&str, &str)] = &[
    ("stefanini", "Stefanini"),
    ("compass", "Compass UOL"),
    ("softplan", "Softplan"),
    ("zenvia", "Zenvia"),
    ("sicredi", "Sicredi"),
    ("localiza", "Localiza&Co"),
    ("globo", "Globo"),
];

/// Intervalo mínimo entre duas requisições à Gupy.
pub const REQUEST_GAP: Duration = Duration::from_secs(8);
/// Páginas de detalhe por empresa a cada coleta (só vagas dos seus cargos).
pub const MAX_DETAILS: usize = 5;
/// Pausa depois de um 429 ou 403.
const LONG_PAUSE_SECONDS: u64 = 12 * 60 * 60;
const MAX_JOBS: usize = 5_000;
const MAX_DESCRIPTION_CHARS: usize = 100_000;

/// Uma coleta da Gupy por vez, para todas as empresas.
pub static GUPY_LOCK: LazyLock<tokio::sync::Mutex<()>> =
    LazyLock::new(|| tokio::sync::Mutex::new(()));

/// Descrições já lidas nesta execução do app: não pede a mesma página de
/// novo enquanto o Scout estiver aberto.
static DETAIL_CACHE: LazyLock<std::sync::Mutex<HashMap<String, Detail>>> =
    LazyLock::new(|| std::sync::Mutex::new(HashMap::new()));

pub fn is_known_company(slug: &str) -> bool {
    ENABLED && COMPANIES.iter().any(|(known, _)| *known == slug)
}

pub fn host(slug: &str) -> String {
    format!("{slug}.gupy.io")
}

pub fn canonical_url(slug: &str) -> String {
    format!("https://{slug}.gupy.io")
}

/// Só estes caminhos podem ser pedidos num subdomínio da Gupy.
pub fn is_allowed_path(url: &Url) -> bool {
    if url.query().is_some() || url.fragment().is_some() {
        return false;
    }
    let segments: Vec<&str> = url
        .path_segments()
        .map(|parts| parts.filter(|part| !part.is_empty()).collect())
        .unwrap_or_default();
    match segments.as_slice() {
        [] | ["robots.txt"] => true,
        ["jobs", id] => !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit()),
        _ => false,
    }
}

// ------------------------------------------------------------ robots.txt

/// Robôs do grupo e regras (Allow = true, prefixo).
type RobotsGroup = (Vec<String>, Vec<(bool, String)>);

/// Diz se `path` pode ser lido por um robô genérico (ou chamado "Scout"),
/// pela regra do prefixo mais longo entre Allow e Disallow.
pub fn robots_allows(robots: &str, path: &str) -> bool {
    let mut groups: Vec<RobotsGroup> = Vec::new();
    let mut last_was_agent = false;
    for raw in robots.lines() {
        let line = raw.split('#').next().unwrap_or_default().trim();
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim().to_owned();
        match key.as_str() {
            "user-agent" => {
                if !last_was_agent || groups.is_empty() {
                    groups.push((Vec::new(), Vec::new()));
                }
                if let Some(group) = groups.last_mut() {
                    group.0.push(value.to_ascii_lowercase());
                }
                last_was_agent = true;
            }
            "allow" | "disallow" => {
                last_was_agent = false;
                if let Some(group) = groups.last_mut() {
                    if !value.is_empty() {
                        group.1.push((key == "allow", value));
                    }
                }
            }
            _ => last_was_agent = false,
        }
    }
    let specific: Vec<_> = groups
        .iter()
        .filter(|(agents, _)| agents.iter().any(|agent| agent == "scout"))
        .collect();
    let chosen = if specific.is_empty() {
        groups
            .iter()
            .filter(|(agents, _)| agents.iter().any(|agent| agent == "*"))
            .collect()
    } else {
        specific
    };
    let mut best: Option<(usize, bool)> = None;
    for (_, rules) in chosen {
        for (allow, prefix) in rules {
            let pattern = prefix.trim_end_matches('$');
            let matches = if pattern.contains('*') {
                let first = pattern.split('*').next().unwrap_or_default();
                path.starts_with(first)
            } else {
                path.starts_with(pattern)
            };
            if matches {
                let length = prefix.len();
                let better = match best {
                    None => true,
                    Some((best_length, best_allow)) => {
                        length > best_length || (length == best_length && *allow && !best_allow)
                    }
                };
                if better {
                    best = Some((length, *allow));
                }
            }
        }
    }
    best.is_none_or(|(_, allow)| allow)
}

// ------------------------------------------------------------- páginas

fn next_data(html: &str) -> Result<Value, CollectorError> {
    let marker = r#"<script id="__NEXT_DATA__" type="application/json">"#;
    let start = html.find(marker).ok_or(CollectorError::InvalidPayload)? + marker.len();
    let end = html[start..]
        .find("</script>")
        .ok_or(CollectorError::InvalidPayload)?;
    serde_json::from_str(&html[start..start + end]).map_err(|_| CollectorError::InvalidJson)
}

#[derive(Debug, Deserialize)]
struct ListedJob {
    id: u64,
    title: String,
    #[serde(default)]
    workplace: Option<Workplace>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Workplace {
    #[serde(default)]
    address: Option<Address>,
    #[serde(default)]
    workplace_type: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Address {
    #[serde(default)]
    country: Option<String>,
    #[serde(default)]
    state_short_name: Option<String>,
    #[serde(default)]
    city: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct Detail {
    description: Option<String>,
    published_at: Option<i64>,
}

fn workplace_value(kind: Option<&str>) -> Option<String> {
    match kind? {
        "remote" => Some("remote".into()),
        "hybrid" => Some("hybrid".into()),
        "on-site" | "onsite" => Some("onsite".into()),
        _ => None,
    }
}

/// "BR" para Brasil; outros países ficam sem código (o nome segue no local
/// e o filtro "Somente Brasil" os reconhece).
fn country_code(country: Option<&str>) -> Option<String> {
    matches!(normalize_text(country?).as_str(), "brasil" | "brazil").then(|| "BR".into())
}

fn is_foreign(country: Option<&str>) -> bool {
    country.is_some_and(|name| {
        let folded = normalize_text(name);
        !folded.is_empty() && folded != "brasil" && folded != "brazil"
    })
}

fn location(address: &Address, remote: bool) -> Option<String> {
    let parts: Vec<&str> = [
        address.city.as_deref(),
        address.state_short_name.as_deref(),
        address.country.as_deref(),
    ]
    .into_iter()
    .flatten()
    .map(str::trim)
    .filter(|part| !part.is_empty())
    .collect();
    if parts.is_empty() {
        return remote.then(|| "Remoto".to_owned());
    }
    let joined = parts.join(", ");
    Some(if remote {
        format!("Remoto - {joined}")
    } else {
        joined
    })
}

/// Lê a listagem pública (`https://{empresa}.gupy.io/`).
fn parse_listing(slug: &str, html: &str) -> Result<Vec<(CollectedJob, bool)>, CollectorError> {
    let data = next_data(html)?;
    let props = &data["props"]["pageProps"];
    let jobs = props["jobs"]
        .as_array()
        .ok_or(CollectorError::InvalidPayload)?;
    if jobs.len() > MAX_JOBS {
        return Err(CollectorError::ResponseTooLarge);
    }
    let company = props["careerPage"]["name"]
        .as_str()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            COMPANIES
                .iter()
                .find(|(known, _)| *known == slug)
                .map(|(_, name)| (*name).to_owned())
        })
        .unwrap_or_else(|| slug.to_owned());
    let mut out = Vec::with_capacity(jobs.len());
    for item in jobs {
        let Ok(job) = serde_json::from_value::<ListedJob>(item.clone()) else {
            continue;
        };
        let title = job.title.split_whitespace().collect::<Vec<_>>().join(" ");
        if title.is_empty() || title.chars().count() > 300 {
            continue;
        }
        let workplace = job.workplace.unwrap_or(Workplace {
            address: None,
            workplace_type: None,
        });
        let address = workplace.address.unwrap_or_default();
        let workplace_type = workplace_value(workplace.workplace_type.as_deref());
        let foreign = is_foreign(address.country.as_deref());
        out.push((
            CollectedJob {
                external_id: job.id.to_string(),
                title,
                original_url: format!("{}/jobs/{}", canonical_url(slug), job.id),
                description_plain: None,
                location_text: location(&address, workplace_type.as_deref() == Some("remote")),
                country_code: country_code(address.country.as_deref()),
                workplace_type,
                employment_type: None,
                published_at: None,
                company_name: Some(company.clone()),
            },
            foreign,
        ));
    }
    Ok(out)
}

/// Lê a página pública de uma vaga (`/jobs/{id}`): descrição e data.
fn parse_detail(html: &str) -> Result<Detail, CollectorError> {
    let data = next_data(html)?;
    let job = &data["props"]["pageProps"]["job"];
    if !job.is_object() {
        return Err(CollectorError::InvalidPayload);
    }
    let sections = [
        ("", "description"),
        ("Responsabilidades", "responsibilities"),
        ("Requisitos", "prerequisites"),
    ];
    let mut text = String::new();
    for (heading, key) in sections {
        let Some(html) = job[key].as_str() else {
            continue;
        };
        let plain = html_to_plain_text(html);
        if plain.trim().is_empty() {
            continue;
        }
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        if !heading.is_empty() {
            text.push_str(heading);
            text.push('\n');
        }
        text.push_str(plain.trim());
    }
    let description =
        (!text.is_empty()).then(|| text.chars().take(MAX_DESCRIPTION_CHARS).collect());
    let published_at = job["publishedAt"].as_str().and_then(|value| {
        time::OffsetDateTime::parse(value, &time::format_description::well_known::Rfc3339)
            .ok()
            .map(|date| (date.unix_timestamp_nanos() / 1_000_000) as i64)
    });
    Ok(Detail {
        description,
        published_at,
    })
}

// -------------------------------------------------------------- coleta

fn long_pause() -> CollectorError {
    CollectorError::RateLimited {
        retry_after_seconds: LONG_PAUSE_SECONDS,
    }
}

/// Uma requisição, sem novas tentativas: a Gupy não documenta limites.
async fn get_once(url: &Url, transport: &impl HttpTransport) -> Result<String, CollectorError> {
    let response = transport.get(url).await?;
    match response.status {
        status if status.is_success() => Ok(response.body),
        StatusCode::TOO_MANY_REQUESTS => Err(CollectorError::RateLimited {
            retry_after_seconds: response
                .retry_after
                .map(|delay| delay.as_secs())
                .unwrap_or_default()
                .max(LONG_PAUSE_SECONDS),
        }),
        StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED => Err(long_pause()),
        StatusCode::NOT_FOUND => Err(CollectorError::InvalidSource),
        _ => Err(CollectorError::RemoteFailure),
    }
}

/// Coleta de uma empresa. `pause` espera entre requisições (nos testes, não espera).
pub(crate) async fn fetch_company<P, F>(
    slug: &str,
    roles: &[String],
    transport: &impl HttpTransport,
    pause: P,
) -> Result<CollectionResult, CollectorError>
where
    P: Fn() -> F,
    F: std::future::Future<Output = ()>,
{
    if !is_known_company(slug) {
        return Err(CollectorError::InvalidSource);
    }
    let base = canonical_url(slug);
    let parse = |path: &str| {
        Url::parse(&format!("{base}{path}")).map_err(|_| CollectorError::InvalidSource)
    };

    let robots_url = parse("/robots.txt")?;
    let robots = match transport.get(&robots_url).await? {
        response if response.status.is_success() => response.body,
        response if response.status == StatusCode::NOT_FOUND => String::new(),
        response if response.status == StatusCode::TOO_MANY_REQUESTS => return Err(long_pause()),
        response if response.status == StatusCode::FORBIDDEN => return Err(long_pause()),
        _ => return Err(CollectorError::RemoteFailure),
    };
    if !robots_allows(&robots, "/") {
        return Err(CollectorError::AccessDenied);
    }
    let details_allowed = robots_allows(&robots, "/jobs/1");

    pause().await;
    let listing = get_once(&parse("/")?, transport).await?;
    let listed = parse_listing(slug, &listing)?;
    let foreign: Vec<bool> = listed.iter().map(|(_, foreign)| *foreign).collect();
    let mut jobs: Vec<CollectedJob> = listed.into_iter().map(|(job, _)| job).collect();

    let mut pages = 2;
    if details_allowed {
        let wanted: Vec<usize> = jobs
            .iter()
            .enumerate()
            .filter(|(index, job)| !foreign[*index] && role_matches_any(&job.title, roles))
            .map(|(index, _)| index)
            .collect();
        let mut fetched = 0;
        for index in wanted {
            let key = format!("{slug}/{}", jobs[index].external_id);
            let cached = DETAIL_CACHE
                .lock()
                .ok()
                .and_then(|cache| cache.get(&key).cloned());
            let detail = match cached {
                Some(detail) => Some(detail),
                None if fetched < MAX_DETAILS => {
                    fetched += 1;
                    pause().await;
                    pages += 1;
                    let url = parse(&format!("/jobs/{}", jobs[index].external_id))?;
                    match get_once(&url, transport).await {
                        Ok(html) => match parse_detail(&html) {
                            Ok(detail) => {
                                if let Ok(mut cache) = DETAIL_CACHE.lock() {
                                    cache.insert(key, detail.clone());
                                }
                                Some(detail)
                            }
                            Err(_) => None,
                        },
                        // Pausa pedida pela Gupy: a coleta para e a fonte espera.
                        Err(error @ CollectorError::RateLimited { .. }) => return Err(error),
                        Err(_) => None,
                    }
                }
                None => None,
            };
            if let Some(detail) = detail {
                jobs[index].description_plain = detail.description;
                jobs[index].published_at = detail.published_at;
            }
        }
    }
    Ok(CollectionResult {
        jobs,
        complete: true,
        pages_scanned: pages,
    })
}

#[cfg(test)]
mod tests;
