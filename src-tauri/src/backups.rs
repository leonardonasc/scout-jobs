//! Backups automáticos (diários) e manuais na pasta `backups/` dos dados do
//! app. Mesmo formato `.scoutbackup` da exportação. Retenção: os 7 válidos
//! mais recentes, e só depois de um backup novo ter sido gravado e conferido;
//! o mais novo válido nunca é apagado. Arquivos com outros nomes ficam.

use std::path::{Path, PathBuf};

use serde::Serialize;
use sqlx::SqlitePool;
use tauri::{AppHandle, Emitter, State};

use crate::app_state::AppState;
use crate::data_transfer::{
    backup_created_at, export_to, stage_import, ImportSummary, TransferError, TransferIpcError,
    BACKUP_EXTENSION,
};

pub const KEEP: usize = 7;
pub const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const PREFIX: &str = "scout-";
const AUTO_KEY: &str = "backup.auto_enabled";
const LAST_KEY: &str = "backup.last_auto_at";
const ERROR_KEY: &str = "backup.last_auto_error";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupFile {
    pub name: String,
    /// "auto" ou "manual".
    pub origin: String,
    pub created_at: i64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupStatus {
    pub auto_enabled: bool,
    pub last_auto_at: Option<i64>,
    /// Motivo da última falha automática (texto seguro, sem caminhos).
    pub last_error: Option<String>,
    pub backups: Vec<BackupFile>,
    pub keep: usize,
}

pub fn backups_dir(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("backups")
}

/// Nome do arquivo: `scout-auto-20261214-101500.scoutbackup`.
pub fn backup_name(origin: &str, now_ms: i64) -> String {
    let date = time::OffsetDateTime::from_unix_timestamp(now_ms.div_euclid(1000))
        .unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    format!(
        "{PREFIX}{origin}-{:04}{:02}{:02}-{:02}{:02}{:02}.{BACKUP_EXTENSION}",
        date.year(),
        u8::from(date.month()),
        date.day(),
        date.hour(),
        date.minute(),
        date.second()
    )
}

/// Origem do arquivo quando o nome é um dos nossos; senão `None`.
fn origin_of(name: &str) -> Option<&'static str> {
    let rest = name.strip_prefix(PREFIX)?;
    let stem = rest.strip_suffix(&format!(".{BACKUP_EXTENSION}"))?;
    let (origin, stamp) = stem.split_once('-')?;
    let valid_stamp = stamp.len() == 15
        && stamp.chars().enumerate().all(|(index, c)| {
            if index == 8 {
                c == '-'
            } else {
                c.is_ascii_digit()
            }
        });
    if !valid_stamp {
        return None;
    }
    match origin {
        "auto" => Some("auto"),
        "manual" => Some("manual"),
        "update" => Some("update"),
        _ => None,
    }
}

/// Backups válidos (manifesto legível), mais novos primeiro. Arquivos
/// estranhos ou corrompidos não entram na lista nem na retenção.
pub fn list_valid(dir: &Path) -> Vec<BackupFile> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<BackupFile> = entries
        .flatten()
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            if !metadata.is_file() {
                return None;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let origin = origin_of(&name)?;
            let created_at = backup_created_at(&entry.path()).ok()?;
            Some(BackupFile {
                name,
                origin: origin.to_owned(),
                created_at,
                bytes: metadata.len(),
            })
        })
        .collect();
    files.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.name.cmp(&a.name)));
    files
}

