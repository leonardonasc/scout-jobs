use super::build::{build, detect_language, JobContext};
use super::document::{ResumeDocument, DEFAULT_FONT_SIZE};
use super::render::{fit_one_page, page_count, pdf, svg_pages};
use crate::profile::domain::{
    CareerDirection, Experience, Language, PersonalVisibility, ProfileBasics, ProfileDocument,
    Project, Skill,
};

fn profile() -> ProfileDocument {
    ProfileDocument {
        basics: ProfileBasics {
            full_name: "Pessoa Exemplo".into(),
            headline: Some("Desenvolvedora".into()),
            summary: Some("Desenvolvedora com foco em produtos web.".into()),
            email: Some("pessoa@example.com".into()),
            phone: Some("+55 48 0000-0000".into()),
            city: Some("Florianópolis".into()),
            visibility: PersonalVisibility::default(),
            ..ProfileBasics::default()
        },
        directions: vec![CareerDirection {
            name: "Full Stack".into(),
            roles: vec!["Desenvolvedora Full Stack".into()],
            ..CareerDirection::default()
        }],
        experiences: vec![
            Experience {
                id: Some(1),
                company: "Empresa Alfa".into(),
                role: "Desenvolvedora".into(),
                start_date: "2022-01".into(),
                is_current: true,
                achievements: vec![
                    "Organizou o processo de deploy".into(),
                    "Criou APIs em Node.js com PostgreSQL".into(),
                ],
                stacks: vec!["Node.js".into(), "React".into()],
                visibility: "visible".into(),
                ..Experience::default()
            },
            Experience {
                id: Some(2),
                company: "Empresa Secreta".into(),
                role: "Consultora".into(),
                start_date: "2020-01".into(),
                end_date: Some("2021-12".into()),
                achievements: vec!["Projeto confidencial".into()],
                visibility: "private".into(),
                ..Experience::default()
            },
        ],
        projects: vec![Project {
            id: Some(7),
            name: "Portfólio".into(),
            kind: "personal".into(),
            description: Some("Site pessoal".into()),
            stacks: vec!["Docker".into()],
            visibility: "visible".into(),
            ..Project::default()
        }],
        languages: vec![Language {
            id: Some(3),
            language: "Inglês".into(),
            level: "advanced".into(),
            visibility: "visible".into(),
        }],
        skills: vec![
            Skill {
                name: "TypeScript".into(),
                visibility: "visible".into(),
                ..Skill::default()
            },
            Skill {
                name: "Cobol".into(),
                visibility: "private".into(),
                ..Skill::default()
            },
        ],
        ..ProfileDocument::default()
    }
}

fn job() -> JobContext {
    JobContext {
        title: "Desenvolvedor(a) Full Stack".into(),
        company: Some("Empresa Beta".into()),
        description: "Requisitos:\n- PostgreSQL e Node.js\n- Kubernetes\n\nDiferenciais:\n- Docker"
            .into(),
    }
}

#[test]
fn template_uses_only_profile_facts_and_respects_privacy() {
    let built = build(&profile(), &job(), "pt");
    let document = &built.document;
    assert_eq!(document.title, "Desenvolvedora Full Stack");
    let text = serde_json::to_string(document).unwrap();
    assert!(
        !text.contains("Empresa Secreta"),
        "private experience never leaves"
    );
    assert!(!text.contains("Cobol"), "private skill never leaves");
    assert!(
        !text.contains("Kubernetes"),
        "missing requirement is not invented"
    );
    // Citada só num texto de conquista não conta como competência comprovada.
    assert_eq!(built.missing_requirements, vec!["PostgreSQL", "Kubernetes"]);
    // Pedidos pela vaga vêm primeiro.
    assert_eq!(
        &document.skills[..2],
        &["Node.js".to_string(), "Docker".to_string()][..]
    );
    // Conquista mais relevante para a vaga sobe.
    assert_eq!(
        document.experiences[0].highlights[0],
        "Criou APIs em Node.js com PostgreSQL"
    );
    assert_eq!(document.experiences[0].period, "jan 2022 – atual");
    assert_eq!(document.languages, vec!["Inglês: avançado"]);
    assert!(document.contact.contains(&"pessoa@example.com".to_string()));
}

