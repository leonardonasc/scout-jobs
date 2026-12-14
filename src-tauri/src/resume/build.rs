//! Template determinístico: monta o currículo da vaga só com fatos do perfil.
//! Seleciona e ordena por relevância para a vaga; não escreve nada novo.
//! É a reserva sempre disponível quando a IA local não está.

use std::collections::BTreeSet;

use super::document::{
    ResumeDocument, ResumeExperience, ResumeLink, ResumeProject, DEFAULT_FONT_SIZE,
};
use crate::matching::dictionary::canonical;
use crate::matching::extract::{self, Tier};
use crate::matching::text::{contains_term, fold, role_tokens};
use crate::profile::domain::{Experience, ProfileDocument, Project};

pub const TEMPLATE_KEY: &str = "ats-classic";
pub const TEMPLATE_VERSION: u32 = 1;

const MAX_SKILLS: usize = 16;
const MAX_HIGHLIGHTS: usize = 4;
const MAX_PROJECTS: usize = 3;

/// Dados da vaga usados para adaptar o currículo.
#[derive(Debug, Clone, Default)]
pub struct JobContext {
    pub title: String,
    pub company: Option<String>,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Built {
    pub document: ResumeDocument,
    /// Requisitos da vaga que o perfil não comprova (só para a tela).
    pub missing_requirements: Vec<String>,
}

/// Item pode sair do perfil? "private" nunca sai.
pub fn shareable(visibility: &str) -> bool {
    visibility != "private"
}

/// Idioma provável da vaga: "en" quando predominam palavras em inglês.
pub fn detect_language(text: &str) -> &'static str {
    let folded = fold(text);
    let count = |words: &[&str]| {
        words
            .iter()
            .filter(|word| contains_term(&folded, word))
            .count()
    };
    let english = count(&[
        "the",
        "and",
        "with",
        "you",
        "requirements",
        "experience",
        "we",
        "our",
        "skills",
        "will",
        "team",
        "years",
    ]);
    let portuguese = count(&[
        "e",
        "com",
        "voce",
        "requisitos",
        "experiencia",
        "nos",
        "nossa",
        "equipe",
        "anos",
        "vaga",
        "para",
        "conhecimento",
    ]);
    if english > portuguese {
        "en"
    } else {
        "pt"
    }
}

fn month_label(value: &str, language: &str) -> String {
    const PT: [&str; 12] = [
        "jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez",
    ];
    const EN: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut parts = value.split('-');
    let year = parts.next().unwrap_or_default();
    match parts.next().and_then(|month| month.parse::<usize>().ok()) {
        Some(month @ 1..=12) => {
            let names = if language == "en" { EN } else { PT };
            format!("{} {year}", names[month - 1])
        }
        _ => year.to_string(),
    }
}

pub fn period(start: &str, end: Option<&str>, current: bool, language: &str) -> String {
    let start = month_label(start, language);
    let end = if current || end.is_none() {
        if language == "en" {
            "Present".to_string()
        } else {
            "atual".to_string()
        }
    } else {
        month_label(end.unwrap_or_default(), language)
    };
    format!("{start} – {end}")
}

/// Pontos da experiência: conquistas; sem elas, frases da descrição.
fn experience_points(experience: &Experience) -> Vec<String> {
    let mut points: Vec<String> = experience
        .achievements
        .iter()
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect();
    if points.is_empty() {
        if let Some(description) = &experience.description {
            points = description
                .split(['\n', ';'])
                .flat_map(|line| line.split(". "))
                .map(|item| {
                    item.trim()
                        .trim_start_matches(['-', '•', '*'])
                        .trim()
                        .trim_end_matches('.')
                        .to_string()
                })
                .filter(|item| item.chars().count() >= 8)
                .collect();
        }
    }
    points
}

fn relevance(text: &str, job_skills: &[String]) -> usize {
    let folded = fold(text);
    job_skills
        .iter()
        .filter(|skill| contains_term(&folded, skill))
        .count()
}

