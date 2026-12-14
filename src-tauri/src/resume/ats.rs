//! Métrica ATS do currículo (AI.md): cobertura ponderada dos requisitos da
//! vaga que estão no documento, comparada ao máximo que o perfil comprova,
//! mais checagens de estrutura e de extração do texto do PDF. Não promete
//! aprovação em um ATS real.

use std::collections::BTreeSet;

use serde::Serialize;

use super::build::{shareable, JobContext};
use super::document::ResumeDocument;
use crate::matching::dictionary::{canonical, skills_in};
use crate::matching::extract::{self, Tier};
use crate::matching::text::fold;
use crate::profile::domain::ProfileDocument;

const REQUIRED_WEIGHT: u32 = 3;
const DESIRED_WEIGHT: u32 = 1;
/// Mais repetições que isso de um mesmo termo parece enchimento.
const STUFFING_LIMIT: usize = 6;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub label: String,
    pub ok: bool,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AtsReport {
    /// Cobertura ponderada no documento (0–100); `None` sem requisitos reconhecidos.
    pub coverage: Option<u32>,
    /// Máximo possível com o que o perfil comprova.
    pub achievable: Option<u32>,
    /// Pedidos pela vaga e presentes no currículo.
    pub present: Vec<String>,
    /// Comprovados no perfil, mas fora deste currículo.
    pub omitted: Vec<String>,
    /// Pedidos pela vaga e não comprovados no perfil.
    pub unproven: Vec<String>,
    pub checks: Vec<Check>,
}

/// Todo o texto visível do documento.
pub fn document_text(document: &ResumeDocument) -> String {
    let mut parts = vec![
        document.name.clone(),
        document.title.clone(),
        document.summary.clone(),
    ];
    parts.extend(document.contact.iter().cloned());
    parts.extend(document.skills.iter().cloned());
    for item in &document.experiences {
        parts.push(format!(
            "{} {} {}",
            item.role,
            item.company,
            item.highlights.join("\n")
        ));
    }
    for item in &document.projects {
        parts.push(format!(
            "{} {} {}",
            item.name,
            item.description,
            item.stacks.join(" ")
        ));
    }
    parts.extend(document.educations.iter().cloned());
    parts.extend(document.certifications.iter().cloned());
    parts.extend(document.languages.iter().cloned());
    parts.join("\n")
}

/// Competências comprovadas no perfil (itens que podem sair dele).
pub fn proven_skills(profile: &ProfileDocument) -> BTreeSet<String> {
    let mut proven: BTreeSet<String> = profile
        .skills
        .iter()
        .filter(|item| shareable(&item.visibility))
        .map(|item| canonical(&item.name))
        .collect();
    for item in profile
        .experiences
        .iter()
        .filter(|item| shareable(&item.visibility))
    {
        proven.extend(item.stacks.iter().map(|stack| canonical(stack)));
        let text = format!(
            "{} {}",
            item.description.clone().unwrap_or_default(),
            item.achievements.join(" ")
        );
        proven.extend(
            skills_in(&fold(&text))
                .into_iter()
                .map(|entry| canonical(entry.name)),
        );
    }
    for item in profile
        .projects
        .iter()
        .filter(|item| shareable(&item.visibility))
    {
        proven.extend(item.stacks.iter().map(|stack| canonical(stack)));
    }
    proven
}

fn percent(part: u32, total: u32) -> Option<u32> {
    (part * 100).checked_div(total)
}

/// Analisa o documento contra a vaga. `pdf_text` é o texto extraído do PDF
/// (ou `None` se a extração falhou).
pub fn analyze(
    document: &ResumeDocument,
    job: &JobContext,
    profile: &ProfileDocument,
    pages: usize,
    pdf_text: Option<&str>,
) -> AtsReport {
    let requirements = extract::extract(&job.title, &job.description);
    let folded = fold(&document_text(document));
    let in_document: BTreeSet<String> = skills_in(&folded)
        .into_iter()
        .map(|entry| canonical(entry.name))
        .chain(document.skills.iter().map(|skill| canonical(skill)))
        .collect();
    let proven = proven_skills(profile);

    let (mut total, mut covered, mut possible) = (0, 0, 0);
    let (mut present, mut omitted, mut unproven) = (Vec::new(), Vec::new(), Vec::new());
    let mut seen = BTreeSet::new();
    for item in &requirements.skills {
        let key = canonical(item.name);
        if !seen.insert(key.clone()) {
            continue;
        }
        let weight = if item.tier == Tier::Required {
            REQUIRED_WEIGHT
        } else {
            DESIRED_WEIGHT
        };
        total += weight;
        let label = item.name.to_string();
        if in_document.contains(&key) {
            covered += weight;
            possible += weight;
            present.push(label);
        } else if proven.contains(&key) {
            possible += weight;
            omitted.push(label);
        } else {
            unproven.push(label);
        }
    }

    let mut checks = vec![Check {
        label: "Uma página".into(),
        ok: pages == 1,
        detail: (pages != 1).then(|| format!("{pages} páginas")),
    }];
    let headings: &[&str] = if document.language == "en" {
        &["experience", "skills"]
    } else {
        &["experiencia", "competencias"]
    };
    let extracted = pdf_text.map(fold);
    let readable = extracted.as_deref().is_some_and(|text| {
        text.contains(&fold(&document.name))
            && (document.experiences.is_empty()
                || headings.iter().all(|heading| text.contains(heading)))
    });
    checks.push(Check {
        label: "Texto do PDF legível por sistemas (nome e seções extraídos)".into(),
        ok: readable,
        detail: None,
    });
    let has_email = document.contact.iter().any(|item| item.contains('@'));
    checks.push(Check {
        label: "Contato com e-mail".into(),
        ok: has_email,
        detail: (!has_email).then(|| "Inclua um e-mail visível no perfil.".to_string()),
    });
    checks.push(Check {
        label: "Experiência com destaques".into(),
        ok: document
            .experiences
            .iter()
            .any(|item| !item.highlights.is_empty()),
        detail: None,
    });
    let stuffed: Vec<String> = in_document
        .iter()
        .filter(|term| {
            let needle = fold(term);
            needle.len() >= 2 && folded.matches(&needle).count() > STUFFING_LIMIT
        })
        .cloned()
        .collect();
    checks.push(Check {
        label: "Sem repetição excessiva de palavras-chave".into(),
        ok: stuffed.is_empty(),
        detail: (!stuffed.is_empty()).then(|| format!("Repetidos demais: {}", stuffed.join(", "))),
    });

    AtsReport {
        coverage: percent(covered, total),
        achievable: percent(possible, total),
        present,
        omitted,
        unproven,
        checks,
    }
}
