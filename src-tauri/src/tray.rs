//! Ícone na bandeja: fechar a janela só a esconde; o processo continua
//! coletando. "Sair" encerra de verdade.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::app_state::AppState;
use crate::scheduler::{self, Scheduler, PAUSED_FOREVER};

struct TrayItems {
    status: MenuItem<Wry>,
    pause_hour: MenuItem<Wry>,
    pause_forever: MenuItem<Wry>,
    resume: MenuItem<Wry>,
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(
        app,
        "status",
        "Coletas automáticas ativas",
        false,
        None::<&str>,
    )?;
    let open = MenuItem::with_id(app, "open", "Abrir o Scout", true, None::<&str>)?;
    let collect = MenuItem::with_id(
        app,
        "collect",
        "Atualizar todas as fontes agora",
        true,
        None::<&str>,
    )?;
    let pause_hour = MenuItem::with_id(
        app,
        "pause_hour",
        "Pausar coletas por 1 hora",
        true,
        None::<&str>,
    )?;
    let pause_forever = MenuItem::with_id(
        app,
        "pause_forever",
        "Pausar coletas até retomar",
        true,
        None::<&str>,
    )?;
    let resume = MenuItem::with_id(app, "resume", "Retomar coletas", false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Sair do Scout", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &PredefinedMenuItem::separator(app)?,
            &open,
            &collect,
            &PredefinedMenuItem::separator(app)?,
            &pause_hour,
            &pause_forever,
            &resume,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Scout")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "collect" => {
                if let Some(scheduler) = app.try_state::<Scheduler>() {
                    scheduler.collect_all_now();
                }
            }
            "pause_hour" => pause(app, Some(60)),
            "pause_forever" => pause(app, None),
            "resume" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let (Some(state), Some(scheduler)) =
                        (app.try_state::<AppState>(), app.try_state::<Scheduler>())
                    {
                        let _ = scheduler::resume(&app, &state, &scheduler).await;
                    }
                });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    app.manage(TrayItems {
        status,
        pause_hour,
        pause_forever,
        resume,
    });
    refresh(app);
    Ok(())
}

fn pause(app: &AppHandle, minutes: Option<i64>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Some(state) = app.try_state::<AppState>() else {
            return;
        };
        let until = minutes.map_or(PAUSED_FOREVER, |minutes| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|now| now.as_millis() as i64)
                .unwrap_or_default()
                + minutes * 60_000
        });
        if scheduler::set_paused_until(&state.database, Some(until))
            .await
            .is_ok()
        {
            if let Some(scheduler) = app.try_state::<Scheduler>() {
                scheduler.set_paused(Some(until));
                scheduler::emit(&app, &scheduler);
            }
        }
    });
}

/// Atualiza o texto e os itens habilitados conforme a pausa.
pub fn refresh(app: &AppHandle) {
    let (Some(items), Some(scheduler)) =
        (app.try_state::<TrayItems>(), app.try_state::<Scheduler>())
    else {
        return;
    };
    let status = scheduler.status();
    let paused = status.paused_until.is_some();
    let text = if status.paused_indefinitely {
        "Coletas pausadas até retomar".to_string()
    } else if paused {
        "Coletas pausadas por um tempo".to_string()
    } else {
        "Coletas automáticas ativas".to_string()
    };
    let _ = items.status.set_text(text);
    let _ = items.pause_hour.set_enabled(!paused);
    let _ = items.pause_forever.set_enabled(!status.paused_indefinitely);
    let _ = items.resume.set_enabled(paused);
}
