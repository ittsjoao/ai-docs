//! Adapters de arquivo: a pasta da sessão (`SessionStore`), os recortes de imagem (`Imaging`) e o
//! PDF do material (`material`).
mod fs_store;
mod imaging;
pub mod material;

pub use fs_store::{salvar_print_editado_na_pasta, session_path, utc_now_rfc3339, FsStore};
pub use imaging::{redact, ImageCrops};
pub use material::{
    abrir_pdf, conferir_pdf, dividir_pdf, extrair_imagens_pdf, regravar_sem_protecao,
    salvar_como_print, ALTURA_MIN, LARGURA_MIN, MAX_PRINTS_POR_ARQUIVO,
};
