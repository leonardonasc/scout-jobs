use std::collections::HashMap;
use std::sync::Mutex;

use reqwest::{StatusCode, Url};

use super::*;
use crate::http_client::HttpResponse;

/// Transporte em memória: responde por caminho e guarda o que foi pedido.
struct FakeGupy {
    pages: HashMap<String, (StatusCode, String)>,
    asked: Mutex<Vec<String>>,
}

impl FakeGupy {
    fn new(pages: &[(&str, StatusCode, String)]) -> Self {
        Self {
            pages: pages
                .iter()
                .map(|(path, status, body)| ((*path).to_owned(), (*status, body.clone())))
                .collect(),
            asked: Mutex::new(Vec::new()),
        }
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

impl HttpTransport for FakeGupy {
    async fn get(&self, url: &Url) -> Result<HttpResponse, CollectorError> {
        assert!(is_allowed_path(url), "caminho fora da lista: {url}");
        assert!(url
            .host_str()
            .is_some_and(|host| host.ends_with(".gupy.io")));
        self.asked.lock().unwrap().push(url.path().to_owned());
        let (status, body) = self
            .pages
            .get(url.path())
            .cloned()
            .unwrap_or((StatusCode::NOT_FOUND, String::new()));
        Ok(HttpResponse {
            status,
            retry_after: None,
            body,
        })
    }
}

fn page(data: serde_json::Value) -> String {
    format!(
        r#"<!DOCTYPE html><html><head></head><body><div id="__next"></div><script id="__NEXT_DATA__" type="application/json">{}</script></body></html>"#,
        serde_json::json!({ "props": { "pageProps": data }, "page": "/" })
    )
}

fn listing() -> String {
    page(serde_json::json!({
        "subdomain": "compass",
        "careerPage": { "name": "Compass UOL" },
        "jobs": [
            { "id": 101, "title": "Desenvolvedor Full Stack Pleno ", "type": "vacancy_type_effective",
              "workplace": { "address": { "country": "Brasil", "stateShortName": "SP", "state": "São Paulo", "city": "São Paulo" }, "workplaceType": "hybrid" } },
            { "id": 102, "title": "Desenvolvedor Full Stack Sênior (Remote)",
              "workplace": { "address": { "country": "Brasil" }, "workplaceType": "remote" } },
            { "id": 103, "title": "Desenvolvedor Full Stack - Lisboa",
              "workplace": { "address": { "country": "Portugal", "city": "Lisboa" }, "workplaceType": "on-site" } },
            { "id": 104, "title": "Analista Financeiro",
              "workplace": { "address": { "country": "Brasil", "city": "Curitiba", "stateShortName": "PR" }, "workplaceType": "on-site" } },
            { "id": "sem-numero", "title": "Inválida" }
        ]
    }))
}

fn detail(id: u64) -> String {
    page(serde_json::json!({
        "job": {
            "id": id,
            "name": "Desenvolvedor Full Stack Pleno",
            "description": "<p>Venha construir <strong>produtos</strong>.</p>",
            "responsibilities": "<ul><li>Criar APIs</li></ul>",
            "prerequisites": "<ul><li>React e Node</li></ul>",
            "publishedAt": "2026-12-10T12:00:00.000Z"
        }
    }))
}

const OPEN_ROBOTS: &str = "User-agent: *\nAllow: /\nDisallow: /companies\nDisallow: /candidates\n";

fn roles() -> Vec<String> {
    vec!["Desenvolvedor Full Stack".to_owned()]
}

async fn no_pause() {}

#[test]
fn only_known_companies_and_public_paths() {
    assert!(is_known_company("compass"));
    assert!(!is_known_company("ciandt"));
    assert!(!is_known_company("../x"));
    for ok in [
        "https://compass.gupy.io/",
        "https://compass.gupy.io/robots.txt",
        "https://compass.gupy.io/jobs/12903231",
    ] {
        assert!(is_allowed_path(&Url::parse(ok).unwrap()), "{ok}");
    }
    for denied in [
        "https://compass.gupy.io/candidates",
        "https://compass.gupy.io/companies/x",
        "https://compass.gupy.io/jobs/abc",
        "https://compass.gupy.io/jobs/1?apply=1",
        "https://compass.gupy.io/api/jobs",
    ] {
        assert!(!is_allowed_path(&Url::parse(denied).unwrap()), "{denied}");
    }
}

#[test]
fn robots_rules_are_respected() {
    // Robots reais de 14/12/2026.
    assert!(robots_allows(OPEN_ROBOTS, "/"));
    assert!(robots_allows(OPEN_ROBOTS, "/jobs/1"));
    assert!(!robots_allows(OPEN_ROBOTS, "/candidates"));
    assert!(robots_allows("User-agent: *\nDisallow:\n", "/jobs/1"));
    assert!(robots_allows("", "/"));
    // Se passar a proibir, não lê.
    assert!(!robots_allows("User-agent: *\nDisallow: /\n", "/"));
    assert!(!robots_allows(
        "User-agent: *\nDisallow: /jobs\n",
        "/jobs/1"
    ));
    assert!(robots_allows("User-agent: *\nDisallow: /jobs\n", "/"));
    // Regra para outro robô não vale para o Scout; regra para o Scout vale.
    assert!(robots_allows("User-agent: GPTBot\nDisallow: /\n", "/"));
    assert!(!robots_allows(
        "User-agent: *\nAllow: /\n\nUser-agent: Scout\nDisallow: /\n",
        "/"
    ));
    // Prefixo mais longo vence.
    assert!(robots_allows(
        "User-agent: *\nDisallow: /\nAllow: /jobs/\n",
        "/jobs/1"
    ));
}

#[tokio::test]
async fn reads_listing_and_details_of_profile_roles_only() {
    let fake = FakeGupy::new(&[
        ("/robots.txt", StatusCode::OK, OPEN_ROBOTS.to_owned()),
        ("/", StatusCode::OK, listing()),
        ("/jobs/101", StatusCode::OK, detail(101)),
        ("/jobs/102", StatusCode::OK, detail(102)),
    ]);
    let result = fetch_company("compass", &roles(), &fake, no_pause)
        .await
        .unwrap();
    // A estrangeira e a do outro cargo não pedem a página de detalhe.
    let asked = fake.asked();
    assert_eq!(asked[0], "/robots.txt");
    assert_eq!(asked[1], "/");
    assert!(asked.contains(&"/jobs/101".to_owned()));
    assert!(!asked.contains(&"/jobs/103".to_owned()));
    assert!(!asked.contains(&"/jobs/104".to_owned()));
    assert_eq!(result.jobs.len(), 4, "a vaga sem id numérico é ignorada");

    let full_stack = &result.jobs[0];
    assert_eq!(full_stack.title, "Desenvolvedor Full Stack Pleno");
    assert_eq!(full_stack.original_url, "https://compass.gupy.io/jobs/101");
    assert_eq!(full_stack.company_name.as_deref(), Some("Compass UOL"));
    assert_eq!(
        full_stack.location_text.as_deref(),
        Some("São Paulo, SP, Brasil")
    );
    assert_eq!(full_stack.country_code.as_deref(), Some("BR"));
    assert_eq!(full_stack.workplace_type.as_deref(), Some("hybrid"));
    let description = full_stack.description_plain.as_deref().unwrap();
    assert!(description.contains("Venha construir produtos."));
    assert!(description.contains("Responsabilidades\nCriar APIs"));
    assert!(description.contains("Requisitos\nReact e Node"));
    assert!(full_stack.published_at.is_some());

    assert_eq!(
        result.jobs[1].location_text.as_deref(),
        Some("Remoto - Brasil")
    );
    let lisbon = &result.jobs[2];
    assert_eq!(lisbon.country_code, None);
    assert_eq!(lisbon.location_text.as_deref(), Some("Lisboa, Portugal"));
    assert_eq!(
        crate::brazil::classify(lisbon.location_text.as_deref(), None, None),
        crate::brazil::Scope::Outside
    );
}

#[tokio::test]
async fn stops_when_robots_forbids() {
    let fake = FakeGupy::new(&[
        (
            "/robots.txt",
            StatusCode::OK,
            "User-agent: *\nDisallow: /\n".to_owned(),
        ),
        ("/", StatusCode::OK, listing()),
    ]);
    let error = fetch_company("softplan", &roles(), &fake, no_pause)
        .await
        .unwrap_err();
    assert_eq!(error, CollectorError::AccessDenied);
    assert_eq!(fake.asked(), vec!["/robots.txt".to_owned()]);
}

#[tokio::test]
async fn details_forbidden_by_robots_are_not_read() {
    let fake = FakeGupy::new(&[
        (
            "/robots.txt",
            StatusCode::OK,
            "User-agent: *\nDisallow: /jobs\n".to_owned(),
        ),
        ("/", StatusCode::OK, listing()),
    ]);
    let result = fetch_company("zenvia", &roles(), &fake, no_pause)
        .await
        .unwrap();
    assert_eq!(fake.asked(), vec!["/robots.txt".to_owned(), "/".to_owned()]);
    assert!(result
        .jobs
        .iter()
        .all(|job| job.description_plain.is_none()));
}

#[tokio::test]
async fn too_many_requests_or_forbidden_pause_for_hours() {
    for status in [StatusCode::TOO_MANY_REQUESTS, StatusCode::FORBIDDEN] {
        let fake = FakeGupy::new(&[
            ("/robots.txt", StatusCode::OK, OPEN_ROBOTS.to_owned()),
            ("/", status, String::new()),
        ]);
        let error = fetch_company("globo", &roles(), &fake, no_pause)
            .await
            .unwrap_err();
        match error {
            CollectorError::RateLimited {
                retry_after_seconds,
            } => assert!(retry_after_seconds >= 12 * 60 * 60, "{status}"),
            other => panic!("{status}: {other:?}"),
        }
        assert_eq!(fake.asked().len(), 2, "sem novas tentativas");
    }
}

#[tokio::test]
async fn detail_pages_are_capped_and_cached() {
    let mut jobs = Vec::new();
    let mut pages = vec![(
        "/robots.txt".to_owned(),
        StatusCode::OK,
        OPEN_ROBOTS.to_owned(),
    )];
    for id in 900..912_u64 {
        jobs.push(
            serde_json::json!({ "id": id, "title": format!("Desenvolvedor Full Stack {id}"),
            "workplace": { "address": { "country": "Brasil" }, "workplaceType": "remote" } }),
        );
        pages.push((format!("/jobs/{id}"), StatusCode::OK, detail(id)));
    }
    pages.push((
        "/".to_owned(),
        StatusCode::OK,
        page(serde_json::json!({ "careerPage": { "name": "Sicredi" }, "jobs": jobs })),
    ));
    let borrowed: Vec<(&str, StatusCode, String)> = pages
        .iter()
        .map(|(path, status, body)| (path.as_str(), *status, body.clone()))
        .collect();

    let first = FakeGupy::new(&borrowed);
    fetch_company("sicredi", &roles(), &first, no_pause)
        .await
        .unwrap();
    assert_eq!(first.asked().len(), 2 + MAX_DETAILS);

    // Na coleta seguinte, as já lidas vêm do cache e só as próximas são pedidas.
    let second = FakeGupy::new(&borrowed);
    let result = fetch_company("sicredi", &roles(), &second, no_pause)
        .await
        .unwrap();
    let asked = second.asked();
    assert_eq!(asked.len(), 2 + MAX_DETAILS);
    assert!(!asked.contains(&"/jobs/900".to_owned()));
    let described = result
        .jobs
        .iter()
        .filter(|job| job.description_plain.is_some())
        .count();
    assert_eq!(described, 2 * MAX_DETAILS);
}

#[tokio::test]
async fn unknown_company_is_refused_without_requests() {
    let fake = FakeGupy::new(&[]);
    assert_eq!(
        fetch_company("ciandt", &roles(), &fake, no_pause)
            .await
            .unwrap_err(),
        CollectorError::InvalidSource
    );
    assert!(fake.asked().is_empty());
}

/// Teste real e pequeno do catálogo: confere robots e listagem de cada
/// empresa (2 requisições por empresa, 8 s de intervalo). Rodar à mão:
/// `cargo test gupy_catalog_is_live -- --ignored --nocapture`.
#[tokio::test]
#[ignore]
async fn gupy_catalog_is_live() {
    for (slug, name) in COMPANIES {
        let client = crate::http_client::SafeHttpClient::for_gupy(slug)
            .await
            .expect("cliente Gupy");
        let robots = client
            .get(&Url::parse(&format!("{}/robots.txt", canonical_url(slug))).unwrap())
            .await
            .expect("robots");
        assert!(robots.status.is_success(), "{slug} robots");
        assert!(robots_allows(&robots.body, "/"), "{slug}: robots proíbe");
        tokio::time::sleep(REQUEST_GAP).await;
        let listing = client
            .get(&Url::parse(&format!("{}/", canonical_url(slug))).unwrap())
            .await
            .expect("listagem");
        assert!(listing.status.is_success(), "{slug} listagem");
        let jobs = parse_listing(slug, &listing.body).expect("listagem legível");
        println!("{slug} ({name}): {} vagas", jobs.len());
        tokio::time::sleep(REQUEST_GAP).await;
    }
}
