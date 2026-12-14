use std::path::Path;

use sqlx::{sqlite::SqliteConnectOptions, sqlite::SqlitePoolOptions};
use tauri::{AppHandle, Manager};

use crate::app_state::AppState;

pub(crate) static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// Checksums que valem para uma migration: o do arquivo embutido e os do
/// mesmo SQL só com fim de linha LF ou CRLF. O sqlx calcula o checksum sobre
/// os bytes do arquivo; um checkout com `core.autocrlf` (Windows) gerava um
/// app que recusava bancos e backups feitos por outro build com o mesmo SQL.
pub(crate) fn equivalent_checksums(migration: &sqlx::migrate::Migration) -> Vec<Vec<u8>> {
    use sha2::{Digest, Sha384};
    let lf = migration.sql.replace("\r\n", "\n");
    let crlf = lf.replace('\n', "\r\n");
    let mut checksums = vec![migration.checksum.to_vec()];
    for variant in [lf, crlf] {
        let checksum = Sha384::digest(variant.as_bytes()).to_vec();
        if !checksums.contains(&checksum) {
            checksums.push(checksum);
        }
    }
    checksums
}

/// Migration conhecida cujo checksum registrado é o do mesmo SQL (só o fim
/// de linha muda)? `None` quando a versão não existe neste app.
pub(crate) fn same_migration(version: i64, checksum: &[u8]) -> Option<bool> {
    MIGRATOR
        .iter()
        .find(|migration| {
            migration.version == version && !migration.migration_type.is_down_migration()
        })
        .map(|migration| {
            equivalent_checksums(migration)
                .iter()
                .any(|known| known.as_slice() == checksum)
        })
}

/// Troca no histórico do banco o checksum de migrations que diferem só no
/// fim de linha pelo checksum deste build. Não mexe no schema nem nos dados;
/// checksum realmente diferente continua sendo recusado pelo sqlx.
pub(crate) async fn align_line_ending_checksums(
    database: &sqlx::SqlitePool,
) -> Result<u64, sqlx::Error> {
    let has_ledger: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations')",
    )
    .fetch_one(database)
    .await?;
    if !has_ledger {
        return Ok(0);
    }
    let applied: Vec<(i64, Vec<u8>)> =
        sqlx::query_as("SELECT version, checksum FROM _sqlx_migrations")
            .fetch_all(database)
            .await?;
    let mut aligned = 0;
    for (version, checksum) in applied {
        let Some(migration) = MIGRATOR.iter().find(|migration| {
            migration.version == version && !migration.migration_type.is_down_migration()
        }) else {
            continue;
        };
        if migration.checksum.as_ref() == checksum.as_slice() {
            continue;
        }
        if same_migration(version, &checksum) == Some(true) {
            aligned += sqlx::query("UPDATE _sqlx_migrations SET checksum = ? WHERE version = ?")
                .bind(migration.checksum.as_ref())
                .bind(version)
                .execute(database)
                .await?
                .rows_affected();
        }
    }
    Ok(aligned)
}

