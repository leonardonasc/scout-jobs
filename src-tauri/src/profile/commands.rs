//! Comandos IPC do perfil: validam no backend, aplicam a escrita em transação
//! curta com a revisão esperada e devolvem o documento persistido.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use super::domain::{
    validate_basics, validate_preferences, validate_section, JobPreferences, ProfileBasics,
    ProfileDocument, ProfileSection, ValidationError,
};
use super::repository::{self, RepositoryError};
use crate::app_state::AppState;

pub const PROFILE_CHANGED_EVENT: &str = "profile:changed";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileError {
    code: &'static str,
    message: String,
    retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    field: Option<String>,
}

impl ProfileError {
    pub(super) fn new(code: &'static str, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code,
            message: message.into(),
            retryable,
            field: None,
        }
    }
}

impl From<ValidationError> for ProfileError {
    fn from(error: ValidationError) -> Self {
        Self {
            code: "invalid_input",
            message: error.message,
            retryable: false,
            field: Some(error.field),
        }
    }
}

impl From<RepositoryError> for ProfileError {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::Conflict { .. } => Self {
                code: "revision_conflict",
                message: "O perfil foi alterado depois que esta tela foi carregada. Recarregue para não sobrescrever as alterações mais recentes.".into(),
                retryable: false,
                field: None,
            },
            RepositoryError::InUse { field, message } => Self {
                code: "in_use",
                message,
                retryable: false,
                field: Some(field),
            },
            RepositoryError::UnknownReference { field, message } => Self {
                code: "invalid_reference",
                message,
                retryable: false,
                field: Some(field),
            },
            RepositoryError::Corrupt => Self {
                code: "corrupt_profile",
                message: "Os dados salvos do perfil não puderam ser lidos. Nada foi alterado.".into(),
                retryable: false,
                field: None,
            },
            RepositoryError::Database(_) => database_error(),
        }
    }
}

fn database_error() -> ProfileError {
    ProfileError {
        code: "database_error",
        message: "Não foi possível concluir a operação no banco local.".into(),
        retryable: true,
        field: None,
    }
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

fn ensure_revision(expected: i64) -> Result<(), ProfileError> {
    if expected < 0 {
        return Err(ValidationError {
            field: "expectedRevision".into(),
            message: "Revisão inválida.".into(),
        }
        .into());
    }
    Ok(())
}

#[tauri::command]
pub async fn get_profile(state: State<'_, AppState>) -> Result<ProfileDocument, ProfileError> {
    let mut conn = state
        .database
        .acquire()
        .await
        .map_err(|_| database_error())?;
    Ok(repository::load_profile(&mut conn).await?)
}

pub(crate) enum Write {
    Basics(Box<ProfileBasics>),
    Preferences(JobPreferences),
    Section(ProfileSection),
    Bundle(Box<Bundle>),
}

/// Todas as partes alteradas na tela, gravadas juntas.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Bundle {
    /// Dados pessoais da tela. No envio em lote a senioridade deles é
    /// ignorada: quem a grava é `seniority`, o seletor do topo da tela.
    pub basics: Option<ProfileBasics>,
    pub seniority: Option<SeniorityChange>,
    pub preferences: Option<JobPreferences>,
    pub sections: Vec<ProfileSection>,
}

#[derive(Debug, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct SeniorityChange {
    pub value: Option<String>,
}

fn section_order(section: &ProfileSection) -> u8 {
    match section {
        ProfileSection::Directions(_) => 0,
        ProfileSection::Experiences(_) => 1,
        ProfileSection::Projects(_) => 2,
        ProfileSection::Educations(_) => 3,
        ProfileSection::Certifications(_) => 4,
        ProfileSection::Languages(_) => 5,
        ProfileSection::Skills(_) => 6,
    }
}

/// Valida cada parte e ordena as seções; rejeita seção repetida.
pub(crate) fn validate_bundle(bundle: Bundle) -> Result<Bundle, ProfileError> {
    let basics = bundle.basics.map(validate_basics).transpose()?;
    let preferences = bundle.preferences.map(validate_preferences).transpose()?;
    let seniority = bundle
        .seniority
        .map(|change| {
            super::domain::validate_seniority(change.value).map(|value| SeniorityChange { value })
        })
        .transpose()?;
    let mut sections = bundle
        .sections
        .into_iter()
        .map(validate_section)
        .collect::<Result<Vec<_>, _>>()?;
    sections.sort_by_key(section_order);
    if sections
        .windows(2)
        .any(|pair| section_order(&pair[0]) == section_order(&pair[1]))
    {
        return Err(ValidationError {
            field: "sections".into(),
            message: "A mesma seção foi enviada duas vezes.".into(),
        }
        .into());
    }
    if basics.is_none() && preferences.is_none() && seniority.is_none() && sections.is_empty() {
        return Err(ValidationError {
            field: "sections".into(),
            message: "Nada para salvar.".into(),
        }
        .into());
    }
    Ok(Bundle {
        basics,
        seniority,
        preferences,
        sections,
    })
}

