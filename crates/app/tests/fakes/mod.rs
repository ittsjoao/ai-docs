#![allow(dead_code)]
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use screenmanual_agent::{AmbienteFaltando, LoginRequired};
use screenmanual_app::{AcaoPasso, Deps, DocxExtraido, EstadoPasso, PassoId};
use screenmanual_core::domain::{
    CaptureConfig, CropSpec, Perguntas, PopAcao, PopWiki, SkillStatus,
};
use screenmanual_core::ports::*;
use screenmanual_settings::AppConfig;
use screenmanual_store::FsStore;

/// O que o agente falso faz no próximo `run`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Plano {
    Ok,
    Login,
    Ambiente,
    EsperaCancelar,
    /// Espera `portao` abrir (ou o Cancelar) e termina como `Ok`.
    Segura,
    Perguntas,
    /// Pergunta no `run` e em cada `continuar` até `n` rodadas respondidas; depois, rascunho.
    Rodadas(usize),
}

/// O que o `extrair_docx` falso faz.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Docx {
    /// Texto fixo e uma imagem PNG 200×150.
    Ok,
    Falha,
    Panico,
    /// O texto e só uma imagem `.emf` (o Word guarda assim; não dá para ler).
    SoEmf,
    /// O texto e 61 imagens PNG diferentes.
    Muitas,
}

/// O texto que o `extrair_docx` falso tira de qualquer Word.
pub const TEXTO_DOCX: &str = "1. Abra o sistema.";

pub struct FakeDeps {
    pub store: FsStore,
    pub recorder: FakeRecorder,
    pub claude: Mutex<Result<String, String>>,
    pub plano: Mutex<Plano>,
    /// Ações que o agente recebeu em `run`, em ordem.
    pub acoes: Arc<Mutex<Vec<PopAcao>>>,
    pub portao: Arc<AtomicBool>,
    pub skill: Arc<Mutex<SkillStatus>>,
    /// Quantas vezes o editor da skill foi aberto.
    pub skill_aberta: Arc<Mutex<usize>>,
    /// Estado de cada passo da configuração; ausente = ok.
    pub passos: Mutex<std::collections::HashMap<PassoId, EstadoPasso>>,
    /// Passos que `instalar` recebeu, em ordem.
    pub instalados: Mutex<Vec<PassoId>>,
    /// Os passos em que se chamou `entrar`, na ordem.
    pub logins: Mutex<Vec<PassoId>>,
    /// Quantos passos foram conferidos.
    pub conferidos: Mutex<usize>,
    /// Com endereço, `entrar` o avisa e espera `login_portao` abrir (a pessoa no navegador).
    pub login_url: Mutex<Option<String>>,
    pub login_portao: Arc<AtomicBool>,
    /// Códigos que chegaram ao login enquanto ele esperava o portão.
    pub codigos: Mutex<Vec<String>>,
    /// O que a próxima busca da lista de POPs devolve (`Err`: a busca falha com essa mensagem).
    pub pops: Mutex<std::result::Result<Vec<PopWiki>, String>>,
    /// Quantas buscas da lista de POPs rodaram.
    pub buscas: Mutex<usize>,
    /// Com `true`, a busca espera `pops_portao` abrir (ou o cancelar).
    pub segurar_busca: AtomicBool,
    pub pops_portao: AtomicBool,
    pub docx: Mutex<Docx>,
}

/// Um POP da wiki para os testes.
pub fn pop_wiki(codigo: &str, nome: &str) -> PopWiki {
    PopWiki {
        id: format!("doc-{codigo}"),
        codigo: codigo.into(),
        nome: nome.into(),
        departamento: "Fiscal".into(),
        url: None,
    }
}

impl FakeDeps {
    pub fn new(root: &Path) -> Self {
        std::fs::create_dir_all(root).unwrap();
        Self {
            store: FsStore::new(root),
            recorder: FakeRecorder::default(),
            claude: Mutex::new(Ok("2.1.289 (Claude Code)".into())),
            plano: Mutex::new(Plano::Ok),
            acoes: Arc::default(),
            portao: Arc::default(),
            skill: Arc::default(),
            skill_aberta: Arc::default(),
            passos: Mutex::default(),
            instalados: Mutex::default(),
            logins: Mutex::default(),
            conferidos: Mutex::default(),
            login_url: Mutex::default(),
            login_portao: Arc::default(),
            codigos: Mutex::default(),
            pops: Mutex::new(Ok(vec![pop_wiki("FIS-25", "DASN-Mei")])),
            buscas: Mutex::default(),
            segurar_busca: AtomicBool::default(),
            pops_portao: AtomicBool::default(),
            docx: Mutex::new(Docx::Ok),
        }
    }

    pub fn acoes(&self) -> Vec<PopAcao> {
        self.acoes.lock().unwrap().clone()
    }
}

impl Deps for FakeDeps {
    type Store = FsStore;
    type Recorder = FakeRecorder;
    type Imaging = FakeImaging;
    type Agent = FakeAgent;

