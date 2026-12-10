#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(error) = scout_lib::run() {
        eprintln!("Falha ao iniciar Scout: {error}");
        std::process::exit(1);
    }
}