async fn persist(
    app: &AppHandle,
    state: &AppState,
    expected_revision: i64,
    write: Write,
) -> Result<ProfileDocument, ProfileError> {
    let document = write_profile(state, expected_revision, write).await?;
    // Evento apenas invalida caches; o estado persistido é a fonte de verdade.
    let _ = app.emit(PROFILE_CHANGED_EVENT, document.revision);
    schedule_match_refresh(app);
    Ok(document)
}

/// Grava uma alteração do perfil em transação e devolve o documento já
/// relido do banco (o que a tela mostra é o que ficou persistido).
pub(crate) async fn write_profile(
    state: &AppState,
    expected_revision: i64,
    write: Write,
) -> Result<ProfileDocument, ProfileError> {
    ensure_revision(expected_revision)?;
    let payload_bytes = match &write {
        Write::Basics(value) => serde_json::to_vec(value).map(|v| v.len()),
        Write::Preferences(value) => serde_json::to_vec(value).map(|v| v.len()),
        Write::Section(value) => serde_json::to_vec(value).map(|v| v.len()),
        Write::Bundle(value) => {
            let basics = value
                .basics
                .as_ref()
                .map_or(Ok(0), |v| serde_json::to_vec(v).map(|v| v.len()));
            let preferences = value
                .preferences
                .as_ref()
                .map_or(Ok(0), |v| serde_json::to_vec(v).map(|v| v.len()));
            let sections = serde_json::to_vec(&value.sections).map(|v| v.len());
            basics.and_then(|a| preferences.and_then(|b| sections.map(|c| a + b + c)))
        }
    }
    .unwrap_or(0) as u64;
    // Linhas, índices e WAL: margem conservadora sobre o payload.
    crate::bootstrap::ensure_growth_room(&state.app_data_dir, payload_bytes * 4 + 64 * 1024)
        .await
        .map_err(|_| ProfileError {
            code: "insufficient_space",
            message: "A cota local ou o espaço livre não comporta esta operação.".into(),
            retryable: false,
            field: None,
        })?;

    let _writer = state.writer.lock().await;
    let mut transaction = state.database.begin().await.map_err(|_| database_error())?;
    let now = now_millis();
    match &write {
        Write::Basics(value) => {
            repository::save_basics(&mut transaction, expected_revision, value, now).await?
        }
        Write::Preferences(value) => {
            repository::save_preferences(&mut transaction, expected_revision, value, now).await?
        }
        Write::Section(value) => {
            repository::save_section(&mut transaction, expected_revision, value, now).await?
        }
        Write::Bundle(value) => {
            repository::save_bundle(
                &mut transaction,
                expected_revision,
                value.basics.as_ref(),
                value
                    .seniority
                    .as_ref()
                    .map(|change| change.value.as_deref()),
                value.preferences.as_ref(),
                &value.sections,
                now,
            )
            .await?
        }
    };
    transaction.commit().await.map_err(|_| database_error())?;
    let mut conn = state
        .database
        .acquire()
        .await
        .map_err(|_| database_error())?;
    Ok(repository::load_profile(&mut conn).await?)
}

#[tauri::command]
pub async fn save_profile_basics(
    app: AppHandle,
    state: State<'_, AppState>,
    expected_revision: i64,
    basics: ProfileBasics,
) -> Result<ProfileDocument, ProfileError> {
    let basics = validate_basics(basics)?;
    persist(
        &app,
        &state,
        expected_revision,
        Write::Basics(Box::new(basics)),
    )
    .await
}

#[tauri::command]
pub async fn save_job_preferences(
    app: AppHandle,
    state: State<'_, AppState>,
    expected_revision: i64,
    preferences: JobPreferences,
) -> Result<ProfileDocument, ProfileError> {
    let preferences = validate_preferences(preferences)?;
    persist(
        &app,
        &state,
        expected_revision,
        Write::Preferences(preferences),
    )
    .await
}

#[tauri::command]
pub async fn save_profile_section(
    app: AppHandle,
    state: State<'_, AppState>,
    expected_revision: i64,
    section: ProfileSection,
) -> Result<ProfileDocument, ProfileError> {
    let section = validate_section(section)?;
    persist(&app, &state, expected_revision, Write::Section(section)).await
}

/// Salva de uma vez tudo o que mudou na tela: uma transação, uma revisão.
#[tauri::command]
pub async fn save_profile_bundle(
    app: AppHandle,
    state: State<'_, AppState>,
    expected_revision: i64,
    bundle: Bundle,
) -> Result<ProfileDocument, ProfileError> {
    let bundle = validate_bundle(bundle)?;
    persist(
        &app,
        &state,
        expected_revision,
        Write::Bundle(Box::new(bundle)),
    )
    .await
}

/// Perfil mudou: recalcula a compatibilidade das vagas em segundo plano e
/// avisa a lista. O salvamento não espera o recálculo.
pub(crate) fn schedule_match_refresh(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        if let Ok(changed) = crate::matching::store::refresh_matches(&state).await {
            if changed > 0 {
                let _ = app.emit("jobs:changed", serde_json::json!({ "matches": changed }));
            }
        }
    });
}
