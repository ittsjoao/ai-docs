use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::domain::*;

pub type PortResult<T> = anyhow::Result<T>;

/// Pasta da sessão (spec §3). Caminhos `rel` são relativos à pasta, com `/`.
pub trait SessionStore {
    fn dir(&self, id: &str) -> PathBuf;
    fn list_ids(&self) -> PortResult<Vec<String>>;
    fn create(&self, meta: &SessionMeta) -> PortResult<()>;
    fn meta(&self, id: &str) -> PortResult<SessionMeta>;
    fn save_meta(&self, meta: &SessionMeta) -> PortResult<()>;
    fn events(&self, id: &str) -> PortResult<Vec<Event>>;
    fn candidates(&self, id: &str) -> PortResult<Vec<Candidate>>;
    fn save_candidates(&self, id: &str, candidates: &[Candidate]) -> PortResult<()>;
    /// Grava `registro.md`, o texto da gravação que a IA lê.
    fn save_registro(&self, id: &str, md: &str) -> PortResult<()>;
    fn read_file(&self, id: &str, rel: &str) -> PortResult<Vec<u8>>;
    /// Aplica `edicao` a `origem` (`crops/` ou `shots/`) e grava o resultado em `crops/u###.png`
    /// (próximo número livre), sem tocar no original. Devolve o caminho relativo da cópia.
    fn salvar_print_editado(
        &self,
        id: &str,
        origem: &str,
        edicao: &EdicaoPrint,
    ) -> PortResult<String>;
    /// Todos os `crops/*.png` e `shots/*.png` da sessão, em ordem.
    fn prints(&self, id: &str) -> PortResult<Vec<String>>;
    /// `pop.json`: cópia do result.json de uma execução bem-sucedida.
    fn pop(&self, id: &str) -> PortResult<Option<PopResult>>;
    /// `pop.md`: o texto do POP escrito pela skill.
    fn pop_md(&self, id: &str) -> PortResult<Option<String>>;
    /// Acrescenta uma linha {t, perguntas, respostas} a conversa.jsonl (o adapter carimba a hora).
    fn append_conversa(&self, id: &str, p: &Perguntas, r: &Respostas) -> PortResult<()>;
    /// Acrescenta uma linha {t, texto} a ajustes.jsonl (o adapter carimba a hora).
    fn append_ajuste(&self, id: &str, texto: &str) -> PortResult<()>;
    fn perguntas(&self, id: &str) -> PortResult<Option<Perguntas>>;
    fn save_respostas(&self, id: &str, respostas: &Respostas) -> PortResult<()>;
    /// Apaga perguntas.json e respostas.json.
    fn clear_perguntas(&self, id: &str) -> PortResult<()>;
    /// `material.json`: o que a pessoa enviou no lugar de uma gravação. Ausente é `None`.
    fn material(&self, id: &str) -> PortResult<Option<MaterialInfo>>;
    fn save_material(&self, id: &str, m: &MaterialInfo) -> PortResult<()>;
    /// Apaga tudo o que a IA produziu (pop.md, perguntas, respostas, conversa, ajustes,
    /// result.json, pop.json); `estado.json` e o material (`material.json`, `material/`, `crops/m###.png`)
    /// ficam.
    fn clear_ia(&self, id: &str) -> PortResult<()>;
    /// Apaga o `estado.json` da skill (a sessão passa de criação a edição). Ausente conta como ok.
    fn clear_estado(&self, id: &str) -> PortResult<()>;
    /// Apaga a pasta da sessão. Pasta inexistente conta como ok.
    fn delete(&self, id: &str) -> PortResult<()>;
    /// Contrato que o adapter de disco (plano 03) deve reproduzir:
    /// `ended` = events.jsonl contém um evento `session_end`; `has_candidates` = candidates.json existe;
    /// `pop` = conteúdo de pop.json; `error` = mensagem gravada por `set_error`
    /// (persistida na pasta da sessão, ex.: `error.txt`) e limpa com `set_error(None)`; `perguntas_pendentes` = perguntas.json existe e respostas.json não.
    fn facts(&self, id: &str) -> PortResult<SessionFacts>;
    fn set_error(&self, id: &str, message: Option<&str>) -> PortResult<()>;
}

pub trait Imaging {
    fn render_crops(&self, dir: &Path, specs: &[CropSpec]) -> PortResult<()>;
}

/// O que uma execução do agente devolve: o resultado da skill ou dúvidas para a pessoa.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum AgentOutcome {
    Pronto(PopResult),
    Perguntas(Perguntas),
}

/// O Cancelar da UI interrompeu o agente. Não é falha da sessão: nada é gravado como erro.
#[derive(Debug, thiserror::Error)]
#[error("Geração cancelada.")]
pub struct Cancelada;

/// A área marcada num print não cabe nele (tamanho zero, fora da imagem ou recorte vazio).
#[derive(Debug, thiserror::Error)]
#[error("A área marcada está fora do print.")]
pub struct AreaForaDoPrint;

/// O print de origem de uma edição não abriu (apagado da pasta ou arquivo estragado).
#[derive(Debug, thiserror::Error)]
#[error("Não consegui abrir esse print.")]
pub struct PrintIlegivel;

pub trait PopAgent {
    fn run(
        &self,
        dir: &Path,
        acao: PopAcao,
        progress: &mut dyn FnMut(&str),
    ) -> PortResult<AgentOutcome>;
    /// Continua depois que a pessoa respondeu (`respostas.json` já gravado).
    fn continuar(&self, dir: &Path, progress: &mut dyn FnMut(&str)) -> PortResult<AgentOutcome>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopInfo {
    pub duration_ms: u64,
}

pub trait RecordingHandle: Send {
    fn pause(&self);
    fn resume(&self);
    fn marker(&self);
    fn stop(self) -> PortResult<StopInfo>;
}

pub trait Recorder {
    type Handle: RecordingHandle;
    fn start(&self, dir: &Path, cfg: &CaptureConfig) -> PortResult<Self::Handle>;
}
