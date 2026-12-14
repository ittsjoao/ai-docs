//! Material enviado no lugar de uma gravação: arquivos (PDF, Word, texto) e/ou texto digitado.
use serde::{Deserialize, Serialize};

use super::pop::vazio;
use super::PopTipo;

pub const MAX_ARQUIVOS: usize = 10;
pub const MAX_BYTES_ARQUIVO: u64 = 50 * 1024 * 1024;
/// Caracteres do nome antes da extensão, no máximo (o caminho da sessão já é longo).
pub const MAX_NOME: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TipoMaterial {
    Pdf,
    Docx,
    Texto,
}

/// Tipo pela extensão, sem diferença de caixa; a mensagem é para a pessoa.
pub fn tipo_do_arquivo(nome: &str) -> Result<TipoMaterial, &'static str> {
    let ext = nome
        .rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "pdf" => Ok(TipoMaterial::Pdf),
        "docx" => Ok(TipoMaterial::Docx),
        "txt" | "md" => Ok(TipoMaterial::Texto),
        "doc" => Err("Este Word é do formato antigo. Salve como .docx ou PDF e envie de novo."),
        _ => Err("Envie PDF, Word (.docx) ou texto (.txt, .md)."),
    }
}

/// Nome que cabe em qualquer pasta: sem caminho, sem caracteres proibidos no Windows.
pub fn nome_seguro(nome: &str) -> String {
    let base = nome.rsplit(['/', '\\']).next().unwrap_or("");
    let limpo: String = base
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let limpo = cortar(&limpo);
    let limpo = limpo.trim().trim_end_matches('.').trim();
    // sem nome antes da extensão (".pdf"), o arquivo vira "arquivo.pdf"
    if limpo.is_empty() {
        "arquivo".to_string()
    } else if limpo.starts_with('.') {
        format!("arquivo{limpo}")
    } else if reservado_no_windows(limpo) {
        format!("_{limpo}")
    } else {
        limpo.to_string()
    }
}

/// Nome antes da extensão com até `MAX_NOME` caracteres; a extensão fica inteira.
fn cortar(nome: &str) -> String {
    let (raiz, ext) = match nome.rsplit_once('.') {
        Some((raiz, ext)) => (raiz, format!(".{ext}")),
        None => (nome, String::new()),
    };
    let raiz: String = raiz.chars().take(MAX_NOME).collect();
    format!("{raiz}{ext}")
}

