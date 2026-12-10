#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(_error) = scout_lib::run() {
        show_startup_failure();
        #[cfg(debug_assertions)]
        eprintln!("Falha ao iniciar Scout: {_error}");
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn show_startup_failure() {
    use windows::{
        core::w,
        Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK},
    };

    let message = w!("O Scout não conseguiu validar ou preparar os dados locais. O aplicativo não apaga o banco automaticamente. Preserve os arquivos em %LOCALAPPDATA%\\app.scout.jobs; verifique espaço livre e permissões e tente novamente. Se o problema continuar, mantenha a pasta inteira para recuperação.");
    // SAFETY: both strings are static, UTF-16, null-terminated strings from `w!`.
    unsafe {
        let _ = MessageBoxW(
            None,
            message,
            w!("Scout — falha ao iniciar"),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn show_startup_failure() {
    eprintln!("O Scout não conseguiu preparar os dados locais. Preserve a pasta de dados para recuperação.");
}
