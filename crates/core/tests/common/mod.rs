#![allow(dead_code)]
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Result};
use screenmanual_core::domain::*;
use screenmanual_core::ports::*;

#[derive(Default, Clone)]
pub struct Sess {
    pub meta: Option<SessionMeta>,
    pub events: Vec<Event>,
    pub candidates: Option<Vec<Candidate>>,
    pub registro: Option<String>,
    pub files: HashMap<String, Vec<u8>>,
    pub pop: Option<PopResult>,
    pub pop_md: Option<String>,
    /// linhas de conversa.jsonl: (perguntas, respostas)
    pub conversa: Vec<(Perguntas, Respostas)>,
    pub ajustes: Vec<String>,
    pub error: Option<String>,
    pub perguntas: Option<Perguntas>,
    pub respostas: Option<Respostas>,
    pub material: Option<MaterialInfo>,
}

#[derive(Default)]
pub struct FakeStore {
    pub s: Mutex<HashMap<String, Sess>>,
}

impl FakeStore {
    pub fn with(id: &str, sess: Sess) -> Self {
        let store = FakeStore::default();
        store.s.lock().unwrap().insert(id.to_string(), sess);
        store
    }
    pub fn get(&self, id: &str) -> Sess {
        self.s.lock().unwrap().get(id).cloned().unwrap_or_default()
    }
    pub fn edit_sess(&self, id: &str, f: impl FnOnce(&mut Sess)) {
        self.edit(id, f)
    }
    fn edit<T>(&self, id: &str, f: impl FnOnce(&mut Sess) -> T) -> T {
        f(self.s.lock().unwrap().entry(id.to_string()).or_default())
    }
}

