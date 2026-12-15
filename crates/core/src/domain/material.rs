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

/// Nome que cabe em qualquer pasta: sem caminho, sem caracteres proibidos no Windows. Aplicado de
/// novo, não muda (o app confere os nomes gravados assim).
pub fn nome_seguro(nome: &str) -> String {
    let base = nome.rsplit(['/', '\\']).next().unwrap_or("");
    let limpo: String = base
        .chars()
        .map(|c| {
            // `$` e a crase: o nome vai entre aspas num comando do PowerShell da skill
            if c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|' | '$' | '`') {
                '_'
            } else {
                c
            }
        })
        .collect();
    // o prefixo olha o nome já cortado; o corte de novo cobre o que o prefixo acrescentou
    let cortado = cortar(aparar(&limpo));
    aparar(&cortar(&prefixar(aparar(&cortado)))).to_string()
}

/// Sem espaço nas pontas nem ponto no fim (o Windows tira os dois).
fn aparar(nome: &str) -> &str {
    nome.trim().trim_end_matches('.').trim()
}

/// Sem nome antes da extensão (".pdf") vira "arquivo.pdf"; nome reservado ganha `_` na frente.
fn prefixar(nome: &str) -> String {
    if nome.is_empty() {
        "arquivo".to_string()
    } else if nome.starts_with('.') {
        format!("arquivo{nome}")
    } else if reservado_no_windows(nome) {
        format!("_{nome}")
    } else {
        nome.to_string()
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
    /// O texto digitado, aparado, quando o pedido é do tipo `para`: na criação ele é o
    /// procedimento (`material/enviado/texto.md`), na edição o "O que muda?" (`o_que_mudou`).
    /// Em branco é `None`.
    pub fn texto_util(&self, para: PopTipo) -> Option<&str> {
        if self.tipo != para {
            return None;
        }
        self.texto
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
    }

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

    /// Caracteres antes da extensão (a parte que `MAX_NOME` limita).
    fn raiz(nome: &str) -> usize {
        nome.rsplit_once('.')
            .map_or(nome, |(r, _)| r)
            .chars()
            .count()
    }

    #[test]
    fn nome_seguro_aplicado_de_novo_nao_muda() {
        let x = |n: usize| "x".repeat(n);
        let entradas = [
            format!(".{}.pdf", x(150)),
            format!("CON.{}.pdf", x(150)),
            format!("CON{}abc", " ".repeat(98)),
            format!("{}.pdf", "ção ".repeat(40)),
            format!("{}.docx", "é".repeat(130)),
            format!("{} .pdf", x(MAX_NOME)),
            "$(calc).docx".into(),
            "a`b`.txt".into(),
            "..".into(),
            " . ".into(),
        ];
        for e in entradas {
            let uma = nome_seguro(&e);
            assert_eq!(nome_seguro(&uma), uma, "{e:?}");
            assert!(raiz(&uma) <= MAX_NOME, "{uma:?}");
            assert!(!uma.contains(['$', '`']), "{uma:?}");
        }
        assert_eq!(nome_seguro("$(calc).docx"), "_(calc).docx");
        assert_eq!(
            nome_seguro(&format!(".{}.pdf", x(150))),
            format!("arquivo.{}.pdf", x(MAX_NOME - 8))
        );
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
    fn texto_util_vai_para_o_tipo_do_pedido() {
        let criar = novo(
            PopTipo::Criar,
            None,
            Some(
                "  1. Abra.
",
            ),
        );
        assert_eq!(criar.texto_util(PopTipo::Criar), Some("1. Abra."));
        assert_eq!(criar.texto_util(PopTipo::Editar), None);
        let editar = novo(PopTipo::Editar, Some("doc"), Some(" mudou "));
        assert_eq!(editar.texto_util(PopTipo::Editar), Some("mudou"));
        assert_eq!(editar.texto_util(PopTipo::Criar), None);
        assert_eq!(
            novo(PopTipo::Criar, None, Some("   ")).texto_util(PopTipo::Criar),
            None
        );
        assert_eq!(
            novo(PopTipo::Criar, None, None).texto_util(PopTipo::Criar),
            None
        );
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
