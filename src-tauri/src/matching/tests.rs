use super::*;
use crate::profile::domain::{
    CareerDirection, Education, Experience, JobPreferences, Language, ProfileBasics,
    ProfileDocument, Project, Skill,
};

const TODAY: Today = Today {
    year: 2026,
    month: 12,
};

fn skill(name: &str) -> Skill {
    Skill {
        name: name.into(),
        visibility: "visible".into(),
        ..Skill::default()
    }
}

fn profile() -> ProfileDocument {
    ProfileDocument {
        revision: 3,
        basics: ProfileBasics {
            full_name: "Pessoa Exemplo".into(),
            city: Some("Florianópolis".into()),
            ..ProfileBasics::default()
        },
        preferences: JobPreferences {
            workplaces: vec!["remote".into(), "hybrid".into()],
            seniorities: vec!["mid".into()],
            regions: vec!["Florianópolis".into()],
            remote_brazil: true,
            exclusions: vec!["gambling".into()],
            ..JobPreferences::default()
        },
        directions: vec![CareerDirection {
            name: "Full Stack".into(),
            roles: vec!["Desenvolvedor Full Stack".into()],
            ..CareerDirection::default()
        }],
        experiences: vec![
            Experience {
                company: "Empresa Alfa".into(),
                role: "Desenvolvedora".into(),
                start_date: "2022-01".into(),
                end_date: None,
                is_current: true,
                stacks: vec!["React".into(), "Node".into()],
                visibility: "visible".into(),
                ..Experience::default()
            },
            // Sobreposta à atual: não conta em dobro.
            Experience {
                company: "Freela".into(),
                role: "Dev".into(),
                start_date: "2023-01".into(),
                end_date: Some("2023-06".into()),
                visibility: "visible".into(),
                ..Experience::default()
            },
        ],
        projects: vec![Project {
            name: "Portfólio".into(),
            kind: "personal".into(),
            stacks: vec!["Docker".into()],
            visibility: "visible".into(),
            ..Project::default()
        }],
        educations: vec![Education {
            kind: "degree".into(),
            institution: "Universidade".into(),
            course: "Sistemas".into(),
            status: "completed".into(),
            visibility: "visible".into(),
            ..Education::default()
        }],
        languages: vec![Language {
            language: "Inglês".into(),
            level: "intermediate".into(),
            visibility: "visible".into(),
            ..Language::default()
        }],
        skills: vec![skill("TypeScript"), skill("postgres")],
        ..ProfileDocument::default()
    }
}

fn job(description: &str) -> JobInput {
    JobInput {
        title: "Desenvolvedor(a) Full Stack Pleno".into(),
        company: Some("Empresa Beta".into()),
        description: Some(description.into()),
        seniority: Some("mid".into()),
        workplace: Some("remote".into()),
        location: Some("Remoto - Brasil".into()),
        country_code: Some("BR".into()),
    }
}

const DESCRIPTION: &str = "Requisitos:\n- 3+ anos de experiência com React, TypeScript e Node.js\n- PostgreSQL\n- Inglês avançado\n- Ensino superior completo\n\nDiferenciais:\n- Docker\n- Kubernetes";

