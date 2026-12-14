//! Comandos IPC de importação. Só leem e devolvem uma proposta; nada é
//! gravado no perfil sem revisão e salvamento explícito na tela.

use std::time::Duration;

use tauri::ipc::{InvokeBody, Request};

use super::commands::ProfileError;
use super::github_import::{fetch_github_proposal, GithubImportError};
use super::import_types::ImportProposal;
use super::resume_heuristics::propose_from_text;
use super::resume_text::{extract_text, ResumeKind, ResumeTextError, MAX_FILE_BYTES};
use crate::http_client::{SafeHttpClient, GITHUB_API_HOST};

const PARSE_TIMEOUT: Duration = Duration::from_secs(15);
const GITHUB_TIMEOUT: Duration = Duration::from_secs(45);
pub const RESUME_KIND_HEADER: &str = "x-resume-kind";

fn resume_error(error: ResumeTextError) -> ProfileError {
    let message = match error {
        ResumeTextError::InvalidSize => {
            format!(
                "Envie um arquivo de até {} MB.",
                MAX_FILE_BYTES / (1024 * 1024)
            )
        }
        ResumeTextError::WrongFormat => {
            "O arquivo não é um PDF ou DOCX válido para o tipo escolhido.".into()
        }
        ResumeTextError::Encrypted => "Documentos protegidos por senha não são suportados.".into(),
        ResumeTextError::Malformed => {
            "Não foi possível ler o documento com segurança (malformado ou acima dos limites)."
                .into()
        }
        ResumeTextError::NoText => {
            "Nenhum texto encontrado. PDFs digitalizados (imagem) exigem preenchimento manual."
                .into()
        }
    };
    ProfileError::new("import_failed", message, false)
}

/// Recebe os bytes do arquivo como corpo binário do IPC e o tipo no
/// cabeçalho `x-resume-kind` (`pdf` ou `docx`). O frontend nunca acessa o
/// filesystem: o usuário escolhe o arquivo no seletor do WebView.
#[tauri::command]
pub async fn parse_resume_import(request: Request<'_>) -> Result<ImportProposal, ProfileError> {
    let kind = request
        .headers()
        .get(RESUME_KIND_HEADER)
        .and_then(|value| value.to_str().ok())
        .and_then(ResumeKind::parse)
        .ok_or_else(|| {
            ProfileError::new("invalid_input", "Tipo de arquivo não suportado.", false)
        })?;
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(ProfileError::new(
            "invalid_input",
            "Conteúdo do arquivo ausente.",
            false,
        ));
    };
    if bytes.is_empty() || bytes.len() > MAX_FILE_BYTES {
        return Err(resume_error(ResumeTextError::InvalidSize));
    }
    let bytes = bytes.clone();
    let task = tokio::task::spawn_blocking(move || {
        extract_text(kind, &bytes).map(|extracted| {
            propose_from_text(
                &extracted.text,
                extracted.title_hint.as_deref(),
                extracted.warnings,
            )
        })
    });
    match tokio::time::timeout(PARSE_TIMEOUT, task).await {
        Ok(Ok(Ok(proposal))) => Ok(proposal),
        Ok(Ok(Err(error))) => Err(resume_error(error)),
        Ok(Err(_)) => Err(resume_error(ResumeTextError::Malformed)),
        Err(_) => Err(ProfileError::new(
            "import_timeout",
            "A leitura do documento excedeu o tempo limite.",
            true,
        )),
    }
}

#[tauri::command]
pub async fn fetch_github_import(login: String) -> Result<ImportProposal, ProfileError> {
    let work = async {
        let client = SafeHttpClient::for_api_host(GITHUB_API_HOST)
            .await
            .map_err(|_| GithubImportError::Network)?;
        fetch_github_proposal(&client, &login).await
    };
    let result = tokio::time::timeout(GITHUB_TIMEOUT, work)
        .await
        .unwrap_or(Err(GithubImportError::Network));
    result.map_err(|error| match error {
        GithubImportError::InvalidLogin => ProfileError::new(
            "invalid_input",
            "Informe um usuário do GitHub válido (ex.: seu-usuario).",
            false,
        ),
        GithubImportError::NotFound => {
            ProfileError::new("not_found", "Usuário do GitHub não encontrado.", false)
        }
        GithubImportError::RateLimited => ProfileError::new(
            "rate_limited",
            "Limite da API pública do GitHub atingido. Tente novamente mais tarde.",
            true,
        ),
        GithubImportError::UnexpectedResponse => ProfileError::new(
            "import_failed",
            "O GitHub respondeu em formato inesperado.",
            true,
        ),
        GithubImportError::Network => ProfileError::new(
            "network_unavailable",
            "Não foi possível consultar o GitHub. Verifique a conexão.",
            true,
        ),
    })
}
