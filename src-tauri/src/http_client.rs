use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

use reqwest::{redirect::Policy, Client, StatusCode, Url};

use crate::collectors::CollectorError;

pub const GREENHOUSE_API_HOST: &str = "boards-api.greenhouse.io";
pub const LEVER_API_HOST: &str = "api.lever.co";
pub const LEVER_EU_API_HOST: &str = "api.eu.lever.co";
pub const ASHBY_API_HOST: &str = "api.ashbyhq.com";
pub const GITHUB_API_HOST: &str = "api.github.com";
pub const HIMALAYAS_API_HOST: &str = "himalayas.app";
pub const REMOTIVE_API_HOST: &str = "remotive.com";
pub const JOBICY_API_HOST: &str = "jobicy.com";
pub const REMOTEOK_API_HOST: &str = "remoteok.com";
pub const MAX_RESPONSE_BYTES: usize = 10 * 1024 * 1024;
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub struct HttpResponse {
    pub status: StatusCode,
    pub retry_after: Option<Duration>,
    pub body: String,
}

#[derive(Debug, thiserror::Error)]
pub enum HttpClientError {
    #[error("destino de rede fora da allowlist")]
    EndpointDenied,
    #[error("DNS indisponível ou retornou endereço não público")]
    UnsafeDns,
    #[error("requisição excedeu o limite de tempo ou falhou")]
    RequestFailed,
    #[error("resposta excedeu o limite de bytes")]
    ResponseTooLarge,
    #[error("resposta comprimida ou encoding não suportado")]
    UnsupportedEncoding,
    #[error("redirecionamento não permitido")]
    RedirectDenied,
}

pub struct SafeHttpClient {
    client: Client,
    host: String,
    pinned_address: SocketAddr,
}

impl SafeHttpClient {
    pub async fn greenhouse() -> Result<Self, HttpClientError> {
        Self::for_api_host(GREENHOUSE_API_HOST).await
    }

    pub async fn for_api_host(host: &str) -> Result<Self, HttpClientError> {
        if !is_allowlisted_host(host) {
            return Err(HttpClientError::EndpointDenied);
        }
        Self::pinned(host).await
    }

    /// Página de vaga indicada pela pessoa (importação manual, uma requisição).
    /// Fora da allowlist de coleta, mas com as mesmas travas: HTTPS, IP
    /// público fixado, sem proxy e sem redirecionamento.
    pub async fn for_user_page(host: &str) -> Result<Self, HttpClientError> {
        if host.is_empty() || host.parse::<IpAddr>().is_ok() || !host.contains('.') {
            return Err(HttpClientError::EndpointDenied);
        }
        Self::pinned(host).await
    }

    /// Subdomínio da Gupy de uma empresa do catálogo (páginas públicas).
    pub async fn for_gupy(slug: &str) -> Result<Self, HttpClientError> {
        if !crate::collectors_gupy::is_known_company(slug) {
            return Err(HttpClientError::EndpointDenied);
        }
        Self::pinned(&crate::collectors_gupy::host(slug)).await
    }

    async fn pinned(host: &str) -> Result<Self, HttpClientError> {
        let addresses = tokio::net::lookup_host((host, 443))
            .await
            .map_err(|_| HttpClientError::UnsafeDns)?
            .collect::<Vec<_>>();
        if addresses.is_empty() || addresses.iter().any(|address| !is_public_ip(address.ip())) {
            return Err(HttpClientError::UnsafeDns);
        }
        let pinned_address = *addresses.first().ok_or(HttpClientError::UnsafeDns)?;
        let client = Client::builder()
            .https_only(true)
            .no_proxy()
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(REQUEST_TIMEOUT)
            .pool_max_idle_per_host(1)
            .resolve(host, pinned_address)
            .user_agent(concat!(
                "Scout/",
                env!("CARGO_PKG_VERSION"),
                " (app local de busca de vagas; +https://github.com/leonardonasc/scout-jobs)"
            ))
            .build()
            .map_err(|_| HttpClientError::RequestFailed)?;
        Ok(Self {
            client,
            host: host.to_owned(),
            pinned_address,
        })
    }