impl SessionStore for FakeStore {
    fn dir(&self, id: &str) -> PathBuf {
        PathBuf::from(id)
    }
    fn list_ids(&self) -> Result<Vec<String>> {
        Ok(self.s.lock().unwrap().keys().cloned().collect())
    }
    fn create(&self, meta: &SessionMeta) -> Result<()> {
        self.edit(&meta.id, |s| s.meta = Some(meta.clone()));
        Ok(())
    }
    fn meta(&self, id: &str) -> Result<SessionMeta> {
        self.get(id)
            .meta
            .ok_or_else(|| anyhow!("session.json ausente"))
    }
    fn save_meta(&self, meta: &SessionMeta) -> Result<()> {
        self.create(meta)
    }
    fn events(&self, id: &str) -> Result<Vec<Event>> {
        Ok(self.get(id).events)
    }
    fn candidates(&self, id: &str) -> Result<Vec<Candidate>> {
        self.get(id)
            .candidates
            .ok_or_else(|| anyhow!("candidates.json ausente"))
    }
    fn save_candidates(&self, id: &str, candidates: &[Candidate]) -> Result<()> {
        self.edit(id, |s| s.candidates = Some(candidates.to_vec()));
        Ok(())
    }
    fn save_registro(&self, id: &str, md: &str) -> Result<()> {
        self.edit(id, |s| s.registro = Some(md.to_string()));
        Ok(())
    }
    fn read_file(&self, id: &str, rel: &str) -> Result<Vec<u8>> {
        self.get(id)
            .files
            .get(rel)
            .cloned()
            .ok_or_else(|| anyhow!("arquivo ausente: {rel}"))
    }
    fn salvar_print_editado(&self, _id: &str, _origem: &str, _e: &EdicaoPrint) -> Result<String> {
        Err(anyhow!("edição de print não simulada"))
    }
    fn prints(&self, id: &str) -> Result<Vec<String>> {
        let mut v: Vec<String> = self
            .get(id)
            .files
            .keys()
            .filter(|k| k.ends_with(".png") && (k.starts_with("crops/") || k.starts_with("shots/")))
            .cloned()
            .collect();
        v.sort();
        Ok(v)
    }
    fn pop(&self, id: &str) -> Result<Option<PopResult>> {
        Ok(self.get(id).pop)
    }
    fn pop_md(&self, id: &str) -> Result<Option<String>> {
        Ok(self.get(id).pop_md)
    }
    fn append_conversa(&self, id: &str, p: &Perguntas, r: &Respostas) -> Result<()> {
        self.edit(id, |s| s.conversa.push((p.clone(), r.clone())));
        Ok(())
    }
    fn append_ajuste(&self, id: &str, texto: &str) -> Result<()> {
        self.edit(id, |s| s.ajustes.push(texto.to_string()));
        Ok(())
    }
    fn perguntas(&self, id: &str) -> Result<Option<Perguntas>> {
        Ok(self.get(id).perguntas)
    }
    fn save_respostas(&self, id: &str, r: &Respostas) -> Result<()> {
        self.edit(id, |s| s.respostas = Some(r.clone()));
        Ok(())
    }
    fn clear_perguntas(&self, id: &str) -> Result<()> {
        self.edit(id, |s| {
            s.perguntas = None;
            s.respostas = None;
        });
        Ok(())
    }
    fn material(&self, id: &str) -> Result<Option<MaterialInfo>> {
        Ok(self.get(id).material)
    }
    fn save_material(&self, id: &str, m: &MaterialInfo) -> Result<()> {
        self.edit(id, |s| s.material = Some(m.clone()));
        Ok(())
    }
    fn clear_ia(&self, id: &str) -> Result<()> {
        self.edit(id, |s| {
            s.pop = None;
            s.pop_md = None;
            s.perguntas = None;
            s.respostas = None;
            s.conversa.clear();
            s.ajustes.clear();
            s.files.remove("result.json");
        });
        Ok(())
    }
    fn clear_estado(&self, id: &str) -> Result<()> {
        self.edit(id, |s| s.files.remove("estado.json"));
        Ok(())
    }
    fn delete(&self, id: &str) -> Result<()> {
        self.s.lock().unwrap().remove(id);
        Ok(())
    }
    fn facts(&self, id: &str) -> Result<SessionFacts> {
        let s = self.get(id);
        Ok(SessionFacts {
            ended: s
                .events
                .iter()
                .any(|e| matches!(e, Event::SessionEnd { .. })),
            has_candidates: s.candidates.is_some(),
            pop: s.pop,
            error: s.error,
            perguntas_pendentes: s.perguntas.is_some() && s.respostas.is_none(),
            // criar_sessao_material só grava o meta; o material.json vem depois, do app
            material: s.material.is_some()
                || s.meta
                    .as_ref()
                    .is_some_and(|m| m.origem == Origem::Material),
        })
    }
    fn set_error(&self, id: &str, message: Option<&str>) -> Result<()> {
        self.edit(id, |s| s.error = message.map(str::to_string));
        Ok(())
    }
}

#[derive(Default)]
pub struct FakeImaging {
    pub specs: Mutex<Vec<CropSpec>>,
    /// Quando preenchido, `render_crops` falha com esta mensagem.
    pub fail: Option<String>,
}

impl Imaging for FakeImaging {
    fn render_crops(&self, _dir: &Path, specs: &[CropSpec]) -> Result<()> {
        if let Some(msg) = &self.fail {
            return Err(anyhow!(msg.clone()));
        }
        self.specs.lock().unwrap().extend_from_slice(specs);
        Ok(())
    }
}

pub struct FakeAgent {
    pub result: Result<AgentOutcome, String>,
    /// resultado do `continuar`
    pub continued: Result<AgentOutcome, String>,
    pub acoes: Mutex<Vec<PopAcao>>,
}

const CANCELADA: &str = "cancelada";

fn erro(msg: String) -> anyhow::Error {
    if msg == CANCELADA {
        Cancelada.into()
    } else {
        anyhow!(msg)
    }
}

pub fn pronto() -> AgentOutcome {
    AgentOutcome::Pronto(PopResult {
        fase: PopFase::Rascunho,
        doc_id: Some("doc-1".into()),
        url: Some("https://wiki.auster.local/doc/doc-1".into()),
        codigo: Some("FIS-33".into()),
        titulo: None,
        departamento: None,
        pdf: None,
        mensagem: None,
    })
}

