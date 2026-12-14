mod app_state;
mod applications;
mod autostart;
mod backups;
mod bootstrap;
mod brazil;
mod catalog;
mod collection_commands;
pub mod collectors;
pub mod collectors_api;
mod collectors_gupy;
mod commands;
mod data_transfer;
pub mod http_client;
mod manual_import;
mod matching;
mod pipeline;
mod profile;
mod recovery;
mod resume;
mod scheduler;
mod storage;
mod tray;
mod updates;

use tauri::Manager;

// Nas cópias de desenvolvimento o plugin fica fora (ver `run`).
#[cfg(debug_assertions)]
use tauri_plugin_single_instance as _;

pub fn run() -> Result<(), tauri::Error> {
    let builder = tauri::Builder::default();
    // Só o app instalado (release) garante uma única instância. Uma cópia de
    // desenvolvimento aberta não pode "capturar" o app instalado: ela carrega
    // a tela do servidor de desenvolvimento (127.0.0.1:1420) e, com ele
    // desligado, a janela mostrava ERR_CONNECTION_REFUSED. As duas já usam
    // pastas de dados separadas (`bootstrap::data_dir`).
    #[cfg(not(debug_assertions))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        tray::show_main_window(app);
    }));
    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![autostart::MINIMIZED_ARG]),
        ))
        .setup(|app| {
            let state = match tauri::async_runtime::block_on(bootstrap::initialize(app.handle())) {
                Ok(state) => state,
                Err(error) => {
                    // Modo de recuperação: sem coletores nem lembretes, banco
                    // preservado, janela aberta com a tela de recuperação.
                    let app_data_dir = bootstrap::data_dir(app.handle())?;
                    app.manage(recovery::RecoveryState {
                        reason: error.to_string(),
                        app_data_dir,
                    });
                    tray::build(app.handle())?;
                    return Ok(());
                }
            };
            // Coletas que ficaram "em andamento" quando o app fechou.
            let _ = tauri::async_runtime::block_on(scheduler::recover_interrupted(&state.database));
            app.manage(state);
            app.manage(scheduler::Scheduler::default());
            app.manage(updates::PendingUpdate::default());
            tray::build(app.handle())?;
            if autostart::started_minimized() {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
            scheduler::start(app.handle().clone());
            applications::start_reminders(app.handle().clone());
            updates::start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Fechar a janela só a esconde: o Scout segue na bandeja coletando.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            updates::get_update_settings,
            updates::set_update_check_on_start,
            updates::check_for_updates,
            updates::install_update,
            applications::list_application_stages,
            applications::save_application_stages,
            applications::list_applications,
            applications::get_application,
            applications::create_application,
            applications::move_application,
            applications::update_application,
            applications::add_application_note,
            applications::add_application_contact,
            applications::archive_application,
            applications::application_stats,
            applications::list_calendar_events,
            applications::save_calendar_event,
            applications::cancel_calendar_event,
            applications::list_reminders,
            applications::add_reminder,
            applications::set_reminder_state,
            applications::export_calendar_ics,
            commands::health,
            commands::list_sources,
            commands::add_job_source,
            commands::list_jobs,
            commands::count_hidden_jobs,
            commands::get_brazil_only,
            commands::set_brazil_only,
            commands::get_job_match,
            commands::study_radar,
            manual_import::preview_manual_job,
            manual_import::read_manual_job_url,
            manual_import::save_manual_job,
            resume::commands::resume_ai_status,
            resume::commands::generate_resume,
            resume::commands::cancel_ai_generation,
            resume::commands::preview_resume,
            resume::commands::analyze_resume,
            resume::commands::save_resume_version,
            resume::commands::list_resume_versions,
            resume::commands::list_resumes,
            resume::letters::generate_letter,
            resume::letters::save_letter,
            resume::letters::list_letters,
            resume::letters::export_letter_pdf,
            resume::commands::get_resume_version,
            resume::commands::export_resume_pdf,
            resume::commands::export_resume_docx,
            collection_commands::save_source_filters,
            collection_commands::get_source_filters,
            collection_commands::deactivate_source,
            collection_commands::validate_source,
            collection_commands::activate_source,
            collection_commands::collect_source,
            collection_commands::list_scan_history,
            collection_commands::get_job,
            collection_commands::open_job_url,
            profile::commands::get_profile,
            profile::commands::save_profile_basics,
            profile::commands::save_job_preferences,
            profile::commands::save_profile_section,
            profile::commands::save_profile_bundle,
            profile::commands::detect_stacks,
            profile::import_commands::parse_resume_import,
            profile::import_commands::fetch_github_import,
            data_transfer::export_data,
            backups::get_backup_status,
            recovery::get_recovery_status,
            recovery::restore_in_recovery,
            recovery::open_data_folder,
            backups::set_auto_backup,
            backups::create_backup_now,
            backups::inspect_local_backup,
            data_transfer::inspect_data_import,
            data_transfer::confirm_data_import,
            data_transfer::cancel_data_import,
            data_transfer::clear_profile,
            catalog::get_source_catalog,
            catalog::activate_catalog_sources,
            scheduler::get_scheduler_status,
            scheduler::pause_collections,
            scheduler::resume_collections,
            scheduler::collect_all_now,
            scheduler::get_notifications_enabled,
            scheduler::set_notifications,
            autostart::get_autostart,
            autostart::set_autostart,
            storage::get_storage_usage
        ])
        .run(tauri::generate_context!())
}