    fn store(&self) -> &FsStore {
        &self.store
    }
    fn recorder(&self) -> &FakeRecorder {
        &self.recorder
    }
    fn imaging(&self) -> &FakeImaging {
        &FakeImaging
    }
    fn claude(&self) -> Result<String, String> {
        self.claude.lock().unwrap().clone()
    }
    fn agent(&self, _cfg: &AppConfig, cancel: Arc<AtomicBool>) -> Result<FakeAgent> {
        Ok(FakeAgent {
            plano: *self.plano.lock().unwrap(),
            cancel,
            acoes: self.acoes.clone(),
            portao: self.portao.clone(),
        })
    }
    fn listar_pops(&self, cancel: Arc<AtomicBool>) -> Result<Vec<PopWiki>> {
        *self.buscas.lock().unwrap() += 1;
        while self.segurar_busca.load(SeqCst) && !self.pops_portao.load(SeqCst) {
            if cancel.load(SeqCst) {
                return Err(Cancelada.into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        self.pops
            .lock()
            .unwrap()
            .clone()
            .map_err(anyhow::Error::msg)
    }
    fn skill_status(&self) -> SkillStatus {
        *self.skill.lock().unwrap()
    }
    fn editar_skill(&self) -> Result<()> {
        *self.skill.lock().unwrap() = SkillStatus {
            personalizada: true,
            editada_em: Some(1),
            desatualizada: false,
        };
        *self.skill_aberta.lock().unwrap() += 1;
        Ok(())
    }
    fn restaurar_skill(&self) -> Result<()> {
        *self.skill.lock().unwrap() = SkillStatus::default();
        Ok(())
    }
    fn conferir(&self, p: PassoId) -> EstadoPasso {
        *self.conferidos.lock().unwrap() += 1;
        if let Some(e) = self.passos.lock().unwrap().get(&p) {
            return e.clone();
        }
        match (p, self.claude()) {
            (PassoId::Claude, Err(e)) => EstadoPasso::Falta {
                detalhe: e,
                acao: AcaoPasso::Instalar,
            },
            _ => EstadoPasso::Ok {
                detalhe: "ok".into(),
            },
        }
    }
    fn instalar(&self, p: PassoId) -> Result<()> {
        self.instalados.lock().unwrap().push(p);
        self.passos.lock().unwrap().remove(&p);
        Ok(())
    }
    fn entrar(
        &self,
        p: PassoId,
        endereco: &dyn Fn(&str),
        codigo: mpsc::Receiver<String>,
    ) -> Result<()> {
        self.logins.lock().unwrap().push(p);
        let url = self.login_url.lock().unwrap().clone();
        if let Some(url) = url {
            endereco(&url);
            while !self.login_portao.load(SeqCst) {
                self.codigos.lock().unwrap().extend(codigo.try_iter());
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        self.passos.lock().unwrap().retain(|_, e| {
            !matches!(
                e,
                EstadoPasso::Falta {
                    acao: AcaoPasso::Entrar,
                    ..
                }
            )
        });
        Ok(())
    }
    fn extrair_docx(&self, _docx: &Path, saida: &Path) -> Result<DocxExtraido> {
        let pngs = match *self.docx.lock().unwrap() {
            Docx::Falha => anyhow::bail!("extrair_docx.py saiu com 1"),
            Docx::Panico => panic!("leitor do Word quebrou"),
            Docx::SoEmf => 0,
            Docx::Ok => 1,
            Docx::Muitas => 61,
        };
        std::fs::create_dir_all(saida)?;
        let mut imagens = Vec::new();
        if pngs == 0 {
            let emf = saida.join("image1.emf");
            std::fs::write(&emf, "metafile do Windows")?;
            imagens.push(emf);
        }
        for i in 1..=pngs {
            let imagem = saida.join(format!("image{i}.png"));
            image::RgbImage::from_fn(200, 150, |x, y| image::Rgb([x as u8, y as u8, i]))
                .save(&imagem)?;
            imagens.push(imagem);
        }
        Ok(DocxExtraido {
            texto: TEXTO_DOCX.into(),
            imagens,
        })
    }
}

#[derive(Default)]
pub struct FakeRecorder {
    pub chamadas: Arc<Mutex<Vec<&'static str>>>,
}

pub struct FakeHandle {
    dir: PathBuf,
    chamadas: Arc<Mutex<Vec<&'static str>>>,
}

impl Recorder for FakeRecorder {
    type Handle = FakeHandle;
    fn start(&self, dir: &Path, _cfg: &CaptureConfig) -> PortResult<FakeHandle> {
        std::fs::create_dir_all(dir)?;
        Ok(FakeHandle {
            dir: dir.to_path_buf(),
            chamadas: self.chamadas.clone(),
        })
    }
}

impl RecordingHandle for FakeHandle {
    fn pause(&self) {
        self.chamadas.lock().unwrap().push("pause");
    }
    fn resume(&self) {
        self.chamadas.lock().unwrap().push("resume");
    }
    fn marker(&self) {
        self.chamadas.lock().unwrap().push("marker");
    }
    fn stop(self) -> PortResult<StopInfo> {
        std::fs::write(
            self.dir.join("events.jsonl"),
            "{\"type\":\"session_end\",\"t\":900}\n",
        )?;
        Ok(StopInfo { duration_ms: 900 })
    }
}

pub struct FakeImaging;

impl Imaging for FakeImaging {
    fn render_crops(&self, _dir: &Path, _specs: &[CropSpec]) -> PortResult<()> {
        Ok(())
    }
}

/// Faz o papel da skill: grava pop.md e pop.json (como o agente real) na fase da ação.
pub struct FakeAgent {
    plano: Plano,
    cancel: Arc<AtomicBool>,
    acoes: Arc<Mutex<Vec<PopAcao>>>,
    portao: Arc<AtomicBool>,
}

const PERGUNTAS: &str = r#"{"perguntas":[{"id":"q1","pergunta":"Qual sistema?","opcoes":["ERP","CRM"]}],"session_id":"sess-1","modo":"criar"}"#;

/// Grava `perguntas.json` com uma pergunta `q<n>`, como a skill.
fn perguntar(dir: &Path, n: usize) -> Result<AgentOutcome> {
    let json = format!(
        r#"{{"perguntas":[{{"id":"q{n}","pergunta":"Dúvida {n}?","opcoes":["a","b"]}}],"modo":"criar","rodada":{n}}}"#
    );
    std::fs::write(dir.join("perguntas.json"), &json)?;
    Ok(AgentOutcome::Perguntas(serde_json::from_str(&json)?))
}

impl FakeAgent {
    fn esperar(&self, ate: impl Fn() -> bool) -> Result<()> {
        loop {
            if self.cancel.load(SeqCst) {
                return Err(Cancelada.into());
            }
            if ate() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl PopAgent for FakeAgent {
    fn run(
        &self,
        dir: &Path,
        acao: PopAcao,
        progress: &mut dyn FnMut(&str),
    ) -> PortResult<AgentOutcome> {
        progress("lendo");
        self.acoes.lock().unwrap().push(acao);
        match self.plano {
            Plano::Login => return Err(LoginRequired.into()),
            Plano::Ambiente => {
                return Err(AmbienteFaltando("A wiki da Auster não respondeu.".into()).into())
            }
            Plano::EsperaCancelar => self.esperar(|| false)?,
            Plano::Segura => self.esperar(|| self.portao.load(SeqCst))?,
            Plano::Perguntas if !dir.join("respostas.json").exists() => {
                std::fs::write(dir.join("perguntas.json"), PERGUNTAS)?;
                return Ok(AgentOutcome::Perguntas(serde_json::from_str::<Perguntas>(
                    PERGUNTAS,
                )?));
            }
            Plano::Rodadas(n) if n > 0 && !dir.join("respostas.json").exists() => {
                return perguntar(dir, 1);
            }
            Plano::Ok | Plano::Perguntas | Plano::Rodadas(_) => {}
        }
        let anterior: Option<serde_json::Value> = std::fs::read(dir.join("pop.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        let fase = match acao {
            PopAcao::Criar => "rascunho",
            PopAcao::Editar => "edicao-pronta",
            PopAcao::Publicar => "publicado",
            PopAcao::Aplicar => "aplicado",
            PopAcao::Ajustar => anterior
                .as_ref()
                .and_then(|p| p["fase"].as_str())
                .unwrap_or("rascunho"),
        };
        let pop = serde_json::json!({
            "fase": fase, "doc_id": "doc", "url": "http://wiki/doc/pop", "codigo": "FIS-33"
        });
        std::fs::write(dir.join("pop.md"), "## DESCRIÇÃO\n\n1. Clique em **OK**.\n")?;
        std::fs::write(dir.join("pop.json"), serde_json::to_vec(&pop)?)?;
        Ok(AgentOutcome::Pronto(serde_json::from_value(pop)?))
    }

    /// Como o agente real: pergunta de novo arquiva as respostas; cancelar volta a esperar.
    fn continuar(&self, dir: &Path, progress: &mut dyn FnMut(&str)) -> PortResult<AgentOutcome> {
        if let Plano::Rodadas(n) = self.plano {
            let respondidas = std::fs::read_to_string(dir.join("conversa.jsonl"))
                .unwrap_or_default()
                .lines()
                .count();
            if respondidas < n {
                progress("lendo");
                let _ = std::fs::remove_file(dir.join("respostas.json"));
                return perguntar(dir, respondidas + 1);
            }
        }
        let r = self.run(dir, PopAcao::Criar, progress);
        if r.as_ref().is_err_and(|e| e.is::<Cancelada>()) {
            let _ = std::fs::remove_file(dir.join("respostas.json"));
            return r;
        }
        let r = r?;
        let _ = std::fs::remove_file(dir.join("perguntas.json"));
        let _ = std::fs::remove_file(dir.join("respostas.json"));
        Ok(r)
    }
}