#[derive(Debug, thiserror::Error)]
pub enum BootstrapError {
    #[error("Não foi possível preparar as pastas de dados do Scout.")]
    Directory(#[from] std::io::Error),
    #[error("Não foi possível abrir o banco local.")]
    Database(#[from] sqlx::Error),
    #[error("Falha ao validar ou aplicar migrations locais. Preserve o banco e consulte o diagnóstico de inicialização antes de tentar novamente.")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("A migration {version} registrada no banco tem checksum diferente do arquivo atual. A inicialização foi interrompida para preservar os dados. Não edite o histórico de migrations nem apague o banco; mantenha o arquivo e solicite diagnóstico de recuperação.")]
    MigrationVersionMismatch { version: i64 },
    #[error("Há boards duplicados para o mesmo adapter. A migration foi interrompida sem remover registros; revise os dados antes de tentar novamente.")]
    DuplicateBoards,
    #[error("A pasta de dados do aplicativo não está disponível.")]
    AppData(#[from] tauri::Error),
    #[error("Espaço insuficiente para proteger o banco antes da migration: {0}")]
    InsufficientSpace(String),
    #[error("O snapshot pré-migration não passou na verificação de integridade.")]
    InvalidSnapshot,
    #[error("Não foi possível concluir a verificação de espaço em disco.")]
    BlockingTask(#[from] tokio::task::JoinError),
    #[error("O banco local não passou na verificação de integridade. Ele foi preservado sem alterações.")]
    Corrupted,
}

const DATA_DIRECTORIES: &[&str] = &[
    "database",
    "documents/resumes",
    "documents/cover-letters",
    "documents/imports",
    "models",
    "backups",
    "cache/http",
    "cache/collectors",
    "cache/ai",
    "logs",
    "temp",
    "config",
    "recovery",
];

pub(crate) const MANAGED_DATA_LIMIT: u64 = 5_000_000_000;
const MIGRATION_RESERVE: u64 = 64 * 1024 * 1024;

pub fn data_dir(app: &AppHandle) -> Result<std::path::PathBuf, BootstrapError> {
    let app_data_dir = app.path().app_local_data_dir()?;
    // Development runs never open the installed application's live data directory.
    #[cfg(debug_assertions)]
    let app_data_dir = app_data_dir.join("dev");
    Ok(app_data_dir)
}

pub async fn initialize(app: &AppHandle) -> Result<AppState, BootstrapError> {
    initialize_at(&data_dir(app)?).await
}

pub(crate) async fn initialize_at(app_data_dir: &Path) -> Result<AppState, BootstrapError> {
    initialize_at_with_available_space(app_data_dir, None).await
}

async fn initialize_at_with_available_space(
    app_data_dir: &Path,
    available_space_override: Option<u64>,
) -> Result<AppState, BootstrapError> {
    prepare_data_directories(app_data_dir)?;
    crate::data_transfer::clean_stale_staging(app_data_dir);
    let database_path = app_data_dir.join("database").join("career.db");
    let existing_database = database_path.exists() && std::fs::metadata(&database_path)?.len() > 0;

    let options = SqliteConnectOptions::new()
        .filename(&database_path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
        .busy_timeout(std::time::Duration::from_secs(5));

    let database = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(options)
        .await?;
    if existing_database {
        // Banco danificado nunca é recriado nem migrado: o app abre em modo
        // de recuperação e o arquivo fica como está.
        let check: Result<Vec<String>, _> = sqlx::query_scalar("PRAGMA quick_check")
            .fetch_all(&database)
            .await;
        if !matches!(check.as_deref(), Ok([ok]) if ok == "ok") {
            database.close().await;
            return Err(BootstrapError::Corrupted);
        }
    }
    align_line_ending_checksums(&database).await?;
    let migrations_pending = has_pending_migrations(&database).await?;
    if existing_database && migrations_pending {
        backup_before_migration(&database, app_data_dir, available_space_override).await?;
    }
    if migrations_pending {
        ensure_source_boards_unique(&database).await?;
    }
    MIGRATOR.run(&database).await.map_err(map_migration_error)?;
    // Classificação "Somente Brasil" das vagas guardadas (idempotente).
    crate::brazil::backfill(&database).await?;

    Ok(AppState {
        database,
        database_path,
        app_data_dir: app_data_dir.to_path_buf(),
        writer: tokio::sync::Mutex::new(()),
        collecting_sources: std::sync::Mutex::new(std::collections::HashSet::new()),
        public_boards_domain: tokio::sync::Semaphore::new(1),
        pending_restore: std::sync::Mutex::new(None),
    })
}

fn map_migration_error(error: sqlx::migrate::MigrateError) -> BootstrapError {
    match error {
        sqlx::migrate::MigrateError::VersionMismatch(version) => {
            BootstrapError::MigrationVersionMismatch { version }
        }
        error => BootstrapError::Migration(error),
    }
}

pub(crate) async fn ensure_source_boards_unique(
    database: &sqlx::SqlitePool,
) -> Result<(), BootstrapError> {
    let table_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'job_sources')",
    )
    .fetch_one(database)
    .await?;
    if !table_exists {
        return Ok(());
    }
    let duplicate_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM job_sources GROUP BY adapter, url HAVING COUNT(*) > 1)",
    )
    .fetch_one(database)
    .await?;
    if duplicate_exists {
        return Err(BootstrapError::DuplicateBoards);
    }
    Ok(())
}

pub async fn ensure_growth_room(
    app_data_dir: &Path,
    estimated_growth: u64,
) -> Result<(), BootstrapError> {
    let root = app_data_dir.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let available = disk_space_available(&root)?;
        check_migration_space(&root, estimated_growth, available)
    })
    .await??;
    Ok(())
}

async fn has_pending_migrations(database: &sqlx::SqlitePool) -> Result<bool, BootstrapError> {
    let migrations_table_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations')",
    )
    .fetch_one(database)
    .await?;

    if migrations_table_exists {
        let has_failed_migration: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM _sqlx_migrations WHERE success = 0)")
                .fetch_one(database)
                .await?;
        if has_failed_migration {
            return Ok(true);
        }
    }

    let applied_versions = if migrations_table_exists {
        sqlx::query_scalar::<_, i64>("SELECT version FROM _sqlx_migrations WHERE success = 1")
            .fetch_all(database)
            .await?
    } else {
        Vec::new()
    };

    Ok(MIGRATOR
        .iter()
        .any(|migration| !applied_versions.contains(&migration.version)))
}

