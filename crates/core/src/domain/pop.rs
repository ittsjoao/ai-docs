//! O POP (procedimento operacional padrão): o que a pessoa pede e o que a skill devolve.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PopTipo {
    #[default]
    Criar,
    Editar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Escopo {
    Inteiro,
    Parte,
}

/// Pedido que abre uma gravação: criar um POP novo ou editar um existente.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NovaGravacao {
    pub titulo: String,
    #[serde(default)]
    pub tipo: PopTipo,
    pub alvo: Option<String>,
    /// `id` do documento escolhido na lista dos POPs da wiki; sem ele, a skill procura pela `alvo`.
    #[serde(default)]
    pub alvo_id: Option<String>,
    pub escopo: Escopo,
    pub o_que_mudou: Option<String>,
}

pub(super) fn vazio(s: &Option<String>) -> bool {
    s.as_deref().is_none_or(|s| s.trim().is_empty())
}

impl NovaGravacao {
    /// Recusa o pedido antes de gravar; a mensagem é para a pessoa.
    pub fn validar(&self) -> Result<(), &'static str> {
        if self.titulo.trim().is_empty() {
            return Err("Dê um título para a gravação.");
        }
        if self.tipo == PopTipo::Editar {
            if vazio(&self.alvo) {
                return Err("Escolha o POP que você quer editar.");
            }
            if self.escopo == Escopo::Parte && vazio(&self.o_que_mudou) {
                return Err("Conte o que mudou para atualizar só essa parte.");
            }
        }
        Ok(())
    }
}

/// Fase em que a skill terminou (`fase` do result.json).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PopFase {
    Rascunho,
    Publicado,
    EdicaoPronta,
    Aplicado,
    ErroAmbiente,
    Erro,
}

/// `result.json` da skill; `pop.json` é a cópia de um resultado bem-sucedido.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PopResult {
    pub fase: PopFase,
    #[serde(default)]
    pub doc_id: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub codigo: Option<String>,
    #[serde(default)]
    pub titulo: Option<String>,
    #[serde(default)]
    pub departamento: Option<String>,
    #[serde(default)]
    pub pdf: Option<String>,
    #[serde(default)]
    pub mensagem: Option<String>,
}

/// Um POP publicado na wiki (título `CÓD · Nome`), para escolher qual atualizar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PopWiki {
    /// `id` do documento na wiki.
    pub id: String,
    pub codigo: String,
    pub nome: String,
    /// Nome da collection onde o POP está.
    pub departamento: String,
    #[serde(default)]
    pub url: Option<String>,
}

/// O que se pede à skill em cada execução.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopAcao {
    Criar,
    Editar,
    Ajustar,
    Publicar,
    Aplicar,
}

impl PopAcao {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Criar => "criar",
            Self::Editar => "editar",
            Self::Ajustar => "ajustar",
            Self::Publicar => "publicar",
            Self::Aplicar => "aplicar",
        }
    }

    #[allow(clippy::should_implement_trait)] // assinatura fixada: devolve Option, não Result
    pub fn from_str(s: &str) -> Option<PopAcao> {
        Some(match s {
            "criar" => Self::Criar,
            "editar" => Self::Editar,
            "ajustar" => Self::Ajustar,
            "publicar" => Self::Publicar,
            "aplicar" => Self::Aplicar,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pedido(tipo: PopTipo, escopo: Escopo) -> NovaGravacao {
        NovaGravacao {
            titulo: "Emitir NFS-e".into(),
            tipo,
            alvo: Some("doc-1".into()),
            alvo_id: None,
            escopo,
            o_que_mudou: Some("O botão mudou de lugar".into()),
        }
    }

    #[test]
    fn nova_gravacao_parte_exige_o_que_mudou() {
        assert!(pedido(PopTipo::Editar, Escopo::Parte).validar().is_ok());
        assert!(pedido(PopTipo::Criar, Escopo::Inteiro).validar().is_ok());
        for faltando in [None, Some("  ".to_string())] {
            let mut p = pedido(PopTipo::Editar, Escopo::Parte);
            p.o_que_mudou = faltando;
            assert!(p.validar().is_err());
        }
        // escopo inteiro não precisa dizer o que mudou
        let mut p = pedido(PopTipo::Editar, Escopo::Inteiro);
        p.o_que_mudou = None;
        assert!(p.validar().is_ok());
        let mut p = pedido(PopTipo::Criar, Escopo::Inteiro);
        p.titulo = "  ".into();
        assert!(p.validar().is_err());
        let mut p = pedido(PopTipo::Editar, Escopo::Inteiro);
        p.alvo = Some(" ".into());
        assert!(p.validar().is_err());
        p.alvo = None;
        assert!(p.validar().is_err());
        // o id da lista não substitui o nome: a skill confere o título com a `alvo`
        p.alvo_id = Some("doc-1".into());
        assert!(p.validar().is_err());
        p.alvo = Some("FIS-25 · DASN-Mei".into());
        assert!(p.validar().is_ok());
    }

    #[test]
    fn pedido_antigo_le_sem_alvo_id() {
        let p: NovaGravacao = serde_json::from_str(
            r#"{"titulo":"T","tipo":"editar","alvo":"FIS-33","escopo":"inteiro","o_que_mudou":null}"#,
        )
        .unwrap();
        assert_eq!(p.alvo_id, None);
    }

    #[test]
    fn pop_result_le_o_result_da_skill() {
        let r: PopResult = serde_json::from_str(
            r#"{"fase":"edicao-pronta","doc_id":"d","url":"https://wiki.auster.local/doc/x","codigo":"FIS-33"}"#,
        )
        .unwrap();
        assert_eq!(r.fase, PopFase::EdicaoPronta);
        assert_eq!(r.codigo.as_deref(), Some("FIS-33"));
        assert_eq!(r.titulo, None);
    }

    #[test]
    fn pop_acao_ida_e_volta() {
        for a in [
            PopAcao::Criar,
            PopAcao::Editar,
            PopAcao::Ajustar,
            PopAcao::Publicar,
            PopAcao::Aplicar,
        ] {
            assert_eq!(PopAcao::from_str(a.as_str()), Some(a));
        }
        assert_eq!(PopAcao::from_str("x"), None);
    }
}
