use std::collections::HashSet;
use std::path::PathBuf;

use sqlx::SqlitePool;
use tokio::sync::{Mutex, Semaphore};

pub struct AppState {
    pub database: SqlitePool,
    pub database_path: PathBuf,
    pub app_data_dir: PathBuf,
    pub writer: Mutex<()>,
    pub collecting_sources: std::sync::Mutex<HashSet<i64>>,
    pub public_boards_domain: Semaphore,
}