pub fn resultado(fase: PopFase, mensagem: Option<&str>) -> AgentOutcome {
    AgentOutcome::Pronto(PopResult {
        fase,
        doc_id: None,
        url: None,
        codigo: None,
        titulo: None,
        departamento: None,
        pdf: None,
        mensagem: mensagem.map(str::to_string),
    })
}

pub fn perguntas() -> Perguntas {
    serde_json::from_str(r#"{"perguntas":[{"id":"q1","pergunta":"Qual sistema?","opcoes":["ERP","CRM"]}],"session_id":"sess-1","modo":"criar"}"#).unwrap()
}

impl FakeAgent {
    pub fn ok() -> Self {
        Self {
            result: Ok(pronto()),
            continued: Ok(pronto()),
            acoes: Mutex::default(),
        }
    }
    pub fn failing(msg: &str) -> Self {
        Self {
            result: Err(msg.to_string()),
            continued: Err(msg.to_string()),
            acoes: Mutex::default(),
        }
    }
    /// O Cancelar da UI: `run` e `continuar` devolvem `Cancelada`.
    pub fn cancelado() -> Self {
        Self::failing(CANCELADA)
    }
    pub fn asking() -> Self {
        Self {
            result: Ok(AgentOutcome::Perguntas(perguntas())),
            continued: Ok(pronto()),
            acoes: Mutex::default(),
        }
    }
}

impl PopAgent for FakeAgent {
    fn run(
        &self,
        _dir: &Path,
        acao: PopAcao,
        progress: &mut dyn FnMut(&str),
    ) -> Result<AgentOutcome> {
        progress("trabalhando");
        self.acoes.lock().unwrap().push(acao);
        self.result.clone().map_err(erro)
    }
    fn continuar(&self, _dir: &Path, progress: &mut dyn FnMut(&str)) -> Result<AgentOutcome> {
        progress("continuando");
        self.continued.clone().map_err(erro)
    }
}

pub struct FakeHandle {
    pub stopped: Arc<Mutex<bool>>,
}

impl RecordingHandle for FakeHandle {
    fn pause(&self) {}
    fn resume(&self) {}
    fn marker(&self) {}
    fn stop(self) -> Result<StopInfo> {
        *self.stopped.lock().unwrap() = true;
        Ok(StopInfo {
            duration_ms: 60_000,
        })
    }
}

#[derive(Default)]
pub struct FakeRecorder {
    pub started: Mutex<Vec<PathBuf>>,
}

impl Recorder for FakeRecorder {
    type Handle = FakeHandle;
    fn start(&self, dir: &Path, _cfg: &CaptureConfig) -> Result<FakeHandle> {
        self.started.lock().unwrap().push(dir.to_path_buf());
        Ok(FakeHandle {
            stopped: Arc::default(),
        })
    }
}

pub fn meta(id: &str, title: &str, started_at: &str) -> SessionMeta {
    SessionMeta {
        schema_version: SCHEMA_VERSION,
        id: id.into(),
        title: title.into(),
        started_at: started_at.into(),
        duration_ms: None,
        tipo: PopTipo::default(),
        alvo: None,
        alvo_id: None,
        escopo: None,
        o_que_mudou: None,
        origem: Default::default(),
    }
}

pub fn cand(id: &str, crop: Option<&str>) -> Candidate {
    Candidate {
        id: id.into(),
        t: 0,
        kind: CandidateKind::Click,
        app: "erp.exe".into(),
        window: "ERP".into(),
        url: None,
        el: None,
        input: None,
        keys: vec![],
        flags: vec![],
        crop: crop.map(str::to_string),
        context_shot: None,
    }
}

pub fn click_ev(t: u64) -> Event {
    Event::Click {
        t,
        button: MouseButton::Left,
        x: 500,
        y: 500,
        up_x: 500,
        up_y: 500,
        shot: Some(format!("shots/{t:08}.png")),
        dhash: None,
        el: None,
        monitor: Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
    }
}
