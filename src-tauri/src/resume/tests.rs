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
    let text = lopdf::Document::load_mem(&pdf(&document).unwrap()).unwrap().extract_text(&[1]).unwrap();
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
