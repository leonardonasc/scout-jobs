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
    /// Importação validada aguardando confirmação do usuário.
    pub pending_restore: std::sync::Mutex<Option<crate::data_transfer::PendingRestore>>,
    /// Arquivo protegido por senha escolhido na importação, aguardando a senha.
    pub locked_import: std::sync::Mutex<Option<PathBuf>>,
}
