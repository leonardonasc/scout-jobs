//! Uso da cota local (5 GB por padrão) e limpeza segura. A limpeza só mexe
//! em arquivos internos conhecidos: snapshots de segurança além dos 7 mais
//! recentes, cópias parciais abandonadas e cache vencido. Banco, documentos,
//! backups e exportações externas nunca são apagados aqui.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::Serialize;
use tauri::State;

use crate::app_state::AppState;
use crate::collection_commands::IpcError;

use crate::bootstrap::MANAGED_DATA_LIMIT;
/// Snapshots de segurança (antes de migration ou de restauração) mantidos.
pub const KEEP_SNAPSHOTS: usize = 7;
const STALE_AFTER: Duration = Duration::from_secs(24 * 60 * 60);
const SNAPSHOT_PREFIXES: &[&str] = &["pre-migration-", "pre-restore-"];

const AREAS: &[(&str, &str)] = &[
    ("database", "Banco de dados"),
    ("documents", "Documentos"),
    ("backups", "Backups"),
    ("recovery", "Cópias de segurança"),
    ("models", "Modelos de IA"),
    ("cache", "Cache"),
    ("logs", "Registros"),
    ("temp", "Temporários"),
    ("config", "Configuração"),
];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StorageArea {
    pub key: String,
    pub label: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageUsage {
    pub total: u64,
    pub limit: u64,
    pub areas: Vec<StorageArea>,
}

/// Tamanho de uma pasta sem seguir links (nem para fora da raiz).
fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| match entry.path().symlink_metadata() {
            Ok(meta) if meta.file_type().is_symlink() => 0,
            Ok(meta) if meta.is_dir() => dir_size(&entry.path()),
            Ok(meta) => meta.len(),
            Err(_) => 0,
        })
        .sum()
}

pub fn usage(root: &Path) -> StorageUsage {
    let areas: Vec<StorageArea> = AREAS
        .iter()
        .map(|(key, label)| StorageArea {
            key: (*key).to_string(),
            label: (*label).to_string(),
            bytes: dir_size(&root.join(key)),
        })
        .collect();
    StorageUsage {
        total: areas.iter().map(|area| area.bytes).sum(),
        limit: MANAGED_DATA_LIMIT,
        areas,
    }
}

