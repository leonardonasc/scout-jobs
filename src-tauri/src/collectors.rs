use std::time::Duration;

use reqwest::{StatusCode, Url};
use serde::Deserialize;

use crate::http_client::{
    ashby_jobs_url, greenhouse_jobs_url, lever_jobs_url, map_http_error, HttpResponse,
    SafeHttpClient, ASHBY_API_HOST, GREENHOUSE_API_HOST, LEVER_API_HOST, LEVER_EU_API_HOST,
};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CollectorError {
    #[error("configuração de fonte inválida")]
    InvalidSource,
    #[error("resposta JSON inválida")]
    InvalidJson,
    #[error("a resposta não contém uma lista de vagas válida")]
    InvalidPayload,
    #[error("destino de rede não permitido")]
    UnsafeDestination,
    #[error("resposta excede o limite permitido")]
    ResponseTooLarge,
    #[error("resposta usa encoding não suportado")]
    UnsupportedResponse,
    #[error("falha de rede")]
    NetworkFailure,
    #[error("limite da fonte (429) excedido")]
    RateLimited,
    #[error("a fonte recusou o acesso")]
    AccessDenied,
    #[error("a fonte retornou erro temporário")]
    RemoteFailure,
    #[error("persistência local falhou")]
    PersistenceFailure,
    #[error("cota local insuficiente")]
    StorageUnavailable,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SourceFilter {
    pub desired_roles: Vec<String>,
    pub seniorities: Vec<String>,
    pub region: String,
    pub remote_brazil: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilteredJob {
    pub job: CollectedJob,
    pub seniority: Option<String>,
    pub workplace: Option<String>,
    pub country_code: Option<String>,
    pub location_warning: bool,
}

pub fn filter_job(job: CollectedJob, filter: &SourceFilter) -> Option<FilteredJob> {
    let title = normalize_text(&job.title);
    if filter.desired_roles.is_empty()
        || !filter
            .desired_roles
            .iter()
            .any(|role| role_matches(&title, &normalize_text(role)))
    {
        return None;
    }

    let seniority = infer_seniority(&title);
    let seniority_key = seniority.as_deref().unwrap_or("unknown");
    if !filter
        .seniorities
        .iter()
        .any(|allowed| normalize_text(allowed) == seniority_key)
    {
        return None;
    }

    let location = job.location_text.as_deref().unwrap_or_default();
    let combined = normalize_text(&format!(
        "{location} {}",
        job.description_plain.as_deref().unwrap_or_default()
    ));
    let workplace = if contains_any(
        &combined,
        &["remote", "remoto", "work from home", "home office"],
    ) {
        Some("remote".to_owned())
    } else if contains_any(
        &combined,
        &[
            "hybrid",
            "hibrido",
            "hibrida",
            "presencial",
            "on-site",
            "onsite",
        ],
    ) {
        Some(
            if contains_any(&combined, &["hybrid", "hibrido", "hibrida"]) {
                "hybrid"
            } else {
                "onsite"
            }
            .to_owned(),
        )
    } else {
        None
    };
    let country_code = if contains_any(&combined, &["brasil", "brazil"]) {
        Some("BR".to_owned())
    } else if contains_any(&combined, &["united states", "usa", "estados unidos"]) {
        Some("US".to_owned())
    } else if contains_any(&combined, &["canada", "canadá"]) {
        Some("CA".to_owned())
    } else {
        None
    };
    let region = normalize_text(&filter.region);
    if country_code
        .as_deref()
        .is_some_and(|country| country != "BR")
        && matches!(workplace.as_deref(), Some("remote" | "hybrid" | "onsite"))
    {
        return None;
    }
    if workplace.as_deref() == Some("remote")
        && country_code.as_deref() == Some("BR")
        && !filter.remote_brazil
    {
        return None;
    }
    if matches!(workplace.as_deref(), Some("hybrid" | "onsite"))
        && !region.is_empty()
        && !normalize_text(location).contains(&region)
        && country_code.as_deref() == Some("BR")
    {
        return None;
    }

    let location_warning = country_code.is_none() || workplace.is_none();
    Some(FilteredJob {
        job,
        seniority,
        workplace,
        country_code,
        location_warning,
    })
}

fn role_matches(title: &str, role: &str) -> bool {
    let role_tokens = role
        .split_whitespace()
        .filter(|token| !matches!(*token, "de" | "da" | "do" | "em" | "para"))
        .collect::<Vec<_>>();
    if role_tokens.is_empty() {
        return false;
    }
    let title_tokens = title.split_whitespace().collect::<Vec<_>>();
    role_tokens.iter().all(|role_token| {
        title_tokens.iter().any(|title_token| {
            *title_token == *role_token
                || role_token.ends_with('o')
                    && role_token.len() > 3
                    && title_token.starts_with(&role_token[..role_token.len() - 1])
        })
    })
}

fn infer_seniority(title: &str) -> Option<String> {
    if contains_any(title, &["intern", "estagio", "estagiario", "estagiaria"]) {
        Some("internship".to_owned())
    } else if contains_any(title, &["junior", "jr.", " jr "]) {
        Some("junior".to_owned())
    } else if contains_any(title, &["senior", "sr.", " sr "]) {
        Some("senior".to_owned())
    } else if contains_any(title, &["lead", "principal", "staff", "head of"]) {
        Some("lead".to_owned())
    } else if contains_any(
        title,
        &["mid-level", "mid level", "pleno", "plena", "intermediate"],
    ) {
        Some("mid".to_owned())
    } else {
        None
    }
}

fn normalize_text(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .replace(['á', 'à', 'â', 'ã', 'ä'], "a")
        .replace(['é', 'ê', 'ë'], "e")
        .replace(['í', 'ï'], "i")
        .replace(['ó', 'ô', 'õ', 'ö'], "o")
        .replace(['ú', 'ü'], "u")
        .replace('ç', "c")
}

fn contains_any(value: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| value.contains(needle))
}

#[derive(Debug, Deserialize)]
struct GreenhouseResponse {
    jobs: Vec<GreenhouseJob>,
    #[serde(default)]
    meta: Option<GreenhouseMeta>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceAdapter {
    Greenhouse,
    Lever { eu: bool },
    Ashby,
}

impl SourceAdapter {
    pub(crate) fn api_host(self) -> &'static str {
        match self {
            Self::Greenhouse => GREENHOUSE_API_HOST,
            Self::Lever { eu: true } => LEVER_EU_API_HOST,
            Self::Lever { eu: false } => LEVER_API_HOST,
            Self::Ashby => ASHBY_API_HOST,
        }
    }
}

#[derive(Debug, Deserialize)]
struct LeverJob {
    id: String,
    text: String,
    #[serde(rename = "hostedUrl")]
    hosted_url: String,
    #[serde(default)]
    description_plain: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    categories: Option<LeverCategories>,
    #[serde(rename = "workplaceType", default)]
    workplace_type: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct LeverCategories {
    #[serde(default)]
    location: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LeverResponse(Vec<LeverJob>);

#[derive(Debug, Deserialize)]
struct AshbyResponse {
    #[serde(rename = "apiVersion")]
    api_version: String,
    jobs: Vec<AshbyJob>,
}

#[derive(Debug, Deserialize)]
struct AshbyJob {
    title: String,
    #[serde(rename = "jobUrl")]
    job_url: String,
    #[serde(rename = "isListed")]
    is_listed: Option<bool>,
    #[serde(default)]
    location: Option<String>,
    #[serde(rename = "workplaceType", default)]
    workplace_type: Option<String>,
    #[serde(default)]
    #[serde(rename = "descriptionPlain")]
    description_plain: Option<String>,
    #[serde(rename = "descriptionHtml", default)]
    description_html: Option<String>,
    #[serde(default)]
    address: Option<AshbyAddress>,
}

#[derive(Debug, Deserialize, Default)]
struct AshbyAddress {
    #[serde(rename = "postalAddress", default)]
    postal_address: Option<AshbyPostalAddress>,
}

#[derive(Debug, Deserialize, Default)]
struct AshbyPostalAddress {
    #[serde(rename = "addressLocality", default)]
    locality: Option<String>,
    #[serde(rename = "addressRegion", default)]
    region: Option<String>,
    #[serde(rename = "addressCountry", default)]
    country: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GreenhouseMeta {
    total: usize,
}

#[derive(Debug, Deserialize)]
struct GreenhouseJob {
    id: i64,
    title: String,
    absolute_url: String,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    location: Option<GreenhouseLocation>,
}

#[derive(Debug, Deserialize)]
struct GreenhouseLocation {
    name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectedJob {
    pub external_id: String,
    pub title: String,
    pub original_url: String,
    pub description_plain: Option<String>,
    pub location_text: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CollectionResult {
    pub jobs: Vec<CollectedJob>,
    pub complete: bool,
    pub pages_scanned: u32,
}

pub(crate) trait HttpTransport: Sync {
    async fn get(&self, url: &Url) -> Result<HttpResponse, CollectorError>;
}

const MAX_JOBS_PER_RESPONSE: usize = 5_000;
const MAX_DESCRIPTION_CHARS: usize = 100_000;

impl HttpTransport for SafeHttpClient {
    async fn get(&self, url: &Url) -> Result<HttpResponse, CollectorError> {
        SafeHttpClient::get(self, url).await.map_err(map_http_error)
    }
}

pub(crate) async fn fetch_greenhouse(
    board_token: &str,
    transport: &impl HttpTransport,
) -> Result<CollectionResult, CollectorError> {
    let url = greenhouse_jobs_url(board_token)?;
    let mut last_error = CollectorError::NetworkFailure;
    for attempt in 0..=3 {
        let response = match transport.get(&url).await {
            Ok(response) => response,
            Err(error) if attempt < 3 => {
                last_error = error;
                tokio::time::sleep(backoff(attempt, None)).await;
                continue;
            }
            Err(error) => return Err(error),
        };
        if response.status == StatusCode::UNAUTHORIZED || response.status == StatusCode::FORBIDDEN {
            return Err(CollectorError::AccessDenied);
        }
        if response.status == StatusCode::TOO_MANY_REQUESTS {
            if attempt < 3 {
                if response
                    .retry_after
                    .is_some_and(|delay| delay > Duration::from_secs(30))
                {
                    return Err(CollectorError::RateLimited);
                }
                tokio::time::sleep(backoff(attempt, response.retry_after)).await;
                continue;
            }
            return Err(CollectorError::RateLimited);
        }
        if response.status.is_server_error() {
            if attempt < 3 {
                if response
                    .retry_after
                    .is_some_and(|delay| delay > Duration::from_secs(30))
                {
                    return Err(CollectorError::RemoteFailure);
                }
                tokio::time::sleep(backoff(attempt, response.retry_after)).await;
                continue;
            }
            return Err(CollectorError::RemoteFailure);
        }
        if !response.status.is_success() {
            return Err(CollectorError::RemoteFailure);
        }
        return parse_greenhouse_collection(&response.body);
    }
    Err(last_error)
}

pub(crate) async fn fetch_public_source(
    adapter: SourceAdapter,
    board_slug: &str,
    transport: &impl HttpTransport,
) -> Result<CollectionResult, CollectorError> {
    match adapter {
        SourceAdapter::Greenhouse => fetch_greenhouse(board_slug, transport).await,
        SourceAdapter::Lever { eu } => fetch_lever(board_slug, eu, transport).await,
        SourceAdapter::Ashby => fetch_ashby(board_slug, transport).await,
    }
}

async fn fetch_lever(
    site: &str,
    eu: bool,
    transport: &impl HttpTransport,
) -> Result<CollectionResult, CollectorError> {
    const PAGE_SIZE: u32 = 100;
    const MAX_PAGES: u32 = 20;
    let mut jobs = Vec::new();
    for page in 0..MAX_PAGES {
        let url = lever_jobs_url(site, page, PAGE_SIZE, eu)?;
        let response = fetch_with_retries(&url, transport).await?;
        if !response.status.is_success() {
            return Err(status_error(response.status));
        }
        let batch = parse_lever_jobs(&response.body)?;
        if batch.len() > PAGE_SIZE as usize
            || jobs.len().saturating_add(batch.len()) > MAX_JOBS_PER_RESPONSE
        {
            return Err(CollectorError::ResponseTooLarge);
        }
        let count = batch.len();
        jobs.extend(batch);
        if count < PAGE_SIZE as usize {
            return Ok(CollectionResult {
                jobs,
                complete: true,
                pages_scanned: page + 1,
            });
        }
    }
    Ok(CollectionResult {
        jobs,
        complete: false,
        pages_scanned: MAX_PAGES,
    })
}

async fn fetch_ashby(
    board_slug: &str,
    transport: &impl HttpTransport,
) -> Result<CollectionResult, CollectorError> {
    let url = ashby_jobs_url(board_slug)?;
    let response = fetch_with_retries(&url, transport).await?;
    if !response.status.is_success() {
        return Err(status_error(response.status));
    }
    parse_ashby_collection(&response.body)
}

async fn fetch_with_retries(
    url: &Url,
    transport: &impl HttpTransport,
) -> Result<HttpResponse, CollectorError> {
    let mut last_error = CollectorError::NetworkFailure;
    for attempt in 0..=3 {
        let response = match transport.get(url).await {
            Ok(response) => response,
            Err(error) if attempt < 3 => {
                last_error = error;
                tokio::time::sleep(backoff(attempt, None)).await;
                continue;
            }
            Err(error) => return Err(error),
        };
        if response.status == StatusCode::UNAUTHORIZED || response.status == StatusCode::FORBIDDEN {
            return Err(CollectorError::AccessDenied);
        }
        if response.status == StatusCode::TOO_MANY_REQUESTS {
            if attempt < 3 {
                if response
                    .retry_after
                    .is_some_and(|delay| delay > Duration::from_secs(30))
                {
                    return Err(CollectorError::RateLimited);
                }
                tokio::time::sleep(backoff(attempt, response.retry_after)).await;
                continue;
            }
            return Err(CollectorError::RateLimited);
        }
        if response.status.is_server_error() {
            if attempt < 3 {
                if response
                    .retry_after
                    .is_some_and(|delay| delay > Duration::from_secs(30))
                {
                    return Err(CollectorError::RemoteFailure);
                }
                tokio::time::sleep(backoff(attempt, response.retry_after)).await;
                continue;
            }
            return Err(CollectorError::RemoteFailure);
        }
        return Ok(response);
    }
    Err(last_error)
}

fn status_error(status: StatusCode) -> CollectorError {
    if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
        CollectorError::AccessDenied
    } else if status == StatusCode::TOO_MANY_REQUESTS {
        CollectorError::RateLimited
    } else {
        CollectorError::RemoteFailure
    }
}

fn parse_lever_jobs(body: &str) -> Result<Vec<CollectedJob>, CollectorError> {
    let response: LeverResponse =
        serde_json::from_str(body).map_err(|_| CollectorError::InvalidJson)?;
    if response.0.len() > MAX_JOBS_PER_RESPONSE {
        return Err(CollectorError::ResponseTooLarge);
    }
    response.0.into_iter().map(normalize_lever_job).collect()
}

fn normalize_lever_job(job: LeverJob) -> Result<CollectedJob, CollectorError> {
    let title = job.text.trim();
    let location = job.categories.and_then(|categories| categories.location);
    let location = match (location, job.workplace_type) {
        (Some(location), Some(workplace)) => Some(format!("{location}, {workplace}")),
        (Some(location), None) => Some(location),
        (None, Some(workplace)) => Some(workplace),
        (None, None) => None,
    };
    if job.id.trim().is_empty()
        || title.is_empty()
        || title.chars().count() > 500
        || job.id.len() > 200
        || !is_safe_job_url(&job.hosted_url)
    {
        return Err(CollectorError::InvalidPayload);
    }
    let description = job.description_plain.or(job.description);
    if description
        .as_ref()
        .is_some_and(|description| description.chars().count() > MAX_DESCRIPTION_CHARS)
    {
        return Err(CollectorError::InvalidPayload);
    }
    Ok(CollectedJob {
        external_id: job.id,
        title: title.to_owned(),
        original_url: job.hosted_url,
        description_plain: description
            .as_deref()
            .map(html_to_plain_text)
            .filter(|description| !description.is_empty()),
        location_text: location,
    })
}

fn parse_ashby_collection(body: &str) -> Result<CollectionResult, CollectorError> {
    let response: AshbyResponse =
        serde_json::from_str(body).map_err(|_| CollectorError::InvalidJson)?;
    if response.api_version != "1" || response.jobs.len() > MAX_JOBS_PER_RESPONSE {
        return Err(CollectorError::InvalidPayload);
    }
    let mut jobs = Vec::new();
    for job in response.jobs {
        match job.is_listed {
            Some(false) => continue,
            Some(true) => {}
            None => return Err(CollectorError::InvalidPayload),
        }
        jobs.push(normalize_ashby_job(job)?);
    }
    Ok(CollectionResult {
        jobs,
        complete: true,
        pages_scanned: 1,
    })
}

fn normalize_ashby_job(job: AshbyJob) -> Result<CollectedJob, CollectorError> {
    let title = job.title.trim();
    let address = job
        .address
        .and_then(|address| address.postal_address)
        .map(|postal| {
            [postal.locality, postal.region, postal.country]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|address| !address.is_empty());
    let mut location = job.location;
    if let Some(address) = address {
        location = Some(match location {
            Some(location) if !location.trim().is_empty() => format!("{location}, {address}"),
            _ => address,
        });
    }
    if let Some(workplace) = job.workplace_type {
        location = Some(match location {
            Some(location) if !location.trim().is_empty() => format!("{location}, {workplace}"),
            _ => workplace,
        });
    }
    if title.is_empty() || title.chars().count() > 500 || !is_safe_job_url(&job.job_url) {
        return Err(CollectorError::InvalidPayload);
    }
    let external_id = Url::parse(&job.job_url)
        .ok()
        .and_then(|url| {
            url.path_segments()?
                .rfind(|s| !s.is_empty())
                .map(str::to_owned)
        })
        .filter(|id| !id.is_empty() && id.len() <= 200)
        .ok_or(CollectorError::InvalidPayload)?;
    let description = job.description_plain.or(job.description_html);
    if description
        .as_ref()
        .is_some_and(|description| description.chars().count() > MAX_DESCRIPTION_CHARS)
    {
        return Err(CollectorError::InvalidPayload);
    }
    Ok(CollectedJob {
        external_id,
        title: title.to_owned(),
        original_url: job.job_url,
        description_plain: description
            .as_deref()
            .map(html_to_plain_text)
            .filter(|description| !description.is_empty()),
        location_text: location,
    })
}

fn backoff(attempt: u32, retry_after: Option<Duration>) -> Duration {
    retry_after
        .unwrap_or_else(|| {
            let jitter = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .subsec_millis() as u64
                % 137;
            Duration::from_millis(200_u64.saturating_mul(2_u64.pow(attempt)) + jitter)
        })
        .min(Duration::from_secs(30))
}

fn parse_greenhouse_collection(body: &str) -> Result<CollectionResult, CollectorError> {
    let response: GreenhouseResponse =
        serde_json::from_str(body).map_err(|_| CollectorError::InvalidJson)?;
    if response.jobs.len() > MAX_JOBS_PER_RESPONSE {
        return Err(CollectorError::ResponseTooLarge);
    }
    let expected_total = response.meta.as_ref().map(|meta| meta.total);
    let jobs = response
        .jobs
        .into_iter()
        .map(normalize_greenhouse_job)
        .collect::<Result<Vec<_>, _>>()?;
    let complete = expected_total.is_some_and(|total| total == jobs.len());
    Ok(CollectionResult {
        jobs,
        complete,
        pages_scanned: 1,
    })
}

fn normalize_greenhouse_job(job: GreenhouseJob) -> Result<CollectedJob, CollectorError> {
    let title = job.title.trim();
    if title.is_empty()
        || title.chars().count() > 500
        || job.id <= 0
        || !is_safe_job_url(&job.absolute_url)
        || job
            .content
            .as_ref()
            .is_some_and(|content| content.chars().count() > MAX_DESCRIPTION_CHARS)
    {
        return Err(CollectorError::InvalidPayload);
    }
    Ok(CollectedJob {
        external_id: job.id.to_string(),
        title: title.to_owned(),
        original_url: job.absolute_url,
        description_plain: job
            .content
            .as_deref()
            .map(html_to_plain_text)
            .filter(|s| !s.is_empty()),
        location_text: job
            .location
            .and_then(|location| location.name)
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty()),
    })
}

pub fn parse_greenhouse_jobs(body: &str) -> Result<Vec<CollectedJob>, CollectorError> {
    parse_greenhouse_collection(body).map(|collection| collection.jobs)
}

fn is_safe_job_url(value: &str) -> bool {
    let Ok(url) = Url::parse(value) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    let segments = url
        .path_segments()
        .map(|segments| {
            segments
                .filter(|segment| !segment.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let supported_posting = match host {
        "boards.greenhouse.io" | "job-boards.greenhouse.io" => {
            segments.len() == 3
                && segments[1] == "jobs"
                && segments[2].bytes().all(|byte| byte.is_ascii_digit())
        }
        "jobs.lever.co" | "jobs.eu.lever.co" | "jobs.ashbyhq.com" => {
            segments.len() == 2 && segments[1].len() >= 8
        }
        _ => false,
    };
    value.len() <= 2048
        && url.scheme() == "https"
        && supported_posting
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none_or(|port| matches!(port, 80 | 443))
        && !value.chars().any(char::is_control)
}

fn html_to_plain_text(html: &str) -> String {
    let mut output = String::new();
    let mut inside_tag = false;
    let mut tag = String::new();
    let mut skip_tag: Option<String> = None;
    for character in html.chars() {
        if character == '<' {
            inside_tag = true;
            tag.clear();
            output.push(' ');
            continue;
        }
        if inside_tag {
            if character == '>' {
                inside_tag = false;
                let trimmed = tag.trim().trim_start_matches('/').to_ascii_lowercase();
                let name = trimmed.split_ascii_whitespace().next().unwrap_or_default();
                if tag.trim_start().starts_with('/') {
                    if skip_tag.as_deref() == Some(name) {
                        skip_tag = None;
                    }
                } else if name == "script" || name == "style" {
                    skip_tag = Some(name.to_owned());
                }
                output.push(' ');
            } else if tag.len() < 128 {
                tag.push(character);
            }
            continue;
        }
        if skip_tag.is_none() {
            output.push(character);
        }
    }
    decode_common_entities(&output)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn decode_common_entities(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    use std::time::Duration;
    use wiremock::{
        matchers::{method, path, query_param},
        Mock, MockServer, Request, ResponseTemplate,
    };

    struct MockServerTransport {
        client: reqwest::Client,
        endpoint: String,
    }

    impl HttpTransport for MockServerTransport {
        async fn get(&self, url: &Url) -> Result<HttpResponse, CollectorError> {
            let mut endpoint =
                Url::parse(&self.endpoint).map_err(|_| CollectorError::InvalidSource)?;
            endpoint.set_path(url.path());
            endpoint.set_query(url.query());
            let response = self
                .client
                .get(endpoint)
                .send()
                .await
                .map_err(|_| CollectorError::NetworkFailure)?;
            let status = response.status();
            let retry_after = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok())
                .map(Duration::from_secs);
            let body = response
                .text()
                .await
                .map_err(|_| CollectorError::NetworkFailure)?;
            Ok(HttpResponse {
                status,
                retry_after,
                body,
            })
        }
    }

    #[test]
    fn parses_greenhouse_jobs_and_keeps_missing_fields_unknown() {
        let body = r#"{"jobs":[{"id":7,"title":"Engenheira de Software","absolute_url":"https://boards.greenhouse.io/acme/jobs/7","location":{"name":"Remoto, Brasil"},"content":"<p>Rust &amp; SQLite</p>"},{"id":8,"title":"Analista","absolute_url":"https://boards.greenhouse.io/acme/jobs/8","location":null,"content":null}],"meta":{"total":2}}"#;
        let jobs = parse_greenhouse_jobs(body).expect("valid fixture");
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].external_id, "7");
        assert_eq!(jobs[0].description_plain.as_deref(), Some("Rust & SQLite"));
        assert_eq!(jobs[0].location_text.as_deref(), Some("Remoto, Brasil"));
        assert_eq!(jobs[1].description_plain, None);
        assert_eq!(jobs[1].location_text, None);
    }

    #[test]
    fn strips_markup_and_script_content_as_plain_text() {
        let text = html_to_plain_text("<h1>Vaga</h1><script>alert(1)</script><p>Texto seguro</p>");
        assert_eq!(text, "Vaga Texto seguro");
    }

    #[test]
    fn rejects_invalid_json_and_unsafe_urls() {
        assert_eq!(parse_greenhouse_jobs("{"), Err(CollectorError::InvalidJson));
        let body =
            r#"{"jobs":[{"id":1,"title":"Engenheiro","absolute_url":"file:///etc/passwd"}]}"#;
        assert_eq!(
            parse_greenhouse_jobs(body),
            Err(CollectorError::InvalidPayload)
        );
    }

    #[test]
    fn lever_and_ashby_parsers_normalize_only_public_listings() {
        let lever = r#"[{"id":"10000000-0000-0000-0000-000000000001","text":"Senior Backend Engineer","hostedUrl":"https://jobs.lever.co/acme/10000000-0000-0000-0000-000000000001","descriptionPlain":"Build systems","categories":{"location":"Remote, Brazil"},"workplaceType":"remote"}]"#;
        let jobs = parse_lever_jobs(lever).expect("Lever fixture");
        assert_eq!(jobs.len(), 1);
        assert_eq!(
            jobs[0].location_text.as_deref(),
            Some("Remote, Brazil, remote")
        );

        let ashby = r#"{"apiVersion":"1","jobs":[{"title":"Senior Software Engineer","jobUrl":"https://jobs.ashbyhq.com/acme/10000000-0000-0000-0000-000000000002","isListed":true,"location":"Remote","workplaceType":"Remote","descriptionHtml":"<p>Rust</p>"},{"title":"Hidden","jobUrl":"https://jobs.ashbyhq.com/acme/10000000-0000-0000-0000-000000000003","isListed":false}]}"#;
        let collection = parse_ashby_collection(ashby).expect("Ashby fixture");
        assert!(collection.complete);
        assert_eq!(collection.jobs.len(), 1);
        assert_eq!(
            collection.jobs[0].external_id,
            "10000000-0000-0000-0000-000000000002"
        );
        assert_eq!(
            collection.jobs[0].description_plain.as_deref(),
            Some("Rust")
        );
        assert!(parse_ashby_collection(r#"{"apiVersion":"1","jobs":[{"title":"Unknown","jobUrl":"https://jobs.ashbyhq.com/acme/10000000-0000-0000-0000-000000000004"}]}"#).is_err());
    }

    #[test]
    fn filter_is_configurable_and_keeps_unknown_location_with_warning() {
        let filter = SourceFilter {
            desired_roles: vec!["engenheiro de software".into()],
            seniorities: vec!["senior".into()],
            region: "Florianópolis".into(),
            remote_brazil: true,
        };
        let candidate = CollectedJob {
            external_id: "9".into(),
            title: "Engenheira Sênior de Software".into(),
            original_url: "https://boards.greenhouse.io/acme/jobs/9".into(),
            description_plain: None,
            location_text: Some("Remote".into()),
        };
        let accepted = filter_job(candidate.clone(), &filter).expect("role match retained");
        assert!(accepted.location_warning);
        assert_eq!(accepted.country_code, None);
        assert_eq!(accepted.seniority.as_deref(), Some("senior"));

        let mut unapproved_remote = candidate;
        unapproved_remote.location_text = Some("Remote, United States".into());
        assert!(filter_job(unapproved_remote, &filter).is_none());
    }

    #[test]
    fn unknown_seniority_is_an_explicit_filter_choice() {
        let filter = SourceFilter {
            desired_roles: vec!["software engineer".into()],
            seniorities: vec!["unknown".into()],
            region: String::new(),
            remote_brazil: false,
        };
        let candidate = CollectedJob {
            external_id: "10".into(),
            title: "Software Engineer".into(),
            original_url: "https://boards.greenhouse.io/acme/jobs/10".into(),
            description_plain: None,
            location_text: None,
        };
        assert!(filter_job(candidate, &filter).is_some());
    }

    #[tokio::test]
    async fn greenhouse_fetch_retries_429_then_parses_complete_mock_response() {
        let server = MockServer::start().await;
        let attempts = Arc::new(AtomicUsize::new(0));
        let attempt_counter = Arc::clone(&attempts);
        Mock::given(method("GET"))
            .and(path("/v1/boards/acme/jobs"))
            .and(query_param("content", "true"))
            .respond_with(move |_request: &Request| {
                if attempt_counter.fetch_add(1, Ordering::SeqCst) == 0 {
                    ResponseTemplate::new(429).insert_header("retry-after", "0")
                } else {
                    ResponseTemplate::new(200).set_body_string(
                        r#"{"jobs":[{"id":11,"title":"Backend Engineer","absolute_url":"https://boards.greenhouse.io/acme/jobs/11","content":"<p>Rust</p>"}],"meta":{"total":1}}"#,
                    )
                }
            })
            .expect(2)
            .mount(&server)
            .await;

        let transport = MockServerTransport {
            client: reqwest::Client::new(),
            endpoint: server.uri(),
        };
        let result = fetch_greenhouse("acme", &transport)
            .await
            .expect("mock collection");
        assert!(result.complete);
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
        assert_eq!(result.pages_scanned, 1);
        assert_eq!(result.jobs[0].title, "Backend Engineer");
    }

    #[tokio::test]
    async fn greenhouse_fetch_retries_transient_server_error_from_mock() {
        let server = MockServer::start().await;
        let attempts = Arc::new(AtomicUsize::new(0));
        let attempt_counter = Arc::clone(&attempts);
        Mock::given(method("GET"))
            .and(path("/v1/boards/acme/jobs"))
            .respond_with(move |_request: &Request| {
                if attempt_counter.fetch_add(1, Ordering::SeqCst) == 0 {
                    ResponseTemplate::new(503).insert_header("retry-after", "0")
                } else {
                    ResponseTemplate::new(200).set_body_string(
                        r#"{"jobs":[{"id":12,"title":"Platform Engineer","absolute_url":"https://boards.greenhouse.io/acme/jobs/12"}],"meta":{"total":1}}"#,
                    )
                }
            })
            .expect(2)
            .mount(&server)
            .await;
        let transport = MockServerTransport {
            client: reqwest::Client::new(),
            endpoint: server.uri(),
        };

        let result = fetch_greenhouse("acme", &transport)
            .await
            .expect("retry transient server failure");
        assert!(result.complete);
        assert_eq!(result.jobs.len(), 1);
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn greenhouse_fetch_does_not_retry_forbidden_responses() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/boards/acme/jobs"))
            .respond_with(ResponseTemplate::new(403))
            .expect(1)
            .mount(&server)
            .await;
        let transport = MockServerTransport {
            client: reqwest::Client::new(),
            endpoint: server.uri(),
        };
        assert_eq!(
            fetch_greenhouse("acme", &transport).await,
            Err(CollectorError::AccessDenied)
        );
    }

    #[tokio::test]
    async fn retry_after_over_thirty_seconds_stops_without_early_retry() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/boards/acme/jobs"))
            .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "31"))
            .expect(1)
            .mount(&server)
            .await;
        let transport = MockServerTransport {
            client: reqwest::Client::new(),
            endpoint: server.uri(),
        };
        assert_eq!(
            fetch_greenhouse("acme", &transport).await,
            Err(CollectorError::RateLimited)
        );
    }

    #[tokio::test]
    async fn lever_paginates_with_the_documented_skip_limit_contract() {
        let server = MockServer::start().await;
        let first_page = (0..100)
            .map(|index| {
                serde_json::json!({
                    "id": format!("10000000-0000-0000-0000-{index:012}"),
                    "text": "Software Engineer",
                    "hostedUrl": format!("https://jobs.lever.co/acme/10000000-0000-0000-0000-{index:012}")
                })
            })
            .collect::<Vec<_>>();
        Mock::given(method("GET"))
            .and(path("/v0/postings/acme"))
            .and(query_param("mode", "json"))
            .and(query_param("skip", "0"))
            .and(query_param("limit", "100"))
            .respond_with(ResponseTemplate::new(200).set_body_json(first_page))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/v0/postings/acme"))
            .and(query_param("mode", "json"))
            .and(query_param("skip", "100"))
            .and(query_param("limit", "100"))
            .respond_with(ResponseTemplate::new(200).set_body_json(Vec::<String>::new()))
            .expect(1)
            .mount(&server)
            .await;
        let transport = MockServerTransport {
            client: reqwest::Client::new(),
            endpoint: server.uri(),
        };
        let result = fetch_public_source(SourceAdapter::Lever { eu: false }, "acme", &transport)
            .await
            .expect("Lever mock pages");
        assert!(result.complete);
        assert_eq!(result.pages_scanned, 2);
        assert_eq!(result.jobs.len(), 100);
    }

    #[tokio::test]
    async fn lever_stops_at_twenty_full_pages_and_marks_the_result_partial() {
        let server = MockServer::start().await;
        let full_page = (0..100)
            .map(|index| {
                serde_json::json!({
                    "id": format!("20000000-0000-0000-0000-{index:012}"),
                    "text": "Software Engineer",
                    "hostedUrl": format!("https://jobs.lever.co/acme/20000000-0000-0000-0000-{index:012}")
                })
            })
            .collect::<Vec<_>>();
        Mock::given(method("GET"))
            .and(path("/v0/postings/acme"))
            .and(query_param("mode", "json"))
            .and(query_param("limit", "100"))
            .respond_with(ResponseTemplate::new(200).set_body_json(full_page))
            .expect(20)
            .mount(&server)
            .await;
        let transport = MockServerTransport {
            client: reqwest::Client::new(),
            endpoint: server.uri(),
        };

        let result = fetch_public_source(SourceAdapter::Lever { eu: false }, "acme", &transport)
            .await
            .expect("bounded Lever mock collection");
        assert!(!result.complete);
        assert_eq!(result.pages_scanned, 20);
        assert_eq!(result.jobs.len(), 2_000);
    }

    #[tokio::test]
    async fn ashby_public_feed_is_read_from_mock_only() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/posting-api/job-board/acme"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                r#"{"apiVersion":"1","jobs":[{"title":"Staff Software Engineer","jobUrl":"https://jobs.ashbyhq.com/acme/10000000-0000-0000-0000-000000000005","isListed":true,"location":"Brazil","workplaceType":"Remote","descriptionPlain":"Rust"}]}"#,
            ))
            .expect(1)
            .mount(&server)
            .await;
        let transport = MockServerTransport {
            client: reqwest::Client::new(),
            endpoint: server.uri(),
        };
        let result = fetch_public_source(SourceAdapter::Ashby, "acme", &transport)
            .await
            .expect("Ashby mock feed");
        assert!(result.complete);
        assert_eq!(result.pages_scanned, 1);
        assert_eq!(result.jobs.len(), 1);
    }

    #[tokio::test]
    async fn missing_total_marks_collection_partial() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/boards/acme/jobs"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                r#"{"jobs":[{"id":11,"title":"Backend Engineer","absolute_url":"https://boards.greenhouse.io/acme/jobs/11"}],"meta":{"total":2}}"#,
            ))
            .mount(&server).await;
        let transport = MockServerTransport {
            client: reqwest::Client::new(),
            endpoint: server.uri(),
        };
        let result = fetch_greenhouse("acme", &transport)
            .await
            .expect("partial result");
        assert!(!result.complete);
        assert_eq!(result.jobs.len(), 1);
    }
}
