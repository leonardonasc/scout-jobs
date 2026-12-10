use std::path::Path;

use sqlx::{sqlite::SqliteConnectOptions, sqlite::SqlitePoolOptions};
use tauri::{AppHandle, Manager};

use crate::app_state::AppState;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

#[derive(Debug, thiserror::Error)]
pub enum BootstrapError {
    #[error("não foi possível preparar os diretórios de dados")]
    Directory(#[from] std::io::Error),
    #[error("não foi possível abrir o banco local")]
    Database(#[from] sqlx::Error),
    #[error("não foi possível aplicar as migrations locais")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("diretório local do aplicativo indisponível")]
    AppData(#[from] tauri::Error),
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

pub async fn initialize(app: &AppHandle) -> Result<AppState, BootstrapError> {
    let app_data_dir = app.path().app_local_data_dir()?;
    initialize_at(&app_data_dir).await
}

async fn initialize_at(app_data_dir: &Path) -> Result<AppState, BootstrapError> {
    prepare_data_directories(app_data_dir)?;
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
    if existing_database && has_pending_migrations(&database).await? {
        backup_before_migration(&database, app_data_dir).await?;
    }
    MIGRATOR.run(&database).await?;

    Ok(AppState {
        database,
        database_path,
        app_data_dir: app_data_dir.to_path_buf(),
    })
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
) -> Result<(), BootstrapError> {
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let backup_path = app_data_dir
        .join("recovery")
        .join(format!("pre-migration-{timestamp}.db"));

    sqlx::query("VACUUM INTO ?")
        .bind(backup_path.to_string_lossy().as_ref())
        .execute(database)
        .await?;

    Ok(())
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
    fn bootstrap_directories_are_idempotent() {
        let root = tempfile::tempdir().expect("temporary directory");
        let first = create_data_directories(root.path()).expect("first bootstrap");
        let second = create_data_directories(root.path()).expect("second bootstrap");
        assert_eq!(first, second);
        assert!(first.iter().all(|path| path.is_dir()));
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
        assert_eq!(value, "1");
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

        let state = initialize_at(root.path())
            .await
            .expect("bootstrap existing database");
        let backup_path = std::fs::read_dir(root.path().join("recovery"))
            .expect("recovery directory")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("pre-migration-"))
            })
            .expect("pre-migration backup");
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
}
