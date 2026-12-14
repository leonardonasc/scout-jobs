//! Atualização do app (Tauri updater). A única requisição é ao GitHub
//! Releases do Scout (`latest.json`), sem dados do usuário. Nada é instalado
//! sem o clique da pessoa; antes de instalar, um backup dos dados é gravado.

use serde::Serialize;
use sqlx::SqlitePool;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::app_state::AppState;

/// Verificação ao abrir: no máximo uma consulta por dia.
pub const CHECK_ON_START_KEY: &str = "updates.check_on_start";
const LAST_CHECK_KEY: &str = "updates.last_check_ms";
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// Atualização encontrada e ainda não instalada.
#[derive(Default)]
pub struct PendingUpdate(pub std::sync::Mutex<Option<Update>>);

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettings {
    pub check_on_start: bool,
    pub last_check_ms: Option<i64>,
    pub current_version: String,
    /// Versão nova já encontrada nesta execução (sem nova consulta).
    pub available: Option<UpdateInfo>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateError {
    code: &'static str,
    message: String,
    retryable: bool,
}

impl UpdateError {
    fn new(code: &'static str, message: &str, retryable: bool) -> Self {
        Self {
            code,
            message: message.to_owned(),
            retryable,
        }
    }
}

/// Traduz o erro do plugin para algo que a pessoa entenda. Detalhes técnicos
/// não vão para a tela nem para o log.
pub fn describe(error: &tauri_plugin_updater::Error) -> UpdateError {
    use tauri_plugin_updater::Error as E;
    match error {
        E::Reqwest(_) | E::Network(_) => UpdateError::new(
            "offline",
            "Não consegui falar com o GitHub. Confira a internet e tente de novo.",
            true,
        ),
        E::ReleaseNotFound => UpdateError::new(
            "no_release",
            "Ainda não há versão publicada para atualizar.",
            false,
        ),
        E::Minisign(_)
        | E::Base64(_)
        | E::SignatureUtf8(_)
        | E::SignedVersionMismatch { .. }
        | E::MissingSignedVersion => UpdateError::new(
            "invalid_signature",
            "A atualização não tem uma assinatura válida do Scout e foi recusada. Nada foi instalado.",
            false,
        ),
        E::TargetNotFound(_) | E::TargetsNotFound(_) | E::UnsupportedArch | E::UnsupportedOs => {
            UpdateError::new(
                "unsupported",
                "A versão publicada não tem instalador para este Windows.",
                false,
            )
        }
        _ => UpdateError::new(
            "failed",
            "Não foi possível concluir a atualização. Nada foi alterado.",
            true,
        ),
    }
}

fn info(update: &Update) -> UpdateInfo {
    UpdateInfo {
        version: update.version.clone(),
        current_version: update.current_version.clone(),
        notes: update
            .body
            .as_deref()
            .map(str::trim)
            .filter(|body| !body.is_empty())
            .map(|body| body.chars().take(4_000).collect()),
        date: update.date.map(|date| date.date().to_string()),
    }
}

async fn read_key(pool: &SqlitePool, key: &str) -> Option<String> {
    sqlx::query_scalar("SELECT value FROM app_metadata WHERE key = ?")
        .bind(key)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}

async fn write_key(pool: &SqlitePool, key: &str, value: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO app_metadata (key, value) VALUES (?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

/// Ligada por padrão; só "0" desliga.
pub async fn check_on_start(pool: &SqlitePool) -> bool {
    read_key(pool, CHECK_ON_START_KEY).await.as_deref() != Some("0")
}

/// Já passou um dia desde a última consulta (ou nunca houve)?
pub fn due(last_check_ms: Option<i64>, now_ms: i64) -> bool {
    match last_check_ms {
        Some(last) => now_ms.saturating_sub(last) >= DAY_MS || now_ms < last,
        None => true,
    }
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or_default()
}

async fn run_check(app: &AppHandle) -> Result<Option<UpdateInfo>, UpdateError> {
    let updater = app.updater().map_err(|error| describe(&error))?;
    let found = updater.check().await.map_err(|error| describe(&error))?;
    if let Some(state) = app.try_state::<AppState>() {
        let _ = write_key(&state.database, LAST_CHECK_KEY, &now_millis().to_string()).await;
    }
    let found_info = found.as_ref().map(info);
    if let Some(pending) = app.try_state::<PendingUpdate>() {
        if let Ok(mut slot) = pending.0.lock() {
            *slot = found;
        }
    }
    Ok(found_info)
}

/// Consulta ao abrir, se ligada e se já passou um dia. Falhas ficam quietas.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let Some(state) = app.try_state::<AppState>() else {
            return;
        };
        let pool = state.database.clone();
        if !check_on_start(&pool).await {
            return;
        }
        let last = read_key(&pool, LAST_CHECK_KEY)
            .await
            .and_then(|value| value.parse().ok());
        if !due(last, now_millis()) {
            return;
        }
        if let Ok(Some(found)) = run_check(&app).await {
            let _ = app.emit("updates:available", found);
        }
    });
}