    pub async fn get(&self, url: &Url) -> Result<HttpResponse, HttpClientError> {
        if let Some(slug) = self.host.strip_suffix(".gupy.io") {
            // Páginas públicas da Gupy: HTML, só os caminhos permitidos.
            let safe = url.scheme() == "https"
                && url.host_str() == Some(self.host.as_str())
                && url.port_or_known_default() == Some(443)
                && url.username().is_empty()
                && url.password().is_none()
                && crate::collectors_gupy::is_known_company(slug)
                && crate::collectors_gupy::is_allowed_path(url);
            if !safe {
                return Err(HttpClientError::EndpointDenied);
            }
            return self
                .fetch(url, "text/html,application/xhtml+xml", 6 * 1024 * 1024)
                .await;
        }
        if !is_allowlisted_url(url, &self.host) {
            return Err(HttpClientError::EndpointDenied);
        }
        self.fetch(url, "application/json", MAX_RESPONSE_BYTES)
            .await
    }

    /// HTML de uma página no host deste cliente (limite de 3 MB).
    pub async fn get_page(&self, url: &Url) -> Result<HttpResponse, HttpClientError> {
        if url.scheme() != "https"
            || url.host_str() != Some(self.host.as_str())
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port().is_some_and(|port| port != 443)
        {
            return Err(HttpClientError::EndpointDenied);
        }
        self.fetch(url, "text/html,application/xhtml+xml", 3 * 1024 * 1024)
            .await
    }

    async fn fetch(
        &self,
        url: &Url,
        accept: &str,
        limit: usize,
    ) -> Result<HttpResponse, HttpClientError> {
        let response = self
            .client
            .get(url.clone())
            .header(reqwest::header::ACCEPT, accept)
            .header(reqwest::header::ACCEPT_ENCODING, "identity")
            .send()
            .await
            .map_err(|_| HttpClientError::RequestFailed)?;
        if response
            .remote_addr()
            .is_none_or(|address| address != self.pinned_address)
        {
            return Err(HttpClientError::UnsafeDns);
        }
        if response.status().is_redirection() {
            return Err(HttpClientError::RedirectDenied);
        }
        let retry_after = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(parse_retry_after);
        if response
            .headers()
            .get(reqwest::header::CONTENT_ENCODING)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|encoding| !encoding.eq_ignore_ascii_case("identity"))
        {
            return Err(HttpClientError::UnsupportedEncoding);
        }
        if response
            .content_length()
            .is_some_and(|length| length > limit as u64)
        {
            return Err(HttpClientError::ResponseTooLarge);
        }
        let status = response.status();
        let mut response = response;
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| HttpClientError::RequestFailed)?
        {
            if bytes.len().saturating_add(chunk.len()) > limit {
                return Err(HttpClientError::ResponseTooLarge);
            }
            bytes.extend_from_slice(&chunk);
        }
        let body = if accept.starts_with("text/html") {
            // Páginas podem vir com bytes inválidos: o texto útil está no JSON-LD.
            String::from_utf8_lossy(&bytes).into_owned()
        } else {
            String::from_utf8(bytes).map_err(|_| HttpClientError::UnsupportedEncoding)?
        };
        Ok(HttpResponse {
            status,
            retry_after,
            body,
        })
    }
}

pub fn greenhouse_jobs_url(board_token: &str) -> Result<Url, CollectorError> {
    validate_board_slug(board_token)?;
    Url::parse(&format!(
        "https://{GREENHOUSE_API_HOST}/v1/boards/{board_token}/jobs?content=true"
    ))
    .map_err(|_| CollectorError::InvalidSource)
}

