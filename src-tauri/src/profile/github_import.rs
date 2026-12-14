//! Importação sob demanda de dados públicos do GitHub (sem token). Gera uma
//! proposta revisável: repositórios viram projetos pessoais, nunca experiência
//! profissional, e linguagens não viram competências automaticamente (PRO-03).

use std::collections::HashMap;

use reqwest::StatusCode;
use serde::Deserialize;

use super::domain::Project;
use super::import_types::{BasicsProposal, ImportProposal};
use crate::collectors::{CollectorError, HttpTransport};
use crate::http_client::{
    github_languages_url, github_repos_url, github_user_url, valid_github_login,
};

const MAX_PROJECTS: usize = 30;
/// Chamadas extras de linguagens por importação (API sem token: 60/h).
const MAX_LANGUAGE_CALLS: usize = 8;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum GithubImportError {
    #[error("usuário inválido")]
    InvalidLogin,
    #[error("usuário não encontrado")]
    NotFound,
    #[error("limite da API pública atingido")]
    RateLimited,
    #[error("resposta inesperada")]
    UnexpectedResponse,
    #[error("falha de rede")]
    Network,
}

#[derive(Deserialize)]
struct GithubUser {
    login: String,
    name: Option<String>,
    bio: Option<String>,
    blog: Option<String>,
    location: Option<String>,
    html_url: String,
}

#[derive(Deserialize)]
struct GithubOwner {
    login: String,
}

#[derive(Deserialize)]
struct GithubRepo {
    name: String,
    description: Option<String>,
    html_url: String,
    homepage: Option<String>,
    language: Option<String>,
    #[serde(default)]
    topics: Vec<String>,
    #[serde(default)]
    fork: bool,
    #[serde(default)]
    archived: bool,
    created_at: Option<String>,
    owner: GithubOwner,
}

/// Aceita `login`, `@login` ou `https://github.com/login`.
pub fn parse_login(input: &str) -> Result<String, GithubImportError> {
    let trimmed = input.trim().trim_start_matches('@').trim_end_matches('/');
    let candidate = trimmed
        .strip_prefix("https://github.com/")
        .or_else(|| trimmed.strip_prefix("http://github.com/"))
        .or_else(|| trimmed.strip_prefix("github.com/"))
        .unwrap_or(trimmed);
    if valid_github_login(candidate) {
        Ok(candidate.to_owned())
    } else {
        Err(GithubImportError::InvalidLogin)
    }
}

fn map_transport(error: CollectorError) -> GithubImportError {
    match error {
        CollectorError::NetworkFailure => GithubImportError::Network,
        _ => GithubImportError::UnexpectedResponse,
    }
}

async fn get_json<T: for<'de> Deserialize<'de>>(
    transport: &impl HttpTransport,
    url: &reqwest::Url,
) -> Result<T, GithubImportError> {
    let response = transport.get(url).await.map_err(map_transport)?;
    match response.status {
        status if status.is_success() => {
            serde_json::from_str(&response.body).map_err(|_| GithubImportError::UnexpectedResponse)
        }
        StatusCode::NOT_FOUND => Err(GithubImportError::NotFound),
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            Err(GithubImportError::RateLimited)
        }
        _ => Err(GithubImportError::UnexpectedResponse),
    }
}

fn clip(value: Option<String>, max: usize) -> Option<String> {
    value
        .map(|v| v.trim().chars().take(max).collect::<String>())
        .filter(|v| !v.is_empty())
}

fn http_url(value: Option<String>) -> Option<String> {
    let value = value?.trim().to_owned();
    if value.is_empty() || value.len() > 300 {
        return None;
    }
    let candidate = if value.starts_with("http://") || value.starts_with("https://") {
        value
    } else {
        format!("https://{value}")
    };
    reqwest::Url::parse(&candidate)
        .ok()
        .filter(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.username().is_empty()
                && url.password().is_none()
        })
        .map(|url| url.to_string())
}

fn year_month(timestamp: Option<&str>) -> Option<String> {
    let value = timestamp?;
    let prefix = value.get(..7)?;
    let valid = prefix.as_bytes()[4] == b'-'
        && prefix
            .bytes()
            .enumerate()
            .all(|(i, b)| i == 4 || b.is_ascii_digit());
    valid.then(|| prefix.to_owned())
}

