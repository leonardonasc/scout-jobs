//! Módulo de perfil ("Meu contexto") — Fase 3.
//!
//! `domain`: DTOs e regras puras; `repository`: SQLite; `commands`: IPC Tauri.

pub mod commands;
pub mod domain;
pub mod repository;

#[cfg(test)]
mod tests;