#[tauri::command]
pub async fn get_update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    pending: State<'_, PendingUpdate>,
) -> Result<UpdateSettings, UpdateError> {
    let available = pending
        .0
        .lock()
        .ok()
        .and_then(|slot| slot.as_ref().map(info));
    Ok(UpdateSettings {
        check_on_start: check_on_start(&state.database).await,
        last_check_ms: read_key(&state.database, LAST_CHECK_KEY)
            .await
            .and_then(|value| value.parse().ok()),
        current_version: app.package_info().version.to_string(),
        available,
    })
}

#[tauri::command]
pub async fn set_update_check_on_start(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<bool, UpdateError> {
    write_key(
        &state.database,
        CHECK_ON_START_KEY,
        if enabled { "1" } else { "0" },
    )
    .await
    .map_err(|_| UpdateError::new("storage", "Não consegui salvar a preferência.", true))?;
    Ok(enabled)
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle) -> Result<Option<UpdateInfo>, UpdateError> {
    run_check(&app).await
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    stage: &'static str,
    downloaded: u64,
    total: Option<u64>,
}

/// Faz backup, baixa, confere a assinatura e instala a versão encontrada.
/// No Windows o instalador fecha o Scout e o abre de novo na versão nova.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    state: State<'_, AppState>,
    pending: State<'_, PendingUpdate>,
) -> Result<(), UpdateError> {
    let update = pending
        .0
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
        .ok_or_else(|| {
            UpdateError::new(
                "no_update",
                "Verifique as atualizações de novo antes de instalar.",
                true,
            )
        })?;
    let emit = |progress: Progress| {
        let _ = app.emit("updates:progress", progress);
    };
    emit(Progress {
        stage: "backup",
        downloaded: 0,
        total: None,
    });
    crate::backups::create(&state, "update", now_millis())
        .await
        .map_err(|_| {
            UpdateError::new(
                "backup_failed",
                "Não consegui fazer o backup dos seus dados, então não instalei a atualização.",
                true,
            )
        })?;
    let _ = app.emit("storage:changed", serde_json::Value::Null);
    let mut downloaded: u64 = 0;
    let bytes = update
        .download(
            |chunk, total| {
                downloaded += chunk as u64;
                emit(Progress {
                    stage: "download",
                    downloaded,
                    total,
                });
            },
            || {},
        )
        .await
        .map_err(|error| describe(&error))?;
    emit(Progress {
        stage: "install",
        downloaded,
        total: Some(downloaded),
    });
    update.install(bytes).map_err(|error| describe(&error))?;
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_at_most_once_a_day() {
        let now = 10 * DAY_MS;
        assert!(due(None, now));
        assert!(!due(Some(now - DAY_MS + 1), now));
        assert!(due(Some(now - DAY_MS), now));
        // Relógio voltou: consulta de novo em vez de esperar.
        assert!(due(Some(now + 1_000), now));
    }

    #[test]
    fn errors_are_explained_without_technical_details() {
        use tauri_plugin_updater::Error as E;
        assert_eq!(describe(&E::Network("x".into())).code, "offline");
        assert_eq!(describe(&E::ReleaseNotFound).code, "no_release");
        assert_eq!(describe(&E::MissingSignedVersion).code, "invalid_signature");
        assert_eq!(
            describe(&E::SignatureUtf8("x".into())).code,
            "invalid_signature"
        );
        assert_eq!(describe(&E::UnsupportedOs).code, "unsupported");
        assert_eq!(describe(&E::EmptyEndpoints).code, "failed");
        assert!(!describe(&E::Network("segredo".into()))
            .message
            .contains("segredo"));
    }

    #[tokio::test]
    async fn check_on_start_is_on_by_default() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::query("CREATE TABLE app_metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL)")
            .execute(&pool)
            .await
            .unwrap();
        assert!(check_on_start(&pool).await);
        write_key(&pool, CHECK_ON_START_KEY, "0").await.unwrap();
        assert!(!check_on_start(&pool).await);
        write_key(&pool, CHECK_ON_START_KEY, "1").await.unwrap();
        assert!(check_on_start(&pool).await);
    }
}
