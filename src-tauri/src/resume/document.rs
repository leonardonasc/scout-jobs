//! Conteúdo de um currículo: o que a pessoa revisa, edita e exporta. A mesma
//! estrutura alimenta a pré-visualização e o PDF.

use serde::{Deserialize, Serialize};

/// Tamanho de fonte padrão e mínimo (pontos): não reduzir até ficar ilegível.
pub const DEFAULT_FONT_SIZE: f32 = 10.5;
pub const MIN_FONT_SIZE: f32 = 9.5;
pub const MAX_FONT_SIZE: f32 = 12.0;

const MAX_LINE: usize = 400;
const MAX_SUMMARY: usize = 1_200;
const MAX_ITEMS: usize = 40;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumeLink {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumeExperience {
    /// Registro de origem no perfil (`None` só em item criado à mão).
    pub experience_id: Option<i64>,
    pub role: String,
    pub company: String,
    pub location: Option<String>,
    pub period: String,
    pub highlights: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumeProject {
    pub project_id: Option<i64>,
    pub name: String,
    pub url: Option<String>,
    pub description: String,
    pub stacks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumeDocument {
    /// "pt" ou "en": títulos de seção e formato de datas.
    pub language: String,
    pub name: String,
    pub title: String,
    /// E-mail, telefone e local já formatados.
    pub contact: Vec<String>,
    pub links: Vec<ResumeLink>,
    pub summary: String,
    pub skills: Vec<String>,
    pub experiences: Vec<ResumeExperience>,
    pub projects: Vec<ResumeProject>,
    pub educations: Vec<String>,
    pub certifications: Vec<String>,
    pub languages: Vec<String>,
    pub font_size: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{field}: {message}")]
pub struct DocumentError {
    pub field: String,
    pub message: String,
}

fn invalid(field: impl Into<String>, message: &str) -> DocumentError {
    DocumentError {
        field: field.into(),
        message: message.into(),
    }
}

fn clean(value: &str, field: &str, max: usize) -> Result<String, DocumentError> {
    if value
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(invalid(field, "Contém caracteres de controle."));
    }
    let value = value.trim();
    if value.chars().count() > max {
        return Err(invalid(field, "Texto longo demais."));
    }
    Ok(value.to_string())
}

fn clean_list(values: &[String], field: &str) -> Result<Vec<String>, DocumentError> {
    if values.len() > MAX_ITEMS {
        return Err(invalid(field, "Itens demais."));
    }
    values
        .iter()
        .enumerate()
        .map(|(index, value)| clean(value, &format!("{field}[{index}]"), MAX_LINE))
        .filter(|value| !matches!(value, Ok(text) if text.is_empty()))
        .collect()
}

fn clean_url(value: &str, field: &str) -> Result<String, DocumentError> {
    let value = clean(value, field, 300)?;
    let lower = value.to_ascii_lowercase();
    if !(lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("mailto:"))
    {
        return Err(invalid(
            field,
            "Link precisa começar com https://, http:// ou mailto:.",
        ));
    }
    Ok(value)
}

impl ResumeDocument {
    /// Normaliza e valida um documento vindo da tela (edição manual).
    pub fn validated(self) -> Result<Self, DocumentError> {
        let language = match self.language.as_str() {
            "pt" | "en" => self.language,
            _ => return Err(invalid("language", "Idioma inválido.")),
        };
        if !self.font_size.is_finite() || !(MIN_FONT_SIZE..=MAX_FONT_SIZE).contains(&self.font_size)
        {
            return Err(invalid(
                "fontSize",
                "Tamanho de fonte fora do limite legível.",
            ));
        }
        let name = clean(&self.name, "name", 120)?;
        if name.is_empty() {
            return Err(invalid("name", "Informe o nome."));
        }
        let links = self
            .links
            .iter()
            .take(MAX_ITEMS)
            .enumerate()
            .map(|(index, link)| {
                Ok(ResumeLink {
                    label: clean(&link.label, &format!("links[{index}].label"), 80)?,
                    url: clean_url(&link.url, &format!("links[{index}].url"))?,
                })
            })
            .collect::<Result<Vec<_>, DocumentError>>()?;
        if self.experiences.len() > MAX_ITEMS || self.projects.len() > MAX_ITEMS {
            return Err(invalid("experiences", "Itens demais."));
        }
        let experiences = self
            .experiences
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let field = format!("experiences[{index}]");
                Ok(ResumeExperience {
                    experience_id: item.experience_id,
                    role: clean(&item.role, &format!("{field}.role"), 160)?,
                    company: clean(&item.company, &format!("{field}.company"), 160)?,
                    location: item
                        .location
                        .as_deref()
                        .map(|value| clean(value, &format!("{field}.location"), 120))
                        .transpose()?
                        .filter(|value| !value.is_empty()),
                    period: clean(&item.period, &format!("{field}.period"), 80)?,
                    highlights: clean_list(&item.highlights, &format!("{field}.highlights"))?,
                })
            })
            .collect::<Result<Vec<_>, DocumentError>>()?;
        let projects = self
            .projects
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let field = format!("projects[{index}]");
                Ok(ResumeProject {
                    project_id: item.project_id,
                    name: clean(&item.name, &format!("{field}.name"), 160)?,
                    url: item
                        .url
                        .as_deref()
                        .filter(|value| !value.trim().is_empty())
                        .map(|value| clean_url(value, &format!("{field}.url")))
                        .transpose()?,
                    description: clean(
                        &item.description,
                        &format!("{field}.description"),
                        MAX_LINE,
                    )?,
                    stacks: clean_list(&item.stacks, &format!("{field}.stacks"))?,
                })
            })
            .collect::<Result<Vec<_>, DocumentError>>()?;
        Ok(Self {
            language,
            name,
            title: clean(&self.title, "title", 160)?,
            contact: clean_list(&self.contact, "contact")?,
            links,
            summary: clean(&self.summary, "summary", MAX_SUMMARY)?,
            skills: clean_list(&self.skills, "skills")?,
            experiences,
            projects,
            educations: clean_list(&self.educations, "educations")?,
            certifications: clean_list(&self.certifications, "certifications")?,
            languages: clean_list(&self.languages, "languages")?,
            font_size: self.font_size,
        })
    }
}