/// Uso igual ou acima da cota: bloqueia crescimento não essencial.
pub fn quota_full(root: &Path) -> bool {
    usage(root).total >= MANAGED_DATA_LIMIT
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupReport {
    pub files: u64,
    pub bytes: u64,
}

fn files_in(dir: &Path) -> Vec<(PathBuf, std::fs::Metadata)> {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter_map(|entry| {
                    let meta = entry.path().symlink_metadata().ok()?;
                    meta.is_file().then(|| (entry.path(), meta))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn remove(report: &mut CleanupReport, path: &Path, bytes: u64) {
    if std::fs::remove_file(path).is_ok() {
        report.files += 1;
        report.bytes += bytes;
    }
}

fn stale(meta: &std::fs::Metadata, now: SystemTime) -> bool {
    meta.modified()
        .ok()
        .and_then(|modified| now.duration_since(modified).ok())
        .is_some_and(|age| age >= STALE_AFTER)
}

/// Número do carimbo no nome (`pre-migration-<n>.db`), para ordenar.
fn snapshot_stamp(name: &str) -> Option<u128> {
    let stem = name.strip_suffix(".db")?;
    SNAPSHOT_PREFIXES
        .iter()
        .find_map(|prefix| stem.strip_prefix(prefix))
        .and_then(|stamp| stamp.parse().ok())
}

/// Limpeza segura e idempotente. `now` vem de fora para os testes.
pub fn cleanup(root: &Path, now: SystemTime) -> CleanupReport {
    let mut report = CleanupReport::default();

    // Snapshots de segurança: ficam os 7 mais recentes. O mais novo nunca sai.
    let mut snapshots: Vec<(u128, PathBuf, u64)> = files_in(&root.join("recovery"))
        .into_iter()
        .filter_map(|(path, meta)| {
            let stamp = snapshot_stamp(path.file_name()?.to_str()?)?;
            Some((stamp, path, meta.len()))
        })
        .collect();
    snapshots.sort_by_key(|item| std::cmp::Reverse(item.0));
    for (_, path, bytes) in snapshots.iter().skip(KEEP_SNAPSHOTS) {
        remove(&mut report, path, *bytes);
    }

    // Cópias parciais abandonadas (uma operação interrompida no meio).
    for (path, meta) in files_in(&root.join("recovery").join("staging")) {
        if path.extension().is_some_and(|ext| ext == "partial") && stale(&meta, now) {
            remove(&mut report, &path, meta.len());
        }
    }

    // Cache: 24 h.
    for folder in ["http", "collectors"] {
        for (path, meta) in files_in(&root.join("cache").join(folder)) {
            if stale(&meta, now) {
                remove(&mut report, &path, meta.len());
            }
        }
    }
    report
}

#[tauri::command]
pub async fn get_storage_usage(state: State<'_, AppState>) -> Result<StorageUsage, IpcError> {
    let root = state.app_data_dir.clone();
    tokio::task::spawn_blocking(move || usage(&root))
        .await
        .map_err(|_| IpcError::system("Não foi possível medir o espaço usado."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, bytes: usize) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, vec![0_u8; bytes]).unwrap();
    }

    #[test]
    fn measures_each_area_and_the_total() {
        let root = tempfile::tempdir().unwrap();
        write(&root.path().join("database/career.db"), 300);
        write(&root.path().join("documents/resumes/a.pdf"), 200);
        write(&root.path().join("cache/http/x"), 50);
        let report = usage(root.path());
        assert_eq!(report.total, 550);
        assert_eq!(report.limit, 5_000_000_000);
        let bytes = |key: &str| {
            report
                .areas
                .iter()
                .find(|area| area.key == key)
                .unwrap()
                .bytes
        };
        assert_eq!(bytes("database"), 300);
        assert_eq!(bytes("documents"), 200);
        assert_eq!(bytes("cache"), 50);
    }

    #[test]
    fn keeps_the_seven_newest_snapshots_and_only_known_files() {
        let root = tempfile::tempdir().unwrap();
        let recovery = root.path().join("recovery");
        for stamp in 1..=9 {
            let prefix = if stamp % 2 == 0 {
                "pre-restore"
            } else {
                "pre-migration"
            };
            write(&recovery.join(format!("{prefix}-{stamp}.db")), 10);
        }
        write(&recovery.join("minha-copia.db"), 10); // desconhecido: fica
        write(&root.path().join("database/career.db"), 10);
        write(&root.path().join("backups/manual.scoutbackup"), 10);

        let report = cleanup(root.path(), SystemTime::now());
        assert_eq!(
            report,
            CleanupReport {
                files: 2,
                bytes: 20
            }
        );
        assert!(!recovery.join("pre-migration-1.db").exists());
        assert!(!recovery.join("pre-restore-2.db").exists());
        assert!(recovery.join("pre-migration-9.db").exists());
        assert!(recovery.join("pre-migration-3.db").exists());
        assert!(recovery.join("minha-copia.db").exists());
        assert!(root.path().join("database/career.db").exists());
        assert!(root.path().join("backups/manual.scoutbackup").exists());
        assert_eq!(
            cleanup(root.path(), SystemTime::now()),
            CleanupReport::default(),
            "idempotent"
        );
    }

    #[test]
    fn removes_only_stale_partials_and_cache() {
        let root = tempfile::tempdir().unwrap();
        write(
            &root.path().join("recovery/staging/pre-restore-1.partial"),
            5,
        );
        write(&root.path().join("cache/http/page"), 7);
        write(&root.path().join("temp/export-1.db"), 9);
        // Agora: nada venceu.
        assert_eq!(
            cleanup(root.path(), SystemTime::now()),
            CleanupReport::default()
        );
        // Dois dias depois: parcial e cache saem; temp é de outra rotina.
        let later = SystemTime::now() + Duration::from_secs(2 * 24 * 60 * 60);
        assert_eq!(
            cleanup(root.path(), later),
            CleanupReport {
                files: 2,
                bytes: 12
            }
        );
        assert!(root.path().join("temp/export-1.db").exists());
    }
}