async fn backup_before_migration(
    database: &sqlx::SqlitePool,
    app_data_dir: &Path,
    available_space_override: Option<u64>,
) -> Result<(), BootstrapError> {
    let logical_size: i64 = sqlx::query_scalar(
        "SELECT page_count * page_size FROM pragma_page_count(), pragma_page_size()",
    )
    .fetch_one(database)
    .await?;
    let database_size = std::fs::metadata(app_data_dir.join("database").join("career.db"))?.len();
    let snapshot_estimate = u64::try_from(logical_size).unwrap_or(0).max(database_size);
    let preflight_root = app_data_dir.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let physical_space_available = match available_space_override {
            Some(available) => Ok(available),
            None => disk_space_available(&preflight_root),
        }?;
        check_migration_space(&preflight_root, snapshot_estimate, physical_space_available)
    })
    .await??;

    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let staging_dir = app_data_dir.join("recovery").join("staging");
    std::fs::create_dir_all(&staging_dir)?;
    let staging_path = staging_dir.join(format!("pre-migration-{timestamp}.partial"));
    let backup_path = app_data_dir
        .join("recovery")
        .join(format!("pre-migration-{timestamp}.db"));

    let snapshot_result = async {
        sqlx::query("VACUUM INTO ?")
            .bind(staging_path.to_string_lossy().as_ref())
            .execute(database)
            .await?;

        validate_and_promote_snapshot(&staging_path, &backup_path).await?;
        Ok::<(), BootstrapError>(())
    }
    .await;

    if snapshot_result.is_err() {
        let _ = std::fs::remove_file(&staging_path);
    }
    snapshot_result
}

pub(crate) async fn validate_and_promote_snapshot(
    staging_path: &Path,
    backup_path: &Path,
) -> Result<(), BootstrapError> {
    let snapshot_options = SqliteConnectOptions::new()
        .filename(staging_path)
        .read_only(true)
        .foreign_keys(true);
    let snapshot = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(snapshot_options)
        .await?;
    let integrity: Vec<String> = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_all(&snapshot)
        .await?;
    snapshot.close().await;

    if integrity.len() != 1 || integrity[0] != "ok" {
        return Err(BootstrapError::InvalidSnapshot);
    }
    std::fs::rename(staging_path, backup_path)?;
    Ok(())
}

fn check_migration_space(
    root: &Path,
    snapshot_estimate: u64,
    physical_space_available: u64,
) -> Result<(), BootstrapError> {
    let managed_bytes = directory_size_without_links(root)?;
    check_space_budget(managed_bytes, snapshot_estimate, physical_space_available)
}

fn check_space_budget(
    managed_bytes: u64,
    snapshot_estimate: u64,
    physical_space_available: u64,
) -> Result<(), BootstrapError> {
    let required_managed = managed_bytes
        .checked_add(snapshot_estimate)
        .and_then(|value| value.checked_add(MIGRATION_RESERVE));
    let required_physical = snapshot_estimate.checked_add(MIGRATION_RESERVE);

    if required_managed.is_none_or(|required| required > MANAGED_DATA_LIMIT) {
        return Err(BootstrapError::InsufficientSpace(
            "a cota operacional local de 5 GB seria excedida".into(),
        ));
    }
    if required_physical.is_none_or(|required| physical_space_available < required) {
        return Err(BootstrapError::InsufficientSpace(
            "o espaÃ§o livre no volume Ã© menor que o necessÃ¡rio para o snapshot".into(),
        ));
    }
    Ok(())
}

fn directory_size_without_links(root: &Path) -> std::io::Result<u64> {
    let mut total = 0_u64;
    let mut pending = vec![root.to_path_buf()];
    while let Some(path) = pending.pop() {
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let metadata = std::fs::symlink_metadata(entry.path())?;
            if metadata.file_type().is_symlink() || is_reparse_point(&metadata) {
                continue;
            }
            if metadata.is_dir() {
                pending.push(entry.path());
            } else if metadata.is_file() {
                total = total.saturating_add(metadata.len());
            }
        }
    }
    Ok(total)
}

#[cfg(windows)]
fn is_reparse_point(metadata: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_metadata: &std::fs::Metadata) -> bool {
    false
}

#[cfg(windows)]
fn disk_space_available(root: &Path) -> Result<u64, BootstrapError> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{core::PCWSTR, Win32::Storage::FileSystem::GetDiskFreeSpaceExW};

    let mut path: Vec<u16> = root.as_os_str().encode_wide().collect();
    path.push(0);
    let mut available = 0_u64;
    // SAFETY: path is null-terminated and all output pointers refer to initialized u64 storage.
    unsafe {
        GetDiskFreeSpaceExW(PCWSTR(path.as_ptr()), Some(&mut available), None, None)
            .map_err(|_| std::io::Error::last_os_error())?;
    }
    Ok(available)
}

