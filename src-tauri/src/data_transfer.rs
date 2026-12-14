//! Exportar e importar todos os dados do usuário em um único arquivo
//! versionado (`.scoutbackup`), para trocar de computador sem recadastrar.
//!
//! Formato (ZIP): `manifest.json` + `career.db` (snapshot `VACUUM INTO` do
//! SQLite, com integridade verificada). A importação valida formato, hash,
//! integridade e versão do schema; backups antigos são migrados numa cópia
//! temporária, backups de versão mais nova são recusados. A troca dos dados é
//! uma única transação SQLite sobre o banco aberto, precedida de um snapshot
//! de segurança em `recovery/`. Os caminhos vêm do diálogo nativo aberto pelo
//! Rust; o frontend nunca recebe acesso ao filesystem.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Connection, SqlitePool};
use tauri::{AppHandle, Emitter, State};

use crate::app_state::AppState;
use crate::bootstrap;

pub const BACKUP_EXTENSION: &str = "scoutbackup";
const FORMAT: &str = "scout-backup";
const FORMAT_VERSION: u32 = 1;
const MANIFEST_ENTRY: &str = "manifest.json";
const DATABASE_ENTRY: &str = "career.db";
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
/// O banco inteiro precisa caber na cota operacional; nada maior é aceito.
const MAX_DATABASE_BYTES: u64 = 4_000_000_000;
const MAX_ARCHIVE_ENTRIES: usize = 16;
const STAGING_PREFIX: &str = "restore-";

