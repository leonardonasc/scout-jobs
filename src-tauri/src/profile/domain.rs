//! Regras puras do perfil: DTOs do contrato IPC, normalização e validação.
//! Não conhece SQLx, Tauri nem filesystem.

use serde::{Deserialize, Serialize};

pub const SENIORITIES: &[&str] = &["internship", "trainee", "junior", "mid", "senior", "lead"];
pub const VISIBILITIES: &[&str] = &["visible", "no_ai", "private"];
pub const WORKPLACES: &[&str] = &["remote", "hybrid", "onsite"];
pub const CONTRACT_TYPES: &[&str] = &["clt", "pj", "internship", "freelance", "temporary", "other"];
pub const SALARY_PERIODS: &[&str] = &["month", "year", "hour"];
pub const PROJECT_KINDS: &[&str] = &["personal", "academic", "open_source", "freelance", "other"];
pub const EDUCATION_KINDS: &[&str] = &["degree", "technical", "course"];
pub const EDUCATION_STATUSES: &[&str] = &["completed", "in_progress", "incomplete"];
pub const LANGUAGE_LEVELS: &[&str] = &["basic", "intermediate", "advanced", "fluent", "native"];
pub const SKILL_LEVELS: &[&str] = &["beginner", "intermediate", "advanced", "expert"];
pub const SKILL_CATEGORIES: &[&str] = &[
    "language",
    "framework",
    "database",
    "cloud",
    "tool",
    "practice",
    "soft",
    "other",
];

pub const MAX_DIRECTIONS: usize = 10;
/// Nome do direcionamento único que guarda a lista de cargos-alvo.
pub const TARGET_ROLES_NAME: &str = "Cargos-alvo";
pub const MAX_EXPERIENCES: usize = 50;
pub const MAX_PROJECTS: usize = 50;
pub const MAX_EDUCATIONS: usize = 30;
pub const MAX_CERTIFICATIONS: usize = 50;
pub const MAX_LANGUAGES: usize = 20;
pub const MAX_SKILLS: usize = 200;
pub const MAX_EVIDENCE_PER_SKILL: usize = 10;

const SHORT: usize = 120;
const MEDIUM: usize = 300;
const LONG: usize = 4_000;
/// A descrição da experiência também recebe as antigas "Conquistas".
const EXPERIENCE_DESCRIPTION: usize = 10_000;
const FREE_CONTEXT: usize = 20_000;

/// Erro de validação com caminho do campo (ex.: `experiences[1].endDate`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub field: String,
    pub message: String,
}

type Result<T> = std::result::Result<T, ValidationError>;

fn fail<T>(field: impl Into<String>, message: impl Into<String>) -> Result<T> {
    Err(ValidationError {
        field: field.into(),
        message: message.into(),
    })
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProfileLinks {
    pub linkedin: Option<String>,
    pub github: Option<String>,
    pub portfolio: Option<String>,
    pub website: Option<String>,
}

/// Visibilidade dos campos pessoais. Contato nunca entra no contexto de IA
/// por padrão; o renderizador de currículo o insere depois (AI.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PersonalVisibility {
    pub contact: String,
    pub location: String,
    pub links: String,
    pub summary: String,
    pub free_context: String,
}

