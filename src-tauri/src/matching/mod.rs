//! Matching determinístico, sem IA (MAT-01 a MAT-03, MATCHING.md).
//!
//! Funções puras: recebem perfil e vaga, devolvem score, cobertura,
//! elegibilidade e explicação por critério e por requisito. Informação
//! ausente não penaliza nem conta como atendida; reduz a cobertura.

pub mod dictionary;
pub mod extract;
pub mod radar;
pub mod store;
pub mod text;

use std::collections::BTreeSet;

use serde::Serialize;

use crate::profile::domain::ProfileDocument;
use dictionary::canonical;
use extract::{Tier, LANGUAGE_LEVELS};
use text::{contains_term, fold, role_tokens};

/// Muda quando a regra de pontuação muda: invalida o cache.
pub const ALGORITHM_VERSION: u32 = 4;
/// Abaixo desta cobertura o resultado é marcado "análise incompleta".
pub const MIN_COVERAGE: u8 = 50;

const SENIORITIES: &[&str] = &["internship", "trainee", "junior", "mid", "senior", "lead"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weights {
    pub stack: u32,
    pub experience: u32,
    pub seniority: u32,
    pub role: u32,
    pub location: u32,
    pub education: u32,
    pub languages: u32,
    /// Peso de um requisito obrigatório em relação a um desejável.
    pub required_multiplier: u32,
}

impl Default for Weights {
    fn default() -> Self {
        Self {
            stack: 35,
            experience: 20,
            seniority: 15,
            role: 10,
            location: 10,
            education: 5,
            languages: 5,
            required_multiplier: 3,
        }
    }
}

/// Dados da vaga usados no cálculo.
#[derive(Debug, Clone, Default)]
pub struct JobInput {
    pub title: String,
    pub company: Option<String>,
    pub description: Option<String>,
    pub seniority: Option<String>,
    pub workplace: Option<String>,
    pub location: Option<String>,
    pub country_code: Option<String>,
}

/// Mês corrente (ano, mês) injetado para o cálculo ser reproduzível.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Today {
    pub year: i32,
    pub month: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Met,
    Partial,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Eligibility {
    Eligible,
    Ineligible,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CriterionResult {
    pub key: &'static str,
    pub label: &'static str,
    pub weight: u32,
    /// 0 a 100; `None` quando não avaliável (fora da cobertura).
    pub score: Option<u8>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequirementResult {
    pub kind: &'static str,
    pub name: String,
    pub tier: Tier,
    pub status: Status,
    /// Onde o perfil comprova (competência, experiência ou projeto).
    pub evidence: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchResult {
    pub score: Option<u8>,
    pub coverage: u8,
    pub classification: Option<&'static str>,
    pub eligibility: Eligibility,
    pub eligibility_reasons: Vec<String>,
    /// Score nulo ou cobertura abaixo de `MIN_COVERAGE`.
    pub incomplete: bool,
    pub incomplete_reasons: Vec<String>,
    /// Motivos da análise incompleta que vêm da vaga.
    pub missing_in_job: Vec<String>,
    /// Motivos que vêm do perfil (a pessoa pode completar em Meu contexto).
    pub missing_in_profile: Vec<String>,
    /// Critérios com peso que puderam ser avaliados, e o total deles.
    pub evaluated_criteria: u8,
    pub total_criteria: u8,
    pub criteria: Vec<CriterionResult>,
    pub requirements: Vec<RequirementResult>,
    /// Nota da vaga para cada direcionamento de carreira (cargos-alvo próprios).
    pub directions: Vec<DirectionScore>,
    /// Direcionamento com a maior nota, quando há mais de um.
    pub best_direction: Option<String>,
    /// Cargo-alvo (como a pessoa escreveu) que mais combina com o título.
    pub best_role: Option<String>,
    pub algorithm_version: u32,
    pub dictionary_version: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectionScore {
    pub name: String,
    pub score: Option<u8>,
    /// Competências de foco do direcionamento que a vaga pede.
    pub focus_hits: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct DirectionFacts {
    name: String,
    roles: Vec<String>,
    focus: Vec<String>,
}

/// Fatos do perfil já normalizados para comparar.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileFacts {
    /// Competência canônica -> de onde veio (para a explicação).
    skills: Vec<(String, String)>,
    professional_months: Option<u32>,
    seniorities: Vec<usize>,
    roles: Vec<String>,
    workplaces: Vec<String>,
    regions: Vec<String>,
    remote_brazil: bool,
    /// Perfil tem alguma formação cadastrada (senão formação é desconhecida).
    has_educations: bool,
    /// Melhor formação superior: 2 concluída, 1 em andamento.
    degree: Option<u8>,
    languages: Vec<(String, usize)>,
    exclusions: Vec<String>,
    directions: Vec<DirectionFacts>,
    /// Cargo-alvo normalizado -> como a pessoa escreveu (para a tela).
    role_labels: Vec<(String, String)>,
}

impl ProfileFacts {
    pub fn from_document(document: &ProfileDocument, today: Today) -> Self {
        let mut facts = Self::default();
        let mut add_skill = |name: &str, origin: String| {
            let key = canonical(name);
            if !key.is_empty() && !facts.skills.iter().any(|(existing, _)| *existing == key) {
                facts.skills.push((key, origin));
            }
        };
        for skill in &document.skills {
            add_skill(&skill.name, "Competências".into());
        }
        for experience in &document.experiences {
            for stack in &experience.stacks {
                add_skill(stack, format!("Experiência em {}", experience.company));
            }
        }
        for project in &document.projects {
            for stack in &project.stacks {
                // Projeto demonstra a habilidade, mas não conta como anos remunerados.
                add_skill(stack, format!("Projeto {}", project.name));
            }
        }

        if !document.experiences.is_empty() {
            let periods: Vec<(i32, i32)> = document
                .experiences
                .iter()
                .filter_map(|experience| {
                    let start = month_index(&experience.start_date)?;
                    let end = if experience.is_current {
                        Some(today.year * 12 + today.month as i32 - 1)
                    } else {
                        experience.end_date.as_deref().and_then(month_index)
                    }
                    .unwrap_or(today.year * 12 + today.month as i32 - 1);
                    (end >= start).then_some((start, end))
                })
                .collect();
            facts.professional_months = Some(merged_months(periods));
        }

        let preferences = &document.preferences;
        facts.seniorities = preferences
            .seniorities
            .iter()
            .chain(
                document
                    .basics
                    .seniority
                    .iter()
                    .filter(|_| preferences.seniorities.is_empty()),
            )
            .filter_map(|value| SENIORITIES.iter().position(|item| item == value))
            .collect();
        for direction in &document.directions {
            for role in &direction.roles {
                let key = fold(role);
                if !facts.role_labels.iter().any(|(known, _)| *known == key) {
                    facts.role_labels.push((key, role.trim().to_string()));
                }
            }
            let mut roles: Vec<String> = direction.roles.iter().map(|role| fold(role)).collect();
            // A lista única de cargos-alvo (migration 0016) não é um cargo.
            if fold(&direction.name) != fold(crate::profile::domain::TARGET_ROLES_NAME) {
                roles.push(fold(&direction.name));
            }
            roles.retain(|role| !role_tokens(role).is_empty());
            roles.sort();
            roles.dedup();
            facts.roles.extend(roles.iter().cloned());
            let mut focus: Vec<String> = direction
                .focus_skills
                .iter()
                .map(|skill| canonical(skill))
                .collect();
            focus.sort();
            focus.dedup();
            facts.directions.push(DirectionFacts {
                name: direction.name.trim().to_string(),
                roles,
                focus,
            });
        }
        if facts.roles.is_empty() {
            if let Some(headline) = &document.basics.headline {
                facts.roles.push(fold(headline));
            }
        }
        facts.roles.retain(|role| !role_tokens(role).is_empty());
        facts.roles.sort();
        facts.roles.dedup();
        facts.workplaces = preferences.workplaces.clone();
        facts.regions = preferences
            .regions
            .iter()
            .map(|region| fold(region))
            .collect();
        if facts.regions.is_empty() {
            facts
                .regions
                .extend(document.basics.city.iter().map(|city| fold(city)));
        }
        facts.remote_brazil = preferences.remote_brazil;
        facts.has_educations = !document.educations.is_empty();
        facts.degree = document
            .educations
            .iter()
            .filter(|education| education.kind == "degree")
            .filter_map(|education| match education.status.as_str() {
                "completed" => Some(2),
                "in_progress" => Some(1),
                _ => None,
            })
            .max();
        facts.languages = document
            .languages
            .iter()
            .filter_map(|language| {
                let key = match fold(&language.language).as_str() {
                    "ingles" | "english" => "ingles",
                    "espanhol" | "spanish" | "espanol" => "espanhol",
                    other => return Some((other.to_string(), level_index(&language.level)?)),
                };
                Some((key.to_string(), level_index(&language.level)?))
            })
            .collect();
        facts.exclusions = preferences
            .exclusions
            .iter()
            .map(|term| fold(term))
            .filter(|term| !term.is_empty())
            .collect();
        facts
    }

    /// Texto estável dos fatos usados, para a chave do cache.
    pub fn fingerprint(&self) -> String {
        format!("{self:?}")
    }
}

fn level_index(level: &str) -> Option<usize> {
    LANGUAGE_LEVELS.iter().position(|item| *item == level)
}

/// "2022-03" -> índice absoluto de mês.
fn month_index(value: &str) -> Option<i32> {
    let (year, month) = value.split_once('-')?;
    let year: i32 = year.parse().ok()?;
    let month: i32 = month.get(..2).unwrap_or(month).parse().ok()?;
    (1..=12).contains(&month).then_some(year * 12 + month - 1)
}

/// Meses distintos cobertos pelos períodos (sobreposições contam uma vez).
fn merged_months(mut periods: Vec<(i32, i32)>) -> u32 {
    periods.sort_unstable();
    let mut total = 0_i32;
    let mut current: Option<(i32, i32)> = None;
    for (start, end) in periods {
        match current {
            Some((open_start, open_end)) if start <= open_end + 1 => {
                current = Some((open_start, open_end.max(end)));
            }
            Some((open_start, open_end)) => {
                total += open_end - open_start + 1;
                current = Some((start, end));
            }
            None => current = Some((start, end)),
        }
    }
    if let Some((start, end)) = current {
        total += end - start + 1;
    }
    total.max(0) as u32
}

pub fn classification(score: u8) -> &'static str {
    match score {
        90..=100 => "excelente",
        75..=89 => "alta",
        50..=74 => "moderada",
        25..=49 => "baixa",
        _ => "muito baixa",
    }
}

fn status_score(status: Status) -> u32 {
    match status {
        Status::Met => 100,
        Status::Partial => 60,
        Status::Missing => 0,
    }
}

/// Avalia a vaga contra o perfil todo e contra cada direcionamento.
pub fn evaluate(facts: &ProfileFacts, job: &JobInput, weights: &Weights) -> MatchResult {
    let mut result = evaluate_base(facts, job, weights);
    if facts.directions.is_empty() {
        return result;
    }
    let asked: BTreeSet<String> = result
        .requirements
        .iter()
        .filter(|item| item.kind == "skill")
        .map(|item| canonical(&item.name))
        .collect();
    result.directions = facts
        .directions
        .iter()
        .map(|direction| {
            let mut scoped = facts.clone();
            scoped.roles = direction.roles.clone();
            scoped.directions.clear();
            let scored = evaluate_base(&scoped, job, weights);
            DirectionScore {
                name: direction.name.clone(),
                score: scored.score,
                focus_hits: result
                    .requirements
                    .iter()
                    .filter(|item| {
                        item.kind == "skill"
                            && direction.focus.contains(&canonical(&item.name))
                            && asked.contains(&canonical(&item.name))
                    })
                    .map(|item| item.name.clone())
                    .collect(),
            }
        })
        .collect();
    if result.directions.len() > 1 {
        result.best_direction = result
            .directions
            .iter()
            .filter(|direction| direction.score.is_some())
            // Empate: vale a ordem de prioridade (a primeira cadastrada).
            .fold(None::<&DirectionScore>, |best, item| match best {
                Some(current) if current.score >= item.score => Some(current),
                _ => Some(item),
            })
            .map(|direction| direction.name.clone());
    }
    result
}

fn evaluate_base(facts: &ProfileFacts, job: &JobInput, weights: &Weights) -> MatchResult {
    let description = job.description.as_deref().unwrap_or("");
    let requirements = extract::extract(&job.title, description);
    let tier_weight = |tier: Tier| match tier {
        Tier::Required => weights.required_multiplier.max(1),
        Tier::Desired => 1,
    };
    let mut criteria = Vec::new();
    let mut results = Vec::new();
    let mut gaps = Vec::new();

    // Stack: requisitos de tecnologia ponderados (obrigatório 3x).
    let (stack_score, stack_detail) = if requirements.skills.is_empty() {
        (
            None,
            "A vaga não cita tecnologias reconhecidas.".to_string(),
        )
    } else if facts.skills.is_empty() {
        gaps.push("Seu perfil não tem competências cadastradas".to_string());
        (None, "Seu perfil ainda não tem competências.".to_string())
    } else {
        let mut sum = 0;
        let mut total = 0;
        let mut met = 0;
        for requirement in &requirements.skills {
            let key = canonical(requirement.name);
            let evidence = facts
                .skills
                .iter()
                .find(|(skill, _)| *skill == key)
                .map(|(_, origin)| origin.clone());
            let status = if evidence.is_some() {
                Status::Met
            } else {
                Status::Missing
            };
            if status == Status::Met {
                met += 1;
            }
            let weight = tier_weight(requirement.tier);
            sum += weight * status_score(status);
            total += weight;
            results.push(RequirementResult {
                kind: "skill",
                name: requirement.name.to_string(),
                tier: requirement.tier,
                status,
                evidence,
            });
        }
        (
            Some(rounded(sum, total)),
            format!(
                "{met} de {} tecnologias citadas estão no seu perfil.",
                requirements.skills.len()
            ),
        )
    };
    criteria.push(criterion(
        "stack",
        "Tecnologias",
        weights.stack,
        stack_score,
        stack_detail,
    ));

    // Experiência profissional: anos reais, sem contar projetos.
    let (experience_score, experience_detail) =
        match (requirements.min_years, facts.professional_months) {
            (None, _) => (
                None,
                "A vaga não informa tempo mínimo de experiência.".to_string(),
            ),
            (Some(_), None) => {
                gaps.push("Seu perfil não tem experiências cadastradas".to_string());
                (
                    None,
                    "Seu perfil ainda não tem experiências profissionais.".to_string(),
                )
            }
            (Some(years), Some(months)) => {
                let need = years * 12;
                let status = if months >= need {
                    Status::Met
                } else if months * 2 >= need {
                    Status::Partial
                } else {
                    Status::Missing
                };
                results.push(RequirementResult {
                    kind: "experience",
                    name: format!("{years}+ anos de experiência"),
                    tier: Tier::Required,
                    status,
                    evidence: Some(format!(
                        "{} de experiência profissional",
                        describe_months(months)
                    )),
                });
                (
                    Some(status_score(status) as u8),
                    format!("Pede {years}+ anos; você tem {}.", describe_months(months)),
                )
            }
        };
    criteria.push(criterion(
        "experience",
        "Experiência profissional",
        weights.experience,
        experience_score,
        experience_detail,
    ));

    // Senioridade: preferências explícitas (ou a senioridade atual do perfil).
    let job_seniority = job
        .seniority
        .as_deref()
        .and_then(|value| SENIORITIES.iter().position(|item| *item == value));
    let (seniority_score, seniority_detail) = match job_seniority {
        None => (None, "A vaga não informa senioridade.".to_string()),
        Some(_) if facts.seniorities.is_empty() => {
            gaps.push("Você não informou a senioridade desejada".to_string());
            (
                None,
                "Defina as senioridades desejadas nas preferências.".to_string(),
            )
        }
        Some(level) => {
            let distance = facts
                .seniorities
                .iter()
                .map(|wanted| wanted.abs_diff(level))
                .min()
                .unwrap_or(usize::MAX);
            let score = match distance {
                0 => 100,
                1 => 60,
                _ => 0,
            };
            (
                Some(score),
                if score == 100 {
                    "Senioridade dentro das suas preferências.".to_string()
                } else {
                    "Senioridade fora das suas preferências.".to_string()
                },
            )
        }
    };
    criteria.push(criterion(
        "seniority",
        "Senioridade",
        weights.seniority,
        seniority_score,
        seniority_detail,
    ));

    // Cargo: título da vaga contra cargos-alvo dos direcionamentos.
    let mut best_role: Option<String> = None;
    let (role_score, role_detail) = if facts.roles.is_empty() {
        gaps.push("Você não informou cargos-alvo".to_string());
        (
            None,
            "Cadastre seus cargos-alvo em Meu contexto.".to_string(),
        )
    } else {
        let title_tokens: BTreeSet<String> = role_tokens(&job.title).into_iter().collect();
        let mut best = 0;
        let mut best_role_key = String::new();
        for role in &facts.roles {
            let tokens = role_tokens(role);
            let shared = tokens
                .iter()
                .filter(|token| title_tokens.contains(*token))
                .count();
            let score = if shared == tokens.len() && shared > 0 {
                100
            } else if shared > 0 {
                60
            } else {
                0
            };
            if score > best {
                best = score;
                best_role_key = role.clone();
            }
        }
        // O nome como a pessoa escreveu (o cargo normalizado é minúsculo).
        let label = facts
            .role_labels
            .iter()
            .find(|(key, _)| *key == best_role_key)
            .map(|(_, label)| label.clone())
            .unwrap_or_else(|| best_role_key.clone());
        if best > 0 {
            best_role = Some(label.clone());
        }
        let detail = match best {
            100 => format!("Título compatível com o cargo-alvo \"{label}\"."),
            60 => format!("Título parcialmente compatível com \"{label}\"."),
            _ => "Título diferente dos seus cargos-alvo.".to_string(),
        };
        (Some(best), detail)
    };
    criteria.push(criterion(
        "role",
        "Cargo",
        weights.role,
        role_score,
        role_detail,
    ));

    // Local e modalidade.
    let (location_score, location_detail) = location_criterion(facts, job, &mut gaps);
    criteria.push(criterion(
        "location",
        "Local e modalidade",
        weights.location,
        location_score,
        location_detail,
    ));

    // Formação: só quando a vaga exige explicitamente.
    let (education_score, education_detail) = if !requirements.degree_required {
        (None, "A vaga não exige formação específica.".to_string())
    } else if !facts.has_educations {
        gaps.push("Seu perfil não tem formação cadastrada".to_string());
        (
            None,
            "Exige ensino superior; cadastre sua formação.".to_string(),
        )
    } else {
        let status = match facts.degree {
            Some(2) => Status::Met,
            Some(_) => Status::Partial,
            None => Status::Missing,
        };
        results.push(RequirementResult {
            kind: "education",
            name: "Ensino superior".into(),
            tier: Tier::Required,
            status,
            evidence: match status {
                Status::Met => Some("Graduação concluída".into()),
                Status::Partial => Some("Graduação em andamento".into()),
                _ => None,
            },
        });
        (
            Some(status_score(status) as u8),
            match status {
                Status::Met => "Exige ensino superior; você tem graduação concluída.".to_string(),
                Status::Partial => {
                    "Exige ensino superior; sua graduação está em andamento.".to_string()
                }
                _ => "Exige ensino superior e não há graduação no perfil.".to_string(),
            },
        )
    };
    criteria.push(criterion(
        "education",
        "Formação",
        weights.education,
        education_score,
        education_detail,
    ));

    // Idiomas.
    let (language_score, language_detail) = if requirements.languages.is_empty() {
        (None, "A vaga não cita idiomas.".to_string())
    } else if facts.languages.is_empty() {
        gaps.push("Seu perfil não tem idiomas cadastrados".to_string());
        (None, "A vaga cita idiomas; cadastre os seus.".to_string())
    } else {
        let mut sum = 0;
        let mut total = 0;
        for requirement in &requirements.languages {
            let have = facts
                .languages
                .iter()
                .find(|(language, _)| language == requirement.language)
                .map(|(_, level)| *level);
            let status = match have {
                Some(level) if level >= requirement.level => Status::Met,
                Some(level) if level + 1 == requirement.level => Status::Partial,
                _ => Status::Missing,
            };
            let weight = tier_weight(requirement.tier);
            sum += weight * status_score(status);
            total += weight;
            results.push(RequirementResult {
                kind: "language",
                name: format!("{} {}", requirement.label, level_label(requirement.level)),
                tier: requirement.tier,
                status,
                evidence: have.map(|level| format!("Seu nível: {}", level_label(level))),
            });
        }
        (
            Some(rounded(sum, total)),
            "Comparado com os idiomas do seu perfil.".to_string(),
        )
    };
    criteria.push(criterion(
        "languages",
        "Idiomas",
        weights.languages,
        language_score,
        language_detail,
    ));

    // Agregação: score sobre os critérios avaliáveis; cobertura pelos pesos.
    let all_weight: u32 = criteria.iter().map(|item| item.weight).sum();
    let evaluated: Vec<&CriterionResult> = criteria
        .iter()
        .filter(|item| item.score.is_some() && item.weight > 0)
        .collect();
    let evaluated_weight: u32 = evaluated.iter().map(|item| item.weight).sum();
    let score = (evaluated_weight > 0).then(|| {
        let sum: u32 = evaluated
            .iter()
            .map(|item| item.weight * u32::from(item.score.unwrap_or(0)))
            .sum();
        rounded(sum, evaluated_weight)
    });
    let coverage = if all_weight == 0 {
        0
    } else {
        rounded(evaluated_weight * 100, all_weight)
    };

    let incomplete = score.is_none() || coverage < MIN_COVERAGE;
    let mut missing_in_job = Vec::new();
    let mut missing_in_profile = Vec::new();
    if incomplete {
        if description.trim().is_empty() {
            missing_in_job.push("A vaga não tem descrição".to_string());
        } else if requirements.skills.is_empty() && requirements.min_years.is_none() {
            missing_in_job
                .push("A descrição não lista requisitos nem tecnologias reconhecíveis".to_string());
        }
        if job.seniority.is_none() {
            missing_in_job.push("A vaga não informa a senioridade".to_string());
        }
        if job.workplace.is_none() {
            missing_in_job
                .push("A vaga não informa se é remota, híbrida ou presencial".to_string());
        }
        missing_in_profile.extend(gaps.iter().cloned());
        if missing_in_job.is_empty() && missing_in_profile.is_empty() {
            missing_in_job.push("Poucos critérios puderam ser avaliados".to_string());
        }
    }
    let incomplete_reasons: Vec<String> = missing_in_job
        .iter()
        .chain(missing_in_profile.iter())
        .cloned()
        .collect();
    let weighted: Vec<&CriterionResult> = criteria.iter().filter(|item| item.weight > 0).collect();
    let total_criteria = u8::try_from(weighted.len()).unwrap_or(u8::MAX);
    let evaluated_criteria =
        u8::try_from(weighted.iter().filter(|item| item.score.is_some()).count())
            .unwrap_or(u8::MAX);

    let (eligibility, eligibility_reasons) = eligibility(facts, job, score);

    MatchResult {
        score,
        coverage,
        classification: score.map(classification),
        eligibility,
        eligibility_reasons,
        incomplete,
        incomplete_reasons,
        missing_in_job,
        missing_in_profile,
        evaluated_criteria,
        total_criteria,
        criteria,
        requirements: results,
        directions: Vec::new(),
        best_direction: None,
        best_role,
        algorithm_version: ALGORITHM_VERSION,
        dictionary_version: dictionary::DICTIONARY_VERSION,
    }
}

fn location_criterion(
    facts: &ProfileFacts,
    job: &JobInput,
    gaps: &mut Vec<String>,
) -> (Option<u8>, String) {
    let Some(workplace) = job.workplace.as_deref() else {
        return (None, "A vaga não informa a modalidade.".into());
    };
    if facts.workplaces.is_empty() {
        gaps.push("Você não informou a modalidade desejada".to_string());
        return (
            None,
            "Defina as modalidades desejadas nas preferências.".into(),
        );
    }
    let label = match workplace {
        "remote" => "Remoto",
        "hybrid" => "Híbrido",
        _ => "Presencial",
    };
    if !facts.workplaces.iter().any(|item| item == workplace) {
        return (
            Some(0),
            format!("{label}, fora das modalidades que você aceita."),
        );
    }
    if workplace == "remote" {
        let abroad = job
            .country_code
            .as_deref()
            .is_some_and(|code| !code.eq_ignore_ascii_case("BR"));
        if abroad && facts.remote_brazil {
            return (Some(60), "Remoto, mas a vaga indica outro país.".into());
        }
        return (Some(100), "Remoto, como você prefere.".into());
    }
    let location = job.location.as_deref().map(fold).unwrap_or_default();
    if location.is_empty() || facts.regions.is_empty() {
        return (
            None,
            format!("{label}; local da vaga ou região preferida não informados."),
        );
    }
    if facts
        .regions
        .iter()
        .any(|region| location.contains(region.as_str()))
    {
        (Some(100), format!("{label} na sua região."))
    } else {
        (Some(25), format!("{label} fora da sua região."))
    }
}

/// Critérios eliminatórios: termos de exclusão das preferências.
fn eligibility(
    facts: &ProfileFacts,
    job: &JobInput,
    score: Option<u8>,
) -> (Eligibility, Vec<String>) {
    let haystack = fold(&format!(
        "{} {} {}",
        job.title,
        job.company.as_deref().unwrap_or(""),
        job.description.as_deref().unwrap_or("")
    ));
    let reasons: Vec<String> = facts
        .exclusions
        .iter()
        .filter(|term| contains_term(&haystack, term))
        .map(|term| format!("Contém o termo excluído \"{term}\"."))
        .collect();
    if !reasons.is_empty() {
        (Eligibility::Ineligible, reasons)
    } else if score.is_some() {
        (Eligibility::Eligible, Vec::new())
    } else {
        (Eligibility::Unknown, Vec::new())
    }
}

fn criterion(
    key: &'static str,
    label: &'static str,
    weight: u32,
    score: Option<u8>,
    detail: String,
) -> CriterionResult {
    CriterionResult {
        key,
        label,
        weight,
        score,
        detail,
    }
}

fn rounded(sum: u32, total: u32) -> u8 {
    if total == 0 {
        return 0;
    }
    ((sum + total / 2) / total).min(100) as u8
}

fn describe_months(months: u32) -> String {
    let years = months / 12;
    let rest = months % 12;
    match (years, rest) {
        (0, 1) => "1 mês".into(),
        (0, m) => format!("{m} meses"),
        (1, 0) => "1 ano".into(),
        (y, 0) => format!("{y} anos"),
        (1, m) => format!("1 ano e {m} {}", if m == 1 { "mês" } else { "meses" }),
        (y, m) => format!("{y} anos e {m} {}", if m == 1 { "mês" } else { "meses" }),
    }
}

fn level_label(level: usize) -> &'static str {
    match level {
        0 => "básico",
        1 => "intermediário",
        2 => "avançado",
        3 => "fluente",
        _ => "nativo",
    }
}

#[cfg(test)]
mod tests;