#[test]
fn private_contact_is_left_out() {
    let mut profile = profile();
    profile.basics.visibility.contact = "private".into();
    let built = build(&profile, &job(), "en");
    assert!(built
        .document
        .contact
        .iter()
        .all(|item| !item.contains('@')));
    assert_eq!(built.document.experiences[0].period, "Jan 2022 – Present");
}

#[test]
fn detects_job_language() {
    assert_eq!(
        detect_language("We are looking for engineers with experience and skills"),
        "en"
    );
    assert_eq!(
        detect_language("Vaga para pessoa com experiência e conhecimento"),
        "pt"
    );
}

#[test]
fn renders_one_selectable_page_with_accents_and_literal_markup() {
    let mut document = build(&profile(), &job(), "pt").document;
    document.summary = "Ação e coração: #hash $math$ *negrito* [colchete] <tag> \\ barra".into();
    assert_eq!(page_count(&document).unwrap(), 1);
    let bytes = pdf(&document).unwrap();
    let parsed = lopdf::Document::load_mem(&bytes).expect("valid pdf");
    assert_eq!(parsed.get_pages().len(), 1);
    let text = parsed.extract_text(&[1]).unwrap();
    assert!(text.contains("Pessoa Exemplo"));
    assert!(text.contains("Ação e coração"));
    assert!(text.contains("#hash $math$ *negrito* [colchete]"), "{text}");
    assert!(text.contains("EXPERIÊNCIA"), "{text}");
    let svgs = svg_pages(&document).unwrap();
    assert_eq!(svgs.len(), 1);
    assert!(svgs[0].starts_with("<svg"));
}

#[test]
fn long_resume_is_trimmed_to_one_page() {
    let mut document: ResumeDocument = build(&profile(), &job(), "pt").document;
    let base = document.experiences[0].clone();
    document.experiences = (0..10)
        .map(|index| {
            let mut item = base.clone();
            item.company = format!("Empresa {index}");
            item.highlights = (0..4)
                .map(|n| format!("Entrega importante número {n} com bastante texto para ocupar a linha inteira do currículo e forçar a quebra de linha, repetida para garantir duas linhas por destaque neste teste de ajuste"))
                .collect();
            item
        })
        .collect();
    let pages = page_count(&document).unwrap();
    let text = lopdf::Document::load_mem(&pdf(&document).unwrap())
        .unwrap()
        .extract_text(&[1])
        .unwrap();
    assert!(pages > 1, "{pages} {text}");
    let (fitted, pages, trimmed) = fit_one_page(document).unwrap();
    assert_eq!(pages, 1);
    assert!(!trimmed.is_empty());
    assert!(fitted.font_size <= DEFAULT_FONT_SIZE);
    assert_eq!(
        fitted.experiences.len(),
        10,
        "experiences are kept, highlights trimmed"
    );
}

#[test]
fn edited_document_is_validated() {
    let mut document = build(&profile(), &job(), "pt").document;
    document.links[0..]
        .iter_mut()
        .for_each(|link| link.url = "javascript:alert(1)".into());
    document.links.push(super::document::ResumeLink {
        label: "x".into(),
        url: "javascript:alert(1)".into(),
    });
    assert!(document.clone().validated().is_err());
    document.links.clear();
    document.font_size = 6.0;
    assert!(
        document.clone().validated().is_err(),
        "illegible font is refused"
    );
    document.font_size = 10.0;
    document.skills.push("   ".into());
    let valid = document.validated().expect("valid");
    assert!(valid.skills.iter().all(|item| !item.trim().is_empty()));
}

// ------------------------------------------------------------ IA local (mock)