/// `CON.pdf`, `nul.txt`, `COM1`…: o Windows abre o dispositivo em vez de um arquivo.
fn reservado_no_windows(nome: &str) -> bool {
    let raiz = nome
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_uppercase();
    match raiz.as_str() {
        "CON" | "PRN" | "AUX" | "NUL" => true,
        _ => {
            let numero = raiz
                .strip_prefix("COM")
                .or_else(|| raiz.strip_prefix("LPT"));
            matches!(numero, Some(d) if d.len() == 1 && ("1"..="9").contains(&d))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArquivoMaterial {
    pub nome: String,
    pub tipo: TipoMaterial,
    pub bytes: u64,
    pub paginas: Option<u32>,
    /// PDF grande dividido: caminhos das partes, relativos à sessão.
    #[serde(default)]
    pub partes: Vec<String>,
    /// Texto extraído (Word): caminho relativo à sessão.
    pub texto: Option<String>,
    /// Prints extraídos (`crops/m###.png`).
    #[serde(default)]
    pub prints: Vec<String>,
    /// Por que o arquivo não pôde ser lido.
    pub falha: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaterialInfo {
    pub arquivos: Vec<ArquivoMaterial>,
    pub texto: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NovoMaterial {
    pub titulo: String,
    #[serde(default)]
    pub tipo: PopTipo,
    pub alvo: Option<String>,
    #[serde(default)]
    pub alvo_id: Option<String>,
    pub texto: Option<String>,
}

impl NovoMaterial {
    /// Recusa o pedido antes de criar a sessão; a mensagem é para a pessoa.
    pub fn validar(&self, arquivos: usize) -> Result<(), &'static str> {
        if self.titulo.trim().is_empty() {
            return Err("Escreva o que você vai documentar.");
        }
        if arquivos > MAX_ARQUIVOS {
            return Err("Envie no máximo 10 arquivos.");
        }
        match self.tipo {
            PopTipo::Criar => {
                if arquivos == 0 && vazio(&self.texto) {
                    return Err("Envie um arquivo ou escreva o procedimento.");
                }
            }
            PopTipo::Editar => {
                if vazio(&self.alvo) {
                    return Err("Escolha o POP na lista.");
                }
                if vazio(&self.texto) {
                    return Err("Escreva o que muda no POP.");
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tipo_pela_extensao() {
        assert_eq!(tipo_do_arquivo("POP.PDF"), Ok(TipoMaterial::Pdf));
        assert_eq!(tipo_do_arquivo("a.docx"), Ok(TipoMaterial::Docx));
        assert_eq!(tipo_do_arquivo("b.txt"), Ok(TipoMaterial::Texto));
        assert_eq!(tipo_do_arquivo("c.md"), Ok(TipoMaterial::Texto));
        assert_eq!(
            tipo_do_arquivo("x.doc"),
            Err("Este Word é do formato antigo. Salve como .docx ou PDF e envie de novo.")
        );
        assert_eq!(
            tipo_do_arquivo("y.xlsx"),
            Err("Envie PDF, Word (.docx) ou texto (.txt, .md).")
        );
        assert!(tipo_do_arquivo("semextensao").is_err());
    }

    #[test]
    fn nome_seguro_tira_caminho_e_proibidos() {
        assert_eq!(nome_seguro("..\\..\\x.pdf"), "x.pdf");
        assert_eq!(nome_seguro("a/b/c.pdf"), "c.pdf");
        assert_eq!(nome_seguro("a:b?.pdf"), "a_b_.pdf");
        assert_eq!(nome_seguro("  .pdf "), "arquivo.pdf");
        assert_eq!(nome_seguro(""), "arquivo");
        assert_eq!(nome_seguro("Emissão.pdf"), "Emissão.pdf");
    }

    #[test]
    fn nome_seguro_desvia_dos_nomes_reservados_do_windows() {
        assert_eq!(nome_seguro("CON.pdf"), "_CON.pdf");
        assert_eq!(nome_seguro("nul.txt"), "_nul.txt");
        assert_eq!(nome_seguro("Com1.tar.md"), "_Com1.tar.md");
        assert_eq!(nome_seguro("LPT9 .docx"), "_LPT9 .docx");
        assert_eq!(nome_seguro("aux"), "_aux");
        assert_eq!(nome_seguro("COM0.pdf"), "COM0.pdf");
        assert_eq!(nome_seguro("CONSOLE.pdf"), "CONSOLE.pdf");
        assert_eq!(nome_seguro("LPT10.pdf"), "LPT10.pdf");
    }

    #[test]
    fn nome_seguro_corta_o_nome_longo_e_guarda_a_extensao() {
        let longo = format!("{}.pdf", "ã".repeat(150));
        let curto = nome_seguro(&longo);
        assert_eq!(curto, format!("{}.pdf", "ã".repeat(MAX_NOME)));
        assert_eq!(nome_seguro(&curto), curto, "cortado uma vez, fica igual");
        assert_eq!(nome_seguro(&"b".repeat(120)), "b".repeat(MAX_NOME));
        // sem extensão, o corte não deixa espaço no fim (o Windows tiraria)
        let espaco = format!("{} zzzz", "c".repeat(MAX_NOME - 1));
        assert_eq!(nome_seguro(&espaco), "c".repeat(MAX_NOME - 1));
        let no_limite = format!("{}.docx", "d".repeat(MAX_NOME));
        assert_eq!(nome_seguro(&no_limite), no_limite);
    }

    fn novo(tipo: PopTipo, alvo: Option<&str>, texto: Option<&str>) -> NovoMaterial {
        NovoMaterial {
            titulo: "Emitir NFS-e".into(),
            tipo,
            alvo: alvo.map(Into::into),
            alvo_id: None,
            texto: texto.map(Into::into),
        }
    }

    #[test]
    fn validar_criar() {
        let criar = |t| novo(PopTipo::Criar, None, t);
        assert_eq!(
            criar(None).validar(0),
            Err("Envie um arquivo ou escreva o procedimento.")
        );
        assert!(criar(Some("  ")).validar(0).is_err());
        assert!(criar(Some("passo a passo")).validar(0).is_ok());
        assert!(criar(None).validar(1).is_ok());
        assert_eq!(criar(None).validar(11), Err("Envie no máximo 10 arquivos."));
        assert!(criar(None).validar(10).is_ok());
        let mut n = criar(Some("x"));
        n.titulo = "  ".into();
        assert_eq!(n.validar(1), Err("Escreva o que você vai documentar."));
    }

    #[test]
    fn validar_editar() {
        let editar = |a, t| novo(PopTipo::Editar, a, t);
        assert_eq!(
            editar(None, Some("mudou")).validar(0),
            Err("Escolha o POP na lista.")
        );
        assert!(editar(Some(" "), Some("mudou")).validar(0).is_err());
        assert_eq!(
            editar(Some("doc"), None).validar(1),
            Err("Escreva o que muda no POP.")
        );
        assert!(editar(Some("doc"), Some("  ")).validar(1).is_err());
        assert!(editar(Some("doc"), Some("mudou")).validar(0).is_ok());
    }
}
