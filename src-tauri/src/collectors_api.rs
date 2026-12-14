//! Coletores de APIs públicas de vagas (sem chave, sem scraping): Himalayas,
//! Remotive, Jobicy e Remote OK. Termos lidos em 14/12/2026 (DECISIONS.md):
//! todas pedem crédito e link de volta, que o app cumpre mostrando a fonte
//! e abrindo o link original da vaga. A busca usa os cargos do perfil; o
//! filtro local e o matching fazem o resto.

use reqwest::Url;
use serde::Deserialize;

use crate::collectors::{
    fetch_with_retries, html_to_plain_text, is_safe_job_url, status_error, CollectedJob,
    CollectionResult, CollectorError, HttpTransport,
};
use crate::http_client::{
    HIMALAYAS_API_HOST, JOBICY_API_HOST, REMOTEOK_API_HOST, REMOTIVE_API_HOST,
};

/// Termos por coleta (cada um é uma requisição nas APIs com busca).
pub const MAX_TERMS: usize = 3;
const MAX_TERM_CHARS: usize = 60;
const MAX_ITEMS: usize = 2_000;
const MAX_DESCRIPTION_CHARS: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiSource {
    Himalayas,
    Remotive,
    Jobicy,
    RemoteOk,
}

impl ApiSource {
    pub fn host(self) -> &'static str {
        match self {
            Self::Himalayas => HIMALAYAS_API_HOST,
            Self::Remotive => REMOTIVE_API_HOST,
            Self::Jobicy => JOBICY_API_HOST,
            Self::RemoteOk => REMOTEOK_API_HOST,
        }
    }
}

/// Valor gravado em `job_sources.adapter`.
pub fn adapter_key(source: ApiSource) -> &'static str {
    match source {
        ApiSource::Himalayas => "himalayas",
        ApiSource::Remotive => "remotive",
        ApiSource::Jobicy => "jobicy",
        ApiSource::RemoteOk => "remoteok",
    }
}

pub fn api_source(adapter: &str) -> Option<ApiSource> {
    match adapter {
        "himalayas" => Some(ApiSource::Himalayas),
        "remotive" => Some(ApiSource::Remotive),
        "jobicy" => Some(ApiSource::Jobicy),
        "remoteok" => Some(ApiSource::RemoteOk),
        _ => None,
    }
}

/// Endereço gravado em `job_sources.url` (o site da fonte, para o crédito).
pub fn canonical_url(source: ApiSource) -> &'static str {
    match source {
        ApiSource::Himalayas => "https://himalayas.app",
        ApiSource::Remotive => "https://remotive.com",
        ApiSource::Jobicy => "https://jobicy.com",
        ApiSource::RemoteOk => "https://remoteok.com",
    }
}

/// Termos de busca em inglês a partir dos cargos (as APIs são em inglês).
pub fn search_terms(roles: &[String]) -> Vec<String> {
    let mut terms: Vec<String> = Vec::new();
    for role in roles {
        let term = translate_role(role);
        if !term.is_empty() && !terms.contains(&term) {
            terms.push(term);
        }
        if terms.len() == MAX_TERMS {
            break;
        }
    }
    terms
}

fn translate_role(role: &str) -> String {
    let folded = role.trim().to_lowercase();
    let words: Vec<&str> = folded
        .split(|c: char| !c.is_alphanumeric() && c != '+' && c != '#' && c != '.')
        .filter(|word| !word.is_empty())
        .collect();
    let mut out: Vec<&str> = Vec::new();
    for word in words {
        let mapped = match word {
            "desenvolvedor" | "desenvolvedora" | "programador" | "programadora" => "developer",
            "engenheiro" | "engenheira" => "engineer",
            "analista" => "analyst",
            "cientista" => "scientist",
            "dados" => "data",
            "software" => "software",
            "suporte" => "support",
            "produto" => "product",
            "gerente" => "manager",
            "designer" => "designer",
            "testes" | "qualidade" => "qa",
            "estagiário" | "estagiario" | "estagiária" | "estagiaria" | "estágio" | "estagio" => {
                "intern"
            }
            "júnior" | "junior" | "jr" | "pleno" | "sênior" | "senior" | "sr" | "de" | "da"
            | "do" | "em" | "e" | "para" => continue,
            other => other,
        };
        if !out.contains(&mapped) {
            out.push(mapped);
        }
    }
    // "developer full stack" lê melhor como "full stack developer".
    if let Some(position) = out
        .iter()
        .position(|word| matches!(*word, "developer" | "engineer" | "analyst" | "scientist"))
    {
        if position == 0 && out.len() > 1 {
            let head = out.remove(0);
            out.push(head);
        }
    }
    out.join(" ").chars().take(MAX_TERM_CHARS).collect()
}