/// Apaga os válidos além dos `KEEP` mais novos. Nunca toca no mais novo nem
/// em arquivos que não são nossos. Devolve quantos saíram.
pub fn apply_retention(dir: &Path) -> usize {
    let files = list_valid(dir);
    let mut removed = 0;
    for file in files.iter().skip(KEEP.max(1)) {
        if std::fs::remove_file(dir.join(&file.name)).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Grava um backup novo, confere e só então aplica a retenção.
pub async fn create(
    state: &AppState,
    origin: &str,
    now_ms: i64,
) -> Result<BackupFile, TransferError> {
    let dir = backups_dir(&state.app_data_dir);
    std::fs::create_dir_all(&dir)?;
    let name = backup_name(origin, now_ms);
    let path = dir.join(&name);
    let summary = export_to(state, &path).await?;
    let check = path.clone();
    let created_at = tokio::task::spawn_blocking(move || backup_created_at(&check)).await??;
    let cleanup = dir.clone();
    let _ = tokio::task::spawn_blocking(move || apply_retention(&cleanup)).await;
    Ok(BackupFile {
        name,
        origin: origin.to_owned(),
        created_at,
        bytes: summary.bytes,
    })
}

async fn metadata(pool: &SqlitePool, key: &str) -> Option<String> {
    sqlx::query_scalar("SELECT value FROM app_metadata WHERE key = ?")
        .bind(key)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}

async fn set_metadata(
    pool: &SqlitePool,
    key: &str,
    value: Option<&str>,
) -> Result<(), sqlx::Error> {
    match value {
        Some(value) => sqlx::query(
            "INSERT INTO app_metadata (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        )
        .bind(key)
        .bind(value)
        .execute(pool)
        .await
        .map(|_| ()),
        None => sqlx::query("DELETE FROM app_metadata WHERE key = ?")
            .bind(key)
            .execute(pool)
            .await
            .map(|_| ()),
    }
}

pub async fn auto_enabled(pool: &SqlitePool) -> bool {
    metadata(pool, AUTO_KEY).await.as_deref() != Some("0")
}

/// Backup automático se ligado e se o último tem 24 h ou mais. Chamado pelo
/// agendador; falha (sem espaço, por exemplo) fica registrada e não para nada.
pub async fn daily(state: &AppState, now_ms: i64) -> Option<Result<BackupFile, TransferError>> {
    let pool = &state.database;
    if !auto_enabled(pool).await {
        return None;
    }
    let last = metadata(pool, LAST_KEY)
        .await
        .and_then(|value| value.parse::<i64>().ok());
    if last.is_some_and(|last| now_ms - last < DAY_MS) {
        return None;
    }
    let result = create(state, "auto", now_ms).await;
    // Mesmo com falha, espera um dia para tentar de novo (sem martelar o disco);
    // o erro fica visível em Configurações.
    let _ = set_metadata(pool, LAST_KEY, Some(&now_ms.to_string())).await;
    let error = result.as_ref().err().map(safe_message);
    let _ = set_metadata(pool, ERROR_KEY, error.as_deref()).await;
    Some(result)
}

/// As mensagens de `TransferError` já são textos para a pessoa, sem caminhos.
fn safe_message(error: &TransferError) -> String {
    error.to_string()
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| i64::try_from(value.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}

// --------------------------------------------------------------------- IPC

#[tauri::command]
pub async fn get_backup_status(
    state: State<'_, AppState>,
) -> Result<BackupStatus, TransferIpcError> {
    let dir = backups_dir(&state.app_data_dir);
    let backups = tokio::task::spawn_blocking(move || list_valid(&dir))
        .await
        .unwrap_or_default();
    let pool = &state.database;
    Ok(BackupStatus {
        auto_enabled: auto_enabled(pool).await,
        last_auto_at: metadata(pool, LAST_KEY).await.and_then(|v| v.parse().ok()),
        last_error: metadata(pool, ERROR_KEY).await,
        backups,
        keep: KEEP,
    })
}

#[tauri::command]
pub async fn set_auto_backup(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<bool, TransferIpcError> {
    set_metadata(
        &state.database,
        AUTO_KEY,
        Some(if enabled { "1" } else { "0" }),
    )
    .await
    .map_err(|error| TransferIpcError::from(TransferError::from(error)))?;
    Ok(enabled)
}

#[tauri::command]
pub async fn create_backup_now(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<BackupFile, TransferIpcError> {
    let file = create(&state, "manual", now_millis()).await?;
    let _ = app.emit("storage:changed", serde_json::Value::Null);
    Ok(file)
}

/// Prepara a restauração de um backup da pasta (mesmo fluxo da importação:
/// resumo, depois `confirm_data_import` com o token).
#[tauri::command]
pub async fn inspect_local_backup(
    state: State<'_, AppState>,
    name: String,
) -> Result<ImportSummary, TransferIpcError> {
    let dir = backups_dir(&state.app_data_dir);
    // Só nomes da lista: nada de caminhos vindos da tela.
    let known = {
        let dir = dir.clone();
        tokio::task::spawn_blocking(move || list_valid(&dir))
            .await
            .unwrap_or_default()
    };
    if !known.iter().any(|file| file.name == name) {
        return Err(TransferError::NotABackup.into());
    }
    Ok(stage_import(&state, &dir.join(&name)).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn daily_backups_keep_the_seven_newest_and_leave_other_files() {
        let root = tempfile::tempdir().unwrap();
        let state = crate::bootstrap::initialize_at(root.path()).await.unwrap();
        let dir = backups_dir(root.path());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("meu-backup.scoutbackup"), b"nao e nosso").unwrap();
        std::fs::write(
            dir.join("scout-auto-20200101-000000.scoutbackup"),
            b"corrompido",
        )
        .unwrap();

        let start = 1_797_000_000_000;
        let first = daily(&state, start).await.expect("due").expect("created");
        assert_eq!(first.origin, "auto");
        // Antes de 24 h não faz outro.
        assert!(daily(&state, start + DAY_MS - 1).await.is_none());
        for day in 1..=8 {
            daily(&state, start + day * DAY_MS)
                .await
                .expect("due")
                .expect("created");
        }
        let kept = list_valid(&dir);
        assert_eq!(kept.len(), KEEP);
        assert_eq!(kept[0].name, backup_name("auto", start + 8 * DAY_MS));
        // Arquivos que não são backups válidos do Scout não são tocados.
        assert!(dir.join("meu-backup.scoutbackup").exists());
        assert!(dir.join("scout-auto-20200101-000000.scoutbackup").exists());

        // Desligado: nada novo.
        set_metadata(&state.database, AUTO_KEY, Some("0"))
            .await
            .unwrap();
        assert!(daily(&state, start + 30 * DAY_MS).await.is_none());

        // Um backup da pasta pode ser preparado para restaurar.
        let summary = stage_import(&state, &dir.join(&kept[0].name))
            .await
            .unwrap();
        assert!(!summary.token.is_empty());
    }

    #[test]
    fn names_are_recognised_strictly() {
        let name = backup_name("auto", 1_797_000_000_000);
        assert_eq!(name, "scout-auto-20261211-144000.scoutbackup");
        assert_eq!(origin_of(&name), Some("auto"));
        assert_eq!(
            origin_of("scout-manual-20261211-144000.scoutbackup"),
            Some("manual")
        );
        assert_eq!(
            origin_of("scout-update-20261211-144000.scoutbackup"),
            Some("update")
        );
        for other in [
            "meu-backup.scoutbackup",
            "scout-auto-20261211-144000.scoutbackup.partial",
            "scout-x-20261211-144000.scoutbackup",
            "scout-auto-2026121-144000.scoutbackup",
            "scout-auto-../../x.scoutbackup",
        ] {
            assert_eq!(origin_of(other), None, "{other}");
        }
    }
}