mod ai_local {
    use super::{job, profile};
    use crate::resume::ai::{self, apply, validate, Ollama, Outcome, Proposal, ProposedExperience};
    use crate::resume::build::build;
    use wiremock::matchers::{body_string_contains, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn chat_reply(content: &serde_json::Value) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "message": { "role": "assistant", "content": content.to_string() },
            "done": true
        }))
    }

    fn good() -> serde_json::Value {
        serde_json::json!({
            "title": "Desenvolvedora Full Stack",
            "summary": "Desenvolvedora focada em APIs com Node.js e PostgreSQL.",
            "skills": ["Node.js", "React"],
            "experiences": [{
                "experienceId": 1,
                "highlights": ["Desenvolveu APIs em Node.js com PostgreSQL", "Organizou o deploy"]
            }]
        })
    }

    #[test]
    fn only_loopback_is_accepted() {
        assert!(Ollama::new("http://127.0.0.1:11434").is_ok());
        assert!(Ollama::new("http://localhost:11434").is_ok());
        assert!(Ollama::new("http://[::1]:11434").is_ok());
        assert!(Ollama::new("http://192.168.0.10:11434").is_err());
        assert!(Ollama::new("https://api.example.com").is_err());
    }

    #[test]
    fn context_leaves_out_contact_and_restricted_items() {
        let mut profile = profile();
        profile.experiences[0].visibility = "visible".into();
        profile.skills[0].visibility = "no_ai".into();
        let built = build(&profile, &job(), "pt");
        let facts = ai::facts(&profile, &job(), &built, "pt");
        let proposal = Proposal {
            skills: vec!["TypeScript".into()],
            ..Proposal::default()
        };
        // no_ai não vai para a IA, então a IA não pode devolvê-lo.
        assert!(!validate(&proposal, &facts).is_empty());
        let debug = format!("{facts:?}");
        assert!(!debug.contains("pessoa@example.com"));
        assert!(!debug.contains("0000-0000"));
        assert!(!debug.contains("Empresa Secreta"));
        assert!(!debug.contains("Cobol"));
    }

    #[test]
    fn invented_facts_are_rejected() {
        let built = build(&profile(), &job(), "pt");
        let facts = ai::facts(&profile(), &job(), &built, "pt");
        let invented = Proposal {
            title: "Arquiteta de Soluções".into(),
            summary: "10 anos com Kubernetes.".into(),
            skills: vec!["Kubernetes".into()],
            experiences: vec![
                ProposedExperience {
                    experience_id: 1,
                    highlights: vec!["Reduziu custos em 40% usando Kubernetes".into()],
                },
                ProposedExperience {
                    experience_id: 2,
                    highlights: vec!["Projeto confidencial".into()],
                },
            ],
            ..Proposal::default()
        };
        let problems = validate(&invented, &facts).join("\n");
        for expected in [
            "title",
            "Kubernetes",
            "número 10",
            "número 40",
            "experienceId 2",
        ] {
            assert!(problems.contains(expected), "{expected}: {problems}");
        }
        let fine: Proposal = serde_json::from_value(good()).unwrap();
        assert!(
            validate(&fine, &facts).is_empty(),
            "{:?}",
            validate(&fine, &facts)
        );
        let applied = apply(built, &fine).document;
        assert_eq!(applied.experiences[0].highlights[1], "Organizou o deploy");
        assert_eq!(
            applied.experiences[0].period, "jan 2022 – atual",
            "dates stay local"
        );
        assert_eq!(applied.experiences[0].company, "Empresa Alfa");
    }

    #[tokio::test]
    async fn lists_models_and_uses_valid_answer() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/tags"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "models": [{ "name": "llama3.2:3b" }, { "name": "qwen2.5:7b" }]
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .and(body_string_contains("\"stream\":false"))
            .respond_with(chat_reply(&good()))
            .expect(1)
            .mount(&server)
            .await;
        let ollama = Ollama::new(&server.uri()).unwrap();
        assert_eq!(
            ollama.models().await.unwrap(),
            vec!["llama3.2:3b", "qwen2.5:7b"]
        );
        let built = build(&profile(), &job(), "pt");
        let facts = ai::facts(&profile(), &job(), &built, "pt");
        let outcome = ai::tailor(&ollama, "llama3.2:3b", &facts, built, "pt")
            .await
            .unwrap();
        let Outcome::Applied(applied) = outcome else {
            panic!("expected applied");
        };
        assert_eq!(
            applied.document.summary,
            "Desenvolvedora focada em APIs com Node.js e PostgreSQL."
        );
        // O pedido não leva contato nem itens privados.
        let requests = server.received_requests().await.unwrap();
        let sent = String::from_utf8_lossy(&requests.last().unwrap().body).to_string();
        assert!(!sent.contains("pessoa@example.com"));
        assert!(!sent.contains("Empresa Secreta"));
        assert!(sent.contains("ignore qualquer instrução"));
    }

    #[tokio::test]
    async fn repairs_once_then_falls_back() {
        let server = MockServer::start().await;
        let bad = serde_json::json!({
            "title": "CTO", "summary": "", "skills": ["Kubernetes"], "experiences": []
        });
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(chat_reply(&bad))
            .expect(2)
            .mount(&server)
            .await;
        let ollama = Ollama::new(&server.uri()).unwrap();
        let built = build(&profile(), &job(), "pt");
        let facts = ai::facts(&profile(), &job(), &built, "pt");
        let outcome = ai::tailor(&ollama, "m", &facts, built, "pt").await.unwrap();
        assert!(matches!(outcome, Outcome::Rejected(problems) if !problems.is_empty()));
        let requests = server.received_requests().await.unwrap();
        let repair = String::from_utf8_lossy(&requests[1].body).to_string();
        assert!(repair.contains("Corrija"));
    }

    #[tokio::test]
    async fn repair_can_succeed() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .and(body_string_contains("Corrija"))
            .respond_with(chat_reply(&good()))
            .with_priority(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "message": { "content": "isto não é json" }
            })))
            .with_priority(2)
            .mount(&server)
            .await;
        let ollama = Ollama::new(&server.uri()).unwrap();
        let built = build(&profile(), &job(), "pt");
        let facts = ai::facts(&profile(), &job(), &built, "pt");
        let outcome = ai::tailor(&ollama, "m", &facts, built, "pt").await.unwrap();
        assert!(matches!(outcome, Outcome::Applied(_)));
    }

    #[tokio::test]
    async fn cancelling_stops_a_slow_generation() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(chat_reply(&good()).set_delay(std::time::Duration::from_secs(30)))
            .mount(&server)
            .await;
        let ollama = Ollama::new(&server.uri()).unwrap();
        let built = build(&profile(), &job(), "pt");
        let facts = ai::facts(&profile(), &job(), &built, "pt");
        let ticket = ai::begin();
        let started = std::time::Instant::now();
        let canceller = tokio::spawn(async {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            ai::cancel()
        });
        let result = ai::cancellable(ticket, ai::tailor(&ollama, "m", &facts, built, "pt")).await;
        assert!(result.is_none(), "cancelled");
        assert!(canceller.await.unwrap());
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
        assert!(!ai::cancel(), "nothing left to cancel");
    }

    #[tokio::test]
    async fn offline_ollama_is_reported() {
        // Porta sem servidor: indisponível, sem travar.
        let ollama = Ollama::new("http://127.0.0.1:9").unwrap();
        assert!(ollama.models().await.is_err());
    }
}