#[test]
fn full_match_is_explained_and_reproducible() {
    let facts = ProfileFacts::from_document(&profile(), TODAY);
    let first = evaluate(&facts, &job(DESCRIPTION), &Weights::default());
    let second = evaluate(&facts, &job(DESCRIPTION), &Weights::default());
    assert_eq!(first, second, "same input, same result");

    let by_key = |key: &str| {
        first
            .criteria
            .iter()
            .find(|item| item.key == key)
            .unwrap()
            .score
    };
    // Stack: obrigatórios React, TS, Node, Postgres atendidos (4x3); Docker (projeto) sim, Kubernetes não.
    assert_eq!(by_key("stack"), Some(93)); // (12*100 + 100 + 0) / 14
                                           // 2022-01..2026-12 = 60 meses; freela sobreposto não soma.
    assert_eq!(by_key("experience"), Some(100));
    assert_eq!(by_key("seniority"), Some(100));
    assert_eq!(by_key("role"), Some(100));
    assert_eq!(by_key("location"), Some(100));
    assert_eq!(by_key("education"), Some(100));
    assert_eq!(
        by_key("languages"),
        Some(60),
        "intermediate vs advanced is partial"
    );
    assert_eq!(first.coverage, 100);
    assert_eq!(first.score, Some(96));
    assert_eq!(first.classification, Some("excelente"));
    assert!(!first.incomplete);
    assert_eq!(first.eligibility, Eligibility::Eligible);

    let docker = first
        .requirements
        .iter()
        .find(|item| item.name == "Docker")
        .unwrap();
    assert_eq!(docker.evidence.as_deref(), Some("Projeto Portfólio"));
    let kubernetes = first
        .requirements
        .iter()
        .find(|item| item.name == "Kubernetes")
        .unwrap();
    assert_eq!(
        (kubernetes.status, kubernetes.tier),
        (Status::Missing, Tier::Desired)
    );
    let experience = first
        .criteria
        .iter()
        .find(|item| item.key == "experience")
        .unwrap();
    assert_eq!(experience.detail, "Pede 3+ anos; você tem 5 anos.");
}

#[test]
fn missing_information_reduces_coverage_without_penalty() {
    let facts = ProfileFacts::from_document(&profile(), TODAY);
    let mut sparse = job("Venha trabalhar conosco.");
    sparse.seniority = None;
    sparse.workplace = None;
    let result = evaluate(&facts, &sparse, &Weights::default());
    // Só o cargo é avaliável (10 de 100).
    assert_eq!(result.score, Some(100));
    assert_eq!(result.coverage, 10);
    assert!(result.incomplete);
    assert!(result
        .incomplete_reasons
        .iter()
        .any(|reason| reason.contains("senioridade")));
    assert!(result
        .missing_in_job
        .contains(&"A vaga não informa a senioridade".to_string()));
    assert!(result
        .missing_in_job
        .iter()
        .any(|reason| reason.contains("remota, híbrida ou presencial")));
    assert_eq!(result.evaluated_criteria, 1);
}

#[test]
fn empty_profile_gives_null_score_and_explains_why() {
    let facts = ProfileFacts::from_document(&ProfileDocument::default(), TODAY);
    let result = evaluate(&facts, &job(DESCRIPTION), &Weights::default());
    // Perfil vazio não é penalizado: nada é avaliável.
    assert!(result
        .criteria
        .iter()
        .all(|criterion| criterion.score.is_none()));
    assert_eq!((result.score, result.coverage), (None, 0));
    assert!(result.incomplete);
    assert!(result
        .incomplete_reasons
        .iter()
        .any(|reason| reason.contains("não tem competências")));
    assert!(result
        .missing_in_profile
        .contains(&"Seu perfil não tem competências cadastradas".to_string()));
    assert!(result.evaluated_criteria < result.total_criteria);
}

#[test]
fn nothing_evaluable_means_null_score() {
    let facts = ProfileFacts::from_document(&ProfileDocument::default(), TODAY);
    let mut sparse = job("");
    sparse.seniority = None;
    sparse.workplace = None;
    let result = evaluate(&facts, &sparse, &Weights::default());
    assert_eq!(
        (result.score, result.coverage, result.classification),
        (None, 0, None)
    );
    assert_eq!(result.eligibility, Eligibility::Unknown);
    assert!(result
        .incomplete_reasons
        .iter()
        .any(|reason| reason.contains("não tem descrição")));
}

#[test]
fn exclusions_make_the_job_ineligible() {
    let facts = ProfileFacts::from_document(&profile(), TODAY);
    let result = evaluate(
        &facts,
        &job("Plataforma de gambling online. Requisitos: React"),
        &Weights::default(),
    );
    assert_eq!(result.eligibility, Eligibility::Ineligible);
    assert_eq!(result.eligibility_reasons.len(), 1);
}

#[test]
fn seniority_location_and_role_mismatches_score_low() {
    let facts = ProfileFacts::from_document(&profile(), TODAY);
    let mut other = job(DESCRIPTION);
    other.title = "Analista de Dados Sênior".into();
    other.seniority = Some("lead".into());
    other.workplace = Some("onsite".into());
    let result = evaluate(&facts, &other, &Weights::default());
    let by_key = |key: &str| {
        result
            .criteria
            .iter()
            .find(|item| item.key == key)
            .unwrap()
            .score
    };
    assert_eq!(by_key("seniority"), Some(0));
    assert_eq!(by_key("location"), Some(0));
    assert_eq!(by_key("role"), Some(0));
}