fn sort_key_date(value: Option<&str>, current: bool) -> String {
    if current {
        "9999-99".to_string()
    } else {
        value.unwrap_or_default().to_string()
    }
}

fn project_description(project: &Project) -> String {
    project
        .description
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| project.features.join("; "))
}

/// Idioma em que o conteúdo livre do perfil foi escrito (resumo, cargos,
/// descrições e conquistas). O template não traduz: sem IA, o currículo sai
/// neste idioma para não misturar rótulos de um idioma com texto de outro.
pub fn profile_language(profile: &ProfileDocument) -> &'static str {
    let basics = &profile.basics;
    let mut text = String::new();
    for part in [&basics.headline, &basics.summary].into_iter().flatten() {
        text.push_str(part);
        text.push(' ');
    }
    for item in profile
        .experiences
        .iter()
        .filter(|item| shareable(&item.visibility))
    {
        text.push_str(&item.role);
        text.push(' ');
        text.push_str(item.description.as_deref().unwrap_or_default());
        text.push(' ');
        text.push_str(&item.achievements.join(" "));
        text.push(' ');
    }
    for item in profile
        .projects
        .iter()
        .filter(|item| shareable(&item.visibility))
    {
        text.push_str(item.description.as_deref().unwrap_or_default());
        text.push(' ');
    }
    detect_language(&text)
}

/// Nome do idioma falado no idioma do currículo (lista fechada; o resto fica
/// como a pessoa escreveu).
fn language_name(name: &str, language: &str) -> String {
    const NAMES: &[(&str, &str, &str)] = &[
        ("portugues", "Português", "Portuguese"),
        ("portuguese", "Português", "Portuguese"),
        ("ingles", "Inglês", "English"),
        ("english", "Inglês", "English"),
        ("espanhol", "Espanhol", "Spanish"),
        ("spanish", "Espanhol", "Spanish"),
        ("frances", "Francês", "French"),
        ("french", "Francês", "French"),
        ("alemao", "Alemão", "German"),
        ("german", "Alemão", "German"),
        ("italiano", "Italiano", "Italian"),
        ("italian", "Italiano", "Italian"),
        ("japones", "Japonês", "Japanese"),
        ("japanese", "Japonês", "Japanese"),
        ("mandarim", "Mandarim", "Mandarin"),
        ("mandarin", "Mandarim", "Mandarin"),
        ("chines", "Chinês", "Chinese"),
        ("chinese", "Chinês", "Chinese"),
    ];
    let key = fold(name.trim());
    NAMES
        .iter()
        .find(|(folded, _, _)| *folded == key)
        .map(|(_, pt, en)| if language == "en" { *en } else { *pt }.to_string())
        .unwrap_or_else(|| name.trim().to_string())
}

fn language_level(level: &str, language: &str) -> &'static str {
    match (level, language) {
        ("basic", "en") => "basic",
        ("intermediate", "en") => "intermediate",
        ("advanced", "en") => "advanced",
        ("fluent", "en") => "fluent",
        ("native", "en") => "native",
        ("basic", _) => "básico",
        ("intermediate", _) => "intermediário",
        ("advanced", _) => "avançado",
        ("fluent", _) => "fluente",
        ("native", _) => "nativo",
        _ => "",
    }
}

fn education_status(status: &str, language: &str) -> &'static str {
    match (status, language) {
        ("in_progress", "en") => "in progress",
        ("incomplete", "en") => "incomplete",
        ("in_progress", _) => "em andamento",
        ("incomplete", _) => "incompleto",
        _ => "",
    }
}