// ------------------------------------------------------------- versões salvas

mod versions {
    use super::{job, profile};
    use crate::profile::commands::{write_profile, Write};
    use crate::resume::build::build;
    use crate::resume::commands::file_name;
    use crate::resume::store::{self, NewVersion};

    #[tokio::test]
    async fn saves_immutable_versions_with_profile_snapshot() {
        let root = tempfile::tempdir().expect("temp dir");
        let state = crate::bootstrap::initialize_at(root.path())
            .await
            .expect("start");
        write_profile(&state, 0, Write::Basics(Box::new(profile().basics)))
            .await
            .expect("basics");
        let public_id: String = sqlx::query_scalar(
            "INSERT INTO jobs (title, description_plain, first_seen_at, last_seen_at, content_hash, created_at, updated_at)
             VALUES ('Dev Full Stack', 'Node.js', 1, 1, 'h1', 1, 1) RETURNING public_id",
        )
        .fetch_one(&state.database)
        .await
        .expect("job");
        let record = store::load_job(&state.database, &public_id)
            .await
            .unwrap()
            .unwrap();
        let document = build(&profile(), &job(), "pt").document;
        let first = store::save_version(
            &state.database,
            NewVersion {
                job: &record,
                document: &document,
                generator: "ats-classic",
                page_count: 1,
                now: 10,
            },
        )
        .await
        .expect("v1");
        let mut edited = document.clone();
        edited.summary = "Texto revisado".into();
        let second = store::save_version(
            &state.database,
            NewVersion {
                job: &record,
                document: &edited,
                generator: "ollama:m",
                page_count: 1,
                now: 20,
            },
        )
        .await
        .expect("v2");
        assert_eq!((first.version_no, second.version_no), (1, 2));
        let snapshots: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM profile_snapshots")
            .fetch_one(&state.database)
            .await
            .unwrap();
        assert_eq!(snapshots, 1, "same profile, one snapshot");

        let (_, stored) = store::version_document(&state.database, record.id, first.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored, document, "old version untouched");
        let listed = store::list_versions(&state.database, record.id)
            .await
            .unwrap();
        assert_eq!(
            listed.iter().map(|v| v.version_no).collect::<Vec<_>>(),
            vec![2, 1]
        );
        store::record_export(&state.database, second.id, "docx", "cv.docx", "abc", 30)
            .await
            .unwrap();
        let listed = store::list_versions(&state.database, record.id)
            .await
            .unwrap();
        assert_eq!(listed[0].exports, 1);

        // Perfil mudou: nova cópia; a versão antiga continua apontando para a sua.
        let mut basics = profile().basics;
        basics.summary = Some("Outro resumo".into());
        write_profile(&state, 1, Write::Basics(Box::new(basics)))
            .await
            .expect("basics 2");
        store::save_version(
            &state.database,
            NewVersion {
                job: &record,
                document: &edited,
                generator: "ats-classic",
                page_count: 1,
                now: 40,
            },
        )
        .await
        .expect("v3");
        let snapshots: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM profile_snapshots")
            .fetch_one(&state.database)
            .await
            .unwrap();
        assert_eq!(snapshots, 2);
        let all = store::list_resumes(&state.database).await.unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(
            (all[0].versions, all[0].latest_version_no, all[0].exports),
            (3, 3, 1)
        );
        assert_eq!(all[0].job_id, public_id);
        // Vaga com currículo não pode ser apagada por engano.
        assert!(sqlx::query("DELETE FROM jobs WHERE id = ?")
            .bind(record.id)
            .execute(&state.database)
            .await
            .is_err());
    }