pub fn lever_jobs_url(
    site: &str,
    page: u32,
    page_size: u32,
    eu: bool,
) -> Result<Url, CollectorError> {
    validate_board_slug(site)?;
    if page_size == 0 || page_size > 100 || page > 19 {
        return Err(CollectorError::InvalidSource);
    }
    let host = if eu {
        LEVER_EU_API_HOST
    } else {
        LEVER_API_HOST
    };
    let skip = page.saturating_mul(page_size);
    Url::parse(&format!(
        "https://{host}/v0/postings/{site}?mode=json&skip={skip}&limit={page_size}"
    ))
    .map_err(|_| CollectorError::InvalidSource)
}

pub fn ashby_jobs_url(board_slug: &str) -> Result<Url, CollectorError> {
    validate_board_slug(board_slug)?;
    Url::parse(&format!(
        "https://{ASHBY_API_HOST}/posting-api/job-board/{board_slug}"
    ))
    .map_err(|_| CollectorError::InvalidSource)
}

fn validate_board_slug(slug: &str) -> Result<(), CollectorError> {
    if slug.is_empty()
        || slug.len() > 100
        || !slug
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(CollectorError::InvalidSource);
    }
    Ok(())
}

fn is_allowlisted_host(host: &str) -> bool {
    matches!(
        host,
        GREENHOUSE_API_HOST
            | LEVER_API_HOST
            | LEVER_EU_API_HOST
            | ASHBY_API_HOST
            | GITHUB_API_HOST
            | HIMALAYAS_API_HOST
            | REMOTIVE_API_HOST
            | JOBICY_API_HOST
            | REMOTEOK_API_HOST
    )
}

fn parse_retry_after(value: &str) -> Option<Duration> {
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(Duration::from_secs(seconds));
    }
    let target = httpdate::parse_http_date(value).ok()?;
    Some(
        target
            .duration_since(std::time::SystemTime::now())
            .unwrap_or_default(),
    )
}

#[cfg(test)]
pub(crate) fn is_allowlisted_api_url(url: &Url) -> bool {
    url.host_str()
        .is_some_and(|host| is_allowlisted_host(host) && is_allowlisted_url(url, host))
}

fn is_allowlisted_url(url: &Url, expected_host: &str) -> bool {
    let common_safe = url.scheme() == "https"
        && url.host_str() == Some(expected_host)
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none();
    if !common_safe {
        return false;
    }
    let path = url
        .path_segments()
        .map(|segments| segments.collect::<Vec<_>>())
        .unwrap_or_default();
    match expected_host {
        GREENHOUSE_API_HOST => {
            path.len() == 4
                && path[0] == "v1"
                && path[1] == "boards"
                && valid_slug(path[2])
                && path[3] == "jobs"
                && url.query() == Some("content=true")
        }
        LEVER_API_HOST | LEVER_EU_API_HOST => {
            path.len() == 3
                && path[0] == "v0"
                && path[1] == "postings"
                && valid_slug(path[2])
                && valid_lever_query(url)
        }
        ASHBY_API_HOST => {
            path.len() == 3
                && path[0] == "posting-api"
                && path[1] == "job-board"
                && valid_slug(path[2])
                && url.query().is_none()
        }
        GITHUB_API_HOST => is_allowlisted_github_path(&path, url),
        HIMALAYAS_API_HOST => {
            path == ["jobs", "api", "search"] && valid_search_query(url, &["q", "page"], "q")
        }
        REMOTIVE_API_HOST => path == ["api", "remote-jobs"] && url.query() == Some("limit=500"),
        JOBICY_API_HOST => {
            path == ["api", "jobs"] && valid_search_query(url, &["count", "tag"], "tag")
        }
        REMOTEOK_API_HOST => path == ["api"] && url.query().is_none(),
        _ => false,
    }
}