pub fn himalayas_url(term: &str) -> Result<Url, CollectorError> {
    let mut url = Url::parse(&format!("https://{HIMALAYAS_API_HOST}/jobs/api/search"))
        .map_err(|_| CollectorError::InvalidSource)?;
    url.query_pairs_mut()
        .append_pair("q", term)
        .append_pair("page", "1");
    Ok(url)
}

pub fn remotive_url() -> Result<Url, CollectorError> {
    Url::parse(&format!(
        "https://{REMOTIVE_API_HOST}/api/remote-jobs?limit=500"
    ))
    .map_err(|_| CollectorError::InvalidSource)
}

pub fn jobicy_url(term: &str) -> Result<Url, CollectorError> {
    let mut url = Url::parse(&format!("https://{JOBICY_API_HOST}/api/jobs"))
        .map_err(|_| CollectorError::InvalidSource)?;
    url.query_pairs_mut()
        .append_pair("count", "50")
        .append_pair("tag", term);
    Ok(url)
}

pub fn remoteok_url() -> Result<Url, CollectorError> {
    Url::parse(&format!("https://{REMOTEOK_API_HOST}/api"))
        .map_err(|_| CollectorError::InvalidSource)
}

/// Coleta uma API. Nas que aceitam busca, uma requisição por termo; nas que
/// só devolvem o feed inteiro, uma requisição e o filtro local por cargo.
pub(crate) async fn fetch_api_source(
    source: ApiSource,
    roles: &[String],
    transport: &impl HttpTransport,
) -> Result<CollectionResult, CollectorError> {
    let urls = match source {
        ApiSource::Himalayas | ApiSource::Jobicy => {
            let terms = search_terms(roles);
            if terms.is_empty() {
                return Err(CollectorError::InvalidSource);
            }
            terms
                .iter()
                .map(|term| match source {
                    ApiSource::Himalayas => himalayas_url(term),
                    _ => jobicy_url(term),
                })
                .collect::<Result<Vec<_>, _>>()?
        }
        ApiSource::Remotive => vec![remotive_url()?],
        ApiSource::RemoteOk => vec![remoteok_url()?],
    };
    let mut jobs: Vec<CollectedJob> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut pages = 0;
    for url in urls {
        let response = fetch_with_retries(&url, transport).await?;
        if !response.status.is_success() {
            return Err(status_error(response.status));
        }
        pages += 1;
        for job in parse(source, &response.body)? {
            if seen.insert(job.external_id.clone()) {
                jobs.push(job);
            }
        }
    }
    Ok(CollectionResult {
        jobs,
        // Busca concluída. Ausência numa busca nunca encerra vaga.
        complete: true,
        pages_scanned: pages,
    })
}

pub fn parse(source: ApiSource, body: &str) -> Result<Vec<CollectedJob>, CollectorError> {
    let items: Vec<serde_json::Value> = match source {
        ApiSource::Himalayas | ApiSource::Remotive | ApiSource::Jobicy => {
            let value: serde_json::Value =
                serde_json::from_str(body).map_err(|_| CollectorError::InvalidJson)?;
            value
                .get("jobs")
                .and_then(serde_json::Value::as_array)
                .cloned()
                .ok_or(CollectorError::InvalidPayload)?
        }
        ApiSource::RemoteOk => serde_json::from_str::<Vec<serde_json::Value>>(body)
            .map_err(|_| CollectorError::InvalidJson)?,
    };
    if items.len() > MAX_ITEMS {
        return Err(CollectorError::ResponseTooLarge);
    }
    // Itens malformados são ignorados um a um (o aviso legal do Remote OK
    // vem como primeiro item da lista, por exemplo).
    Ok(items
        .into_iter()
        .filter_map(|item| match source {
            ApiSource::Himalayas => serde_json::from_value::<HimalayasJob>(item)
                .ok()?
                .into_job(),
            ApiSource::Remotive => serde_json::from_value::<RemotiveJob>(item).ok()?.into_job(),
            ApiSource::Jobicy => serde_json::from_value::<JobicyJob>(item).ok()?.into_job(),
            ApiSource::RemoteOk => serde_json::from_value::<RemoteOkJob>(item).ok()?.into_job(),
        })
        .collect())
}