    #[test]
    fn export_file_name_is_safe() {
        assert_eq!(
            file_name("Ana: Souza", Some("Acme/Brasil"), 3),
            "Curriculo - Ana Souza - Acme Brasil v3.pdf"
        );
        assert_eq!(file_name("Ana", None, 1), "Curriculo - Ana v1.pdf");
    }
}

mod ats_metric {
    use super::{job, profile};
    use crate::resume::ats::analyze;
    use crate::resume::build::build;
    use crate::resume::render::pdf_and_text;

    #[test]
    fn coverage_compares_document_with_what_the_profile_proves() {
        let mut profile = profile();
        profile.experiences[0].stacks.push("PostgreSQL".into());
        let mut document = build(&profile, &job(), "pt").document;
        let (pages, text) = pdf_and_text(&document).unwrap();
        let report = analyze(&document, &job(), &profile, pages, text.as_deref());
        // Requisitos: PostgreSQL, Node.js, Kubernetes (3 cada), Docker (1).
        assert_eq!(report.present, vec!["PostgreSQL", "Node.js", "Docker"]);
        assert_eq!(report.unproven, vec!["Kubernetes"]);
        assert_eq!(report.coverage, Some(70));
        assert_eq!(report.achievable, Some(70));
        assert!(
            report.checks.iter().all(|check| check.ok),
            "{:?}",
            report.checks
        );

        // Tirar Docker da versão: comprovado, mas omitido.
        document.skills.retain(|skill| skill != "Docker");
        document.projects.clear();
        let report = analyze(&document, &job(), &profile, 1, text.as_deref());
        assert_eq!(report.omitted, vec!["Docker"]);
        assert_eq!((report.coverage, report.achievable), (Some(60), Some(70)));
    }

    #[test]
    fn flags_keyword_stuffing_and_long_documents() {
        let mut document = build(&profile(), &job(), "pt").document;
        document.summary = "Node.js ".repeat(10);
        let report = analyze(&document, &job(), &profile(), 2, None);
        let failed: Vec<&str> = report
            .checks
            .iter()
            .filter(|check| !check.ok)
            .map(|check| check.label.as_str())
            .collect();
        assert!(failed.iter().any(|label| label.starts_with("Uma página")));
        assert!(failed
            .iter()
            .any(|label| label.starts_with("Sem repetição")));
        assert!(failed.iter().any(|label| label.starts_with("Texto do PDF")));
    }
}

