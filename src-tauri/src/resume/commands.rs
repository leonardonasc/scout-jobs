//! IPC do currículo por vaga: gerar rascunho (template ou IA local), prévia,
//! salvar versão revisada e exportar PDF por diálogo nativo.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use super::ai::{self, Ollama, Outcome};
use super::build::{build, detect_language, Built};
use super::document::ResumeDocument;
use super::render::{self, RenderError};
use super::store::{self, JobRecord, NewVersion, VersionSummary};
use crate::app_state::AppState;
use crate::profile::repository::load_profile;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumeError {
    code: &'static str,
    message: String,
    retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    field: Option<String>,
}

impl ResumeError {
    pub fn new(code: &'static str, message: impl Into<String>, retryable: bool) -> Self {
        error(code, message, retryable)
    }
}

fn error(code: &'static str, message: impl Into<String>, retryable: bool) -> ResumeError {
    ResumeError {
        code,
        message: message.into(),
        retryable,
        field: None,
    }
}

fn database_error() -> ResumeError {
    error(
        "database_error",
        "Não foi possível concluir a operação no banco local.",
        true,
    )
}

impl From<store::StoreError> for ResumeError {
    fn from(_: store::StoreError) -> Self {
        database_error()
    }
}

impl From<RenderError> for ResumeError {
    fn from(value: RenderError) -> Self {
        error("render_error", value.to_string(), false)
    }
}

impl From<super::document::DocumentError> for ResumeError {
    fn from(value: super::document::DocumentError) -> Self {
        ResumeError {
            code: "invalid_input",
            message: value.message,
            retryable: false,
            field: Some(value.field),
        }
    }
}

pub(crate) fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

async fn job(state: &AppState, public_id: &str) -> Result<JobRecord, ResumeError> {
    let public_id = public_id.trim();
    if public_id.is_empty() || public_id.len() > 64 {
        return Err(error("invalid_input", "Vaga inválida.", false));
    }
    store::load_job(&state.database, public_id)
        .await?
        .ok_or_else(|| error("not_found", "Vaga não encontrada.", false))
}

