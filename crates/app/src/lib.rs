//! App desktop (spec 2026-10-05): a orquestração fica aqui, sem Tauri; o bin faz a composição.
mod pops_wiki;
mod service;
mod setup;

pub use pops_wiki::ListaPops;
pub use service::*;
pub use setup::*;