impl Default for PersonalVisibility {
    fn default() -> Self {
        Self {
            contact: "no_ai".into(),
            location: "visible".into(),
            links: "visible".into(),
            summary: "visible".into(),
            free_context: "visible".into(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProfileBasics {
    pub full_name: String,
    pub headline: Option<String>,
    pub summary: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub city: Option<String>,
    pub region: Option<String>,
    pub country_code: Option<String>,
    pub links: ProfileLinks,
    pub seniority: Option<String>,
    pub free_context: Option<String>,
    pub visibility: PersonalVisibility,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct JobPreferences {
    pub workplaces: Vec<String>,
    pub seniorities: Vec<String>,
    pub regions: Vec<String>,
    pub remote_brazil: bool,
    pub contract_types: Vec<String>,
    /// Valores monetários em unidades mínimas (centavos).
    pub salary_min: Option<i64>,
    pub salary_max: Option<i64>,
    pub salary_currency: Option<String>,
    pub salary_period: Option<String>,
    pub exclusions: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CareerDirection {
    pub id: Option<i64>,
    pub name: String,
    pub objective: Option<String>,
    pub priority: i64,
    pub roles: Vec<String>,
    pub focus_skills: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Experience {
    pub id: Option<i64>,
    pub company: String,
    pub role: String,
    pub employment_type: Option<String>,
    pub location: Option<String>,
    pub start_date: String,
    pub end_date: Option<String>,
    pub is_current: bool,
    pub description: Option<String>,
    pub achievements: Vec<String>,
    pub stacks: Vec<String>,
    pub visibility: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Project {
    pub id: Option<i64>,
    pub name: String,
    pub kind: String,
    pub description: Option<String>,
    pub features: Vec<String>,
    pub repo_url: Option<String>,
    pub demo_url: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub stacks: Vec<String>,
    pub visibility: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Education {
    pub id: Option<i64>,
    pub kind: String,
    pub institution: String,
    pub course: String,
    pub status: String,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub workload_hours: Option<i64>,
    pub visibility: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Certification {
    pub id: Option<i64>,
    pub title: String,
    pub issuer: Option<String>,
    pub issued_at: Option<String>,
    pub expires_at: Option<String>,
    pub credential_url: Option<String>,
    pub visibility: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Language {
    pub id: Option<i64>,
    pub language: String,
    pub level: String,
    pub visibility: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SkillEvidence {
    pub experience_id: Option<i64>,
    pub project_id: Option<i64>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Skill {
    pub id: Option<i64>,
    pub name: String,
    pub category: Option<String>,
    pub level: Option<String>,
    pub years_experience: Option<f64>,
    pub context: Option<String>,
    pub visibility: String,
    pub evidence: Vec<SkillEvidence>,
}

/// Seções de lista salvas de forma independente, cada uma com a revisão esperada.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "items", rename_all = "camelCase")]
pub enum ProfileSection {
    Directions(Vec<CareerDirection>),
    Experiences(Vec<Experience>),
    Projects(Vec<Project>),
    Educations(Vec<Education>),
    Certifications(Vec<Certification>),
    Languages(Vec<Language>),
    Skills(Vec<Skill>),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileDocument {
    /// 0 quando o perfil ainda não foi salvo.
    pub revision: i64,
    pub updated_at: Option<i64>,
    pub basics: ProfileBasics,
    pub preferences: JobPreferences,
    pub directions: Vec<CareerDirection>,
    pub experiences: Vec<Experience>,
    pub projects: Vec<Project>,
    pub educations: Vec<Education>,
    pub certifications: Vec<Certification>,
    pub languages: Vec<Language>,
    pub skills: Vec<Skill>,
}

// ---------------------------------------------------------------------------
// Normalização de texto
// ---------------------------------------------------------------------------

fn has_forbidden_control(value: &str) -> bool {
    value
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
}

/// Linha única: colapsa espaços; vazio vira `None`.
fn line(value: Option<String>, max: usize, field: &str) -> Result<Option<String>> {
    let Some(value) = value else { return Ok(None) };
    let value = value.replace("\r\n", "\n");
    if has_forbidden_control(&value.replace('\r', "")) {
        return fail(field, "Remova caracteres de controle do texto.");
    }
    let collapsed = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return Ok(None);
    }
    if collapsed.chars().count() > max {
        return fail(field, format!("Use no máximo {max} caracteres."));
    }
    Ok(Some(collapsed))
}

fn required_line(value: String, max: usize, field: &str, label: &str) -> Result<String> {
    match line(Some(value), max, field)? {
        Some(value) => Ok(value),
        None => fail(field, format!("Informe {label}.")),
    }
}

/// Texto multilinha: preserva quebras, remove espaços nas pontas.
/// Junta as antigas conquistas ao fim da descrição, uma por linha com "• ".
pub(crate) fn merge_achievements(
    description: Option<String>,
    achievements: &[String],
) -> Option<String> {
    if achievements.is_empty() {
        return description;
    }
    let bullets = achievements
        .iter()
        .map(|line| format!("• {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    Some(match description.filter(|text| !text.trim().is_empty()) {
        Some(text) => format!("{}\n{bullets}", text.trim_end()),
        None => bullets,
    })
}

fn paragraph(value: Option<String>, max: usize, field: &str) -> Result<Option<String>> {
    let Some(value) = value else { return Ok(None) };
    let value = value.replace("\r\n", "\n").replace('\r', "\n");
    if has_forbidden_control(&value) {
        return fail(field, "Remova caracteres de controle do texto.");
    }
    let trimmed = value
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > max {
        return fail(field, format!("Use no máximo {max} caracteres."));
    }
    Ok(Some(trimmed))
}

/// Lista de itens curtos: remove vazios e duplicados (sem diferenciar caixa).
fn text_list(
    values: Vec<String>,
    max_items: usize,
    max_len: usize,
    field: &str,
) -> Result<Vec<String>> {
    let mut result: Vec<String> = Vec::new();
    for (index, value) in values.into_iter().enumerate() {
        let item_field = format!("{field}[{index}]");
        if let Some(value) = line(Some(value), max_len, &item_field)? {
            let key = normalize_key(&value);
            if !result.iter().any(|existing| normalize_key(existing) == key) {
                result.push(value);
            }
        }
    }
    if result.len() > max_items {
        return fail(field, format!("Use no máximo {max_items} itens."));
    }
    Ok(result)
}

fn choice(value: String, allowed: &[&str], field: &str) -> Result<String> {
    let value = value.trim().to_ascii_lowercase();
    if allowed.contains(&value.as_str()) {
        Ok(value)
    } else {
        fail(field, "Selecione uma opção válida.")
    }
}

fn optional_choice(value: Option<String>, allowed: &[&str], field: &str) -> Result<Option<String>> {
    match value.filter(|value| !value.trim().is_empty()) {
        Some(value) => choice(value, allowed, field).map(Some),
        None => Ok(None),
    }
}

fn visibility(value: String, field: &str) -> Result<String> {
    if value.trim().is_empty() {
        return Ok("visible".into());
    }
    choice(value, VISIBILITIES, field)
}

fn choice_list(values: Vec<String>, allowed: &[&str], field: &str) -> Result<Vec<String>> {
    let mut result = Vec::new();
    for (index, value) in values.into_iter().enumerate() {
        let value = choice(value, allowed, &format!("{field}[{index}]"))?;
        if !result.contains(&value) {
            result.push(value);
        }
    }
    Ok(result)
}

/// Chave de comparação para competências, idiomas e listas.
pub fn normalize_key(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Data de carreira no formato `YYYY-MM`.
fn month(value: Option<String>, field: &str) -> Result<Option<String>> {
    month_with(value, field, false)
}

/// Formação e certificações: `YYYY-MM` ou só o ano, gravado como `YYYY-00`
/// (o currículo pode trazer só "2023"; o mês nunca é inventado).
fn month_or_year(value: Option<String>, field: &str) -> Result<Option<String>> {
    month_with(value, field, true)
}

fn month_with(value: Option<String>, field: &str, year_only: bool) -> Result<Option<String>> {
    let Some(value) = value.map(|value| value.trim().to_owned()) else {
        return Ok(None);
    };
    if value.is_empty() {
        return Ok(None);
    }
    let bytes = value.as_bytes();
    let shaped = bytes.len() == 7
        && bytes[4] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit());
    if !shaped {
        return fail(field, "Use o formato AAAA-MM.");
    }
    let year: u32 = value[..4].parse().unwrap_or(0);
    let month: u32 = value[5..].parse().unwrap_or(0);
    let month_ok = (1..=12).contains(&month) || (year_only && month == 0);
    if !(1900..=2100).contains(&year) || !month_ok {
        return fail(field, "Informe um mês e ano válidos.");
    }
    Ok(Some(value))
}

fn required_month(value: String, field: &str, label: &str) -> Result<String> {
    match month(Some(value), field)? {
        Some(value) => Ok(value),
        None => fail(field, format!("Informe {label}.")),
    }
}

fn date_order(start: Option<&String>, end: Option<&String>, field: &str) -> Result<()> {
    if let (Some(start), Some(end)) = (start, end) {
        // `YYYY-MM` validado ordena lexicograficamente; com só o ano
        // (`YYYY-00`) de um dos lados, compara apenas os anos.
        let year_only = start.ends_with("-00") || end.ends_with("-00");
        let (start, end) = if year_only {
            (&start[..4], &end[..4])
        } else {
            (start.as_str(), end.as_str())
        };
        if end < start {
            return fail(field, "A data final não pode ser anterior à inicial.");
        }
    }
    Ok(())
}

fn http_url(value: Option<String>, field: &str) -> Result<Option<String>> {
    let Some(value) = line(value, MEDIUM, field)? else {
        return Ok(None);
    };
    match reqwest::Url::parse(&value) {
        Ok(url)
            if matches!(url.scheme(), "http" | "https")
                && url.host_str().is_some()
                && url.username().is_empty()
                && url.password().is_none() =>
        {
            Ok(Some(url.to_string()))
        }
        _ => fail(
            field,
            "Informe um endereço http(s) válido, sem credenciais.",
        ),
    }
}

fn email(value: Option<String>, field: &str) -> Result<Option<String>> {
    let Some(value) = line(value, 254, field)? else {
        return Ok(None);
    };
    let valid = match value.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty()
                && !domain.contains('@')
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !value.contains(' ')
        }
        None => false,
    };
    if valid {
        Ok(Some(value))
    } else {
        fail(field, "Informe um e-mail válido.")
    }
}

fn phone(value: Option<String>, field: &str) -> Result<Option<String>> {
    let Some(value) = line(value, 30, field)? else {
        return Ok(None);
    };
    let allowed = value
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '(' | ')' | '-' | ' ' | '.'));
    let digits = value.chars().filter(char::is_ascii_digit).count();
    if allowed && (8..=15).contains(&digits) {
        Ok(Some(value))
    } else {
        fail(field, "Informe um telefone com 8 a 15 dígitos.")
    }
}

fn ensure_max<T>(items: &[T], max: usize, field: &str) -> Result<()> {
    if items.len() > max {
        return fail(field, format!("Use no máximo {max} itens."));
    }
    Ok(())
}

fn ensure_positive_id(id: Option<i64>, field: &str) -> Result<()> {
    if matches!(id, Some(id) if id <= 0) {
        return fail(field, "Identificador inválido.");
    }
    Ok(())
}

fn ensure_unique_ids(ids: impl Iterator<Item = Option<i64>>, field: &str) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    for id in ids.flatten() {
        if !seen.insert(id) {
            return fail(field, "Há itens repetidos na lista.");
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Validação por seção
// ---------------------------------------------------------------------------

pub fn validate_basics(input: ProfileBasics) -> Result<ProfileBasics> {
    let country_code = match line(input.country_code, 2, "countryCode")? {
        Some(code) if code.len() == 2 && code.chars().all(|c| c.is_ascii_alphabetic()) => {
            Some(code.to_ascii_uppercase())
        }
        Some(_) => {
            return fail(
                "countryCode",
                "Use o código de país com duas letras (ex.: BR).",
            )
        }
        None => None,
    };
    let visibility_input = input.visibility;
    Ok(ProfileBasics {
        full_name: line(Some(input.full_name), SHORT, "fullName")?.unwrap_or_default(),
        headline: line(input.headline, SHORT, "headline")?,
        summary: paragraph(input.summary, LONG, "summary")?,
        email: email(input.email, "email")?,
        phone: phone(input.phone, "phone")?,
        city: line(input.city, SHORT, "city")?,
        region: line(input.region, SHORT, "region")?,
        country_code,
        links: ProfileLinks {
            linkedin: http_url(input.links.linkedin, "links.linkedin")?,
            github: http_url(input.links.github, "links.github")?,
            portfolio: http_url(input.links.portfolio, "links.portfolio")?,
            website: http_url(input.links.website, "links.website")?,
        },
        seniority: optional_choice(input.seniority, SENIORITIES, "seniority")?,
        free_context: paragraph(input.free_context, FREE_CONTEXT, "freeContext")?,
        visibility: PersonalVisibility {
            contact: visibility(visibility_input.contact, "visibility.contact")?,
            location: visibility(visibility_input.location, "visibility.location")?,
            links: visibility(visibility_input.links, "visibility.links")?,
            summary: visibility(visibility_input.summary, "visibility.summary")?,
            free_context: visibility(visibility_input.free_context, "visibility.freeContext")?,
        },
    })
}

pub fn validate_preferences(input: JobPreferences) -> Result<JobPreferences> {
    const MAX_SALARY: i64 = 1_000_000_000_000;
    for (value, field) in [
        (input.salary_min, "salaryMin"),
        (input.salary_max, "salaryMax"),
    ] {
        if matches!(value, Some(value) if !(0..=MAX_SALARY).contains(&value)) {
            return fail(field, "Informe um valor salarial válido.");
        }
    }
    if let (Some(min), Some(max)) = (input.salary_min, input.salary_max) {
        if min > max {
            return fail("salaryMax", "O máximo não pode ser menor que o mínimo.");
        }
    }
    let has_salary = input.salary_min.is_some() || input.salary_max.is_some();
    let (salary_currency, salary_period) = if has_salary {
        let currency = match line(input.salary_currency, 3, "salaryCurrency")? {
            Some(code) if code.len() == 3 && code.chars().all(|c| c.is_ascii_alphabetic()) => {
                code.to_ascii_uppercase()
            }
            _ => {
                return fail(
                    "salaryCurrency",
                    "Informe a moeda com três letras (ex.: BRL).",
                )
            }
        };
        let period = match optional_choice(input.salary_period, SALARY_PERIODS, "salaryPeriod")? {
            Some(period) => period,
            None => return fail("salaryPeriod", "Informe o período da faixa salarial."),
        };
        (Some(currency), Some(period))
    } else {
        (None, None)
    };
    Ok(JobPreferences {
        workplaces: choice_list(input.workplaces, WORKPLACES, "workplaces")?,
        seniorities: choice_list(input.seniorities, SENIORITIES, "seniorities")?,
        regions: text_list(input.regions, 10, SHORT, "regions")?,
        remote_brazil: input.remote_brazil,
        contract_types: choice_list(input.contract_types, CONTRACT_TYPES, "contractTypes")?,
        salary_min: input.salary_min,
        salary_max: input.salary_max,
        salary_currency,
        salary_period,
        exclusions: text_list(input.exclusions, 30, SHORT, "exclusions")?,
    })
}

pub fn validate_section(section: ProfileSection) -> Result<ProfileSection> {
    Ok(match section {
        ProfileSection::Directions(items) => {
            ensure_max(&items, MAX_DIRECTIONS, "directions")?;
            ensure_unique_ids(items.iter().map(|item| item.id), "directions")?;
            ProfileSection::Directions(
                items
                    .into_iter()
                    .enumerate()
                    .map(|(index, item)| validate_direction(item, &format!("directions[{index}]")))
                    .collect::<Result<_>>()?,
            )
        }
        ProfileSection::Experiences(items) => {
            ensure_max(&items, MAX_EXPERIENCES, "experiences")?;
            ensure_unique_ids(items.iter().map(|item| item.id), "experiences")?;
            ProfileSection::Experiences(
                items
                    .into_iter()
                    .enumerate()
                    .map(|(index, item)| {
                        validate_experience(item, &format!("experiences[{index}]"))
                    })
                    .collect::<Result<_>>()?,
            )
        }
        ProfileSection::Projects(items) => {
            ensure_max(&items, MAX_PROJECTS, "projects")?;
            ensure_unique_ids(items.iter().map(|item| item.id), "projects")?;
            ProfileSection::Projects(
                items
                    .into_iter()
                    .enumerate()
                    .map(|(index, item)| validate_project(item, &format!("projects[{index}]")))
                    .collect::<Result<_>>()?,
            )
        }
        ProfileSection::Educations(items) => {
            ensure_max(&items, MAX_EDUCATIONS, "educations")?;
            ensure_unique_ids(items.iter().map(|item| item.id), "educations")?;
            ProfileSection::Educations(
                items
                    .into_iter()
                    .enumerate()
                    .map(|(index, item)| validate_education(item, &format!("educations[{index}]")))
                    .collect::<Result<_>>()?,
            )
        }
        ProfileSection::Certifications(items) => {
            ensure_max(&items, MAX_CERTIFICATIONS, "certifications")?;
            ensure_unique_ids(items.iter().map(|item| item.id), "certifications")?;
            ProfileSection::Certifications(
                items
                    .into_iter()
                    .enumerate()
                    .map(|(index, item)| {
                        validate_certification(item, &format!("certifications[{index}]"))
                    })
                    .collect::<Result<_>>()?,
            )
        }
        ProfileSection::Languages(items) => {
            ensure_max(&items, MAX_LANGUAGES, "languages")?;
            let items = items
                .into_iter()
                .enumerate()
                .map(|(index, item)| validate_language(item, &format!("languages[{index}]")))
                .collect::<Result<Vec<_>>>()?;
            ensure_unique_keys(
                items.iter().map(|item| item.language.as_str()),
                "languages",
                "language",
                "Idioma repetido.",
            )?;
            ProfileSection::Languages(items)
        }
        ProfileSection::Skills(items) => {
            ensure_max(&items, MAX_SKILLS, "skills")?;
            let items = items
                .into_iter()
                .enumerate()
                .map(|(index, item)| validate_skill(item, &format!("skills[{index}]")))
                .collect::<Result<Vec<_>>>()?;
            ensure_unique_keys(
                items.iter().map(|item| item.name.as_str()),
                "skills",
                "name",
                "Competência repetida.",
            )?;
            ProfileSection::Skills(items)
        }
    })
}

fn ensure_unique_keys<'a>(
    values: impl Iterator<Item = &'a str>,
    section: &str,
    field: &str,
    message: &str,
) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    for (index, value) in values.enumerate() {
        if !seen.insert(normalize_key(value)) {
            return fail(format!("{section}[{index}].{field}"), message);
        }
    }
    Ok(())
}

fn validate_direction(item: CareerDirection, field: &str) -> Result<CareerDirection> {
    ensure_positive_id(item.id, &format!("{field}.id"))?;
    let priority = if item.priority == 0 { 3 } else { item.priority };
    if !(1..=5).contains(&priority) {
        return fail(format!("{field}.priority"), "Use prioridade de 1 a 5.");
    }
    // Lista única de cargos-alvo (antes um por direcionamento).
    let roles = text_list(item.roles, 60, SHORT, &format!("{field}.roles"))?;
    if roles.is_empty() {
        return fail(format!("{field}.roles"), "Informe ao menos um cargo-alvo.");
    }
    Ok(CareerDirection {
        id: item.id,
        name: required_line(
            item.name,
            SHORT,
            &format!("{field}.name"),
            "o nome do direcionamento",
        )?,
        objective: paragraph(item.objective, LONG, &format!("{field}.objective"))?,
        priority,
        roles,
        focus_skills: text_list(
            item.focus_skills,
            30,
            SHORT,
            &format!("{field}.focusSkills"),
        )?,
    })
}

fn validate_experience(item: Experience, field: &str) -> Result<Experience> {
    ensure_positive_id(item.id, &format!("{field}.id"))?;
    let start_date = required_month(item.start_date, &format!("{field}.startDate"), "o início")?;
    let end_date = month(item.end_date, &format!("{field}.endDate"))?;
    if item.is_current && end_date.is_some() {
        return fail(
            format!("{field}.endDate"),
            "Experiência atual não tem data final.",
        );
    }
    if !item.is_current && end_date.is_none() {
        return fail(
            format!("{field}.endDate"),
            "Informe a data final ou marque como experiência atual.",
        );
    }
    date_order(
        Some(&start_date),
        end_date.as_ref(),
        &format!("{field}.endDate"),
    )?;
    let achievements = text_list(
        item.achievements,
        20,
        MEDIUM,
        &format!("{field}.achievements"),
    )?;
    let description = paragraph(
        merge_achievements(item.description, &achievements),
        EXPERIENCE_DESCRIPTION,
        &format!("{field}.description"),
    )?;
    Ok(Experience {
        id: item.id,
        company: required_line(
            item.company,
            SHORT,
            &format!("{field}.company"),
            "a empresa",
        )?,
        role: required_line(item.role, SHORT, &format!("{field}.role"), "o cargo")?,
        employment_type: optional_choice(
            item.employment_type,
            CONTRACT_TYPES,
            &format!("{field}.employmentType"),
        )?,
        location: line(item.location, SHORT, &format!("{field}.location"))?,
        start_date,
        end_date,
        is_current: item.is_current,
        description,
        // "Conquistas" saiu da tela: vêm para a descrição, uma por linha
        // (ex.: backup ou JSON antigo). A coluna antiga continua existindo.
        achievements: Vec::new(),
        stacks: text_list(item.stacks, 40, 60, &format!("{field}.stacks"))?,
        visibility: visibility(item.visibility, &format!("{field}.visibility"))?,
    })
}

fn validate_project(item: Project, field: &str) -> Result<Project> {
    ensure_positive_id(item.id, &format!("{field}.id"))?;
    let start_date = month(item.start_date, &format!("{field}.startDate"))?;
    let end_date = month(item.end_date, &format!("{field}.endDate"))?;
    date_order(
        start_date.as_ref(),
        end_date.as_ref(),
        &format!("{field}.endDate"),
    )?;
    let kind = if item.kind.trim().is_empty() {
        "personal".to_owned()
    } else {
        choice(item.kind, PROJECT_KINDS, &format!("{field}.kind"))?
    };
    Ok(Project {
        id: item.id,
        name: required_line(
            item.name,
            SHORT,
            &format!("{field}.name"),
            "o nome do projeto",
        )?,
        kind,
        description: paragraph(item.description, LONG, &format!("{field}.description"))?,
        features: text_list(item.features, 20, MEDIUM, &format!("{field}.features"))?,
        repo_url: http_url(item.repo_url, &format!("{field}.repoUrl"))?,
        demo_url: http_url(item.demo_url, &format!("{field}.demoUrl"))?,
        start_date,
        end_date,
        stacks: text_list(item.stacks, 40, 60, &format!("{field}.stacks"))?,
        visibility: visibility(item.visibility, &format!("{field}.visibility"))?,
    })
}

fn validate_education(item: Education, field: &str) -> Result<Education> {
    ensure_positive_id(item.id, &format!("{field}.id"))?;
    let start_date = month_or_year(item.start_date, &format!("{field}.startDate"))?;
    let end_date = month_or_year(item.end_date, &format!("{field}.endDate"))?;
    date_order(
        start_date.as_ref(),
        end_date.as_ref(),
        &format!("{field}.endDate"),
    )?;
    if matches!(item.workload_hours, Some(hours) if !(1..=20_000).contains(&hours)) {
        return fail(
            format!("{field}.workloadHours"),
            "Informe uma carga horária válida.",
        );
    }
    Ok(Education {
        id: item.id,
        kind: choice(item.kind, EDUCATION_KINDS, &format!("{field}.kind"))?,
        institution: required_line(
            item.institution,
            SHORT,
            &format!("{field}.institution"),
            "a instituição",
        )?,
        course: required_line(item.course, SHORT, &format!("{field}.course"), "o curso")?,
        status: choice(item.status, EDUCATION_STATUSES, &format!("{field}.status"))?,
        start_date,
        end_date,
        workload_hours: item.workload_hours,
        visibility: visibility(item.visibility, &format!("{field}.visibility"))?,
    })
}

fn validate_certification(item: Certification, field: &str) -> Result<Certification> {
    ensure_positive_id(item.id, &format!("{field}.id"))?;
    let issued_at = month_or_year(item.issued_at, &format!("{field}.issuedAt"))?;
    let expires_at = month_or_year(item.expires_at, &format!("{field}.expiresAt"))?;
    date_order(
        issued_at.as_ref(),
        expires_at.as_ref(),
        &format!("{field}.expiresAt"),
    )?;
    Ok(Certification {
        id: item.id,
        title: required_line(item.title, SHORT, &format!("{field}.title"), "o título")?,
        issuer: line(item.issuer, SHORT, &format!("{field}.issuer"))?,
        issued_at,
        expires_at,
        credential_url: http_url(item.credential_url, &format!("{field}.credentialUrl"))?,
        visibility: visibility(item.visibility, &format!("{field}.visibility"))?,
    })
}

fn validate_language(item: Language, field: &str) -> Result<Language> {
    ensure_positive_id(item.id, &format!("{field}.id"))?;
    Ok(Language {
        id: item.id,
        language: required_line(item.language, 60, &format!("{field}.language"), "o idioma")?,
        level: choice(item.level, LANGUAGE_LEVELS, &format!("{field}.level"))?,
        visibility: visibility(item.visibility, &format!("{field}.visibility"))?,
    })
}

fn validate_skill(item: Skill, field: &str) -> Result<Skill> {
    ensure_positive_id(item.id, &format!("{field}.id"))?;
    let years_experience = match item.years_experience {
        Some(years) if years.is_finite() && (0.0..=60.0).contains(&years) => {
            Some((years * 10.0).round() / 10.0)
        }
        Some(_) => {
            return fail(
                format!("{field}.yearsExperience"),
                "Informe anos de experiência entre 0 e 60.",
            )
        }
        None => None,
    };
    ensure_max(
        &item.evidence,
        MAX_EVIDENCE_PER_SKILL,
        &format!("{field}.evidence"),
    )?;
    let mut evidence = Vec::with_capacity(item.evidence.len());
    for (index, entry) in item.evidence.into_iter().enumerate() {
        let entry_field = format!("{field}.evidence[{index}]");
        ensure_positive_id(entry.experience_id, &format!("{entry_field}.experienceId"))?;
        ensure_positive_id(entry.project_id, &format!("{entry_field}.projectId"))?;
        if entry.experience_id.is_some() && entry.project_id.is_some() {
            return fail(
                entry_field,
                "Vincule a evidência a uma experiência ou a um projeto, não aos dois.",
            );
        }
        let description = paragraph(
            entry.description,
            MEDIUM,
            &format!("{entry_field}.description"),
        )?;
        if entry.experience_id.is_none() && entry.project_id.is_none() && description.is_none() {
            return fail(
                entry_field,
                "Descreva a evidência ou vincule uma experiência/projeto.",
            );
        }
        evidence.push(SkillEvidence {
            experience_id: entry.experience_id,
            project_id: entry.project_id,
            description,
        });
    }
    Ok(Skill {
        id: item.id,
        name: required_line(
            item.name,
            60,
            &format!("{field}.name"),
            "o nome da competência",
        )?,
        category: optional_choice(
            item.category,
            SKILL_CATEGORIES,
            &format!("{field}.category"),
        )?,
        level: optional_choice(item.level, SKILL_LEVELS, &format!("{field}.level"))?,
        years_experience,
        context: paragraph(item.context, MEDIUM, &format!("{field}.context"))?,
        visibility: visibility(item.visibility, &format!("{field}.visibility"))?,
        evidence,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn experience() -> Experience {
        Experience {
            company: "  Empresa   Exemplo ".into(),
            role: "Desenvolvedor".into(),
            start_date: "2022-03".into(),
            end_date: Some("2023-01".into()),
            stacks: vec!["React".into(), " react ".into(), "Rust".into()],
            ..Experience::default()
        }
    }

    #[test]
    fn basics_are_normalized_and_contact_defaults_to_no_ai() {
        let basics = validate_basics(ProfileBasics {
            full_name: "  Pessoa   Teste ".into(),
            email: Some(" pessoa@example.com ".into()),
            phone: Some("+55 (48) 99999-0000".into()),
            country_code: Some("br".into()),
            links: ProfileLinks {
                github: Some("https://github.com/exemplo".into()),
                ..ProfileLinks::default()
            },
            headline: Some("   ".into()),
            ..ProfileBasics::default()
        })
        .expect("valid basics");
        assert_eq!(basics.full_name, "Pessoa Teste");
        assert_eq!(basics.email.as_deref(), Some("pessoa@example.com"));
        assert_eq!(basics.country_code.as_deref(), Some("BR"));
        assert_eq!(basics.headline, None);
        assert_eq!(basics.visibility.contact, "no_ai");
    }

    #[test]
    fn basics_reject_invalid_contact_and_links() {
        let invalid_email = validate_basics(ProfileBasics {
            email: Some("sem-arroba".into()),
            ..ProfileBasics::default()
        });
        assert_eq!(invalid_email.unwrap_err().field, "email");
        let credential_link = validate_basics(ProfileBasics {
            links: ProfileLinks {
                portfolio: Some("https://user:pass@example.com".into()),
                ..ProfileLinks::default()
            },
            ..ProfileBasics::default()
        });
        assert_eq!(credential_link.unwrap_err().field, "links.portfolio");
        let script_link = validate_basics(ProfileBasics {
            links: ProfileLinks {
                website: Some("javascript:alert(1)".into()),
                ..ProfileLinks::default()
            },
            ..ProfileBasics::default()
        });
        assert_eq!(script_link.unwrap_err().field, "links.website");
        let phone = validate_basics(ProfileBasics {
            phone: Some("12ab".into()),
            ..ProfileBasics::default()
        });
        assert_eq!(phone.unwrap_err().field, "phone");
    }

    #[test]
    fn experience_dates_and_current_flag_are_consistent() {
        let ok = validate_section(ProfileSection::Experiences(vec![experience()])).expect("valid");
        let ProfileSection::Experiences(items) = ok else {
            panic!("unexpected section")
        };
        assert_eq!(items[0].company, "Empresa Exemplo");
        assert_eq!(items[0].stacks, vec!["React", "Rust"]);
        assert_eq!(items[0].visibility, "visible");

        let reversed = Experience {
            start_date: "2023-05".into(),
            end_date: Some("2023-01".into()),
            ..experience()
        };
        let error = validate_section(ProfileSection::Experiences(vec![reversed])).unwrap_err();
        assert_eq!(error.field, "experiences[0].endDate");

        let current_with_end = Experience {
            is_current: true,
            ..experience()
        };
        assert!(validate_section(ProfileSection::Experiences(vec![current_with_end])).is_err());

        let finished_without_end = Experience {
            end_date: None,
            ..experience()
        };
        assert!(validate_section(ProfileSection::Experiences(vec![finished_without_end])).is_err());

        let bad_month = Experience {
            start_date: "2023-13".into(),
            ..experience()
        };
        assert_eq!(
            validate_section(ProfileSection::Experiences(vec![bad_month]))
                .unwrap_err()
                .field,
            "experiences[0].startDate"
        );
    }

    #[test]
    fn duplicated_ids_skills_and_languages_are_rejected() {
        let duplicated = validate_section(ProfileSection::Experiences(vec![
            Experience {
                id: Some(1),
                ..experience()
            },
            Experience {
                id: Some(1),
                ..experience()
            },
        ]));
        assert!(duplicated.is_err());

        let skills = validate_section(ProfileSection::Skills(vec![
            Skill {
                name: "TypeScript".into(),
                ..Skill::default()
            },
            Skill {
                name: " typescript ".into(),
                ..Skill::default()
            },
        ]));
        assert_eq!(skills.unwrap_err().field, "skills[1].name");

        let languages = validate_section(ProfileSection::Languages(vec![
            Language {
                language: "Inglês".into(),
                level: "advanced".into(),
                ..Language::default()
            },
            Language {
                language: "inglês".into(),
                level: "basic".into(),
                ..Language::default()
            },
        ]));
        assert!(languages.is_err());
    }

    #[test]
    fn skill_evidence_requires_single_reference_or_description() {
        let both = Skill {
            name: "Rust".into(),
            evidence: vec![SkillEvidence {
                experience_id: Some(1),
                project_id: Some(2),
                description: None,
            }],
            ..Skill::default()
        };
        assert!(validate_section(ProfileSection::Skills(vec![both])).is_err());
        let empty = Skill {
            name: "Rust".into(),
            evidence: vec![SkillEvidence::default()],
            ..Skill::default()
        };
        assert!(validate_section(ProfileSection::Skills(vec![empty])).is_err());
        let years = Skill {
            name: "Rust".into(),
            years_experience: Some(2.345),
            ..Skill::default()
        };
        let ProfileSection::Skills(items) =
            validate_section(ProfileSection::Skills(vec![years])).expect("valid")
        else {
            panic!("unexpected section")
        };
        assert_eq!(items[0].years_experience, Some(2.3));
        let negative = Skill {
            name: "Rust".into(),
            years_experience: Some(-1.0),
            ..Skill::default()
        };
        assert!(validate_section(ProfileSection::Skills(vec![negative])).is_err());
    }

    #[test]
    fn preferences_require_complete_salary_range() {
        let ok = validate_preferences(JobPreferences {
            workplaces: vec!["remote".into(), "REMOTE".into(), "hybrid".into()],
            salary_min: Some(800_000),
            salary_max: Some(1_200_000),
            salary_currency: Some("brl".into()),
            salary_period: Some("month".into()),
            ..JobPreferences::default()
        })
        .expect("valid preferences");
        assert_eq!(ok.workplaces, vec!["remote", "hybrid"]);
        assert_eq!(ok.salary_currency.as_deref(), Some("BRL"));

        let inverted = validate_preferences(JobPreferences {
            salary_min: Some(2),
            salary_max: Some(1),
            salary_currency: Some("BRL".into()),
            salary_period: Some("month".into()),
            ..JobPreferences::default()
        });
        assert_eq!(inverted.unwrap_err().field, "salaryMax");
        let no_currency = validate_preferences(JobPreferences {
            salary_min: Some(1),
            ..JobPreferences::default()
        });
        assert_eq!(no_currency.unwrap_err().field, "salaryCurrency");
        let unknown_workplace = validate_preferences(JobPreferences {
            workplaces: vec!["moon".into()],
            ..JobPreferences::default()
        });
        assert!(unknown_workplace.is_err());
        let no_salary = validate_preferences(JobPreferences {
            salary_currency: Some("BRL".into()),
            ..JobPreferences::default()
        })
        .expect("currency ignored without values");
        assert_eq!(no_salary.salary_currency, None);
    }

    #[test]
    fn directions_need_roles_and_valid_priority() {
        let missing_roles = validate_section(ProfileSection::Directions(vec![CareerDirection {
            name: "Full Stack".into(),
            ..CareerDirection::default()
        }]));
        assert_eq!(missing_roles.unwrap_err().field, "directions[0].roles");
        let ok = validate_section(ProfileSection::Directions(vec![CareerDirection {
            name: "Full Stack".into(),
            roles: vec!["Desenvolvedor Full Stack".into()],
            ..CareerDirection::default()
        }]))
        .expect("valid");
        let ProfileSection::Directions(items) = ok else {
            panic!("unexpected section")
        };
        assert_eq!(items[0].priority, 3);
    }

    #[test]
    fn control_characters_are_rejected() {
        let error = validate_basics(ProfileBasics {
            full_name: "Nome\u{0007}".into(),
            ..ProfileBasics::default()
        });
        assert_eq!(error.unwrap_err().field, "fullName");
    }

    #[test]
    fn section_payload_uses_tagged_contract() {
        let section: ProfileSection = serde_json::from_str(
            r#"{"kind":"languages","items":[{"language":"Inglês","level":"advanced","visibility":"no_ai"}]}"#,
        )
        .expect("deserialize");
        assert!(
            matches!(section, ProfileSection::Languages(ref items) if items[0].visibility == "no_ai")
        );
    }
}