pub async fn fetch_github_proposal(
    transport: &impl HttpTransport,
    input: &str,
) -> Result<ImportProposal, GithubImportError> {
    let login = parse_login(input)?;
    let user_url = github_user_url(&login).ok_or(GithubImportError::InvalidLogin)?;
    let repos_url = github_repos_url(&login).ok_or(GithubImportError::InvalidLogin)?;
    let user: GithubUser = get_json(transport, &user_url).await?;
    let repos: Vec<GithubRepo> = get_json(transport, &repos_url).await?;
    let mut warnings = Vec::new();

    let owned: Vec<GithubRepo> = repos
        .into_iter()
        .filter(|repo| repo.owner.login.eq_ignore_ascii_case(&user.login))
        .collect();
    let forks = owned.iter().filter(|repo| repo.fork).count();
    if forks > 0 {
        warnings.push(format!(
            "{forks} fork(s) ignorado(s): não são projetos de autoria própria."
        ));
    }
    let mut candidates: Vec<GithubRepo> = owned.into_iter().filter(|repo| !repo.fork).collect();
    if candidates.len() > MAX_PROJECTS {
        warnings.push(format!(
            "Mostrando os {MAX_PROJECTS} repositórios atualizados mais recentemente."
        ));
        candidates.truncate(MAX_PROJECTS);
    }

    let mut languages: HashMap<String, Vec<String>> = HashMap::new();
    let mut language_failures = false;
    for repo in candidates.iter().take(MAX_LANGUAGE_CALLS) {
        let Some(url) = github_languages_url(&repo.owner.login, &repo.name) else {
            continue;
        };
        match get_json::<HashMap<String, u64>>(transport, &url).await {
            Ok(map) => {
                let mut ordered: Vec<(String, u64)> = map.into_iter().collect();
                ordered.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                languages.insert(
                    repo.name.clone(),
                    ordered.into_iter().map(|(name, _)| name).take(10).collect(),
                );
            }
            // Linguagens são complementares: falha parcial mantém a linguagem principal.
            Err(GithubImportError::RateLimited) => {
                language_failures = true;
                break;
            }
            Err(_) => language_failures = true,
        }
    }
    if language_failures {
        warnings.push(
            "Algumas linguagens não puderam ser consultadas; usada a linguagem principal do repositório."
                .into(),
        );
    }

    let projects = candidates
        .into_iter()
        .map(|repo| {
            let mut stacks = languages
                .remove(&repo.name)
                .unwrap_or_else(|| repo.language.clone().into_iter().collect());
            for topic in &repo.topics {
                if stacks.len() >= 40 {
                    break;
                }
                if !stacks.iter().any(|s| s.eq_ignore_ascii_case(topic)) {
                    stacks.push(topic.chars().take(60).collect());
                }
            }
            let mut description = clip(repo.description, 3_900);
            if repo.archived {
                description = Some(match description {
                    Some(text) => format!("{text}\n(Repositório arquivado)"),
                    None => "(Repositório arquivado)".into(),
                });
            }
            Project {
                id: None,
                name: repo.name.chars().take(120).collect(),
                kind: "personal".into(),
                description,
                features: Vec::new(),
                repo_url: http_url(Some(repo.html_url)),
                demo_url: http_url(repo.homepage),
                start_date: year_month(repo.created_at.as_deref()),
                end_date: None,
                stacks,
                visibility: "visible".into(),
            }
        })
        .collect();

    let bio = clip(user.bio, 4_000);
    let (headline, summary) = match bio {
        Some(text) if text.chars().count() <= 120 && !text.contains('\n') => (Some(text), None),
        other => (None, other),
    };
    Ok(ImportProposal {
        source: "github".into(),
        basics: BasicsProposal {
            full_name: clip(user.name, 120),
            headline,
            summary,
            city: clip(user.location, 120),
            github: http_url(Some(user.html_url)),
            website: http_url(user.blog),
            ..BasicsProposal::default()
        },
        projects,
        warnings,
        ..ImportProposal::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http_client::HttpResponse;
    use std::time::Duration;
    use wiremock::{
        matchers::{method, path, query_param},
        Mock, MockServer, ResponseTemplate,
    };

    /// Redireciona as URLs (já validadas pela allowlist) para o WireMock local.
    struct MockTransport {
        endpoint: String,
        client: reqwest::Client,
    }

    impl HttpTransport for MockTransport {
        async fn get(&self, url: &reqwest::Url) -> Result<HttpResponse, CollectorError> {
            assert_eq!(url.host_str(), Some(crate::http_client::GITHUB_API_HOST));
            let mut target =
                reqwest::Url::parse(&self.endpoint).map_err(|_| CollectorError::InvalidSource)?;
            target.set_path(url.path());
            target.set_query(url.query());
            let response = self
                .client
                .get(target)
                .send()
                .await
                .map_err(|_| CollectorError::NetworkFailure)?;
            Ok(HttpResponse {
                status: response.status(),
                retry_after: None::<Duration>,
                body: response
                    .text()
                    .await
                    .map_err(|_| CollectorError::NetworkFailure)?,
            })
        }
    }

    async fn transport(server: &MockServer) -> MockTransport {
        MockTransport {
            endpoint: server.uri(),
            client: reqwest::Client::new(),
        }
    }

    async fn mount_user(server: &MockServer) {
        Mock::given(method("GET"))
            .and(path("/users/pessoa-teste"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                r#"{"login":"pessoa-teste","name":"Pessoa Teste","bio":"Dev full stack","blog":"exemplo.dev","location":"Cidade Exemplo","html_url":"https://github.com/pessoa-teste"}"#,
            ))
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn repositories_become_personal_projects_with_languages_and_topics() {
        let server = MockServer::start().await;
        mount_user(&server).await;
        Mock::given(method("GET"))
            .and(path("/users/pessoa-teste/repos"))
            .and(query_param("type", "owner"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                r#"[
                {"name":"scout","description":"App local","html_url":"https://github.com/pessoa-teste/scout","homepage":"","language":"Rust","topics":["tauri","rust"],"fork":false,"archived":false,"created_at":"2025-11-03T10:00:00Z","owner":{"login":"pessoa-teste"}},
                {"name":"lib-fork","description":null,"html_url":"https://github.com/pessoa-teste/lib-fork","homepage":null,"language":"Go","topics":[],"fork":true,"archived":false,"created_at":"2020-01-01T00:00:00Z","owner":{"login":"pessoa-teste"}},
                {"name":"antigo","description":"Projeto antigo","html_url":"https://github.com/pessoa-teste/antigo","homepage":"https://antigo.example.com","language":"JavaScript","topics":[],"fork":false,"archived":true,"created_at":"2019-05-20T00:00:00Z","owner":{"login":"pessoa-teste"}}
            ]"#,
            ))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/repos/pessoa-teste/scout/languages"))
            .respond_with(
                ResponseTemplate::new(200).set_body_string(r#"{"TypeScript":500,"Rust":9000}"#),
            )
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/repos/pessoa-teste/antigo/languages"))
            .respond_with(ResponseTemplate::new(403).set_body_string("{}"))
            .mount(&server)
            .await;

        let proposal = fetch_github_proposal(
            &transport(&server).await,
            "https://github.com/pessoa-teste/",
        )
        .await
        .expect("proposal");
        assert_eq!(proposal.source, "github");
        assert_eq!(proposal.basics.full_name.as_deref(), Some("Pessoa Teste"));
        assert_eq!(proposal.basics.headline.as_deref(), Some("Dev full stack"));
        assert_eq!(
            proposal.basics.website.as_deref(),
            Some("https://exemplo.dev/")
        );
        assert!(
            proposal.experiences.is_empty(),
            "never professional experience"
        );
        assert!(proposal.skills.is_empty(), "languages are not auto skills");
        assert_eq!(proposal.projects.len(), 2, "fork skipped");
        let scout = &proposal.projects[0];
        assert_eq!(scout.kind, "personal");
        assert_eq!(scout.stacks, vec!["Rust", "TypeScript", "tauri"]);
        assert_eq!(scout.start_date.as_deref(), Some("2025-11"));
        assert_eq!(scout.end_date, None);
        assert_eq!(scout.demo_url, None);
        let old = &proposal.projects[1];
        assert_eq!(old.stacks, vec!["JavaScript"]);
        assert!(old
            .description
            .as_deref()
            .is_some_and(|d| d.contains("arquivado")));
        assert!(proposal.warnings.iter().any(|w| w.contains("fork")));
        assert!(proposal.warnings.iter().any(|w| w.contains("linguagens")));
    }

    #[tokio::test]
    async fn missing_user_and_rate_limit_are_typed_errors() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/users/ninguem"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/users/limitado"))
            .respond_with(ResponseTemplate::new(403))
            .mount(&server)
            .await;
        let transport = transport(&server).await;
        assert_eq!(
            fetch_github_proposal(&transport, "ninguem").await.err(),
            Some(GithubImportError::NotFound)
        );
        assert_eq!(
            fetch_github_proposal(&transport, "limitado").await.err(),
            Some(GithubImportError::RateLimited)
        );
        assert_eq!(
            fetch_github_proposal(&transport, "../../etc").await.err(),
            Some(GithubImportError::InvalidLogin)
        );
    }

    #[test]
    fn login_parsing_accepts_handles_and_profile_urls() {
        assert_eq!(parse_login("@pessoa-teste").as_deref(), Ok("pessoa-teste"));
        assert_eq!(
            parse_login("github.com/pessoa-teste").as_deref(),
            Ok("pessoa-teste")
        );
        assert!(parse_login("https://github.com/a/b").is_err());
        assert!(parse_login("").is_err());
    }
}
