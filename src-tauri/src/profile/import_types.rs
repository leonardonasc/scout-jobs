//! Proposta de importação: dados extraídos para revisão. Nunca é gravada
//! diretamente; a tela aplica itens aceitos aos rascunhos das seções e o
//! usuário salva com a revisão vigente.

use serde::Serialize;

use super::domain::{Certification, Education, Experience, Language, Project};

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BasicsProposal {
    pub full_name: Option<String>,
    pub headline: Option<String>,
    pub summary: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub city: Option<String>,
    pub region: Option<String>,
    pub linkedin: Option<String>,
    pub github: Option<String>,
    pub portfolio: Option<String>,
    pub website: Option<String>,
    /// Senioridade lida do título ou do cargo atual (palavras explícitas como
    /// "Júnior" ou "Pleno"); nunca estimada por anos de experiência.
    pub seniority: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProposal {
    /// `resume` ou `github`.
    pub source: String,
    pub basics: BasicsProposal,
    pub experiences: Vec<Experience>,
    pub projects: Vec<Project>,
    pub educations: Vec<Education>,
    pub certifications: Vec<Certification>,
    pub languages: Vec<Language>,
    pub skills: Vec<String>,
    pub warnings: Vec<String>,
    /// Trecho do texto lido, para conferência (somente currículo).
    pub text_preview: Option<String>,
}
