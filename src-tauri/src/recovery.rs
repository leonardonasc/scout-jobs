//! Modo de recuperação: quando o banco não abre, não passa na verificação de
//! integridade ou a migration falha, o Scout abre sem coletores e mostra esta
//! tela em vez de fechar ou recriar um banco vazio. O banco atual nunca é
//! apagado: antes de restaurar, ele é movido para `recovery/broken-<n>/`.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::backups::{backups_dir, list_valid};
use crate::data_transfer::{
    extract_database, prepare_snapshot, read_manifest, remove_database_files, unique_stamp,
    TransferError, TransferIpcError,
};

pub struct RecoveryState {
    pub reason: String,
    pub app_data_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryOption {
    /// "backup" (arquivo .scoutbackup) ou "snapshot" (cópia de segurança .db).
    pub kind: String,
    pub name: String,
    pub created_at: i64,
    pub bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryStatus {
    pub active: bool,
    pub reason: Option<String>,
    pub options: Vec<RecoveryOption>,
}

const SNAPSHOT_PREFIXES: &[&str] = &["pre-migration-", "pre-restore-"];

/// Backups da pasta e snapshots de segurança, mais novos primeiro.
pub fn options(app_data_dir: &Path) -> Vec<RecoveryOption> {
    let mut found: Vec<RecoveryOption> = list_valid(&backups_dir(app_data_dir))
        .into_iter()
        .map(|file| RecoveryOption {
            kind: "backup".into(),
            name: file.name,
            created_at: file.created_at,
            bytes: file.bytes,
        })
        .collect();
    if let Ok(entries) = std::fs::read_dir(app_data_dir.join("recovery")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_snapshot = name.ends_with(".db")
                && SNAPSHOT_PREFIXES
                    .iter()
                    .any(|prefix| name.starts_with(prefix));
            let Ok(meta) = entry.path().symlink_metadata() else {
                continue;
            };
            if !is_snapshot || !meta.is_file() {
                continue;
            }
            let created_at = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|value| i64::try_from(value.as_millis()).unwrap_or(i64::MAX))
                .unwrap_or_default();
            found.push(RecoveryOption {
                kind: "snapshot".into(),
                name,
                created_at,
                bytes: meta.len(),
            });
        }
    }
    found.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.name.cmp(&a.name)));
    found
}

/// Prepara a cópia escolhida em `temp/`, conferida (integridade, histórico de
/// migrations e chaves estrangeiras) e migrada para a versão atual.
async fn prepare(app_data_dir: &Path, option: &RecoveryOption) -> Result<PathBuf, TransferError> {
    let temp = app_data_dir.join("temp");
    std::fs::create_dir_all(&temp)?;
    let staging = temp.join(format!("restore-recovery-{}.db", unique_stamp()));
    let result = async {
        match option.kind.as_str() {
            "backup" => {
                let source = backups_dir(app_data_dir).join(&option.name);
                let target = staging.clone();
                tokio::task::spawn_blocking(move || {
                    let manifest = read_manifest(&source)?;
                    extract_database(&source, &target, &manifest.database)
                })
                .await??;
            }
            _ => {
                std::fs::copy(app_data_dir.join("recovery").join(&option.name), &staging)?;
            }
        }
        prepare_snapshot(&staging).await?;
        Ok::<_, TransferError>(())
    }
    .await;
    match result {
        Ok(()) => Ok(staging),
        Err(error) => {
            remove_database_files(&staging);
            Err(error)
        }
    }
}