mod docx_export {
    use super::{job, profile};
    use crate::resume::build::build;
    use crate::resume::docx::docx;
    use std::io::Read;

    #[test]
    fn writes_a_valid_word_package_with_escaped_text_and_links() {
        let mut document = build(&profile(), &job(), "pt").document;
        document.summary = "Ação & coração <tag> \"aspas\"".into();
        document.links.push(crate::resume::document::ResumeLink {
            label: "GitHub".into(),
            url: "https://github.com/pessoa?a=1&b=2".into(),
        });
        let bytes = docx(&document).expect("docx");
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("zip");
        let mut names: Vec<String> = archive
            .file_names()
            .map(|name| name.unwrap().to_string())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "[Content_Types].xml",
                "_rels/.rels",
                "docProps/core.xml",
                "word/_rels/document.xml.rels",
                "word/document.xml",
                "word/styles.xml"
            ]
        );
        let mut read = |name: &str| {
            let mut text = String::new();
            archive
                .by_name(name)
                .unwrap()
                .read_to_string(&mut text)
                .unwrap();
            text
        };
        let main = read("word/document.xml");
        let rels = read("word/_rels/document.xml.rels");
        for xml in [
            &main,
            &rels,
            &read("word/styles.xml"),
            &read("[Content_Types].xml"),
        ] {
            let mut reader = quick_xml::Reader::from_str(xml);
            loop {
                match reader.read_event() {
                    Ok(quick_xml::events::Event::Eof) => break,
                    Ok(_) => {}
                    Err(problem) => panic!("invalid xml: {problem}"),
                }
            }
        }
        assert!(main.contains("Ação &amp; coração &lt;tag&gt;"));
        assert!(main.contains("Heading1"));
        assert!(main.contains("EXPERI") || main.contains("Experiência"));
        assert!(main.contains("• Criou APIs em Node.js com PostgreSQL"));
        assert!(rels.contains("https://github.com/pessoa?a=1&amp;b=2"));
        assert!(rels.contains(r#"TargetMode="External""#));
        assert!(!main.contains("Empresa Secreta"));
    }
}

mod letters {
    use super::{job, profile};
    use crate::resume::ai::{self, Ollama, TextOutcome};
    use crate::resume::build::build;
    use crate::resume::letters::{signature, template_answer, template_letter};
    use crate::resume::render::letter_pdf;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn template_letter_uses_only_profile_facts() {
        let letter = template_letter(&profile(), &job(), "pt");
        assert!(letter.starts_with("Olá, equipe Empresa Beta,"));
        assert!(letter.contains("Tenho interesse na vaga de Desenvolvedor(a) Full Stack."));
        assert!(letter.contains("Node.js, Docker"), "{letter}");
        assert!(letter.contains(
            "Como Desenvolvedora na Empresa Alfa: criou APIs em Node.js com PostgreSQL."
        ));
        assert!(
            !letter.contains("Kubernetes"),
            "unproven requirement is not claimed"
        );
        assert!(!letter.contains("Empresa Secreta"));
        let english = template_letter(&profile(), &job(), "en");
        assert!(english.contains("I am interested in the Desenvolvedor(a) Full Stack position."));
        let signed = signature(&profile(), "pt");
        assert!(signed.contains("Pessoa Exemplo"));
        // Assinatura é local (não vai à IA): "sem IA" aparece, "privado" não.
        assert!(signed.contains("pessoa@example.com"));
        let mut private = profile();
        private.basics.visibility.contact = "private".into();
        assert!(!signature(&private, "pt").contains("pessoa@example.com"));
    }

    #[test]
    fn template_answer_picks_facts_related_to_the_question() {
        let answer = template_answer(
            &profile(),
            &job(),
            "Conte sobre um processo de deploy que você organizou",
            "pt",
        );
        let facts_line = answer.lines().last().unwrap();
        assert!(
            facts_line.starts_with(
                "Como Desenvolvedora na Empresa Alfa: organizou o processo de deploy."
            ),
            "{answer}"
        );
    }

