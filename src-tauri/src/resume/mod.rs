//! Currículo otimizado por vaga (Fase 5): montagem determinística, IA local
//! opcional com validação, renderização em PDF de uma página e versões.

pub mod ai;
pub mod ats;
pub mod build;
pub mod commands;
pub mod document;
pub mod docx;
pub mod letters;
pub mod render;
pub mod store;

#[cfg(test)]
mod tests;
