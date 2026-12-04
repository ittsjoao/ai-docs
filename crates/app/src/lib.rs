//! App desktop (spec 2026-10-05): a orquestração fica aqui, sem Tauri; o bin faz a composição.
mod service;
mod setup;

pub use service::*;
pub use setup::*;
