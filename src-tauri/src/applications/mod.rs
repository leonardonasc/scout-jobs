//! Fase 7: candidaturas, etapas, notas, contatos, agenda, lembretes e .ics.
//! O app só registra o que a pessoa fez: nada é enviado e abrir o link de uma
//! vaga nunca cria candidatura.

pub mod calendar;
pub mod store;
#[cfg(test)]
mod tests;

use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::app_state::AppState;
use calendar::{CalendarEvent, EventInput, Reminder};
use store::{
    ApplicationDetail, ApplicationSummary, Contact, DetailsInput, NewApplication, Stage,
    StageInput, Stats,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    code: &'static str,
    message: &'static str,
    retryable: bool,
    /// Candidatura já existente para a vaga (código `already_exists`).
    #[serde(skip_serializing_if = "Option::is_none")]
    existing: Option<String>,
}

impl AppError {
    fn new(code: &'static str, message: &'static str, retryable: bool) -> Self {
        Self {
            code,
            message,
            retryable,
            existing: None,
        }
    }
    pub fn invalid(message: &'static str) -> Self {
        Self::new("invalid_input", message, false)
    }
    pub fn not_found() -> Self {
        Self::new(
            "not_found",
            "Candidatura ou compromisso não encontrado.",
            false,
        )
    }
    pub fn duplicate(existing: String) -> Self {
        Self {
            existing: Some(existing),
            ..Self::new(
                "already_exists",
                "Esta vaga já tem uma candidatura registrada.",
                false,
            )
        }
    }
    #[cfg(test)]
    pub fn code(&self) -> &'static str {
        self.code
    }
}

