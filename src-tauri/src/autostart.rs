//! Abrir com o Windows (opcional, desligado por padrão). Usa o plugin
//! oficial, que grava só a entrada do usuário atual (HKCU\...\Run).
//! Aberto assim, o Scout começa escondido na bandeja.

use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

use crate::collection_commands::IpcError;

/// Argumento passado pelo início automático.
pub const MINIMIZED_ARG: &str = "--minimized";

pub fn started_minimized() -> bool {
    std::env::args().any(|arg| arg == MINIMIZED_ARG)
}

#[tauri::command]
pub fn get_autostart(app: AppHandle) -> Result<bool, IpcError> {
    app.autolaunch()
        .is_enabled()
        .map_err(|_| IpcError::system("Não foi possível ler a inicialização com o Windows."))
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, IpcError> {
    let manager = app.autolaunch();
    let result = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    result
        .map_err(|_| IpcError::system("Não foi possível alterar a inicialização com o Windows."))?;
    manager
        .is_enabled()
        .map_err(|_| IpcError::system("Não foi possível ler a inicialização com o Windows."))
}
