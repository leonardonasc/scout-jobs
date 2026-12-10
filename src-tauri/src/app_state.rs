use std::path::PathBuf;

use sqlx::SqlitePool;

pub struct AppState {
    pub database: SqlitePool,
    pub database_path: PathBuf,
    pub app_data_dir: PathBuf,
}