/// Move o banco atual (com WAL/SHM) para `recovery/broken-<n>/` e coloca a
/// cópia preparada no lugar. Se a troca falhar, devolve o original.
pub async fn restore(app_data_dir: &Path, name: &str) -> Result<String, TransferError> {
    let option = options(app_data_dir)
        .into_iter()
        .find(|option| option.name == name)
        .ok_or(TransferError::NotABackup)?;
    let staging = prepare(app_data_dir, &option).await?;

    let database = app_data_dir.join("database").join("career.db");
    let kept = app_data_dir
        .join("recovery")
        .join(format!("broken-{}", unique_stamp()));
    std::fs::create_dir_all(&kept)?;
    let mut moved = Vec::new();
    let swap = (|| {
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let mut from = database.as_os_str().to_owned();
            from.push(suffix);
            let from = PathBuf::from(from);
            if from.exists() {
                let to = kept.join(format!("career.db{suffix}"));
                std::fs::rename(&from, &to)?;
                moved.push((from, to));
            }
        }
        std::fs::rename(&staging, &database)
    })();
    if let Err(error) = swap {
        for (from, to) in moved.iter().rev() {
            let _ = std::fs::rename(to, from);
        }
        remove_database_files(&staging);
        return Err(error.into());
    }
    Ok(kept
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default())
}

// --------------------------------------------------------------------- IPC

#[tauri::command]
pub async fn get_recovery_status(app: AppHandle) -> Result<RecoveryStatus, TransferIpcError> {
    let Some(state) = app.try_state::<RecoveryState>() else {
        return Ok(RecoveryStatus {
            active: false,
            reason: None,
            options: Vec::new(),
        });
    };
    let dir = state.app_data_dir.clone();
    let found = tokio::task::spawn_blocking(move || options(&dir))
        .await
        .map_err(TransferError::from)?;
    Ok(RecoveryStatus {
        active: true,
        reason: Some(state.reason.clone()),
        options: found,
    })
}

/// Só existe no modo de recuperação. Depois da troca o Scout reinicia.
#[tauri::command]
pub async fn restore_in_recovery(app: AppHandle, name: String) -> Result<(), TransferIpcError> {
    let Some(state) = app.try_state::<RecoveryState>() else {
        return Err(TransferError::UnknownToken.into());
    };
    restore(&state.app_data_dir, &name).await?;
    app.restart();
}

#[tauri::command]
pub async fn open_data_folder(app: AppHandle) -> Result<(), TransferIpcError> {
    use tauri_plugin_opener::OpenerExt;
    let dir = crate::bootstrap::data_dir(&app).map_err(TransferError::from)?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|_| TransferError::Dialog)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn corrupted_database_opens_recovery_and_restores_without_deleting() {
        let root = tempfile::tempdir().unwrap();
        let state = crate::bootstrap::initialize_at(root.path()).await.unwrap();
        sqlx::query("INSERT INTO app_metadata (key, value) VALUES ('marker', 'from-backup')")
            .execute(&state.database)
            .await
            .unwrap();
        let backup = crate::backups::create(&state, "manual", 1_797_000_000_000)
            .await
            .unwrap();
        state.database.close().await;
        drop(state);

        // Estraga o banco: cabeçalho válido, páginas sobrescritas.
        let database = root.path().join("database/career.db");
        let mut bytes = std::fs::read(&database).unwrap();
        for byte in bytes.iter_mut().skip(4096).take(8192) {
            *byte = 0xA5;
        }
        std::fs::write(&database, &bytes).unwrap();
        for suffix in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(root.path().join(format!("database/career.db{suffix}")));
        }

        let failure = crate::bootstrap::initialize_at(root.path()).await;
        assert!(
            failure.is_err(),
            "banco estragado não pode abrir normalmente"
        );
        assert_eq!(
            std::fs::read(&database).unwrap(),
            bytes,
            "nada foi alterado"
        );

        let found = options(root.path());
        assert!(found.iter().any(|option| option.name == backup.name));
        assert!(restore(root.path(), "../database/career.db").await.is_err());

        let kept = restore(root.path(), &backup.name).await.unwrap();
        let preserved = root.path().join("recovery").join(&kept).join("career.db");
        assert_eq!(
            std::fs::read(&preserved).unwrap(),
            bytes,
            "o banco estragado foi guardado"
        );

        let reopened = crate::bootstrap::initialize_at(root.path()).await.unwrap();
        let marker: String =
            sqlx::query_scalar("SELECT value FROM app_metadata WHERE key = 'marker'")
                .fetch_one(&reopened.database)
                .await
                .unwrap();
        assert_eq!(marker, "from-backup");
    }
}
