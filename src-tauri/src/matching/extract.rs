//! Extrai requisitos da descrição da vaga por seções, termos e dicionário.
//! Só registra o que tem sinal no texto; nada é inferido sem evidência.

use super::dictionary::skills_in;
use super::text::{contains_term, fold};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Tier {
    Required,
    Desired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    /// Texto antes de qualquer título reconhecido.
    Intro,
    Required,
    Desired,
    Responsibilities,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillRequirement {
    pub name: &'static str,
    pub tier: Tier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageRequirement {
    /// Chave normalizada: "ingles", "espanhol".
    pub language: &'static str,
    pub label: &'static str,
    /// Índice em `LANGUAGE_LEVELS`.
    pub level: usize,
    pub tier: Tier,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Requirements {
    pub skills: Vec<SkillRequirement>,
    pub min_years: Option<u32>,
    pub degree_required: bool,
    pub languages: Vec<LanguageRequirement>,
    /// A descrição tinha seções reconhecidas de requisitos/diferenciais.
    pub structured: bool,
}

pub const LANGUAGE_LEVELS: &[&str] = &["basic", "intermediate", "advanced", "fluent", "native"];

const REQUIRED_HEADINGS: &[&str] = &[
    "requisitos",
    "requisitos obrigatorios",
    "requisitos tecnicos",
    "requirements",
    "qualificacoes",
    "qualifications",
    "must have",
    "must-have",
    "o que esperamos",
    "o que esperamos de voce",
    "o que buscamos",
    "o que voce precisa",
    "o que voce precisa ter",
    "what you need",
    "what we're looking for",
    "what we are looking for",
    "what you'll bring",
    "voce tem",
    "competencias tecnicas",
    "conhecimentos necessarios",
    "pre-requisitos",
    "minimum qualifications",
    "basic qualifications",
    "required skills",
    "skills",
    "perfil",
    "perfil desejado",
    "about you",
];

const DESIRED_HEADINGS: &[&str] = &[
    "diferenciais",
    "desejavel",
    "desejaveis",
    "requisitos desejaveis",
    "nice to have",
    "nice-to-have",
    "bonus",
    "bonus points",
    "pontos extras",
    "sera um diferencial",
    "vai ser um diferencial",
    "preferred qualifications",
    "preferred",
    "plus",
];

const RESPONSIBILITY_HEADINGS: &[&str] = &[
    "responsabilidades",
    "atividades",
    "atribuicoes",
    "o que voce vai fazer",
    "o que voce fara",
    "suas responsabilidades",
    "responsibilities",
    "what you'll do",
    "what you will do",
    "your role",
    "desafios",
];

const OTHER_HEADINGS: &[&str] = &[
    "beneficios",
    "benefits",
    "sobre nos",
    "sobre a empresa",
    "about us",
    "about the company",
    "quem somos",
    "local",
    "informacoes adicionais",
    "etapas do processo",
    "processo seletivo",
    "remuneracao",
    "salario",
    "compensation",
];

fn heading(line: &str) -> Option<Section> {
    let cleaned = line
        .trim()
        .trim_start_matches(['#', '*', '-', '•', ' '])
        .trim_end_matches([':', '*', ' ', '!', '?'])
        .trim();
    if cleaned.is_empty() || cleaned.chars().count() > 60 {
        return None;
    }
    let matches = |list: &[&str]| list.contains(&cleaned);
    if matches(DESIRED_HEADINGS) {
        Some(Section::Desired)
    } else if matches(REQUIRED_HEADINGS) {
        Some(Section::Required)
    } else if matches(RESPONSIBILITY_HEADINGS) {
        Some(Section::Responsibilities)
    } else if matches(OTHER_HEADINGS) {
        Some(Section::Other)
    } else {
        None
    }
}

/// Marcadores na própria linha mudam o peso do item.
fn inline_tier(line: &str) -> Option<Tier> {
    const DESIRED: &[&str] = &[
        "diferencial",
        "desejavel",
        "nice to have",
        "e um plus",
        "sera um plus",
        "is a plus",
        "a plus",
        "bonus",
        "preferencialmente",
        "preferred",
        "nice-to-have",
    ];
    const REQUIRED: &[&str] = &[
        "obrigatorio",
        "obrigatoria",
        "required",
        "must have",
        "imprescindivel",
        "essencial",
    ];
    if DESIRED.iter().any(|term| line.contains(term)) {
        Some(Tier::Desired)
    } else if REQUIRED.iter().any(|term| line.contains(term)) {
        Some(Tier::Required)
    } else {
        None
    }
}

pub fn extract(title: &str, description: &str) -> Requirements {
    let mut requirements = Requirements::default();
    let mut section = Section::Intro;
    let lines: Vec<String> = description.lines().map(fold).collect();
    requirements.structured = lines
        .iter()
        .any(|line| matches!(heading(line), Some(Section::Required | Section::Desired)));

    // O título conta como requisito: "Desenvolvedor React" exige React.
    let folded_title = fold(title);
    for entry in skills_in(&folded_title) {
        push_skill(&mut requirements.skills, entry.name, Tier::Required);
    }

    for line in &lines {
        if let Some(next) = heading(line) {
            section = next;
            continue;
        }
        let base = match section {
            Section::Required => Some(Tier::Required),
            Section::Desired => Some(Tier::Desired),
            // Tecnologias usadas no dia a dia, sem marcação de obrigatório.
            Section::Responsibilities => Some(Tier::Desired),
            // Sem seções reconhecidas, tudo é citação sem peso de obrigatório.
            Section::Intro if !requirements.structured => Some(Tier::Desired),
            Section::Intro | Section::Other => None,
        };
        let Some(base) = base else {
            continue;
        };
        let tier = inline_tier(line).unwrap_or(base);
        for entry in skills_in(line) {
            push_skill(&mut requirements.skills, entry.name, tier);
        }
        if tier == Tier::Required {
            if let Some(years) = years_of_experience(line) {
                requirements.min_years = Some(
                    requirements
                        .min_years
                        .map_or(years, |current| current.max(years)),
                );
            }
            if mentions_degree(line) {
                requirements.degree_required = true;
            }
        }
        for language in languages_in(line, tier) {
            push_language(&mut requirements.languages, language);
        }
    }
    requirements
}

fn push_skill(list: &mut Vec<SkillRequirement>, name: &'static str, tier: Tier) {
    match list.iter_mut().find(|item| item.name == name) {
        // Obrigatório prevalece sobre desejável quando aparece nos dois.
        Some(existing) => existing.tier = existing.tier.min(tier),
        None => list.push(SkillRequirement { name, tier }),
    }
}

fn push_language(list: &mut Vec<LanguageRequirement>, item: LanguageRequirement) {
    match list
        .iter_mut()
        .find(|existing| existing.language == item.language)
    {
        Some(existing) => {
            existing.tier = existing.tier.min(item.tier);
            existing.level = existing.level.max(item.level);
        }
        None => list.push(item),
    }
}

/// "3+ anos de experiência", "mínimo de 2 anos", "5 years of experience".
fn years_of_experience(line: &str) -> Option<u32> {
    if !(line.contains("experi") || line.contains("atuacao") || line.contains("vivencia")) {
        return None;
    }
    let chars: Vec<char> = line.chars().collect();
    let mut best: Option<u32> = None;
    let mut index = 0;
    while index < chars.len() {
        if chars[index].is_ascii_digit() && (index == 0 || !chars[index - 1].is_alphanumeric()) {
            let start = index;
            while index < chars.len() && chars[index].is_ascii_digit() {
                index += 1;
            }
            let number: String = chars[start..index].iter().collect();
            let rest: String = chars[index..].iter().collect::<String>();
            let rest = rest.trim_start_matches(['+', ' ', '-', '~']);
            let unit = ["anos", "ano", "years", "year", "yrs"]
                .iter()
                .any(|unit| rest.starts_with(unit));
            if unit {
                if let Ok(value) = number.parse::<u32>() {
                    if (1..=15).contains(&value) {
                        best = Some(best.map_or(value, |current| current.max(value)));
                    }
                }
            }
        } else {
            index += 1;
        }
    }
    best
}

fn mentions_degree(line: &str) -> bool {
    const TERMS: &[&str] = &[
        "ensino superior",
        "graduacao",
        "bacharel",
        "formacao superior",
        "curso superior",
        "superior completo",
        "bachelor",
        "degree in",
        "university degree",
        "bs in",
        "bsc",
    ];
    TERMS.iter().any(|term| line.contains(term))
}

fn languages_in(line: &str, tier: Tier) -> Vec<LanguageRequirement> {
    const LANGUAGES: &[(&str, &str, &[&str])] = &[
        ("ingles", "Inglês", &["ingles", "english"]),
        ("espanhol", "Espanhol", &["espanhol", "spanish"]),
    ];
    let mut found = Vec::new();
    for (key, label, names) in LANGUAGES {
        if !names.iter().any(|name| contains_term(line, name)) {
            continue;
        }
        let level = if ["nativo", "native"].iter().any(|term| line.contains(term)) {
            4
        } else if [
            "fluente",
            "fluent",
            "fluencia",
            "fluency",
            "proficient",
            "proficiente",
        ]
        .iter()
        .any(|term| line.contains(term))
        {
            3
        } else if ["avancado", "advanced", "upper"]
            .iter()
            .any(|term| line.contains(term))
        {
            2
        } else if ["basico", "basic"].iter().any(|term| line.contains(term)) {
            0
        } else {
            1
        };
        found.push(LanguageRequirement {
            language: key,
            label,
            level,
            tier,
        });
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESCRIPTION: &str = "Sobre nós\nSomos uma fintech que usa Kotlin.\n\nResponsabilidades:\n- Construir APIs em Node.js\n\nRequisitos:\n- 3+ anos de experiência com React e TypeScript\n- Inglês avançado\n- Ensino superior completo\n\nDiferenciais\n- Docker\n- AWS é um diferencial\n\nBenefícios\n- Plano de saúde";

    #[test]
    fn sections_define_tiers() {
        let requirements = extract("Desenvolvedor Frontend", DESCRIPTION);
        let tiers: Vec<_> = requirements
            .skills
            .iter()
            .map(|item| (item.name, item.tier))
            .collect();
        assert_eq!(
            tiers,
            vec![
                ("Node.js", Tier::Desired),
                ("React", Tier::Required),
                ("TypeScript", Tier::Required),
                ("Docker", Tier::Desired),
                ("AWS", Tier::Desired),
            ]
        );
        assert!(requirements.structured);
        assert_eq!(requirements.min_years, Some(3));
        assert!(requirements.degree_required);
        assert_eq!(requirements.languages.len(), 1);
        assert_eq!(requirements.languages[0].level, 2);
        assert_eq!(requirements.languages[0].tier, Tier::Required);
    }

    #[test]
    fn unstructured_text_only_creates_desired_mentions() {
        let requirements = extract(
            "Engenheiro de Software",
            "Trabalhamos com Python e Django. Experiência de 10 anos de empresa.",
        );
        assert!(!requirements.structured);
        assert!(requirements
            .skills
            .iter()
            .all(|item| item.tier == Tier::Desired));
        assert_eq!(
            requirements.min_years, None,
            "years only count in required lines"
        );
        assert!(!requirements.degree_required);
    }

    #[test]
    fn title_skills_are_required() {
        let requirements = extract("Desenvolvedor React Native", "");
        assert_eq!(
            requirements.skills,
            vec![SkillRequirement {
                name: "React Native",
                tier: Tier::Required
            }]
        );
    }

    #[test]
    fn years_ignore_company_age_and_take_the_highest() {
        assert_eq!(years_of_experience("empresa com 10 anos de mercado"), None);
        assert_eq!(
            years_of_experience("experiencia de 2 a 4 anos com java"),
            Some(4)
        );
        assert_eq!(years_of_experience("5+ years of experience"), Some(5));
    }
}