/// Monta o currículo da vaga a partir do perfil.
pub fn build(profile: &ProfileDocument, job: &JobContext, language: &str) -> Built {
    let requirements = extract::extract(&job.title, &job.description);
    let required: Vec<String> = requirements
        .skills
        .iter()
        .filter(|item| item.tier == Tier::Required)
        .map(|item| canonical(item.name))
        .collect();
    let desired: Vec<String> = requirements
        .skills
        .iter()
        .filter(|item| item.tier == Tier::Desired)
        .map(|item| canonical(item.name))
        .collect();
    let job_terms: Vec<String> = requirements
        .skills
        .iter()
        .map(|item| fold(item.name))
        .collect();

    let basics = &profile.basics;
    let visibility = &basics.visibility;
    let mut contact = Vec::new();
    if shareable(&visibility.contact) {
        contact.extend(basics.email.clone().filter(|value| !value.is_empty()));
        contact.extend(basics.phone.clone().filter(|value| !value.is_empty()));
    }
    if shareable(&visibility.location) {
        let place: Vec<&str> = [basics.city.as_deref(), basics.region.as_deref()]
            .into_iter()
            .flatten()
            .filter(|value| !value.is_empty())
            .collect();
        if !place.is_empty() {
            contact.push(place.join(", "));
        }
    }
    let mut links = Vec::new();
    if shareable(&visibility.links) {
        for (label, url) in [
            ("LinkedIn", &basics.links.linkedin),
            ("GitHub", &basics.links.github),
            ("Portfólio", &basics.links.portfolio),
        ] {
            if let Some(url) = url.as_deref().filter(|value| !value.is_empty()) {
                let url = if url.contains("://") {
                    url.to_string()
                } else {
                    format!("https://{url}")
                };
                links.push(ResumeLink {
                    label: if label == "Portfólio" && language == "en" {
                        "Portfolio".into()
                    } else {
                        label.into()
                    },
                    url,
                });
            }
        }
    }

    // Título: cargo-alvo mais próximo do título da vaga; senão o headline.
    let title_tokens: BTreeSet<String> = role_tokens(&job.title).into_iter().collect();
    let title = profile
        .directions
        .iter()
        .flat_map(|direction| {
            direction
                .roles
                .iter()
                .chain(std::iter::once(&direction.name))
        })
        .map(|role| {
            let shared = role_tokens(role)
                .iter()
                .filter(|token| title_tokens.contains(*token))
                .count();
            (shared, role.trim().to_string())
        })
        .filter(|(shared, _)| *shared > 0)
        .max_by_key(|(shared, _)| *shared)
        .map(|(_, role)| role)
        .or_else(|| basics.headline.clone())
        .unwrap_or_default();

    // Competências do perfil (itens visíveis e stacks das experiências).
    let mut owned: Vec<(String, String)> = Vec::new();
    let mut add_skill = |name: &str| {
        let name = name.trim();
        let key = canonical(name);
        if !name.is_empty() && !owned.iter().any(|(existing, _)| *existing == key) {
            owned.push((key, name.to_string()));
        }
    };
    for skill in profile
        .skills
        .iter()
        .filter(|item| shareable(&item.visibility))
    {
        add_skill(&skill.name);
    }
    let experiences: Vec<&Experience> = profile
        .experiences
        .iter()
        .filter(|item| shareable(&item.visibility))
        .collect();
    let projects: Vec<&Project> = profile
        .projects
        .iter()
        .filter(|item| shareable(&item.visibility))
        .collect();
    for stack in experiences.iter().flat_map(|item| item.stacks.iter()) {
        add_skill(stack);
    }
    for stack in projects.iter().flat_map(|item| item.stacks.iter()) {
        add_skill(stack);
    }
    let owned_keys: BTreeSet<String> = owned.iter().map(|(key, _)| key.clone()).collect();
    let rank = |key: &str| {
        if required.iter().any(|item| item == key) {
            0
        } else if desired.iter().any(|item| item == key) {
            1
        } else {
            2
        }
    };
    let mut skills = owned.clone();
    skills.sort_by_key(|(key, _)| rank(key));
    let skills: Vec<String> = skills
        .into_iter()
        .take(MAX_SKILLS)
        .map(|(_, name)| name)
        .collect();

    let mut missing_requirements: Vec<String> = Vec::new();
    for item in &requirements.skills {
        let key = canonical(item.name);
        if !owned_keys.contains(&key) && !missing_requirements.iter().any(|name| name == item.name)
        {
            missing_requirements.push(item.name.to_string());
        }
    }

    let mut ordered = experiences.clone();
    ordered.sort_by_key(|item| {
        std::cmp::Reverse((
            sort_key_date(item.end_date.as_deref(), item.is_current),
            item.start_date.clone(),
        ))
    });
    let resume_experiences = ordered
        .iter()
        .map(|item| {
            let mut points = experience_points(item);
            // Estável: mais relevantes para a vaga primeiro, depois a ordem original.
            points.sort_by_key(|point| std::cmp::Reverse(relevance(point, &job_terms)));
            points.truncate(MAX_HIGHLIGHTS);
            ResumeExperience {
                experience_id: item.id,
                role: item.role.trim().to_string(),
                company: item.company.trim().to_string(),
                location: item
                    .location
                    .clone()
                    .filter(|value| !value.trim().is_empty()),
                period: period(
                    &item.start_date,
                    item.end_date.as_deref(),
                    item.is_current,
                    language,
                ),
                highlights: points,
            }
        })
        .collect();

    let mut ranked_projects: Vec<(usize, &&Project)> = projects
        .iter()
        .map(|project| {
            let stacks: usize = project
                .stacks
                .iter()
                .filter(|stack| {
                    let key = canonical(stack);
                    required.contains(&key) || desired.contains(&key)
                })
                .count();
            (
                stacks * 2 + relevance(&project_description(project), &job_terms),
                project,
            )
        })
        .collect();
    ranked_projects.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let resume_projects = ranked_projects
        .into_iter()
        .take(MAX_PROJECTS)
        .map(|(_, project)| ResumeProject {
            project_id: project.id,
            name: project.name.trim().to_string(),
            url: project
                .demo_url
                .clone()
                .or_else(|| project.repo_url.clone())
                .filter(|value| value.starts_with("http")),
            description: project_description(project),
            stacks: project.stacks.clone(),
        })
        .collect();

    let educations = profile
        .educations
        .iter()
        .filter(|item| shareable(&item.visibility))
        .map(|item| {
            let mut line = format!("{} — {}", item.course.trim(), item.institution.trim());
            let status = education_status(&item.status, language);
            let year = item
                .end_date
                .as_deref()
                .and_then(|value| value.split('-').next())
                .filter(|value| !value.is_empty());
            match (status.is_empty(), year) {
                (false, _) => line.push_str(&format!(" ({status})")),
                (true, Some(year)) => line.push_str(&format!(" ({year})")),
                _ => {}
            }
            line
        })
        .collect();
    let certifications = profile
        .certifications
        .iter()
        .filter(|item| shareable(&item.visibility))
        .map(|item| {
            let mut line = item.title.trim().to_string();
            if let Some(issuer) = item
                .issuer
                .as_deref()
                .filter(|value| !value.trim().is_empty())
            {
                line.push_str(&format!(" — {}", issuer.trim()));
            }
            if let Some(year) = item
                .issued_at
                .as_deref()
                .and_then(|value| value.split('-').next())
            {
                line.push_str(&format!(" ({year})"));
            }
            line
        })
        .collect();
    let languages = profile
        .languages
        .iter()
        .filter(|item| shareable(&item.visibility))
        .map(|item| {
            let level = language_level(&item.level, language);
            let name = language_name(&item.language, language);
            if level.is_empty() {
                name
            } else {
                format!("{name}: {level}")
            }
        })
        .collect();

    Built {
        document: ResumeDocument {
            language: language.to_string(),
            name: basics.full_name.trim().to_string(),
            title,
            contact,
            links,
            summary: if shareable(&visibility.summary) {
                basics
                    .summary
                    .clone()
                    .unwrap_or_default()
                    .trim()
                    .to_string()
            } else {
                String::new()
            },
            skills,
            experiences: resume_experiences,
            projects: resume_projects,
            educations,
            certifications,
            languages,
            font_size: DEFAULT_FONT_SIZE,
        },
        missing_requirements,
    }
}