fn description(html: Option<&str>) -> Option<String> {
    html.filter(|text| text.chars().count() <= MAX_DESCRIPTION_CHARS)
        .map(html_to_plain_text)
        .filter(|text| !text.is_empty())
}

fn clean(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(|text| text.chars().take(300).collect())
}

#[allow(clippy::too_many_arguments)]
fn build(
    id: String,
    title: &str,
    url: &str,
    company: Option<&str>,
    location: Option<String>,
    employment: Option<String>,
    published_at: Option<i64>,
    html: Option<&str>,
) -> Option<CollectedJob> {
    let title = title.trim();
    if id.is_empty() || title.is_empty() || title.chars().count() > 500 || !is_safe_job_url(url) {
        return None;
    }
    Some(CollectedJob {
        external_id: id,
        title: title.to_owned(),
        original_url: url.to_owned(),
        description_plain: description(html),
        // Vaga sem restrição de país é remota global.
        location_text: Some(
            location
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| "Remote (worldwide)".into()),
        ),
        country_code: None,
        workplace_type: Some("remote".into()),
        employment_type: employment,
        published_at,
        company_name: clean(company),
    })
}

fn rfc3339_millis(value: &str) -> Option<i64> {
    let parsed = time::OffsetDateTime::parse(value, &time::format_description::well_known::Rfc3339)
        .ok()
        // Remotive manda sem fuso ("2026-12-11T20:18:13"): trata como UTC.
        .or_else(|| {
            time::OffsetDateTime::parse(
                &format!("{value}Z"),
                &time::format_description::well_known::Rfc3339,
            )
            .ok()
        })?;
    i64::try_from(parsed.unix_timestamp_nanos() / 1_000_000).ok()
}