#[test]
fn hybrid_job_checks_the_region() {
    let facts = ProfileFacts::from_document(&profile(), TODAY);
    let mut hybrid = job(DESCRIPTION);
    hybrid.workplace = Some("hybrid".into());
    hybrid.location = Some("São Paulo, SP".into());
    let away = evaluate(&facts, &hybrid, &Weights::default());
    assert_eq!(
        away.criteria
            .iter()
            .find(|c| c.key == "location")
            .unwrap()
            .score,
        Some(25)
    );
    hybrid.location = Some("Florianópolis - SC".into());
    let near = evaluate(&facts, &hybrid, &Weights::default());
    assert_eq!(
        near.criteria
            .iter()
            .find(|c| c.key == "location")
            .unwrap()
            .score,
        Some(100)
    );
}

#[test]
fn merged_months_does_not_double_count() {
    assert_eq!(merged_months(vec![(0, 11), (6, 17), (30, 35)]), 24);
    assert_eq!(merged_months(vec![]), 0);
}

#[test]
fn classification_bands() {
    assert_eq!(classification(90), "excelente");
    assert_eq!(classification(75), "alta");
    assert_eq!(classification(50), "moderada");
    assert_eq!(classification(25), "baixa");
    assert_eq!(classification(24), "muito baixa");
}

#[test]
fn each_direction_gets_its_own_score_and_focus_hits() {
    let mut document = profile();
    document.directions = vec![
        CareerDirection {
            name: "Frontend".into(),
            roles: vec!["Desenvolvedor Frontend".into()],
            focus_skills: vec!["react".into()],
            ..CareerDirection::default()
        },
        CareerDirection {
            name: "Full Stack".into(),
            roles: vec!["Desenvolvedor Full Stack".into()],
            focus_skills: vec!["Node".into(), "Kubernetes".into()],
            ..CareerDirection::default()
        },
    ];
    let facts = ProfileFacts::from_document(&document, TODAY);
    let result = evaluate(&facts, &job(DESCRIPTION), &Weights::default());
    let score = |name: &str| {
        result
            .directions
            .iter()
            .find(|direction| direction.name == name)
            .unwrap()
            .clone()
    };
    let frontend = score("Frontend");
    let full_stack = score("Full Stack");
    assert!(
        full_stack.score > frontend.score,
        "title matches Full Stack"
    );
    assert_eq!(result.best_direction.as_deref(), Some("Full Stack"));
    assert_eq!(frontend.focus_hits, vec!["React"]);
    assert_eq!(full_stack.focus_hits, vec!["Node.js", "Kubernetes"]);
    // Nota geral usa todos os cargos-alvo: igual à melhor direção.
    assert_eq!(result.score, full_stack.score);
}

#[test]
fn single_direction_has_no_best_label() {
    let facts = ProfileFacts::from_document(&profile(), TODAY);
    let result = evaluate(&facts, &job(DESCRIPTION), &Weights::default());
    assert_eq!(result.directions.len(), 1);
    assert_eq!(result.best_direction, None);
}

#[test]
fn best_target_role_is_shown_as_written() {
    let mut document = profile();
    document.directions = vec![CareerDirection {
        name: crate::profile::domain::TARGET_ROLES_NAME.into(),
        roles: vec!["Frontend".into(), "Desenvolvedor Full Stack".into()],
        ..CareerDirection::default()
    }];
    let facts = ProfileFacts::from_document(&document, TODAY);
    let result = evaluate(&facts, &job(DESCRIPTION), &Weights::default());
    assert_eq!(
        result.best_role.as_deref(),
        Some("Desenvolvedor Full Stack")
    );
    // A lista única não vira um "direcionamento" com nota própria.
    assert!(result.best_direction.is_none());
    let role = result
        .criteria
        .iter()
        .find(|c| c.key == "role")
        .expect("role");
    assert!(role.detail.contains("\"Desenvolvedor Full Stack\""));
}
