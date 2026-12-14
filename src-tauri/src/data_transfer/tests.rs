use std::io::{Read, Write as _};
use std::path::Path;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;

use super::*;
use crate::app_state::AppState;
use crate::profile::commands::{write_profile, Write};
use crate::profile::domain::{
    validate_basics, validate_section, Language, ProfileBasics, ProfileSection,
};

async fn start(root: &Path) -> AppState {
    crate::bootstrap::initialize_at(root)
        .await
        .expect("bootstrap temp app")
}

async fn seed(state: &AppState, name: &str, languages: &[&str]) {
    let basics = validate_basics(ProfileBasics {
        full_name: name.into(),
        headline: Some("Desenvolvedora".into()),
        ..ProfileBasics::default()
    })
    .expect("valid basics");
    let document = write_profile(state, 0, Write::Basics(Box::new(basics)))
        .await
        .expect("save basics");
    let section = validate_section(ProfileSection::Languages(
        languages
            .iter()
            .map(|language| Language {
                id: None,
                language: (*language).into(),
                level: "advanced".into(),
                visibility: "visible".into(),
            })
            .collect(),
    ))
    .expect("valid languages");
    write_profile(state, document.revision, Write::Section(section))
        .await
        .expect("save languages");
    let db = &state.database;
    sqlx::query("INSERT INTO job_sources (id, name, url, adapter, created_at, updated_at) VALUES (1, 'Empresa', 'https://boards.greenhouse.io/empresa', 'greenhouse', 1, 1)").execute(db).await.expect("source");
    sqlx::query(
        "INSERT INTO source_configs (source_id, schema_version, config_json) VALUES (1, 1, '{}')",
    )
    .execute(db)
    .await
    .expect("config");
    sqlx::query("INSERT INTO jobs (id, title, first_seen_at, last_seen_at, content_hash, created_at, updated_at) VALUES (1, 'Engenheira', 1, 1, 'hash', 1, 1)").execute(db).await.expect("job");
    sqlx::query("INSERT INTO job_source_entries (job_id, source_id, external_id, original_url, content_hash, first_seen_at, last_seen_at, scope_revision) VALUES (1, 1, 'ext-1', 'https://boards.greenhouse.io/empresa/jobs/1', 'hash', 1, 1, 1)").execute(db).await.expect("entry");
    sqlx::query("INSERT INTO scan_runs (id, trigger, state, started_at, finished_at) VALUES (1, 'manual', 'succeeded', 1, 2)").execute(db).await.expect("run");
}

async fn dump_rows(database: &SqlitePool) -> Vec<(String, i64, String)> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name <> '_sqlx_migrations' AND name NOT LIKE 'jobs_fts%' ORDER BY name",
    )
    .fetch_all(database)
    .await
    .expect("tables");
    let mut out = Vec::new();
    for table in tables {
        let columns: Vec<String> =
            sqlx::query_scalar("SELECT name FROM pragma_table_info(?) ORDER BY cid")
                .bind(&table)
                .fetch_all(database)
                .await
                .expect("columns");
        let expression = columns
            .iter()
            .map(|column| format!("quote({})", quote(column)))
            .collect::<Vec<_>>()
            .join(" || '|' || ");
        let rows: Vec<String> = sqlx::query_scalar(&format!(
            "SELECT {expression} FROM {} ORDER BY rowid",
            quote(&table)
        ))
        .fetch_all(database)
        .await
        .expect("rows");
        for (index, row) in rows.into_iter().enumerate() {
            out.push((table.clone(), index as i64, row));
        }
    }
    out
}