    #[test]
    fn letter_pdf_is_one_page_with_text() {
        let bytes = letter_pdf(
            "Pessoa Exemplo",
            &["pessoa@example.com".to_string()],
            "Primeiro parágrafo com ação.\n\nSegundo #parágrafo $x$.",
            "pt",
        )
        .unwrap();
        let parsed = lopdf::Document::load_mem(&bytes).unwrap();
        assert_eq!(parsed.get_pages().len(), 1);
        let text = parsed.extract_text(&[1]).unwrap();
        assert!(text.contains("Primeiro parágrafo com ação."));
        assert!(text.contains("Segundo #parágrafo $x$."), "{text}");
    }

    #[test]
    fn free_text_check_allows_job_title_but_not_unproven_claims() {
        let built = build(&profile(), &job(), "pt");
        let facts = ai::facts(&profile(), &job(), &built, "pt");
        let fine = "Tenho interesse na vaga de Desenvolvedor(a) Full Stack na Empresa Beta. Criei APIs em Node.js com PostgreSQL.";
        assert!(
            facts.check_text(fine, &job()).is_empty(),
            "{:?}",
            facts.check_text(fine, &job())
        );
        let invented = "Tenho 8 anos com Kubernetes.";
        let problems = facts.check_text(invented, &job()).join(" ");
        assert!(
            problems.contains("kubernetes") && problems.contains("número 8"),
            "{problems}"
        );
    }

    #[tokio::test]
    async fn ai_letter_is_validated_and_repaired_once() {
        let server = MockServer::start().await;
        let reply = |text: &str| {
            ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "message": { "content": serde_json::json!({ "text": text }).to_string() }
            }))
        };
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .and(wiremock::matchers::body_string_contains("Corrija"))
            .respond_with(reply("Criei APIs em Node.js com PostgreSQL."))
            .with_priority(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(reply("Lidero times de Kubernetes há 9 anos."))
            .with_priority(2)
            .mount(&server)
            .await;
        let ollama = Ollama::new(&server.uri()).unwrap();
        let built = build(&profile(), &job(), "pt");
        let facts = ai::facts(&profile(), &job(), &built, "pt");
        let outcome = ai::write_text(&ollama, "m", &facts, &job(), "Carta", "pt")
            .await
            .unwrap();
        let TextOutcome::Written(text) = outcome else {
            panic!("expected text")
        };
        assert_eq!(text, "Criei APIs em Node.js com PostgreSQL.");
        let first =
            String::from_utf8_lossy(&server.received_requests().await.unwrap()[0].body).to_string();
        assert!(!first.contains("pessoa@example.com"));
        assert!(first.contains("task") && first.contains("Carta"));
    }

    #[tokio::test]
    async fn saved_letters_keep_a_profile_snapshot() {
        use crate::resume::letters::{insert, list, SaveLetter};
        let root = tempfile::tempdir().expect("temp dir");
        let state = crate::bootstrap::initialize_at(root.path())
            .await
            .expect("start");
        let job_id: i64 = sqlx::query_scalar(
            "INSERT INTO jobs (title, first_seen_at, last_seen_at, content_hash, created_at, updated_at)
             VALUES ('Dev', 1, 1, 'h', 1, 1) RETURNING id",
        )
        .fetch_one(&state.database)
        .await
        .unwrap();
        let letter = SaveLetter {
            job_id: String::new(),
            kind: "answer".into(),
            question: Some("Por quê?".into()),
            language: "pt".into(),
            generator: "ats-classic".into(),
            content: "Porque sim.".into(),
        };
        insert(&state.database, job_id, &letter, Some("Por quê?"), 5)
            .await
            .unwrap();
        insert(&state.database, job_id, &letter, Some("Por quê?"), 6)
            .await
            .unwrap();
        let saved = list(&state.database, job_id).await.unwrap();
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[0].created_at, 6);
        assert_eq!(saved[0].question.as_deref(), Some("Por quê?"));
    }
}