#[cfg(not(windows))]
fn disk_space_available(_root: &Path) -> Result<u64, BootstrapError> {
    // The shipped target is Windows. Non-Windows tests may supply an explicit space value.
    Err(BootstrapError::InsufficientSpace(
        "a consulta de espaÃ§o fÃsico sÃ³ estÃ¡ implementada para Windows".into(),
    ))
}

fn prepare_data_directories(root: &Path) -> std::io::Result<()> {
    for relative in DATA_DIRECTORIES {
        std::fs::create_dir_all(root.join(relative))?;
    }
    Ok(())
}

#[cfg(test)]
fn create_data_directories(root: &Path) -> std::io::Result<Vec<std::path::PathBuf>> {
    prepare_data_directories(root)?;
    Ok(DATA_DIRECTORIES
        .iter()
        .map(|path| root.join(path))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_checksum_mismatch_has_actionable_portuguese_error() {
        let error = map_migration_error(sqlx::migrate::MigrateError::VersionMismatch(2));
        let message = error.to_string();
        assert!(message.contains("migration 2"));
        assert!(message.contains("checksum diferente"));
        assert!(message.contains("Não edite o histórico"));
    }

    #[test]
    fn bootstrap_directories_are_idempotent() {
        let root = tempfile::tempdir().expect("temporary directory");
        let first = create_data_directories(root.path()).expect("first bootstrap");
        let second = create_data_directories(root.path()).expect("second bootstrap");
        assert_eq!(first, second);
        assert!(first.iter().all(|path| path.is_dir()));
    }

    #[test]
    fn migration_space_preflight_rejects_insufficient_space_and_quota() {
        assert!(check_space_budget(0, 1024, 0).is_err());
        assert!(check_space_budget(MANAGED_DATA_LIMIT, 1, u64::MAX).is_err());
        assert!(check_space_budget(0, 1024, MIGRATION_RESERVE + 1024).is_ok());

        let snapshot = 1024;
        let managed_at_limit = MANAGED_DATA_LIMIT - MIGRATION_RESERVE - snapshot;
        assert!(
            check_space_budget(managed_at_limit, snapshot, MIGRATION_RESERVE + snapshot).is_ok()
        );
        assert!(
            check_space_budget(managed_at_limit + 1, snapshot, MIGRATION_RESERVE + snapshot)
                .is_err()
        );
        assert!(check_space_budget(0, snapshot, MIGRATION_RESERVE + snapshot - 1).is_err());
    }

    #[test]
    fn migration_space_preflight_checks_physical_boundary_and_preserves_existing_files() {
        let root = tempfile::tempdir().expect("temporary data directory");
        let database_dir = root.path().join("database");
        std::fs::create_dir_all(&database_dir).expect("database directory");
        let database_file = database_dir.join("scout.db");
        let contents = b"existing local data";
        std::fs::write(&database_file, contents).expect("existing database fixture");
        let existing_size = contents.len() as u64;
        let snapshot_estimate = 64;

        assert!(check_migration_space(
            root.path(),
            snapshot_estimate,
            MIGRATION_RESERVE + snapshot_estimate - 1
        )
        .is_err());
        check_migration_space(
            root.path(),
            snapshot_estimate,
            existing_size + MIGRATION_RESERVE + snapshot_estimate,
        )
        .expect("exact quota and physical boundary");
        assert_eq!(
            std::fs::read(database_file).expect("database unchanged"),
            contents
        );
    }

    #[tokio::test]
    async fn invalid_staged_snapshot_is_never_promoted() {
        let root = tempfile::tempdir().expect("temporary directory");
        let staging_path = root.path().join("snapshot.partial");
        let backup_path = root.path().join("snapshot.db");
        std::fs::write(&staging_path, b"invalid snapshot").expect("invalid staged file");

        assert!(validate_and_promote_snapshot(&staging_path, &backup_path)
            .await
            .is_err());
        assert!(staging_path.exists());
        assert!(!backup_path.exists());
    }

    #[tokio::test]
    async fn upgrades_v2_database_preserving_jobs_history_and_backup_across_reopen() {
        let root = tempfile::tempdir().expect("temporary directory");
        let migrations_dir = root.path().join("legacy-migrations");
        std::fs::create_dir_all(&migrations_dir).expect("legacy migrations directory");
        for name in ["0001_initial.sql", "0002_jobs_and_sources.sql"] {
            let source = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("migrations")
                .join(name);
            std::fs::copy(source, migrations_dir.join(name)).expect("copy exact v2 migration");
        }
        let database_path = root.path().join("database").join("career.db");
        std::fs::create_dir_all(database_path.parent().unwrap()).expect("database directory");
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&database_path)
                    .create_if_missing(true)
                    .foreign_keys(true),
            )
            .await
            .expect("legacy database");
        sqlx::migrate::Migrator::new(migrations_dir.clone())
            .await
            .expect("legacy migrator")
            .run(&pool)
            .await
            .expect("apply v2");
        sqlx::query("INSERT INTO job_sources (id, name, url, adapter, created_at, updated_at) VALUES (1, 'Company', 'https://boards.greenhouse.io/company', 'greenhouse', 1, 1)").execute(&pool).await.expect("source fixture");
        sqlx::query("INSERT INTO source_configs (source_id, schema_version, config_json) VALUES (1, 1, '{}')").execute(&pool).await.expect("source config fixture");
        sqlx::query("INSERT INTO jobs (id, title, first_seen_at, last_seen_at, content_hash, created_at, updated_at) VALUES (1, 'Engineer', 1, 1, 'hash', 1, 1)").execute(&pool).await.expect("job fixture");
        sqlx::query("INSERT INTO job_source_entries (job_id, source_id, external_id, original_url, content_hash, first_seen_at, last_seen_at, scope_revision) VALUES (1, 1, 'ext-1', 'https://boards.greenhouse.io/company/jobs/1', 'hash', 1, 1, 1)").execute(&pool).await.expect("entry fixture");
        sqlx::query("INSERT INTO scan_runs (id, trigger, state, started_at, finished_at) VALUES (1, 'manual', 'succeeded', 1, 2)").execute(&pool).await.expect("history fixture");
        sqlx::query("INSERT INTO scan_source_runs (scan_run_id, source_id, state, started_at, finished_at, complete, scope_revision) VALUES (1, 1, 'succeeded', 1, 2, 1, 1)").execute(&pool).await.expect("source history fixture");
        pool.close().await;

        let app = initialize_at_with_available_space(root.path(), Some(u64::MAX))
            .await
            .expect("upgrade v2 database");
        let epoch: String =
            sqlx::query_scalar("SELECT value FROM app_metadata WHERE key='schema_epoch'")
                .fetch_one(&app.database)
                .await
                .expect("new epoch");
        let jobs: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs")
            .fetch_one(&app.database)
            .await
            .expect("jobs preserved");
        let history: i64 = sqlx::query_scalar("SELECT count(*) FROM scan_source_runs")
            .fetch_one(&app.database)
            .await
            .expect("history preserved");
        let index_exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='index' AND name='idx_job_sources_adapter_board')").fetch_one(&app.database).await.expect("new index");
        let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&app.database)
            .await
            .expect("integrity");
        assert_eq!(
            (
                epoch.as_str(),
                jobs,
                history,
                index_exists,
                integrity.as_str()
            ),
            ("4", 1, 1, true, "ok")
        );
        let foreign_key_violations: i64 =
            sqlx::query_scalar("SELECT count(*) FROM pragma_foreign_key_check")
                .fetch_one(&app.database)
                .await
                .expect("foreign key integrity");
        assert_eq!(foreign_key_violations, 0);
        // 0011 recria job_sources: a fonte antiga continua ligada às entradas,
        // as chaves estrangeiras voltam ligadas e os adapters de API entram.
        let foreign_keys: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
            .fetch_one(&app.database)
            .await
            .expect("foreign keys pragma");
        assert_eq!(foreign_keys, 1);
        sqlx::query("INSERT INTO job_sources (name, url, adapter, created_at, updated_at) VALUES ('Himalayas', 'https://himalayas.app', 'himalayas', 1, 1)").execute(&app.database).await.expect("api adapter allowed");
        assert!(sqlx::query("INSERT INTO job_sources (name, url, adapter, created_at, updated_at) VALUES ('X', 'https://x.example', 'scraper', 1, 1)").execute(&app.database).await.is_err());
        assert!(sqlx::query("DELETE FROM job_sources WHERE id = 1")
            .execute(&app.database)
            .await
            .is_err());
        app.database.close().await;

        let reopened = initialize_at_with_available_space(root.path(), Some(u64::MAX))
            .await
            .expect("idempotent reopen");
        let jobs_after_reopen: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs")
            .fetch_one(&reopened.database)
            .await
            .expect("reopened jobs");
        let backups = std::fs::read_dir(root.path().join("recovery"))
            .expect("recovery directory")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "db")
            })
            .count();
        assert_eq!(jobs_after_reopen, 1);
        assert_eq!(backups, 1);
        reopened.database.close().await;
        let backup_path = std::fs::read_dir(root.path().join("recovery"))
            .expect("recovery directory")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|extension| extension == "db"))
            .expect("pre-migration backup exists");
        let backup = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(backup_path))
            .await
            .expect("open pre-migration backup");
        let backup_jobs: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs")
            .fetch_one(&backup)
            .await
            .expect("backup retains jobs");
        let backup_integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&backup)
            .await
            .expect("backup integrity");
        assert_eq!((backup_jobs, backup_integrity.as_str()), (1, "ok"));
        backup.close().await;
    }

    #[tokio::test]
    async fn duplicate_boards_abort_upgrade_without_deleting_records() {
        let root = tempfile::tempdir().expect("temporary directory");
        let migrations_dir = root.path().join("legacy-migrations");
        std::fs::create_dir_all(&migrations_dir).expect("legacy migrations directory");
        for name in ["0001_initial.sql", "0002_jobs_and_sources.sql"] {
            std::fs::copy(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("migrations")
                    .join(name),
                migrations_dir.join(name),
            )
            .expect("copy v2 migration");
        }
        let database_path = root.path().join("database").join("career.db");
        std::fs::create_dir_all(database_path.parent().unwrap()).expect("database directory");
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&database_path)
                    .create_if_missing(true)
                    .foreign_keys(true),
            )
            .await
            .expect("legacy database");
        sqlx::migrate::Migrator::new(migrations_dir.clone())
            .await
            .expect("legacy migrator")
            .run(&pool)
            .await
            .expect("apply v2");
        for id in 1..=2 {
            sqlx::query("INSERT INTO job_sources (id, name, url, adapter, created_at, updated_at) VALUES (?, ?, 'https://boards.greenhouse.io/company', 'greenhouse', 1, 1)").bind(id).bind(format!("Company {id}")).execute(&pool).await.expect("duplicate board fixture");
        }
        pool.close().await;
        let result = initialize_at_with_available_space(root.path(), Some(u64::MAX)).await;
        assert!(matches!(result, Err(BootstrapError::DuplicateBoards)));
        let check = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(&database_path))
            .await
            .expect("reopen preserved database");
        let sources: i64 = sqlx::query_scalar("SELECT count(*) FROM job_sources")
            .fetch_one(&check)
            .await
            .expect("sources retained");
        let backups = std::fs::read_dir(root.path().join("recovery"))
            .expect("recovery directory")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "db")
            })
            .count();
        assert_eq!(sources, 2);
        assert_eq!(backups, 1);
        check.close().await;
    }

    #[tokio::test]
    async fn embedded_migrations_create_initial_schema_idempotently() {
        let options = SqliteConnectOptions::new()
            .filename(":memory:")
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .expect("memory database");
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("first migration");
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("repeat migration");
        let value: String = sqlx::query_scalar("SELECT value FROM app_metadata WHERE key = ?")
            .bind("schema_epoch")
            .fetch_one(&pool)
            .await
            .expect("schema epoch");
        assert_eq!(value, "4");
    }

    #[tokio::test]
    async fn existing_database_is_backed_up_before_migration() {
        let root = tempfile::tempdir().expect("temporary directory");
        let database_path = root.path().join("database").join("career.db");
        std::fs::create_dir_all(database_path.parent().expect("database directory"))
            .expect("database directory creation");
        let database = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&database_path)
                    .create_if_missing(true),
            )
            .await
            .expect("existing database");
        sqlx::query("CREATE TABLE preserved_data (value TEXT NOT NULL)")
            .execute(&database)
            .await
            .expect("existing data table");
        sqlx::query("INSERT INTO preserved_data (value) VALUES (?)")
            .bind("keep")
            .execute(&database)
            .await
            .expect("existing data");
        database.close().await;

        let state = initialize_at_with_available_space(root.path(), Some(u64::MAX))
            .await
            .expect("bootstrap existing database");
        let backup_path = std::fs::read_dir(root.path().join("recovery"))
            .expect("recovery directory")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("pre-migration-"))
                    && path.extension().is_some_and(|extension| extension == "db")
            })
            .expect("validated pre-migration backup");
        let backup = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(backup_path))
            .await
            .expect("open backup");
        let value: String = sqlx::query_scalar("SELECT value FROM preserved_data")
            .fetch_one(&backup)
            .await
            .expect("preserved backup content");

        assert_eq!(value, "keep");
        assert!(state.database_path.exists());
        backup.close().await;
        state.database.close().await;
    }

    #[tokio::test]
    async fn insufficient_space_preserves_original_and_does_not_promote_backup() {
        let root = tempfile::tempdir().expect("temporary directory");
        let database_path = root.path().join("database").join("career.db");
        std::fs::create_dir_all(database_path.parent().expect("database directory"))
            .expect("database directory creation");
        let database = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&database_path)
                    .create_if_missing(true),
            )
            .await
            .expect("create database");
        sqlx::query("CREATE TABLE preserved_data (value TEXT NOT NULL)")
            .execute(&database)
            .await
            .expect("create data table");
        sqlx::query("INSERT INTO preserved_data (value) VALUES ('keep')")
            .execute(&database)
            .await
            .expect("insert data");
        database.close().await;
        let result = initialize_at_with_available_space(root.path(), Some(0)).await;
        assert!(matches!(result, Err(BootstrapError::InsufficientSpace(_))));
        let preserved = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(&database_path))
            .await
            .expect("reopen preserved database");
        let value: String = sqlx::query_scalar("SELECT value FROM preserved_data")
            .fetch_one(&preserved)
            .await
            .expect("preserved data remains readable");
        assert_eq!(value, "keep");
        preserved.close().await;
        let recovery = std::fs::read_dir(root.path().join("recovery")).expect("recovery directory");
        assert!(!recovery.filter_map(Result::ok).any(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "db")
        }));
    }

    #[tokio::test]
    async fn failed_migration_keeps_original_data_and_a_valid_recovery_snapshot() {
        let root = tempfile::tempdir().expect("temporary directory");
        let database_path = root.path().join("database").join("career.db");
        std::fs::create_dir_all(database_path.parent().expect("database directory"))
            .expect("database directory creation");
        let database = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&database_path)
                    .create_if_missing(true),
            )
            .await
            .expect("create database");
        sqlx::query("CREATE TABLE preserved_data (value TEXT NOT NULL)")
            .execute(&database)
            .await
            .expect("create data table");
        sqlx::query("INSERT INTO preserved_data (value) VALUES ('keep')")
            .execute(&database)
            .await
            .expect("insert preserved data");
        sqlx::query("CREATE TABLE _sqlx_migrations (version BIGINT PRIMARY KEY, description TEXT NOT NULL, installed_on BIGINT NOT NULL, success BOOLEAN NOT NULL, checksum BLOB NOT NULL, execution_time BIGINT NOT NULL)")
            .execute(&database)
            .await
            .expect("migration ledger");
        sqlx::query("INSERT INTO _sqlx_migrations (version, description, installed_on, success, checksum, execution_time) VALUES (99, 'interrupted', 0, 0, X'', 0)")
            .execute(&database)
            .await
            .expect("interrupted migration marker");
        database.close().await;

        let result = initialize_at_with_available_space(root.path(), Some(u64::MAX)).await;
        assert!(matches!(result, Err(BootstrapError::Migration(_))));
        let original = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(&database_path))
            .await
            .expect("reopen original database");
        let original_value: String = sqlx::query_scalar("SELECT value FROM preserved_data")
            .fetch_one(&original)
            .await
            .expect("original data remains readable");
        assert_eq!(original_value, "keep");
        original.close().await;

        let backup_path = std::fs::read_dir(root.path().join("recovery"))
            .expect("recovery directory")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|extension| extension == "db"))
            .expect("validated snapshot after failed migration");
        let backup = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(backup_path))
            .await
            .expect("open recovery snapshot");
        let backup_value: String = sqlx::query_scalar("SELECT value FROM preserved_data")
            .fetch_one(&backup)
            .await
            .expect("snapshot data remains readable");
        assert_eq!(backup_value, "keep");
        backup.close().await;
    }

    #[tokio::test]
    async fn altered_v2_checksum_stops_upgrade_and_preserves_database_and_snapshot() {
        let root = tempfile::tempdir().expect("temporary directory");
        let migrations_dir = root.path().join("legacy-migrations");
        std::fs::create_dir_all(&migrations_dir).expect("legacy migrations directory");
        for name in ["0001_initial.sql", "0002_jobs_and_sources.sql"] {
            let source = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("migrations")
                .join(name);
            std::fs::copy(source, migrations_dir.join(name)).expect("copy original migration");
        }
        let database_path = root.path().join("database").join("career.db");
        std::fs::create_dir_all(database_path.parent().expect("database directory"))
            .expect("database directory creation");
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&database_path)
                    .create_if_missing(true)
                    .foreign_keys(true),
            )
            .await
            .expect("legacy database");
        sqlx::migrate::Migrator::new(migrations_dir)
            .await
            .expect("legacy migrator")
            .run(&pool)
            .await
            .expect("apply original v2 migrations");
        sqlx::query("CREATE TABLE preserved_data (value TEXT NOT NULL)")
            .execute(&pool)
            .await
            .expect("create preservation fixture");
        sqlx::query("INSERT INTO preserved_data (value) VALUES ('keep')")
            .execute(&pool)
            .await
            .expect("insert preservation fixture");
        sqlx::query("UPDATE _sqlx_migrations SET checksum = zeroblob(48) WHERE version = 2")
            .execute(&pool)
            .await
            .expect("simulate checksum from altered published migration");
        pool.close().await;

        let result = initialize_at_with_available_space(root.path(), Some(u64::MAX)).await;
        assert!(matches!(
            result,
            Err(BootstrapError::MigrationVersionMismatch { version: 2 })
        ));
        let original = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(&database_path))
            .await
            .expect("reopen original database");
        let value: String = sqlx::query_scalar("SELECT value FROM preserved_data")
            .fetch_one(&original)
            .await
            .expect("preserved record remains");
        assert_eq!(value, "keep");
        let epoch: String =
            sqlx::query_scalar("SELECT value FROM app_metadata WHERE key='schema_epoch'")
                .fetch_one(&original)
                .await
                .expect("schema remains at v2");
        assert_eq!(epoch, "2");
        original.close().await;

        let backup_path = std::fs::read_dir(root.path().join("recovery"))
            .expect("recovery directory")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|extension| extension == "db"))
            .expect("pre-migration snapshot");
        let backup = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(backup_path))
            .await
            .expect("open snapshot");
        let backup_value: String = sqlx::query_scalar("SELECT value FROM preserved_data")
            .fetch_one(&backup)
            .await
            .expect("snapshot retained record");
        assert_eq!(backup_value, "keep");
        let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&backup)
            .await
            .expect("snapshot integrity check");
        assert_eq!(integrity, "ok");
        backup.close().await;
    }

    #[tokio::test]
    async fn corrupt_database_fails_without_deleting_or_promoting_a_backup() {
        let root = tempfile::tempdir().expect("temporary directory");
        let database_path = root.path().join("database").join("career.db");
        std::fs::create_dir_all(database_path.parent().expect("database directory"))
            .expect("database directory creation");
        let invalid_bytes = b"not a SQLite database";
        std::fs::write(&database_path, invalid_bytes).expect("corrupt fixture");

        assert!(
            initialize_at_with_available_space(root.path(), Some(u64::MAX))
                .await
                .is_err()
        );
        assert_eq!(
            std::fs::read(&database_path).expect("preserved original"),
            invalid_bytes
        );
        let recovery = std::fs::read_dir(root.path().join("recovery")).expect("recovery directory");
        assert!(!recovery.filter_map(Result::ok).any(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "db")
        }));
    }

    /// Banco criado por um build com as migrations em CRLF (mesmo SQL): abre,
    /// recebe as migrations novas e o histórico fica com os checksums deste
    /// build. Era o "127.0.0.1"/recuperação depois de instalar por cima.
    #[tokio::test]
    async fn database_from_a_crlf_build_opens_and_migrates() {
        use sha2::{Digest, Sha384};
        let root = tempfile::tempdir().expect("root");
        let database_path = root.path().join("database").join("career.db");
        std::fs::create_dir_all(database_path.parent().expect("dir")).expect("dir");
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&database_path)
                    .create_if_missing(true)
                    .foreign_keys(true),
            )
            .await
            .expect("database");
        let mut older = sqlx::migrate!("./migrations");
        older.migrations = std::borrow::Cow::Owned(
            older
                .migrations
                .iter()
                .filter(|migration| migration.version <= 12)
                .cloned()
                .collect(),
        );
        older.run(&pool).await.expect("apply up to 12");
        for migration in older.migrations.iter() {
            let crlf = migration.sql.replace("\r\n", "\n").replace('\n', "\r\n");
            sqlx::query("UPDATE _sqlx_migrations SET checksum = ? WHERE version = ?")
                .bind(Sha384::digest(crlf.as_bytes()).to_vec())
                .bind(migration.version)
                .execute(&pool)
                .await
                .expect("crlf ledger");
        }
        pool.close().await;

        let state = initialize_at_with_available_space(root.path(), Some(u64::MAX))
            .await
            .expect("opens instead of recovery mode");
        let rows: Vec<(i64, Vec<u8>)> =
            sqlx::query_as("SELECT version, checksum FROM _sqlx_migrations ORDER BY version")
                .fetch_all(&state.database)
                .await
                .expect("ledger");
        let expected: Vec<(i64, Vec<u8>)> = MIGRATOR
            .iter()
            .map(|migration| (migration.version, migration.checksum.to_vec()))
            .collect();
        assert_eq!(rows, expected);
        state.database.close().await;
    }
}