/// Busca de API pública: exatamente estes parâmetros, termo curto e sem
/// caracteres de controle.
fn valid_search_query(url: &Url, keys: &[&str], term_key: &str) -> bool {
    let pairs = url.query_pairs().collect::<Vec<_>>();
    pairs.len() == keys.len()
        && pairs
            .iter()
            .zip(keys)
            .all(|((key, _), expected)| key == expected)
        && pairs.iter().all(|(key, value)| {
            if key == term_key {
                !value.trim().is_empty()
                    && value.chars().count() <= 60
                    && !value.chars().any(char::is_control)
            } else {
                matches!(value.as_ref(), "1" | "50")
            }
        })
}

/// Somente leitura pública: perfil, repositórios do dono e linguagens.
fn is_allowlisted_github_path(path: &[&str], url: &Url) -> bool {
    match path {
        ["users", login] => valid_github_login(login) && url.query().is_none(),
        ["users", login, "repos"] => {
            valid_github_login(login) && url.query() == Some("per_page=100&type=owner&sort=pushed")
        }
        ["repos", owner, repo, "languages"] => {
            valid_github_login(owner) && valid_github_repo(repo) && url.query().is_none()
        }
        _ => false,
    }
}

pub fn valid_github_login(login: &str) -> bool {
    !login.is_empty()
        && login.len() <= 39
        && !login.starts_with('-')
        && !login.ends_with('-')
        && !login.contains("--")
        && login
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

pub fn valid_github_repo(repo: &str) -> bool {
    !repo.is_empty()
        && repo.len() <= 100
        && repo != "."
        && repo != ".."
        && repo
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

pub fn github_user_url(login: &str) -> Option<Url> {
    valid_github_login(login)
        .then(|| Url::parse(&format!("https://{GITHUB_API_HOST}/users/{login}")).ok())
        .flatten()
}

pub fn github_repos_url(login: &str) -> Option<Url> {
    valid_github_login(login)
        .then(|| {
            Url::parse(&format!(
                "https://{GITHUB_API_HOST}/users/{login}/repos?per_page=100&type=owner&sort=pushed"
            ))
            .ok()
        })
        .flatten()
}

pub fn github_languages_url(owner: &str, repo: &str) -> Option<Url> {
    (valid_github_login(owner) && valid_github_repo(repo))
        .then(|| {
            Url::parse(&format!(
                "https://{GITHUB_API_HOST}/repos/{owner}/{repo}/languages"
            ))
            .ok()
        })
        .flatten()
}

fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 100
        && slug
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn valid_lever_query(url: &Url) -> bool {
    let pairs = url.query_pairs().collect::<Vec<_>>();
    pairs.len() == 3
        && pairs
            .iter()
            .any(|(key, value)| key == "mode" && value == "json")
        && pairs.iter().any(|(key, value)| {
            key == "skip" && value.parse::<u32>().is_ok_and(|skip| skip <= 1_900)
        })
        && pairs.iter().any(|(key, value)| {
            key == "limit"
                && value
                    .parse::<u32>()
                    .is_ok_and(|limit| (1..=100).contains(&limit))
        })
}

fn is_public_ip(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip.is_unspecified()
                || ip.is_multicast()
                || a == 0
                || (a == 100 && (64..=127).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 192 && b == 0 && c == 2)
                || (a == 192 && b == 88 && c == 99)
                || (a == 198 && (b == 18 || b == 19))
                || (a == 198 && b == 51 && c == 100)
                || (a == 203 && b == 0 && c == 113)
                || a >= 224)
        }
        IpAddr::V6(ip) => {
            let segments = ip.segments();
            let global_unicast = (0x2000..=0x3fff).contains(&segments[0]);
            global_unicast
                && !ip.is_loopback()
                && !ip.is_unspecified()
                && !ip.is_multicast()
                && !(segments[0] == 0x2001 && segments[1] == 0x0db8)
                && ip
                    .to_ipv4_mapped()
                    .is_none_or(|mapped| is_public_ip(IpAddr::V4(mapped)))
        }
    }
}