#[tokio::test]
async fn export_wipe_import_restores_every_table() {
    let old_pc = tempfile::tempdir().expect("old pc");
    let new_pc = tempfile::tempdir().expect("new pc");
    let outside = tempfile::tempdir().expect("export folder");
    let file = outside.path().join("dados.scoutbackup");

    let source = start(old_pc.path()).await;
    seed(&source, "Pessoa Exemplo", &["Inglês", "Espanhol"]).await;
    let exported = export_to(&source, &file).await.expect("export");
    assert_eq!(
        exported.counts.profile_name.as_deref(),
        Some("Pessoa Exemplo")
    );
    assert_eq!((exported.counts.languages, exported.counts.jobs), (2, 1));
    assert!(exported.bytes > 0 && file.exists());
    let expected = dump_rows(&source.database).await;
    source.database.close().await;

    // Outro computador já com dados diferentes, que serão substituídos.
    let target = start(new_pc.path()).await;
    seed(&target, "Outra Pessoa", &["Francês"]).await;
    let summary = stage_import(&target, &file).await.expect("inspect");
    assert!(!summary.migrated);
    assert_eq!(
        summary.incoming.profile_name.as_deref(),
        Some("Pessoa Exemplo")
    );
    assert_eq!(
        summary.current.profile_name.as_deref(),
        Some("Outra Pessoa")
    );
    assert_eq!(
        (summary.incoming.languages, summary.current.languages),
        (2, 1)
    );

    let restored = apply_import(&target, &summary.token)
        .await
        .expect("restore");
    assert_eq!(restored.counts, exported.counts);
    assert_eq!(dump_rows(&target.database).await, expected);
    // Índice de busca refeito pelos gatilhos: aponta para as vagas restauradas.
    let indexed: Vec<i64> = sqlx::query_scalar("SELECT rowid FROM jobs_fts ORDER BY rowid")
        .fetch_all(&target.database)
        .await
        .expect("fts");
    let jobs: Vec<i64> = sqlx::query_scalar("SELECT id FROM jobs ORDER BY id")
        .fetch_all(&target.database)
        .await
        .expect("jobs");
    assert_eq!(indexed, jobs);
    assert!(new_pc
        .path()
        .join("recovery")
        .join(&restored.safety_backup)
        .exists());
    let leftovers = std::fs::read_dir(new_pc.path().join("temp"))
        .expect("temp")
        .count();
    assert_eq!(leftovers, 0, "staging files are removed");

    // A troca sobrevive a fechar e reabrir o app.
    target.database.close().await;
    drop(target);
    let reopened = start(new_pc.path()).await;
    assert_eq!(dump_rows(&reopened.database).await, expected);
    let mut connection = reopened.database.acquire().await.expect("connection");
    let profile = crate::profile::repository::load_profile(&mut connection)
        .await
        .expect("load profile");
    drop(connection);
    assert_eq!(profile.basics.full_name, "Pessoa Exemplo");
    reopened.database.close().await;
}

#[tokio::test]
async fn token_is_single_use_and_cancel_discards_staging() {
    let root = tempfile::tempdir().expect("root");
    let outside = tempfile::tempdir().expect("outside");
    let file = outside.path().join("dados.scoutbackup");
    let state = start(root.path()).await;
    seed(&state, "Pessoa Exemplo", &["Inglês"]).await;
    export_to(&state, &file).await.expect("export");

    let summary = stage_import(&state, &file).await.expect("inspect");
    assert!(matches!(
        apply_import(&state, "outro-token").await,
        Err(TransferError::UnknownToken)
    ));
    discard_pending(&state, Some(&summary.token));
    assert!(matches!(
        apply_import(&state, &summary.token).await,
        Err(TransferError::UnknownToken)
    ));
    assert_eq!(
        std::fs::read_dir(root.path().join("temp"))
            .expect("temp")
            .count(),
        0
    );
    state.database.close().await;
}

fn rewrite_archive(file: &Path, edit: impl Fn(&mut serde_json::Value), database: Option<&[u8]>) {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(file).expect("open")).expect("zip");
    let mut manifest = String::new();
    archive
        .by_name(MANIFEST_ENTRY)
        .expect("manifest")
        .read_to_string(&mut manifest)
        .expect("read manifest");
    let mut db = Vec::new();
    archive
        .by_name(DATABASE_ENTRY)
        .expect("db")
        .read_to_end(&mut db)
        .expect("read db");
    drop(archive);
    let mut manifest: serde_json::Value = serde_json::from_str(&manifest).expect("json");
    edit(&mut manifest);
    let db = database.map(<[u8]>::to_vec).unwrap_or(db);
    let mut zip = zip::ZipWriter::new(std::fs::File::create(file).expect("create"));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file(MANIFEST_ENTRY, options).expect("entry");
    zip.write_all(manifest.to_string().as_bytes())
        .expect("write");
    zip.start_file(DATABASE_ENTRY, options).expect("entry");
    zip.write_all(&db).expect("write");
    zip.finish().expect("finish");
}