impl From<sqlx::Error> for AppError {
    fn from(_: sqlx::Error) -> Self {
        Self::new(
            "database_error",
            "Não foi possível concluir a operação no banco local.",
            true,
        )
    }
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| i64::try_from(value.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}

fn changed(app: &AppHandle) {
    let _ = app.emit("applications:changed", ());
}

// --------------------------------------------------------------------- IPC

#[tauri::command]
pub async fn list_application_stages(state: State<'_, AppState>) -> Result<Vec<Stage>, AppError> {
    store::list_stages(&state.database).await
}

#[tauri::command]
pub async fn save_application_stages(
    app: AppHandle,
    state: State<'_, AppState>,
    stages: Vec<StageInput>,
) -> Result<Vec<Stage>, AppError> {
    let _writer = state.writer.lock().await;
    let saved = store::save_stages(&state.database, stages, now_millis()).await?;
    changed(&app);
    Ok(saved)
}

#[tauri::command]
pub async fn list_applications(
    state: State<'_, AppState>,
    include_archived: bool,
) -> Result<Vec<ApplicationSummary>, AppError> {
    store::list(&state.database, include_archived, now_millis()).await
}

#[tauri::command]
pub async fn get_application(
    state: State<'_, AppState>,
    application_id: String,
) -> Result<ApplicationDetail, AppError> {
    store::get(&state.database, &application_id, now_millis()).await
}

#[tauri::command]
pub async fn create_application(
    app: AppHandle,
    state: State<'_, AppState>,
    input: NewApplication,
) -> Result<String, AppError> {
    let _writer = state.writer.lock().await;
    let id = store::create(&state.database, input, now_millis()).await?;
    changed(&app);
    Ok(id)
}

#[tauri::command]
pub async fn move_application(
    app: AppHandle,
    state: State<'_, AppState>,
    application_id: String,
    stage_id: i64,
) -> Result<(), AppError> {
    let _writer = state.writer.lock().await;
    store::move_to(&state.database, &application_id, stage_id, now_millis()).await?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn update_application(
    app: AppHandle,
    state: State<'_, AppState>,
    application_id: String,
    details: DetailsInput,
) -> Result<(), AppError> {
    let _writer = state.writer.lock().await;
    store::update_details(&state.database, &application_id, details, now_millis()).await?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn add_application_note(
    app: AppHandle,
    state: State<'_, AppState>,
    application_id: String,
    text: String,
) -> Result<(), AppError> {
    let _writer = state.writer.lock().await;
    store::add_note(&state.database, &application_id, text, now_millis()).await?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn add_application_contact(
    app: AppHandle,
    state: State<'_, AppState>,
    application_id: String,
    contact: Contact,
) -> Result<(), AppError> {
    let _writer = state.writer.lock().await;
    store::add_contact(&state.database, &application_id, contact, now_millis()).await?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn archive_application(
    app: AppHandle,
    state: State<'_, AppState>,
    application_id: String,
    archived: bool,
    reason: Option<String>,
) -> Result<(), AppError> {
    let _writer = state.writer.lock().await;
    store::set_archived(
        &state.database,
        &application_id,
        archived,
        reason,
        now_millis(),
    )
    .await?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn application_stats(state: State<'_, AppState>) -> Result<Stats, AppError> {
    store::stats(&state.database).await
}

#[tauri::command]
pub async fn list_calendar_events(
    state: State<'_, AppState>,
    application_id: Option<String>,
) -> Result<Vec<CalendarEvent>, AppError> {
    calendar::list_events(&state.database, application_id.as_deref()).await
}

#[tauri::command]
pub async fn save_calendar_event(
    app: AppHandle,
    state: State<'_, AppState>,
    event: EventInput,
) -> Result<String, AppError> {
    let _writer = state.writer.lock().await;
    let id = calendar::save_event(&state.database, event, now_millis()).await?;
    changed(&app);
    Ok(id)
}

#[tauri::command]
pub async fn cancel_calendar_event(
    app: AppHandle,
    state: State<'_, AppState>,
    event_id: String,
) -> Result<(), AppError> {
    let _writer = state.writer.lock().await;
    calendar::cancel_event(&state.database, &event_id, now_millis()).await?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn list_reminders(
    state: State<'_, AppState>,
    application_id: Option<String>,
    include_closed: bool,
) -> Result<Vec<Reminder>, AppError> {
    calendar::list_reminders(&state.database, application_id.as_deref(), include_closed).await
}

#[tauri::command]
pub async fn add_reminder(
    app: AppHandle,
    state: State<'_, AppState>,
    application_id: Option<String>,
    title: String,
    due_at: i64,
) -> Result<(), AppError> {
    let _writer = state.writer.lock().await;
    calendar::add_reminder(
        &state.database,
        application_id.as_deref(),
        title,
        due_at,
        now_millis(),
    )
    .await?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn set_reminder_state(
    app: AppHandle,
    state: State<'_, AppState>,
    reminder_id: String,
    reminder_state: String,
) -> Result<(), AppError> {
    let _writer = state.writer.lock().await;
    calendar::set_reminder_state(&state.database, &reminder_id, &reminder_state).await?;
    changed(&app);
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IcsExport {
    pub file_name: String,
    pub events: usize,
}

/// Exporta um compromisso (ou todos os não cancelados) para um .ics escolhido
/// pela pessoa no diálogo nativo. `None` = diálogo cancelado.
#[tauri::command]
pub async fn export_calendar_ics(
    app: AppHandle,
    state: State<'_, AppState>,
    event_id: Option<String>,
) -> Result<Option<IcsExport>, AppError> {
    let events: Vec<CalendarEvent> = calendar::list_events(&state.database, None)
        .await?
        .into_iter()
        .filter(|event| match &event_id {
            Some(id) => &event.public_id == id,
            None => event.cancelled_at.is_none(),
        })
        .collect();
    if events.is_empty() {
        return Err(AppError::invalid("Não há compromisso para exportar."));
    }
    let ics = calendar::to_ics(&events, now_millis());
    let suggested = if event_id.is_some() {
        "compromisso-scout.ics"
    } else {
        "agenda-scout.ics"
    };
    let saved = crate::resume::commands::save_with_dialog(
        &app,
        suggested.to_owned(),
        "ics",
        "Calendário",
        ics.into_bytes(),
    )
    .await
    .map_err(|_| AppError::new("io_error", "Não foi possível salvar o arquivo .ics.", true))?;
    Ok(saved.map(|(file_name, _)| IcsExport {
        file_name,
        events: events.len(),
    }))
}

// ---------------------------------------------------------------- lembretes

const REMINDER_TICK: Duration = Duration::from_secs(60);

/// Texto da notificação de lembretes: só a contagem, como nas vagas novas
/// (a central de notificações do Windows guarda o texto).
pub fn reminder_text(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 lembrete de candidatura".into()),
        n => Some(format!("{n} lembretes de candidaturas")),
    }
}

/// Laço leve que entrega lembretes vencidos enquanto o app estiver aberto,
/// inclusive na bandeja. Cada lembrete é avisado uma vez.
pub fn start_reminders(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(REMINDER_TICK).await;
            let Some(state) = app.try_state::<AppState>() else {
                return;
            };
            let due = {
                let _writer = state.writer.lock().await;
                calendar::take_due_reminders(&state.database, now_millis()).await
            };
            let Ok(due) = due else { continue };
            if due.is_empty() {
                continue;
            }
            changed(&app);
            let enabled = crate::scheduler::notifications_enabled(&state.database)
                .await
                .unwrap_or(false);
            if let (true, Some(text)) = (enabled, reminder_text(due.len())) {
                use tauri_plugin_notification::NotificationExt;
                let _ = app
                    .notification()
                    .builder()
                    .title("Scout")
                    .body(text)
                    .show();
            }
        }
    });
}
