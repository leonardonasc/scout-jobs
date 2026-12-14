//! Módulo de perfil ("Meu contexto") — Fase 3.
//!
//! `domain`: DTOs e regras puras; `repository`: SQLite; `commands`: IPC Tauri.

pub mod commands;
pub mod domain;
pub mod github_import;
pub mod import_commands;
pub mod import_types;
mod pdf_layout;
pub mod repository;
pub mod resume_heuristics;
pub mod resume_text;

#[cfg(test)]
mod tests;