#[tokio::test]
async fn invalid_backups_are_refused_without_touching_data() {
    let root = tempfile::tempdir().expect("root");
    let outside = tempfile::tempdir().expect("outside");
    let state = start(root.path()).await;
    seed(&state, "Pessoa Exemplo", &["Inglês"]).await;
    let before = dump_rows(&state.database).await;
    let good = outside.path().join("bom.scoutbackup");
    export_to(&state, &good).await.expect("export");

    let not_zip = outside.path().join("texto.scoutbackup");
    std::fs::write(&not_zip, b"isto nao e um backup").expect("write");
    assert!(matches!(
        stage_import(&state, &not_zip).await,
        Err(TransferError::NotABackup)
    ));

    let tampered = outside.path().join("alterado.scoutbackup");
    std::fs::copy(&good, &tampered).expect("copy");
    rewrite_archive(
        &tampered,
        |manifest| manifest["database"]["sha256"] = "00".repeat(32).into(),
        None,
    );
    assert!(matches!(
        stage_import(&state, &tampered).await,
        Err(TransferError::Corrupted)
    ));

    let newer = outside.path().join("novo.scoutbackup");
    std::fs::copy(&good, &newer).expect("copy");
    rewrite_archive(
        &newer,
        |manifest| manifest["formatVersion"] = 99.into(),
        None,
    );
    assert!(matches!(
        stage_import(&state, &newer).await,
        Err(TransferError::NewerVersion)
    ));

    let foreign = outside.path().join("outro.scoutbackup");
    std::fs::copy(&good, &foreign).expect("copy");
    rewrite_archive(&foreign, |manifest| manifest["format"] = "zip".into(), None);
    assert!(matches!(
        stage_import(&state, &foreign).await,
        Err(TransferError::NotABackup)
    ));

    assert_eq!(dump_rows(&state.database).await, before);
    assert_eq!(
        std::fs::read_dir(root.path().join("temp"))
            .expect("temp")
            .count(),
        0
    );
    state.database.close().await;
}

/// Banco de uma versão futura (migration desconhecida) é recusado.
#[tokio::test]
async fn backup_from_newer_schema_is_refused() {
    let root = tempfile::tempdir().expect("root");
    let outside = tempfile::tempdir().expect("outside");
    let state = start(root.path()).await;
    let file = outside.path().join("futuro.scoutbackup");
    export_to(&state, &file).await.expect("export");

    let future_db = outside.path().join("futuro.db");
    sqlx::query("VACUUM INTO ?")
        .bind(future_db.to_string_lossy().as_ref())
        .execute(&state.database)
        .await
        .expect("copy");
    let pool = open(&future_db).await;
    sqlx::query("INSERT INTO _sqlx_migrations (version, description, installed_on, success, checksum, execution_time) VALUES (9999, 'future', CURRENT_TIMESTAMP, 1, X'00', 0)")
        .execute(&pool)
        .await
        .expect("future ledger");
    pool.close().await;
    let bytes = std::fs::read(&future_db).expect("db bytes");
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let size = bytes.len() as u64;
    rewrite_archive(
        &file,
        move |manifest| {
            manifest["database"]["sha256"] = digest.clone().into();
            manifest["database"]["bytes"] = size.into();
        },
        Some(&bytes),
    );
    assert!(matches!(
        stage_import(&state, &file).await,
        Err(TransferError::NewerVersion)
    ));
    state.database.close().await;
}

async fn open(path: &Path) -> SqlitePool {
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(true)
                .foreign_keys(true),
        )
        .await
        .expect("open db")
}

/// Backup de uma versão anterior (schema v2, sem perfil) é migrado na cópia.
#[tokio::test]
async fn backup_from_older_schema_is_migrated() {
    let root = tempfile::tempdir().expect("root");
    let outside = tempfile::tempdir().expect("outside");
    let migrations = outside.path().join("legacy");
    std::fs::create_dir_all(&migrations).expect("dir");
    for name in ["0001_initial.sql", "0002_jobs_and_sources.sql"] {
        std::fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("migrations")
                .join(name),
            migrations.join(name),
        )
        .expect("copy migration");
    }
    let legacy = outside.path().join("legacy.db");
    let pool = open(&legacy).await;
    sqlx::migrate::Migrator::new(migrations)
        .await
        .expect("legacy migrator")
        .run(&pool)
        .await
        .expect("apply v2");
    sqlx::query("INSERT INTO jobs (id, title, first_seen_at, last_seen_at, content_hash, created_at, updated_at) VALUES (7, 'Vaga antiga', 1, 1, 'hash', 1, 1)").execute(&pool).await.expect("job");
    pool.close().await;

    let manifest = Manifest {
        format: FORMAT.into(),
        format_version: FORMAT_VERSION,
        app_version: "0.0.1".into(),
        schema_version: 2,
        created_at: 1,
        database: ManifestDatabase {
            entry: DATABASE_ENTRY.into(),
            bytes: 0,
            sha256: String::new(),
        },
        counts: DataCounts::default(),
    };
    let file = outside.path().join("antigo.scoutbackup");
    write_archive(&legacy, &file, manifest).expect("pack legacy backup");

    let state = start(root.path()).await;
    seed(&state, "Pessoa Atual", &["Inglês"]).await;
    let summary = stage_import(&state, &file).await.expect("inspect legacy");
    assert!(summary.migrated);
    assert_eq!(summary.incoming.jobs, 1);
    assert_eq!(summary.incoming.profile_name, None);
    apply_import(&state, &summary.token)
        .await
        .expect("restore legacy");
    let title: String = sqlx::query_scalar("SELECT title FROM jobs")
        .fetch_one(&state.database)
        .await
        .expect("job");
    assert_eq!(title, "Vaga antiga");
    let profiles: i64 = sqlx::query_scalar("SELECT count(*) FROM profiles")
        .fetch_one(&state.database)
        .await
        .expect("profiles");
    assert_eq!(profiles, 0);
    state.database.close().await;
}