pub fn map_http_error(error: HttpClientError) -> CollectorError {
    match error {
        HttpClientError::EndpointDenied
        | HttpClientError::UnsafeDns
        | HttpClientError::RedirectDenied => CollectorError::UnsafeDestination,
        HttpClientError::ResponseTooLarge => CollectorError::ResponseTooLarge,
        HttpClientError::UnsupportedEncoding => CollectorError::UnsupportedResponse,
        HttpClientError::RequestFailed => CollectorError::NetworkFailure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_public_and_special_ip_ranges() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "169.254.10.20",
            "192.168.1.1",
            "100.64.0.1",
            "::1",
            "fe80::1",
            "2001:db8::1",
        ] {
            assert!(!is_public_ip(ip.parse().expect("IP literal")), "{ip}");
        }
        assert!(is_public_ip("8.8.8.8".parse().expect("public IP")));
        assert!(is_public_ip(
            "2606:4700:4700::1111".parse().expect("public IPv6")
        ));
    }

    #[test]
    fn greenhouse_url_is_fixed_to_allowlisted_api_and_validated_token() {
        let url = greenhouse_jobs_url("acme-board").expect("valid board token");
        assert_eq!(url.host_str(), Some(GREENHOUSE_API_HOST));
        assert!(is_allowlisted_url(&url, GREENHOUSE_API_HOST));
        assert!(greenhouse_jobs_url("../127.0.0.1").is_err());
        let redirect =
            Url::parse("https://127.0.0.1/v1/boards/acme/jobs?content=true").expect("url");
        assert!(!is_allowlisted_url(&redirect, GREENHOUSE_API_HOST));
    }

    #[test]
    fn lever_and_ashby_urls_stay_inside_their_public_api_allowlists() {
        let global = lever_jobs_url("company", 2, 100, false).expect("Lever URL");
        let eu = lever_jobs_url("company", 0, 100, true).expect("Lever EU URL");
        let ashby = ashby_jobs_url("company").expect("Ashby URL");
        assert!(is_allowlisted_url(&global, LEVER_API_HOST));
        assert!(is_allowlisted_url(&eu, LEVER_EU_API_HOST));
        assert!(is_allowlisted_url(&ashby, ASHBY_API_HOST));
        assert!(lever_jobs_url("../internal", 0, 100, false).is_err());
        assert!(lever_jobs_url("company", 20, 100, false).is_err());
        assert!(ashby_jobs_url("company/../../internal").is_err());

        let unsafe_url = Url::parse("https://api.ashbyhq.com/v1/boards/company/jobs?content=true")
            .expect("valid URL syntax");
        assert!(!is_allowlisted_url(&unsafe_url, ASHBY_API_HOST));
    }

    #[test]
    fn github_urls_are_limited_to_public_read_endpoints() {
        let user = github_user_url("pessoa-teste").expect("user url");
        let repos = github_repos_url("pessoa-teste").expect("repos url");
        let languages = github_languages_url("pessoa-teste", "scout.app").expect("languages url");
        for url in [&user, &repos, &languages] {
            assert!(is_allowlisted_url(url, GITHUB_API_HOST), "{url}");
        }
        assert!(github_user_url("../admin").is_none());
        assert!(github_user_url("-bad").is_none());
        assert!(github_languages_url("ok", "..").is_none());
        for denied in [
            "https://api.github.com/user",
            "https://api.github.com/users/a/repos",
            "https://api.github.com/repos/a/b/contents/x",
            "https://api.github.com/users/a/events",
            "http://api.github.com/users/a",
        ] {
            let url = Url::parse(denied).expect("url");
            assert!(!is_allowlisted_url(&url, GITHUB_API_HOST), "{denied}");
        }
    }

    #[test]
    fn retry_after_accepts_delta_seconds_and_http_date() {
        assert_eq!(parse_retry_after("12"), Some(Duration::from_secs(12)));
        assert!(parse_retry_after("not a date").is_none());
    }
}
