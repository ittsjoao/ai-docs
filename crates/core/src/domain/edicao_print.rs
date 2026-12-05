//! Edição de um print pela pessoa: recortar ou tarjar áreas. Coordenadas em pixels da imagem original.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetPrint {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum EdicaoPrint {
    Recortar { x: u32, y: u32, w: u32, h: u32 },
    Tarjar { retangulos: Vec<RetPrint> },
}