/// Falha no meio da troca desfaz tudo: o banco continua idêntico.
#[tokio::test]
async fn failed_restore_rolls_back_every_table() {
    let root = tempfile::tempdir().expect("root");
    let outside = tempfile::tempdir().expect("outside");
    let state = start(root.path()).await;
    seed(&state, "Pessoa Exemplo", &["Inglês"]).await;
    let before = dump_rows(&state.database).await;

    // Snapshot sem uma tabela filha: a cópia falha depois das exclusões.
    let broken = outside.path().join("quebrado.db");
    sqlx::query("VACUUM INTO ?")
        .bind(broken.to_string_lossy().as_ref())
        .execute(&state.database)
        .await
        .expect("copy");
    let pool = open(&broken).await;
    sqlx::query("PRAGMA foreign_keys = OFF")
        .execute(&pool)
        .await
        .expect("fk off");
    sqlx::query("DROP TABLE skill_evidence")
        .execute(&pool)
        .await
        .expect("drop");
    pool.close().await;

    let error = replace_all_data(&state.database, &broken).await;
    assert!(matches!(error, Err(TransferError::IncompatibleSchema)));
    assert_eq!(dump_rows(&state.database).await, before);

    // O pool continua utilizável e sem o banco anexado.
    let attached: i64 =
        sqlx::query_scalar("SELECT count(*) FROM pragma_database_list WHERE name = 'restore_src'")
            .fetch_one(&state.database)
            .await
            .expect("database list");
    assert_eq!(attached, 0);
    state.database.close().await;
}

#[tokio::test]
async fn clearing_profile_keeps_jobs_and_a_safety_snapshot() {
    let root = tempfile::tempdir().expect("root");
    let state = start(root.path()).await;
    seed(&state, "Pessoa Exemplo", &["Inglês", "Espanhol"]).await;
    let result = clear_profile_data(&state).await.expect("clear");
    assert_eq!(result.counts.profile_name, None);
    assert_eq!((result.counts.languages, result.counts.experiences), (0, 0));
    assert_eq!((result.counts.jobs, result.counts.sources), (1, 1));
    let backup = root.path().join("recovery").join(&result.safety_backup);
    let snapshot = open(&backup).await;
    let languages: i64 = sqlx::query_scalar("SELECT count(*) FROM languages")
        .fetch_one(&snapshot)
        .await
        .expect("snapshot languages");
    snapshot.close().await;
    assert_eq!(languages, 2, "safety snapshot keeps the old profile");

    // O perfil volta a ser editável do zero (revisão esperada 0).
    let basics = validate_basics(ProfileBasics {
        full_name: "Novo Começo".into(),
        ..ProfileBasics::default()
    })
    .expect("valid basics");
    let document = write_profile(&state, 0, Write::Basics(Box::new(basics)))
        .await
        .expect("save after clear");
    assert_eq!(document.basics.full_name, "Novo Começo");
    state.database.close().await;
}

#[tokio::test]
async fn password_protected_export_round_trips_and_refuses_wrong_password() {
    let source_root = tempfile::tempdir().unwrap();
    let source = start(source_root.path()).await;
    seed(&source, "Ana Protegida", &["Inglês"]).await;
    let out = tempfile::tempdir().unwrap();
    let file = out.path().join("protegido.scoutbackup");
    export_encrypted(&source, &file, "senha forte 123".into())
        .await
        .unwrap();
    assert!(crate::backup_crypto::is_encrypted(&file).unwrap());
    // Sem senha o arquivo não é lido como backup comum.
    assert!(read_manifest(&file).is_err());

    let target_root = tempfile::tempdir().unwrap();
    let target = start(target_root.path()).await;
    let wrong = stage_encrypted(&target, &file, "senha errada 1".into()).await;
    assert!(matches!(
        wrong,
        Err(TransferError::Crypto(
            crate::backup_crypto::CryptoError::WrongPasswordOrCorrupted
        ))
    ));
    let summary = stage_encrypted(&target, &file, "senha forte 123".into())
        .await
        .unwrap();
    assert_eq!(summary.file_name, "protegido.scoutbackup");
    assert_eq!(
        summary.incoming.profile_name.as_deref(),
        Some("Ana Protegida")
    );
    apply_import(&target, &summary.token).await.unwrap();
    // Nenhuma cópia em claro fica na pasta temporária.
    let leftovers: Vec<_> = std::fs::read_dir(target_root.path().join("temp"))
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("import-") || name.starts_with("export-"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}