/// Renderização é CPU: fora do executor assíncrono.
async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, RenderError> + Send + 'static,
) -> Result<T, ResumeError> {
    tokio::task::spawn_blocking(task)
        .await
        .map_err(|_| error("render_error", "O PDF não pôde ser gerado.", true))?
        .map_err(Into::into)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStatus {
    pub available: bool,
    pub models: Vec<String>,
}

/// Detecta o Ollama local e os modelos instalados. Sem Ollama, o template
/// continua funcionando.
#[tauri::command]
pub async fn resume_ai_status() -> Result<AiStatus, ResumeError> {
    let Ok(ollama) = Ollama::local() else {
        return Ok(AiStatus {
            available: false,
            models: Vec::new(),
        });
    };
    Ok(match ollama.models().await {
        Ok(models) => AiStatus {
            available: true,
            models,
        },
        Err(_) => AiStatus {
            available: false,
            models: Vec::new(),
        },
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateRequest {
    pub job_id: String,
    pub language: Option<String>,
    /// Modelo do Ollama; ausente = só template.
    pub model: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub document: ResumeDocument,
    pub missing_requirements: Vec<String>,
    pub page_count: usize,
    /// O que o ajuste de uma página cortou, para revisão.
    pub trimmed: Vec<String>,
    /// Prévia em SVG, uma por página.
    pub pages: Vec<String>,
    pub generator: String,
    /// Por que a IA não foi usada, quando pedida.
    pub ai_notice: Option<String>,
    /// Idioma pedido (ou o da vaga) quando o currículo saiu em outro para não
    /// misturar idiomas; a tela explica e oferece a IA local.
    pub language_notice: Option<String>,
}

fn language_name(language: &str) -> &'static str {
    if language == "en" {
        "inglês"
    } else {
        "português"
    }
}

/// Idioma final do currículo: o pedido, se o conteúdo já está nele ou se a
/// IA vai traduzir; senão o do conteúdo, com aviso (nunca misturado).
pub fn choose_language(
    wanted: &'static str,
    content: &'static str,
    with_ai: bool,
) -> (&'static str, Option<String>) {
    if wanted == content || with_ai {
        (wanted, None)
    } else {
        (content, Some(language_notice(wanted, content, "")))
    }
}

/// Aviso quando o currículo não pôde sair no idioma pedido.
pub fn language_notice(wanted: &str, content: &str, reason: &str) -> String {
    format!(
        "O conteúdo do seu perfil está em {}; para gerar em {} é preciso a IA local para traduzir{reason}. Gerei em {} para não misturar idiomas.",
        language_name(content),
        language_name(wanted),
        language_name(content),
    )
}

pub(crate) fn valid_model(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= 200
        && model
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.:/".contains(c))
}

/// Gera um rascunho para revisão. Nunca salva nem envia nada sozinho.
#[tauri::command]
pub async fn generate_resume(
    state: State<'_, AppState>,
    request: GenerateRequest,
) -> Result<Draft, ResumeError> {
    let job = job(&state, &request.job_id).await?;
    let profile = {
        let mut connection = state
            .database
            .acquire()
            .await
            .map_err(|_| database_error())?;
        load_profile(&mut connection)
            .await
            .map_err(|_| database_error())?
    };
    if profile.basics.full_name.trim().is_empty() {
        return Err(error(
            "profile_incomplete",
            "Preencha seu nome no perfil antes de gerar o currículo.",
            false,
        ));
    }
    let language = match request.language.as_deref() {
        Some("pt") => "pt",
        Some("en") => "en",
        Some(_) => return Err(error("invalid_input", "Idioma inválido.", false)),
        None => detect_language(&format!(
            "{} {}",
            job.context.title, job.context.description
        )),
    };
    // Um idioma só para rótulos, datas e texto. O template não traduz: sem IA,
    // o currículo sai no idioma do conteúdo do perfil.
    let content_language = super::build::profile_language(&profile);
    let model = request
        .model
        .as_deref()
        .map(str::trim)
        .filter(|model| !model.is_empty());
    let (language, mut language_notice) =
        choose_language(language, content_language, model.is_some());
    let built: Built = build(&profile, &job.context, language);
    let mut generator = super::build::TEMPLATE_KEY.to_string();
    let mut ai_notice = None;
    // Se a tradução pela IA falhar, volta ao idioma do conteúdo (nunca misto).
    let fallback = |notice: &mut Option<String>, reason: &str| -> Built {
        if language == content_language {
            return build(&profile, &job.context, language);
        }
        *notice = Some(self::language_notice(language, content_language, reason));
        build(&profile, &job.context, content_language)
    };
    let built = match model {
        None => built,
        Some(model) if !valid_model(model) => {
            return Err(error("invalid_input", "Modelo inválido.", false));
        }
        Some(model) => {
            let facts = ai::facts(&profile, &job.context, &built, language);
            let outcome = match Ollama::local() {
                Ok(ollama) => {
                    let ticket = ai::begin();
                    let work = ai::tailor(&ollama, model, &facts, built.clone(), language);
                    match ai::cancellable(ticket, work).await {
                        Some(outcome) => outcome,
                        None => {
                            return Err(error("cancelled", "Geração cancelada.", false));
                        }
                    }
                }
                Err(problem) => Err(problem),
            };
            match outcome {
                Ok(Outcome::Applied(tailored)) => {
                    generator = format!("ollama:{model}");
                    *tailored
                }
                Ok(Outcome::Rejected(problems)) => {
                    let shown: Vec<String> = problems.into_iter().take(3).collect();
                    ai_notice = Some(format!(
                        "A IA local sugeriu algo que não está no seu perfil ({}); usei o modelo sem IA.",
                        shown.join("; ")
                    ));
                    fallback(
                        &mut language_notice,
                        ", e a tradução não passou na conferência",
                    )
                }
                Err(problem) => {
                    ai_notice = Some(format!("{problem} Usei o modelo sem IA."));
                    fallback(&mut language_notice, ", e ela não respondeu")
                }
            }
        }
    };
    let missing_requirements = built.missing_requirements;
    let (document, page_count, trimmed, pages) = blocking(move || {
        let (document, page_count, trimmed) = render::fit_one_page(built.document)?;
        let pages = render::svg_pages(&document)?;
        Ok((document, page_count, trimmed, pages))
    })
    .await?;
    Ok(Draft {
        document,
        missing_requirements,
        page_count,
        trimmed,
        pages,
        generator,
        ai_notice,
        language_notice,
    })
}

/// Métrica ATS do documento em edição contra a vaga.
#[tauri::command]
pub async fn analyze_resume(
    state: State<'_, AppState>,
    job_id: String,
    document: ResumeDocument,
) -> Result<super::ats::AtsReport, ResumeError> {
    let job = job(&state, &job_id).await?;
    let document = document.validated()?;
    let profile = {
        let mut connection = state
            .database
            .acquire()
            .await
            .map_err(|_| database_error())?;
        load_profile(&mut connection)
            .await
            .map_err(|_| database_error())?
    };
    let rendered = document.clone();
    let (pages, text) = blocking(move || render::pdf_and_text(&rendered)).await?;
    Ok(super::ats::analyze(
        &document,
        &job.context,
        &profile,
        pages,
        text.as_deref(),
    ))
}

/// Cancela a geração com IA em andamento (currículo ou carta).
#[tauri::command]
pub async fn cancel_ai_generation() -> Result<bool, ResumeError> {
    Ok(ai::cancel())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub page_count: usize,
    pub pages: Vec<String>,
}

/// Prévia de um documento editado à mão.
#[tauri::command]
pub async fn preview_resume(document: ResumeDocument) -> Result<Preview, ResumeError> {
    let document = document.validated()?;
    let pages = blocking(move || render::svg_pages(&document)).await?;
    Ok(Preview {
        page_count: pages.len(),
        pages,
    })
}

pub(crate) fn valid_generator(generator: &str) -> bool {
    generator == super::build::TEMPLATE_KEY
        || generator.strip_prefix("ollama:").is_some_and(valid_model)
}

/// Salva o documento revisado como nova versão (imutável), com cópia do
/// perfil e da vaga. Recusa o que não cabe em uma página.
#[tauri::command]
pub async fn save_resume_version(
    state: State<'_, AppState>,
    job_id: String,
    document: ResumeDocument,
    generator: String,
) -> Result<VersionSummary, ResumeError> {
    let job = job(&state, &job_id).await?;
    if !valid_generator(&generator) {
        return Err(error(
            "invalid_input",
            "Origem do rascunho inválida.",
            false,
        ));
    }
    let document = document.validated()?;
    let checked = document.clone();
    let page_count = blocking(move || render::page_count(&checked)).await?;
    if page_count > 1 {
        return Err(error(
            "too_long",
            format!("O currículo ocupa {page_count} páginas. Corte destaques ou itens até caber em uma."),
            false,
        ));
    }
    let _writer = state.writer.lock().await;
    Ok(store::save_version(
        &state.database,
        NewVersion {
            job: &job,
            document: &document,
            generator: &generator,
            page_count,
            now: now_millis(),
        },
    )
    .await?)
}

#[tauri::command]
pub async fn list_resume_versions(
    state: State<'_, AppState>,
    job_id: String,
) -> Result<Vec<VersionSummary>, ResumeError> {
    let job = job(&state, &job_id).await?;
    Ok(store::list_versions(&state.database, job.id).await?)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedVersion {
    pub version_no: i64,
    pub document: ResumeDocument,
    pub pages: Vec<String>,
}

#[tauri::command]
pub async fn get_resume_version(
    state: State<'_, AppState>,
    job_id: String,
    version_id: i64,
) -> Result<SavedVersion, ResumeError> {
    let job = job(&state, &job_id).await?;
    let (version_no, document) = store::version_document(&state.database, job.id, version_id)
        .await?
        .ok_or_else(|| error("not_found", "Versão não encontrada.", false))?;
    let rendered = document.clone();
    let pages = blocking(move || render::svg_pages(&rendered)).await?;
    Ok(SavedVersion {
        version_no,
        document,
        pages,
    })
}

/// Nome de arquivo seguro para o Windows.
pub fn file_name(name: &str, company: Option<&str>, version_no: i64) -> String {
    let mut base = format!("Curriculo - {}", name.trim());
    if let Some(company) = company.filter(|value| !value.trim().is_empty()) {
        base.push_str(&format!(" - {}", company.trim()));
    }
    let mut cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    cleaned = cleaned
        .chars()
        .take(120)
        .collect::<String>()
        .trim_end_matches(['.', ' '])
        .to_string();
    format!("{cleaned} v{version_no}.pdf")
}

/// Diálogo nativo de salvar, aberto pelo Rust, e gravação do arquivo.
/// Devolve o nome do arquivo e o SHA-256, ou `None` se a pessoa cancelar.
pub(crate) async fn save_with_dialog(
    app: &AppHandle,
    suggested: String,
    extension: &'static str,
    filter: &'static str,
    bytes: Vec<u8>,
) -> Result<Option<(String, String)>, ResumeError> {
    use tauri_plugin_dialog::DialogExt;

    let (sender, receiver) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter(filter, &[extension])
        .set_file_name(&suggested)
        .save_file(move |path| {
            let _ = sender.send(path);
        });
    let dialog_error = || {
        error(
            "dialog_error",
            "Não foi possível abrir a janela de salvar.",
            true,
        )
    };
    let Some(path) = receiver.await.map_err(|_| dialog_error())? else {
        return Ok(None);
    };
    let mut path = path.into_path().map_err(|_| dialog_error())?;
    if path
        .extension()
        .is_none_or(|ext| !ext.eq_ignore_ascii_case(extension))
    {
        path.set_extension(extension);
    }
    let shown = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or(suggested);
    let sha = store::sha256_hex(&bytes);
    tokio::task::spawn_blocking(move || std::fs::write(&path, &bytes))
        .await
        .map_err(|_| error("io_error", "Não foi possível salvar o arquivo.", true))?
        .map_err(|_| {
            error(
                "io_error",
                "Não foi possível salvar o arquivo nesse local.",
                true,
            )
        })?;
    Ok(Some((shown, sha)))
}

async fn export_version(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: String,
    version_id: i64,
    format: &'static str,
) -> Result<Option<String>, ResumeError> {
    let job = job(&state, &job_id).await?;
    let (version_no, document) = store::version_document(&state.database, job.id, version_id)
        .await?
        .ok_or_else(|| error("not_found", "Versão não encontrada.", false))?;
    let suggested = file_name(&document.name, job.context.company.as_deref(), version_no);
    let (suggested, filter, bytes) = if format == "docx" {
        let bytes = super::docx::docx(&document)
            .map_err(|problem| error("render_error", problem.to_string(), false))?;
        (
            suggested.replace(".pdf", ".docx"),
            "Documento do Word",
            bytes,
        )
    } else {
        (
            suggested,
            "PDF",
            blocking(move || render::pdf(&document)).await?,
        )
    };
    let Some((shown, sha)) = save_with_dialog(&app, suggested, format, filter, bytes).await? else {
        return Ok(None);
    };
    store::record_export(
        &state.database,
        version_id,
        format,
        &shown,
        &sha,
        now_millis(),
    )
    .await?;
    Ok(Some(shown))
}

/// Exporta uma versão salva em PDF para onde a pessoa escolher.
/// Devolve o nome do arquivo ou `None` se o diálogo for cancelado.
#[tauri::command]
pub async fn export_resume_pdf(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: String,
    version_id: i64,
) -> Result<Option<String>, ResumeError> {
    export_version(app, state, job_id, version_id, "pdf").await
}

/// Exporta uma versão salva em DOCX (a fonte depende do editor que abrir).
#[tauri::command]
pub async fn export_resume_docx(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: String,
    version_id: i64,
) -> Result<Option<String>, ResumeError> {
    export_version(app, state, job_id, version_id, "docx").await
}

/// Todos os currículos salvos (tela Currículos).
#[tauri::command]
pub async fn list_resumes(
    state: State<'_, AppState>,
) -> Result<Vec<store::ResumeListItem>, ResumeError> {
    Ok(store::list_resumes(&state.database).await?)
}