#[derive(Debug, thiserror::Error)]
pub enum TransferError {
    #[error("O arquivo não é um backup do Scout ou está danificado.")]
    NotABackup,
    #[error("O backup está corrompido: o conteúdo não confere com o manifesto.")]
    Corrupted,
    #[error("Este backup foi criado por uma versão mais nova do Scout. Atualize o aplicativo antes de importar.")]
    NewerVersion,
    #[error(
        "O histórico de versões do backup não é compatível com este aplicativo. Nada foi alterado."
    )]
    IncompatibleSchema,
    #[error("O backup é maior que o limite de dados gerenciados.")]
    TooLarge,
    #[error("Não há espaço suficiente para importar com segurança: {0}")]
    InsufficientSpace(String),
    #[error("Há uma coleta em andamento. Aguarde terminar e tente de novo.")]
    Busy,
    #[error("A importação expirou ou já foi usada. Escolha o arquivo novamente.")]
    UnknownToken,
    #[error("Não foi possível ler ou gravar o arquivo escolhido.")]
    Io(#[from] std::io::Error),
    #[error("Falha no banco local; nenhum dado foi substituído.")]
    Database(#[from] sqlx::Error),
    #[error("Falha ao migrar o backup para a versão atual; nenhum dado foi substituído.")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("O diálogo de arquivos não pôde ser aberto.")]
    Dialog,
    #[error("Falha interna ao processar o backup.")]
    Task(#[from] tokio::task::JoinError),
    #[error("Este backup é protegido por senha.")]
    PasswordRequired,
    #[error("{0}")]
    Crypto(#[from] crate::backup_crypto::CryptoError),
}

impl From<zip::result::ZipError> for TransferError {
    fn from(error: zip::result::ZipError) -> Self {
        match error {
            zip::result::ZipError::Io(error) => Self::Io(error),
            _ => Self::NotABackup,
        }
    }
}

impl From<bootstrap::BootstrapError> for TransferError {
    fn from(error: bootstrap::BootstrapError) -> Self {
        match error {
            bootstrap::BootstrapError::InsufficientSpace(reason) => Self::InsufficientSpace(reason),
            bootstrap::BootstrapError::InvalidSnapshot => Self::Corrupted,
            bootstrap::BootstrapError::DuplicateBoards => Self::IncompatibleSchema,
            bootstrap::BootstrapError::Database(error) => Self::Database(error),
            bootstrap::BootstrapError::Directory(error) => Self::Io(error),
            bootstrap::BootstrapError::BlockingTask(error) => Self::Task(error),
            _ => Self::IncompatibleSchema,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferIpcError {
    code: &'static str,
    message: String,
    retryable: bool,
}

impl From<TransferError> for TransferIpcError {
    fn from(error: TransferError) -> Self {
        let (code, retryable) = match &error {
            TransferError::NotABackup => ("not_a_backup", false),
            TransferError::Corrupted => ("backup_corrupted", false),
            TransferError::NewerVersion => ("backup_newer_version", false),
            TransferError::IncompatibleSchema => ("backup_incompatible", false),
            TransferError::TooLarge => ("backup_too_large", false),
            TransferError::InsufficientSpace(_) => ("insufficient_space", true),
            TransferError::Busy => ("busy", true),
            TransferError::UnknownToken => ("import_expired", false),
            TransferError::Io(_) => ("io_error", true),
            TransferError::Database(_) | TransferError::Migration(_) => ("database_error", true),
            TransferError::Dialog => ("dialog_unavailable", true),
            TransferError::Task(_) => ("internal_error", true),
            TransferError::PasswordRequired => ("password_required", false),
            TransferError::Crypto(crate::backup_crypto::CryptoError::WeakPassword) => {
                ("weak_password", false)
            }
            TransferError::Crypto(crate::backup_crypto::CryptoError::WrongPasswordOrCorrupted) => {
                ("wrong_password", false)
            }
            TransferError::Crypto(_) => ("not_a_backup", false),
        };
        Self {
            code,
            message: error.to_string(),
            retryable,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Manifest {
    format: String,
    format_version: u32,
    app_version: String,
    schema_version: i64,
    pub(crate) created_at: i64,
    pub(crate) database: ManifestDatabase,
    counts: DataCounts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ManifestDatabase {
    entry: String,
    pub(crate) bytes: u64,
    sha256: String,
}

/// Contagens exibidas na exportação e no resumo antes de substituir.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DataCounts {
    pub profile_name: Option<String>,
    pub experiences: i64,
    pub projects: i64,
    pub educations: i64,
    pub certifications: i64,
    pub languages: i64,
    pub skills: i64,
    pub directions: i64,
    pub sources: i64,
    pub jobs: i64,
    pub scan_runs: i64,
    pub applications: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSummary {
    pub file_name: String,
    pub bytes: u64,
    pub counts: DataCounts,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub token: String,
    pub file_name: String,
    pub created_at: i64,
    pub app_version: String,
    pub schema_version: i64,
    /// O backup veio de uma versão anterior do schema e foi migrado na cópia.
    pub migrated: bool,
    pub incoming: DataCounts,
    pub current: DataCounts,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub counts: DataCounts,
    /// Nome do snapshot de segurança gravado em `recovery/` antes da troca.
    pub safety_backup: String,
}

pub struct PendingRestore {
    token: String,
    staging_path: PathBuf,
}

// ---------------------------------------------------------------- comandos

#[tauri::command]
pub async fn export_data(
    app: AppHandle,
    state: State<'_, AppState>,
    password: Option<String>,
) -> Result<Option<ExportSummary>, TransferIpcError> {
    let password = password.filter(|value| !value.is_empty());
    if let Some(password) = &password {
        crate::backup_crypto::validate_password(password).map_err(TransferError::from)?;
    }
    let suggested = format!("scout-dados-{}.{BACKUP_EXTENSION}", today_label());
    let Some(destination) = pick_path(&app, Some(suggested)).await? else {
        return Ok(None);
    };
    match password {
        None => Ok(Some(export_to(&state, &destination).await?)),
        Some(password) => Ok(Some(
            export_encrypted(&state, &destination, password).await?,
        )),
    }
}

/// Exporta para um temporário e cifra com a senha; o arquivo em claro nunca
/// fica no destino e é apagado ao final.
pub(crate) async fn export_encrypted(
    state: &AppState,
    destination: &Path,
    password: String,
) -> Result<ExportSummary, TransferError> {
    let staging_dir = state.app_data_dir.join("temp");
    std::fs::create_dir_all(&staging_dir)?;
    let plain = staging_dir.join(format!("export-{}.{BACKUP_EXTENSION}", unique_stamp()));
    let result = async {
        let summary = export_to(state, &plain).await?;
        bootstrap::ensure_growth_room(&state.app_data_dir, summary.bytes).await?;
        let partial = destination.with_extension(format!("{BACKUP_EXTENSION}.partial"));
        let (source, target, final_path) =
            (plain.clone(), partial.clone(), destination.to_path_buf());
        let bytes = tokio::task::spawn_blocking(move || {
            let sealed = crate::backup_crypto::encrypt_file(&source, &target, &password);
            if let Err(error) = sealed {
                let _ = std::fs::remove_file(&target);
                return Err(TransferError::from(error));
            }
            if final_path.exists() {
                std::fs::remove_file(&final_path)?;
            }
            std::fs::rename(&target, &final_path)?;
            Ok::<_, TransferError>(std::fs::metadata(&final_path)?.len())
        })
        .await??;
        Ok(ExportSummary {
            file_name: file_name(destination),
            bytes,
            counts: summary.counts,
        })
    }
    .await;
    let _ = std::fs::remove_file(&plain);
    result
}

#[tauri::command]
pub async fn inspect_data_import(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ImportSummary>, TransferIpcError> {
    let Some(source) = pick_path(&app, None).await? else {
        return Ok(None);
    };
    *lock_locked(&state) = None;
    let check = source.clone();
    let encrypted = tokio::task::spawn_blocking(move || crate::backup_crypto::is_encrypted(&check))
        .await
        .map_err(TransferError::from)?
        .map_err(TransferError::from)?;
    if encrypted {
        // Guarda só o caminho escolhido no diálogo; a tela pede a senha.
        *lock_locked(&state) = Some(source);
        return Err(TransferError::PasswordRequired.into());
    }
    Ok(Some(stage_import(&state, &source).await?))
}

/// Segunda etapa da importação de um arquivo protegido: decifra numa cópia
/// temporária (apagada no fim) e segue o fluxo normal de conferência.
#[tauri::command]
pub async fn unlock_data_import(
    state: State<'_, AppState>,
    password: String,
) -> Result<ImportSummary, TransferIpcError> {
    let Some(source) = lock_locked(&state).clone() else {
        return Err(TransferError::UnknownToken.into());
    };
    let summary = stage_encrypted(&state, &source, password).await?;
    *lock_locked(&state) = None;
    Ok(summary)
}

#[tauri::command]
pub async fn cancel_locked_import(state: State<'_, AppState>) -> Result<(), TransferIpcError> {
    *lock_locked(&state) = None;
    Ok(())
}

pub(crate) async fn stage_encrypted(
    state: &AppState,
    source: &Path,
    password: String,
) -> Result<ImportSummary, TransferError> {
    let bytes = std::fs::metadata(source)?.len();
    bootstrap::ensure_growth_room(&state.app_data_dir, bytes).await?;
    let staging_dir = state.app_data_dir.join("temp");
    std::fs::create_dir_all(&staging_dir)?;
    let plain = staging_dir.join(format!("import-{}.{BACKUP_EXTENSION}", unique_stamp()));
    let result = async {
        let (from, to) = (source.to_path_buf(), plain.clone());
        tokio::task::spawn_blocking(move || {
            crate::backup_crypto::decrypt_file(&from, &to, &password)
        })
        .await??;
        let mut summary = stage_import(state, &plain).await?;
        summary.file_name = file_name(source);
        Ok(summary)
    }
    .await;
    let _ = std::fs::remove_file(&plain);
    result
}

fn lock_locked(state: &AppState) -> std::sync::MutexGuard<'_, Option<PathBuf>> {
    state
        .locked_import
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[tauri::command]
pub async fn confirm_data_import(
    app: AppHandle,
    state: State<'_, AppState>,
    token: String,
) -> Result<RestoreResult, TransferIpcError> {
    let result = apply_import(&state, &token).await?;
    let _ = app.emit("profile:changed", serde_json::Value::Null);
    let _ = app.emit("jobs:changed", serde_json::json!({ "restored": true }));
    let _ = app.emit("scan:updated", serde_json::json!({ "restored": true }));
    Ok(result)
}

/// Apaga o perfil inteiro (dados pessoais, seções e preferências) a pedido do
/// usuário, depois de um snapshot de segurança. Vagas, fontes e histórico ficam.
#[tauri::command]
pub async fn clear_profile(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<RestoreResult, TransferIpcError> {
    let result = clear_profile_data(&state).await?;
    let _ = app.emit("profile:changed", serde_json::Value::Null);
    crate::profile::commands::schedule_match_refresh(&app);
    Ok(result)
}

#[tauri::command]
pub async fn cancel_data_import(
    state: State<'_, AppState>,
    token: String,
) -> Result<(), TransferIpcError> {
    discard_pending(&state, Some(&token));
    Ok(())
}

/// Diálogo nativo aberto pelo Rust: salvar quando há nome sugerido, abrir caso contrário.
async fn pick_path(
    app: &AppHandle,
    suggested_name: Option<String>,
) -> Result<Option<PathBuf>, TransferError> {
    use tauri_plugin_dialog::DialogExt;

    let (sender, receiver) = tokio::sync::oneshot::channel();
    let dialog = app
        .dialog()
        .file()
        .add_filter("Backup do Scout", &[BACKUP_EXTENSION]);
    match suggested_name {
        Some(name) => dialog.set_file_name(name).save_file(move |path| {
            let _ = sender.send(path);
        }),
        None => dialog.pick_file(move |path| {
            let _ = sender.send(path);
        }),
    }
    let picked = receiver.await.map_err(|_| TransferError::Dialog)?;
    match picked {
        None => Ok(None),
        Some(path) => path
            .into_path()
            .map(Some)
            .map_err(|_| TransferError::Dialog),
    }
}

// ---------------------------------------------------------------- exportar

pub(crate) async fn export_to(
    state: &AppState,
    destination: &Path,
) -> Result<ExportSummary, TransferError> {
    let snapshot_bytes = logical_size(&state.database).await?;
    bootstrap::ensure_growth_room(&state.app_data_dir, snapshot_bytes).await?;

    let staging_dir = state.app_data_dir.join("temp");
    std::fs::create_dir_all(&staging_dir)?;
    let stamp = unique_stamp();
    let staging = staging_dir.join(format!("export-{stamp}.partial"));
    let validated = staging_dir.join(format!("export-{stamp}.db"));

    let result = async {
        sqlx::query("VACUUM INTO ?")
            .bind(staging.to_string_lossy().as_ref())
            .execute(&state.database)
            .await?;
        bootstrap::validate_and_promote_snapshot(&staging, &validated).await?;

        let counts = count_data(&state.database).await?;
        let manifest = Manifest {
            format: FORMAT.into(),
            format_version: FORMAT_VERSION,
            app_version: env!("CARGO_PKG_VERSION").into(),
            schema_version: schema_version(&state.database).await?,
            created_at: now_millis(),
            database: ManifestDatabase {
                entry: DATABASE_ENTRY.into(),
                bytes: 0,
                sha256: String::new(),
            },
            counts: counts.clone(),
        };
        let validated_path = validated.clone();
        let destination = destination.to_path_buf();
        let bytes = tokio::task::spawn_blocking(move || {
            write_archive(&validated_path, &destination, manifest)
        })
        .await??;
        Ok::<_, TransferError>((counts, bytes))
    }
    .await;

    let _ = std::fs::remove_file(&staging);
    let _ = std::fs::remove_file(&validated);
    let (counts, bytes) = result?;
    Ok(ExportSummary {
        file_name: file_name(destination),
        bytes,
        counts,
    })
}

fn write_archive(
    database: &Path,
    destination: &Path,
    mut manifest: Manifest,
) -> Result<u64, TransferError> {
    let (sha256, bytes) = hash_file(database)?;
    manifest.database.sha256 = sha256;
    manifest.database.bytes = bytes;
    let manifest_json =
        serde_json::to_vec_pretty(&manifest).map_err(|_| TransferError::Corrupted)?;

    // Grava ao lado do destino e renomeia: um arquivo incompleto nunca fica com o nome final.
    let partial = destination.with_extension(format!("{BACKUP_EXTENSION}.partial"));
    let written = (|| {
        let file = std::fs::File::create(&partial)?;
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(bytes > u32::MAX as u64);
        zip.start_file(MANIFEST_ENTRY, options)?;
        zip.write_all(&manifest_json)?;
        zip.start_file(DATABASE_ENTRY, options)?;
        let mut source = std::fs::File::open(database)?;
        std::io::copy(&mut source, &mut zip)?;
        let file = zip.finish()?;
        file.sync_all()?;
        Ok::<_, TransferError>(())
    })();
    if let Err(error) = written {
        let _ = std::fs::remove_file(&partial);
        return Err(error);
    }
    if destination.exists() {
        std::fs::remove_file(destination)?;
    }
    std::fs::rename(&partial, destination)?;
    Ok(std::fs::metadata(destination)?.len())
}

// ---------------------------------------------------------------- importar

pub(crate) async fn stage_import(
    state: &AppState,
    source: &Path,
) -> Result<ImportSummary, TransferError> {
    discard_pending(state, None);

    let staging_dir = state.app_data_dir.join("temp");
    std::fs::create_dir_all(&staging_dir)?;
    let staging = staging_dir.join(format!("{STAGING_PREFIX}{}.db", unique_stamp()));

    let result = async {
        let source_path = source.to_path_buf();
        let staging_path = staging.clone();
        let app_data_dir = state.app_data_dir.clone();
        let manifest = {
            let source_path = source_path.clone();
            tokio::task::spawn_blocking(move || read_manifest(&source_path)).await??
        };
        // Cópia temporária, snapshot de segurança e margem de migration.
        bootstrap::ensure_growth_room(&app_data_dir, manifest.database.bytes.saturating_mul(2))
            .await?;
        let expected = manifest.database.clone();
        tokio::task::spawn_blocking(move || {
            extract_database(&source_path, &staging_path, &expected)
        })
        .await??;

        let migrated = prepare_snapshot(&staging).await?;
        let snapshot = open_snapshot(&staging, true).await?;
        let incoming = count_data(&snapshot).await;
        snapshot.close().await;
        let incoming = incoming?;
        let current = count_data(&state.database).await?;

        let token: String = sqlx::query_scalar("SELECT lower(hex(randomblob(16)))")
            .fetch_one(&state.database)
            .await?;
        Ok::<_, TransferError>(ImportSummary {
            token,
            file_name: file_name(source),
            created_at: manifest.created_at,
            app_version: manifest.app_version,
            schema_version: manifest.schema_version,
            migrated,
            incoming,
            current,
        })
    }
    .await;

    match result {
        Ok(summary) => {
            let mut pending = lock_pending(state);
            *pending = Some(PendingRestore {
                token: summary.token.clone(),
                staging_path: staging,
            });
            Ok(summary)
        }
        Err(error) => {
            remove_database_files(&staging);
            Err(error)
        }
    }
}

fn open_archive(source: &Path) -> Result<zip::ZipArchive<std::fs::File>, TransferError> {
    let file = std::fs::File::open(source)?;
    let archive = zip::ZipArchive::new(file)?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(TransferError::NotABackup);
    }
    Ok(archive)
}

/// Data de criação de um backup, lendo só o manifesto (validado).
pub(crate) fn backup_created_at(source: &Path) -> Result<i64, TransferError> {
    read_manifest(source).map(|manifest| manifest.created_at)
}

/// Lê e valida o manifesto (formato, versão do formato e tamanho declarado).
pub(crate) fn read_manifest(source: &Path) -> Result<Manifest, TransferError> {
    let mut archive = open_archive(source)?;

    let manifest: Manifest = {
        let entry = archive.by_name(MANIFEST_ENTRY)?;
        let mut raw = Vec::new();
        entry.take(MAX_MANIFEST_BYTES + 1).read_to_end(&mut raw)?;
        if raw.len() as u64 > MAX_MANIFEST_BYTES {
            return Err(TransferError::NotABackup);
        }
        serde_json::from_slice(&raw).map_err(|_| TransferError::NotABackup)?
    };
    if manifest.format != FORMAT || manifest.database.entry != DATABASE_ENTRY {
        return Err(TransferError::NotABackup);
    }
    if manifest.format_version > FORMAT_VERSION {
        return Err(TransferError::NewerVersion);
    }
    if manifest.format_version == 0 {
        return Err(TransferError::NotABackup);
    }
    if manifest.database.bytes > MAX_DATABASE_BYTES {
        return Err(TransferError::TooLarge);
    }
    Ok(manifest)
}

/// Extrai o banco com limite real de bytes e confere o SHA-256 do manifesto.
pub(crate) fn extract_database(
    source: &Path,
    staging: &Path,
    expected: &ManifestDatabase,
) -> Result<(), TransferError> {
    let mut archive = open_archive(source)?;
    let mut entry = archive.by_name(DATABASE_ENTRY)?;
    let mut output = std::fs::File::create(staging)?;
    let mut hasher = Sha256::new();
    let mut total = 0_u64;
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let read = entry.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        total += read as u64;
        if total > expected.bytes {
            return Err(TransferError::Corrupted);
        }
        hasher.update(&buffer[..read]);
        output.write_all(&buffer[..read])?;
    }
    output.sync_all()?;
    let digest = format!("{:x}", hasher.finalize());
    if total != expected.bytes || !digest.eq_ignore_ascii_case(&expected.sha256) {
        return Err(TransferError::Corrupted);
    }
    Ok(())
}

/// Verifica integridade e histórico de migrations do snapshot e o atualiza
/// para o schema atual. Retorna `true` quando precisou migrar.
pub(crate) async fn prepare_snapshot(staging: &Path) -> Result<bool, TransferError> {
    let snapshot = open_snapshot(staging, false).await?;
    let outcome = async {
        let integrity: Vec<String> = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_all(&snapshot)
            .await
            .map_err(|_| TransferError::NotABackup)?;
        if integrity.len() != 1 || integrity[0] != "ok" {
            return Err(TransferError::Corrupted);
        }
        let has_ledger: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations')
               AND EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'app_metadata')",
        )
        .fetch_one(&snapshot)
        .await?;
        if !has_ledger {
            return Err(TransferError::NotABackup);
        }

        let applied: Vec<(i64, Vec<u8>, bool)> =
            sqlx::query_as("SELECT version, checksum, success FROM _sqlx_migrations")
                .fetch_all(&snapshot)
                .await?;
        let known: BTreeMap<i64, &[u8]> = bootstrap::MIGRATOR
            .iter()
            .filter(|migration| !migration.migration_type.is_down_migration())
            .map(|migration| (migration.version, migration.checksum.as_ref()))
            .collect();
        for (version, checksum, success) in &applied {
            match known.get(version) {
                None => return Err(TransferError::NewerVersion),
                Some(expected) if *expected != checksum.as_slice() || !success => {
                    return Err(TransferError::IncompatibleSchema)
                }
                Some(_) => {}
            }
        }
        let applied_versions: BTreeSet<i64> = applied.iter().map(|row| row.0).collect();
        let migrated = known.keys().any(|version| !applied_versions.contains(version));
        if migrated {
            bootstrap::ensure_source_boards_unique(&snapshot).await?;
            bootstrap::MIGRATOR.run(&snapshot).await?;
        }

        let violations = sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&snapshot)
            .await?;
        if !violations.is_empty() {
            return Err(TransferError::Corrupted);
        }
        Ok(migrated)
    }
    .await;
    // Sem WAL residual: o arquivo fica autocontido para o ATTACH.
    let _ = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
        .execute(&snapshot)
        .await;
    snapshot.close().await;
    outcome
}

pub(crate) async fn apply_import(
    state: &AppState,
    token: &str,
) -> Result<RestoreResult, TransferError> {
    let pending = {
        let mut slot = lock_pending(state);
        match slot.as_ref() {
            Some(pending) if pending.token == token => slot.take(),
            _ => None,
        }
    }
    .ok_or(TransferError::UnknownToken)?;

    let _writer = state.writer.lock().await;
    let busy = state
        .collecting_sources
        .lock()
        .map(|sources| !sources.is_empty())
        .unwrap_or(true);
    if busy {
        // Mantém a importação preparada para nova tentativa.
        *lock_pending(state) = Some(pending);
        return Err(TransferError::Busy);
    }

    let outcome = async {
        let safety_backup = safety_snapshot(state).await?;
        replace_all_data(&state.database, &pending.staging_path).await?;
        let counts = count_data(&state.database).await?;
        Ok::<_, TransferError>(RestoreResult {
            counts,
            safety_backup,
        })
    }
    .await;
    remove_database_files(&pending.staging_path);
    outcome
}

/// Tabelas do perfil, filhos antes dos pais (há `ON DELETE RESTRICT` para `profiles`).
/// O dicionário `skills` fica: só guarda nomes normalizados, sem vínculo pessoal.
const PROFILE_TABLES: &[&str] = &[
    "skill_evidence",
    "experience_skills",
    "project_skills",
    "profile_skills",
    "career_directions",
    "job_preferences",
    "experiences",
    "projects",
    "educations",
    "certifications",
    "languages",
    "profiles",
];

pub(crate) async fn clear_profile_data(state: &AppState) -> Result<RestoreResult, TransferError> {
    let _writer = state.writer.lock().await;
    let safety_backup = safety_snapshot(state).await?;
    let mut transaction = state.database.begin().await?;
    for table in PROFILE_TABLES {
        sqlx::query(&format!("DELETE FROM {}", quote(table)))
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(RestoreResult {
        counts: count_data(&state.database).await?,
        safety_backup,
    })
}

/// Snapshot validado do banco atual em `recovery/`, antes de qualquer troca.
async fn safety_snapshot(state: &AppState) -> Result<String, TransferError> {
    let estimate = logical_size(&state.database).await?;
    bootstrap::ensure_growth_room(&state.app_data_dir, estimate).await?;
    let recovery = state.app_data_dir.join("recovery");
    let staging_dir = recovery.join("staging");
    std::fs::create_dir_all(&staging_dir)?;
    let stamp = unique_stamp();
    let staging = staging_dir.join(format!("pre-restore-{stamp}.partial"));
    let name = format!("pre-restore-{stamp}.db");
    let target = recovery.join(&name);
    let result = async {
        sqlx::query("VACUUM INTO ?")
            .bind(staging.to_string_lossy().as_ref())
            .execute(&state.database)
            .await?;
        bootstrap::validate_and_promote_snapshot(&staging, &target).await?;
        Ok::<_, TransferError>(())
    }
    .await;
    if result.is_err() {
        let _ = std::fs::remove_file(&staging);
    }
    result.map(|()| name)
}

/// Substitui o conteúdo de todas as tabelas de dados numa única transação.
/// Qualquer falha desfaz tudo e o banco continua como estava.
async fn replace_all_data(database: &SqlitePool, snapshot: &Path) -> Result<(), TransferError> {
    let mut connection = database.acquire().await?;
    sqlx::query("ATTACH DATABASE ? AS restore_src")
        .bind(snapshot.to_string_lossy().as_ref())
        .execute(&mut *connection)
        .await?;

    let copied = async {
        let tables = ordered_tables(&mut connection).await?;
        sqlx::query("BEGIN IMMEDIATE").execute(&mut *connection).await?;
        let work = async {
            sqlx::query("PRAGMA defer_foreign_keys = ON")
                .execute(&mut *connection)
                .await?;
            // Filhos antes dos pais na exclusão (há ON DELETE RESTRICT), pais antes na inserção.
            for table in tables.iter().rev() {
                sqlx::query(&format!("DELETE FROM main.{}", quote(table)))
                    .execute(&mut *connection)
                    .await?;
            }
            for table in &tables {
                let columns: Vec<String> =
                    sqlx::query_scalar("SELECT name FROM pragma_table_info(?) ORDER BY cid")
                        .bind(table)
                        .fetch_all(&mut *connection)
                        .await?;
                let source_has_table: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM restore_src.sqlite_master WHERE type = 'table' AND name = ?)",
                )
                .bind(table)
                .fetch_one(&mut *connection)
                .await?;
                if !source_has_table {
                    return Err(TransferError::IncompatibleSchema);
                }
                let list = columns.iter().map(|c| quote(c)).collect::<Vec<_>>().join(", ");
                sqlx::query(&format!(
                    "INSERT INTO main.{table_q} ({list}) SELECT {list} FROM restore_src.{table_q}",
                    table_q = quote(table)
                ))
                .execute(&mut *connection)
                .await?;
            }
            let violations = sqlx::query("PRAGMA main.foreign_key_check")
                .fetch_all(&mut *connection)
                .await?;
            if !violations.is_empty() {
                return Err(TransferError::Corrupted);
            }
            Ok(())
        }
        .await;
        match work {
            Ok(()) => {
                sqlx::query("COMMIT").execute(&mut *connection).await?;
                Ok(())
            }
            Err(error) => {
                let _ = sqlx::query("ROLLBACK").execute(&mut *connection).await;
                Err(error)
            }
        }
    }
    .await;

    let detached = sqlx::query("DETACH DATABASE restore_src")
        .execute(&mut *connection)
        .await;
    if detached.is_err() {
        // Conexão em estado incerto: não volta ao pool.
        let _ = connection.detach().close().await;
    }
    copied
}

/// Tabelas de dados do banco atual em ordem de dependência (pais primeiro).
async fn ordered_tables(
    connection: &mut sqlx::SqliteConnection,
) -> Result<Vec<String>, TransferError> {
    let names: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM main.sqlite_master WHERE type = 'table'
           AND name NOT LIKE 'sqlite_%' AND name <> '_sqlx_migrations'
           -- Índice de busca é derivado de `jobs`: os gatilhos o refazem.
           AND name NOT LIKE 'jobs_fts%' ORDER BY name",
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut parents: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for name in &names {
        let referenced: Vec<String> =
            sqlx::query_scalar("SELECT DISTINCT \"table\" FROM pragma_foreign_key_list(?)")
                .bind(name)
                .fetch_all(&mut *connection)
                .await?;
        parents.insert(
            name.clone(),
            referenced
                .into_iter()
                .filter(|parent| parent != name && names.contains(parent))
                .collect(),
        );
    }
    let mut ordered = Vec::with_capacity(names.len());
    let mut placed = BTreeSet::new();
    while ordered.len() < names.len() {
        let ready: Vec<String> = names
            .iter()
            .filter(|name| !placed.contains(*name))
            .filter(|name| parents[*name].iter().all(|parent| placed.contains(parent)))
            .cloned()
            .collect();
        if ready.is_empty() {
            return Err(TransferError::IncompatibleSchema);
        }
        for name in ready {
            placed.insert(name.clone());
            ordered.push(name);
        }
    }
    Ok(ordered)
}

// ---------------------------------------------------------------- apoio

async fn count_data(database: &SqlitePool) -> Result<DataCounts, sqlx::Error> {
    async fn count(database: &SqlitePool, table: &str) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(&format!("SELECT count(*) FROM {}", quote(table)))
            .fetch_one(database)
            .await
    }
    let profile_name: Option<String> =
        sqlx::query_scalar("SELECT full_name FROM profiles WHERE trim(full_name) <> '' LIMIT 1")
            .fetch_optional(database)
            .await?;
    Ok(DataCounts {
        profile_name,
        experiences: count(database, "experiences").await?,
        projects: count(database, "projects").await?,
        educations: count(database, "educations").await?,
        certifications: count(database, "certifications").await?,
        languages: count(database, "languages").await?,
        skills: count(database, "profile_skills").await?,
        directions: count(database, "career_directions").await?,
        sources: count(database, "job_sources").await?,
        jobs: count(database, "jobs").await?,
        scan_runs: count(database, "scan_runs").await?,
        applications: count(database, "applications").await?,
    })
}

async fn schema_version(database: &SqlitePool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT coalesce(max(version), 0) FROM _sqlx_migrations WHERE success = 1")
        .fetch_one(database)
        .await
}

async fn logical_size(database: &SqlitePool) -> Result<u64, sqlx::Error> {
    let size: i64 = sqlx::query_scalar(
        "SELECT page_count * page_size FROM pragma_page_count(), pragma_page_size()",
    )
    .fetch_one(database)
    .await?;
    Ok(u64::try_from(size).unwrap_or(0))
}

async fn open_snapshot(path: &Path, read_only: bool) -> Result<SqlitePool, TransferError> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .read_only(read_only)
        .foreign_keys(true);
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .map_err(|_| TransferError::NotABackup)
}

fn hash_file(path: &Path) -> std::io::Result<(String, u64)> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024];
    let mut total = 0_u64;
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        total += read as u64;
        hasher.update(&buffer[..read]);
    }
    Ok((format!("{:x}", hasher.finalize()), total))
}

fn lock_pending(state: &AppState) -> std::sync::MutexGuard<'_, Option<PendingRestore>> {
    state
        .pending_restore
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn discard_pending(state: &AppState, token: Option<&str>) {
    let removed = {
        let mut slot = lock_pending(state);
        match (slot.as_ref(), token) {
            (Some(pending), Some(token)) if pending.token != token => None,
            _ => slot.take(),
        }
    };
    if let Some(pending) = removed {
        remove_database_files(&pending.staging_path);
    }
}

pub(crate) fn remove_database_files(path: &Path) {
    let _ = std::fs::remove_file(path);
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut sidecar = path.as_os_str().to_owned();
        sidecar.push(suffix);
        let _ = std::fs::remove_file(PathBuf::from(sidecar));
    }
}

/// Remove cópias temporárias de importações interrompidas (só nomes conhecidos em `temp/`).
pub(crate) fn clean_stale_staging(app_data_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(app_data_dir.join("temp")) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if (name.starts_with(STAGING_PREFIX)
            || name.starts_with("export-")
            || name.starts_with("import-"))
            && entry
                .file_type()
                .map(|kind| kind.is_file())
                .unwrap_or(false)
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn quote(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

pub(crate) fn unique_stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}

fn today_label() -> String {
    let today = time::OffsetDateTime::now_utc().date();
    format!(
        "{:04}-{:02}-{:02}",
        today.year(),
        u8::from(today.month()),
        today.day()
    )
}

#[cfg(test)]
mod tests;