fn seconds_to_millis(value: Option<i64>) -> Option<i64> {
    value
        .filter(|seconds| *seconds > 0)
        .map(|seconds| seconds.saturating_mul(1000))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HimalayasJob {
    title: String,
    guid: String,
    #[serde(default)]
    company_name: Option<String>,
    #[serde(default)]
    location_restrictions: Vec<String>,
    #[serde(default)]
    employment_type: Option<String>,
    #[serde(default)]
    pub_date: Option<i64>,
    #[serde(default)]
    description: Option<String>,
}

impl HimalayasJob {
    fn into_job(self) -> Option<CollectedJob> {
        // A página da vaga no Himalayas é o link de volta pedido nos termos.
        build(
            format!("himalayas:{}", self.guid),
            &self.title,
            &self.guid,
            self.company_name.as_deref(),
            Some(self.location_restrictions.join(", ")),
            clean(self.employment_type.as_deref()),
            seconds_to_millis(self.pub_date),
            self.description.as_deref(),
        )
    }
}

#[derive(Deserialize)]
struct RemotiveJob {
    id: i64,
    url: String,
    title: String,
    #[serde(default)]
    company_name: Option<String>,
    #[serde(default)]
    candidate_required_location: Option<String>,
    #[serde(default)]
    job_type: Option<String>,
    #[serde(default)]
    publication_date: Option<String>,
    #[serde(default)]
    description: Option<String>,
}

impl RemotiveJob {
    fn into_job(self) -> Option<CollectedJob> {
        let location = self
            .candidate_required_location
            .filter(|text| !text.trim().eq_ignore_ascii_case("worldwide"));
        build(
            format!("remotive:{}", self.id),
            &self.title,
            &self.url,
            self.company_name.as_deref(),
            location,
            clean(self.job_type.as_deref()),
            self.publication_date.as_deref().and_then(rfc3339_millis),
            self.description.as_deref(),
        )
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JobicyJob {
    id: serde_json::Value,
    url: String,
    job_title: String,
    #[serde(default)]
    company_name: Option<String>,
    #[serde(default)]
    job_geo: Option<String>,
    #[serde(default)]
    job_type: Option<serde_json::Value>,
    #[serde(default)]
    pub_date: Option<String>,
    #[serde(default)]
    job_description: Option<String>,
}

impl JobicyJob {
    fn into_job(self) -> Option<CollectedJob> {
        let id = match &self.id {
            serde_json::Value::Number(number) => number.to_string(),
            serde_json::Value::String(text) => text.clone(),
            _ => return None,
        };
        let employment = match &self.job_type {
            Some(serde_json::Value::Array(values)) => values
                .iter()
                .filter_map(serde_json::Value::as_str)
                .next()
                .map(str::to_owned),
            Some(serde_json::Value::String(text)) => Some(text.clone()),
            _ => None,
        };
        let location = self.job_geo.filter(|text| {
            !matches!(
                text.trim().to_lowercase().as_str(),
                "anywhere" | "worldwide"
            )
        });
        build(
            format!("jobicy:{id}"),
            &self.job_title,
            &self.url,
            self.company_name.as_deref(),
            location,
            employment,
            self.pub_date.as_deref().and_then(rfc3339_millis),
            self.job_description.as_deref(),
        )
    }
}

#[derive(Deserialize)]
struct RemoteOkJob {
    id: serde_json::Value,
    position: String,
    url: String,
    #[serde(default)]
    company: Option<String>,
    #[serde(default)]
    location: Option<String>,
    #[serde(default)]
    epoch: Option<i64>,
    #[serde(default)]
    description: Option<String>,
}

impl RemoteOkJob {
    fn into_job(self) -> Option<CollectedJob> {
        let id = match &self.id {
            serde_json::Value::Number(number) => number.to_string(),
            serde_json::Value::String(text) => text.clone(),
            _ => return None,
        };
        build(
            format!("remoteok:{id}"),
            &self.position,
            &self.url,
            self.company.as_deref(),
            self.location,
            None,
            seconds_to_millis(self.epoch),
            self.description.as_deref(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portuguese_roles_become_english_search_terms() {
        let roles = [
            "Desenvolvedor Full Stack".to_string(),
            "Engenheiro de Dados Júnior".to_string(),
            "Analista de Suporte".to_string(),
            "Desenvolvedor Full Stack Pleno".to_string(),
            "Designer".to_string(),
        ];
        assert_eq!(
            search_terms(&roles),
            ["full stack developer", "data engineer", "support analyst"]
        );
        assert_eq!(
            search_terms(&["React Developer".to_string()]),
            ["react developer"]
        );
        assert!(search_terms(&[]).is_empty());
    }

    #[test]
    fn urls_are_encoded_and_fixed() {
        assert_eq!(
            himalayas_url("full stack developer").unwrap().as_str(),
            "https://himalayas.app/jobs/api/search?q=full+stack+developer&page=1"
        );
        assert_eq!(
            jobicy_url("c# developer").unwrap().as_str(),
            "https://jobicy.com/api/jobs?count=50&tag=c%23+developer"
        );
        assert_eq!(
            remotive_url().unwrap().as_str(),
            "https://remotive.com/api/remote-jobs?limit=500"
        );
        assert_eq!(remoteok_url().unwrap().as_str(), "https://remoteok.com/api");
    }

    #[test]
    fn parses_each_api_and_skips_bad_items() {
        let himalayas = r#"{"jobs":[{"title":"Full Stack Developer","guid":"https://himalayas.app/companies/acme/jobs/full-stack","companyName":"Acme","locationRestrictions":["Brazil","Mexico"],"employmentType":"Full Time","pubDate":1795719509,"description":"<p>React &amp; Node</p>"},{"title":"","guid":"x"}]}"#;
        let jobs = parse(ApiSource::Himalayas, himalayas).unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(
            jobs[0].external_id,
            "himalayas:https://himalayas.app/companies/acme/jobs/full-stack"
        );
        assert_eq!(jobs[0].location_text.as_deref(), Some("Brazil, Mexico"));
        assert_eq!(jobs[0].company_name.as_deref(), Some("Acme"));
        assert_eq!(jobs[0].published_at, Some(1_795_719_509_000));
        assert_eq!(jobs[0].description_plain.as_deref(), Some("React & Node"));
        assert_eq!(jobs[0].workplace_type.as_deref(), Some("remote"));

        let remotive = r#"{"0-legal-notice":"x","jobs":[{"id":1680495,"url":"https://remotive.com/remote-jobs/software-dev/dev-1680495","title":"Backend Developer","company_name":"Beta ","candidate_required_location":"Worldwide","job_type":"full_time","publication_date":"2026-12-11T20:18:13","description":"<p>Rust</p>"}]}"#;
        let jobs = parse(ApiSource::Remotive, remotive).unwrap();
        assert_eq!(jobs[0].external_id, "remotive:1680495");
        assert_eq!(jobs[0].company_name.as_deref(), Some("Beta"));
        assert_eq!(jobs[0].location_text.as_deref(), Some("Remote (worldwide)"));
        assert!(jobs[0].published_at.is_some());

        let jobicy = r#"{"jobs":[{"id":168800,"url":"https://jobicy.com/jobs/168800-docs-engineer","jobTitle":"Docs Engineer","companyName":"Tailscale","jobGeo":"USA","jobType":["Full-Time"],"pubDate":"2026-12-13T12:00:19+00:00","jobDescription":"<p>Go</p>"}]}"#;
        let jobs = parse(ApiSource::Jobicy, jobicy).unwrap();
        assert_eq!(jobs[0].external_id, "jobicy:168800");
        assert_eq!(jobs[0].location_text.as_deref(), Some("USA"));
        assert_eq!(jobs[0].employment_type.as_deref(), Some("Full-Time"));

        let remoteok = r#"[{"legal":"Please link back"},{"id":"1138907","position":"Staff Backend Engineer","url":"https://remoteOK.com/remote-jobs/remote-staff-backend-engineer-1138907","company":"GitLab","location":"US Only","epoch":1797126016,"description":"<div>Ruby</div>"}]"#;
        let jobs = parse(ApiSource::RemoteOk, remoteok).unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].external_id, "remoteok:1138907");
        assert_eq!(jobs[0].title, "Staff Backend Engineer");
    }

    struct FixtureTransport {
        body: &'static str,
        seen: std::sync::Mutex<Vec<String>>,
    }

    impl HttpTransport for FixtureTransport {
        async fn get(&self, url: &Url) -> Result<crate::http_client::HttpResponse, CollectorError> {
            self.seen.lock().unwrap().push(url.to_string());
            Ok(crate::http_client::HttpResponse {
                status: reqwest::StatusCode::OK,
                retry_after: None,
                body: self.body.to_owned(),
            })
        }
    }

    #[tokio::test]
    async fn searches_one_request_per_term_and_dedupes() {
        let transport = FixtureTransport {
            body: r#"{"jobs":[{"id":1,"url":"https://jobicy.com/jobs/1-dev","jobTitle":"Full Stack Developer","companyName":"Acme"}]}"#,
            seen: std::sync::Mutex::new(Vec::new()),
        };
        let roles = [
            "Desenvolvedor Full Stack".to_string(),
            "Engenheiro de Dados".to_string(),
        ];
        let result = fetch_api_source(ApiSource::Jobicy, &roles, &transport)
            .await
            .expect("coleta");
        assert_eq!(result.jobs.len(), 1);
        assert!(result.complete);
        assert_eq!(result.pages_scanned, 2);
        assert_eq!(
            *transport.seen.lock().unwrap(),
            [
                "https://jobicy.com/api/jobs?count=50&tag=full+stack+developer",
                "https://jobicy.com/api/jobs?count=50&tag=data+engineer"
            ]
        );
        assert_eq!(
            fetch_api_source(ApiSource::Himalayas, &[], &transport).await,
            Err(CollectorError::InvalidSource)
        );
        // Feed completo: uma requisição só, sem termos.
        let feed = FixtureTransport {
            body: r#"[{"legal":"x"}]"#,
            seen: std::sync::Mutex::new(Vec::new()),
        };
        fetch_api_source(ApiSource::RemoteOk, &roles, &feed)
            .await
            .expect("feed");
        assert_eq!(*feed.seen.lock().unwrap(), ["https://remoteok.com/api"]);
    }

    #[test]
    fn api_jobs_pass_the_profile_filter_only_when_relevant() {
        use crate::collectors::{filter_job, SourceFilter};
        let filter = SourceFilter {
            desired_roles: vec!["Engenheiro de Dados".into()],
            seniorities: vec![],
            region: String::new(),
            remote_brazil: true,
        };
        let body = r#"{"jobs":[
            {"id":1,"url":"https://jobicy.com/jobs/1-a","jobTitle":"Senior Data Engineer","jobGeo":"Anywhere"},
            {"id":2,"url":"https://jobicy.com/jobs/2-b","jobTitle":"Data Engineer","jobGeo":"USA"},
            {"id":3,"url":"https://jobicy.com/jobs/3-c","jobTitle":"Data Engineer","jobGeo":"Brazil"},
            {"id":4,"url":"https://jobicy.com/jobs/4-d","jobTitle":"Product Designer","jobGeo":"Anywhere"}]}"#;
        let kept = parse(ApiSource::Jobicy, body)
            .unwrap()
            .into_iter()
            .filter_map(|job| filter_job(job, &filter))
            .map(|job| job.job.external_id)
            .collect::<Vec<_>>();
        assert_eq!(kept, ["jobicy:1", "jobicy:3"]);
    }

    #[test]
    fn allowlist_accepts_only_the_fixed_api_queries() {
        for url in [
            himalayas_url("react developer").unwrap(),
            jobicy_url("react developer").unwrap(),
            remotive_url().unwrap(),
            remoteok_url().unwrap(),
        ] {
            assert!(crate::http_client::is_allowlisted_api_url(&url), "{url}");
        }
        for bad in [
            "https://himalayas.app/jobs/api/search?q=x&page=1&extra=1",
            "https://himalayas.app/admin",
            "https://jobicy.com/api/jobs?count=999&tag=x",
            "https://remotive.com/api/remote-jobs?search=x",
            "https://remoteok.com/api?x=1",
            "http://remoteok.com/api",
        ] {
            assert!(
                !crate::http_client::is_allowlisted_api_url(&Url::parse(bad).unwrap()),
                "{bad}"
            );
        }
    }

    /// Validação manual contra as APIs reais (uma requisição por fonte):
    /// `cargo test real_apis -- --ignored`. Fora da suíte normal.
    #[tokio::test]
    #[ignore]
    async fn real_apis_answer_through_the_safe_client() {
        let roles = ["Desenvolvedor Full Stack".to_string()];
        for source in [
            ApiSource::Himalayas,
            ApiSource::Remotive,
            ApiSource::Jobicy,
            ApiSource::RemoteOk,
        ] {
            let client = crate::http_client::SafeHttpClient::for_api_host(source.host())
                .await
                .expect("cliente");
            let result = fetch_api_source(source, &roles, &client).await;
            let jobs = result.expect("coleta real").jobs;
            println!("{source:?}: {} vagas", jobs.len());
            assert!(!jobs.is_empty(), "{source:?} sem vagas");
        }
    }

    #[test]
    fn rejects_wrong_shapes() {
        assert_eq!(
            parse(ApiSource::Himalayas, "nope"),
            Err(CollectorError::InvalidJson)
        );
        assert_eq!(
            parse(ApiSource::Jobicy, r#"{"data":[]}"#),
            Err(CollectorError::InvalidPayload)
        );
        assert_eq!(
            parse(ApiSource::RemoteOk, r#"{"jobs":[]}"#),
            Err(CollectorError::InvalidJson)
        );
    }
}