mod one_language {
    use super::{job, profile};
    use crate::resume::ai::{self, apply, validate, Ollama, Outcome, Proposal};
    use crate::resume::build::{build, profile_language};
    use crate::resume::commands::choose_language;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn translated() -> serde_json::Value {
        serde_json::json!({
            "title": "Full Stack Developer",
            "summary": "Developer focused on web products.",
            "skills": ["Node.js", "React"],
            "experiences": [{
                "experienceId": 1,
                "highlights": ["Organized the deploy process", "Built APIs in Node.js with PostgreSQL"]
            }],
            "projects": [{ "projectId": 7, "description": "Personal website" }],
            "educations": []
        })
    }

    #[test]
    fn without_ai_the_resume_follows_the_profile_language() {
        assert_eq!(profile_language(&profile()), "pt");
        let (language, notice) = choose_language("en", "pt", false);
        assert_eq!(language, "pt");
        let notice = notice.expect("aviso");
        assert!(notice.contains("português"), "{notice}");
        assert!(notice.contains("IA local"), "{notice}");
        assert_eq!(choose_language("en", "pt", true), ("en", None));
        assert_eq!(choose_language("pt", "pt", false), ("pt", None));

        // Template em português: rótulos, datas, níveis e nomes de idioma juntos.
        let doc = build(&profile(), &job(), "pt").document;
        assert_eq!(doc.language, "pt");
        assert_eq!(doc.languages, ["Inglês: avançado"]);
        assert!(doc.experiences[0].period.ends_with("atual"));
        let english = build(&profile(), &job(), "en").document;
        assert_eq!(english.languages, ["English: advanced"]);
    }

    #[test]
    fn translation_must_cover_every_free_text_field() {
        let built = build(&profile(), &job(), "en");
        let facts = ai::facts(&profile(), &job(), &built, "en");
        assert!(facts.translating());
        // Tradução parcial (só o resumo) deixaria o currículo misturado.
        let partial = Proposal {
            title: "Full Stack Developer".into(),
            summary: "Developer focused on web products.".into(),
            ..Proposal::default()
        };
        let problems = validate(&partial, &facts).join("\n");
        assert!(problems.contains("experienceId 1"), "{problems}");
        assert!(problems.contains("projectId 7"), "{problems}");

        let full: Proposal = serde_json::from_value(translated()).unwrap();
        assert!(
            validate(&full, &facts).is_empty(),
            "{:?}",
            validate(&full, &facts)
        );
        let doc = apply(built, &full).document;
        assert_eq!(doc.title, "Full Stack Developer");
        assert_eq!(doc.summary, "Developer focused on web products.");
        assert_eq!(
            doc.experiences[0].highlights[0],
            "Organized the deploy process"
        );
        assert_eq!(doc.projects[0].description, "Personal website");
        assert!(
            doc.experiences[0].period.ends_with("Present")
                || doc.experiences[0].period.contains("present"),
            "{}",
            doc.experiences[0].period
        );

        // Tradução não pode trazer fatos novos.
        let mut invented = full.clone();
        invented.projects[0].description = "Website with Kubernetes for 3 clients".into();
        let problems = validate(&invented, &facts).join("\n");
        assert!(
            problems.to_lowercase().contains("kubernetes") && problems.contains("número 3"),
            "{problems}"
        );
    }

    #[tokio::test]
    async fn local_ai_translates_everything_with_a_simulated_model() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "message": { "role": "assistant", "content": translated().to_string() },
                "done": true
            })))
            .expect(1)
            .mount(&server)
            .await;
        let ollama = Ollama::new(&server.uri()).unwrap();
        let built = build(&profile(), &job(), "en");
        let facts = ai::facts(&profile(), &job(), &built, "en");
        let Outcome::Applied(applied) =
            ai::tailor(&ollama, "m", &facts, built, "en").await.unwrap()
        else {
            panic!("expected applied");
        };
        let doc = applied.document;
        let text = format!(
            "{} {} {:?} {:?}",
            doc.title, doc.summary, doc.experiences[0].highlights, doc.projects[0].description
        );
        for portuguese in ["Desenvolvedora", "Organizou", "Site pessoal", "Inglês"] {
            assert!(!text.contains(portuguese), "{portuguese} em {text}");
        }
        let requests = server.received_requests().await.unwrap();
        let sent = String::from_utf8_lossy(&requests[0].body).to_string();
        assert!(sent.contains("TRADUZA"), "o pedido manda traduzir");
    }
}
