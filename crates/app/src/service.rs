//! Orquestração do app (spec 2026-12-04 §6): estado em memória, locks e eventos, sem Tauri.
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, TryLockError};
use std::time::Duration;

use screenmanual_agent::{AmbienteFaltando, LoginRequired, NAO_LISTOU};
use screenmanual_core::commands::{
    ajustar_pop, answer_questions, cancel_questions, converter_em_edicao, delete_session,
    gerar_pop, pagina_para_editar, process_session, publicar_pop, refazer_pop, start_recording,
    stop_recording, CommandError,
};
use screenmanual_core::domain::{
    caminho_de_print_valido, Activity, Atalhos, Candidate, EdicaoPrint, Escopo, NovaGravacao,
    Perguntas, PopFase, PopResult, PopWiki, Respostas, SessionStatus, SkillStatus,
};
use screenmanual_core::ports::{
    AgentOutcome, AreaForaDoPrint, Cancelada, Imaging, PopAgent, PrintIlegivel, Recorder,
    RecordingHandle, SessionStore,
};
use screenmanual_core::queries::{get_session, list_sessions, SessionSummary};
use screenmanual_settings::AppConfig;
use serde::Serialize;

use crate::pops_wiki::{agora_utc, gravar_cache, ler_cache, ListaPops};
use crate::setup::{conferir_todos, tudo_ok, AcaoPasso, EstadoPasso, Passo, PassoId};

/// Os adapters do app; `RealDeps` no bin, fakes nos testes.
pub trait Deps: Send + Sync + 'static {
    type Store: SessionStore + Send + Sync;
    type Recorder: Recorder + Send + Sync;
    type Imaging: Imaging + Send + Sync;
    type Agent: PopAgent;

    fn store(&self) -> &Self::Store;
    fn recorder(&self) -> &Self::Recorder;
    fn imaging(&self) -> &Self::Imaging;
    /// Versão do Claude Code, ou por que ele não está disponível.
    fn claude(&self) -> Result<String, String>;
    /// Novo a cada execução da skill, com a config atual.
    fn agent(&self, cfg: &AppConfig, cancel: Arc<AtomicBool>) -> anyhow::Result<Self::Agent>;
    /// Busca na wiki os POPs que a pessoa vê (demora: roda o Claude); `cancel` interrompe.
    fn listar_pops(&self, cancel: Arc<AtomicBool>) -> anyhow::Result<Vec<PopWiki>>;
    /// Skill personalizada pelo operador (spec 2026-10-14 §3).
    fn skill_status(&self) -> SkillStatus;
    /// Cria a cópia personalizada se faltar e abre no editor.
    fn editar_skill(&self) -> anyhow::Result<()>;
    /// Apaga a cópia personalizada; a próxima geração usa a embutida.
    fn restaurar_skill(&self) -> anyhow::Result<()>;
    /// Confere um passo da configuração inicial, sem instalar nada.
    fn conferir(&self, p: PassoId) -> EstadoPasso;
    /// Instala ou conecta o que falta no passo (só a pedido da pessoa).
    fn instalar(&self, p: PassoId) -> anyhow::Result<()>;
    /// Abre o navegador no login do passo (`Wiki` ou `Claude`) e espera a pessoa terminar;
    /// `endereco` recebe a URL do login assim que ela aparece; `codigo` traz o que a pessoa colou
    /// (o login do Claude mostra um código no navegador e espera por ele no terminal).
    fn entrar(
        &self,
        p: PassoId,
        endereco: &dyn Fn(&str),
        codigo: mpsc::Receiver<String>,
    ) -> anyhow::Result<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoGravacao {
    Gravando,
    Pausado,
    Parado,
}

/// Qual ação terminou; escolhe o texto da notificação.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Acao {
    Parar,
    Processar,
    Gerar,
    Ajustar,
    Publicar,
    Responder,
}

/// (título, corpo) da notificação do Windows ao fim de uma ação.
pub fn texto_notificacao(
    acao: Acao,
    titulo: &str,
    pop: Option<&PopResult>,
    erro: Option<&str>,
) -> (String, String) {
    if let Some(e) = erro {
        return (format!("Falhou: {titulo}"), e.to_string());
    }
    let Some(pop) = pop else {
        return match acao {
            Acao::Processar => (
                format!("Gravação processada: {titulo}"),
                "Pronta para gerar o POP.".into(),
            ),
            _ => (format!("Pronto: {titulo}"), String::new()),
        };
    };
    let url = pop.url.clone().unwrap_or_default();
    match pop.fase {
        PopFase::Rascunho => (format!("POP pronto para revisar: {titulo}"), url),
        PopFase::EdicaoPronta => (format!("Alterações prontas para revisar: {titulo}"), url),
        PopFase::Publicado => (format!("POP publicado: {titulo}"), url),
        PopFase::Aplicado => (format!("Alterações aplicadas: {titulo}"), url),
        // fase de erro vira `Err` no core; não chega aqui como sucesso
        PopFase::ErroAmbiente | PopFase::Erro => (
            format!("Falhou: {titulo}"),
            pop.mensagem.clone().unwrap_or_default(),
        ),
    }
}

/// (título, corpo) da notificação quando a IA para com perguntas.
pub fn texto_perguntas(titulo: &str) -> (String, String) {
    (
        format!("A IA tem perguntas: {titulo}"),
        "Abra o Pops para responder.".into(),
    )
}

/// (título, corpo) da notificação quando a gravação começa: lembra os atalhos em uso.
pub fn texto_gravacao_iniciada(atalhos: &Atalhos) -> (String, String) {
    (
        "Gravação iniciada".into(),
        format!(
            "{} pausa ou retoma · {} marca um passo",
            atalhos.pausar, atalhos.marcar
        ),
    )
}

/// Vai para a UI pelo canal `app` (A8).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "evento", rename_all = "snake_case")]
pub enum Evento {
    Sessao {
        id: String,
    },
    Progresso {
        id: String,
        texto: String,
    },
    Gravacao {
        estado: EstadoGravacao,
        id: String,
    },
    /// Endereço do login aberto no navegador: a UI mostra o link de reserva.
    LoginUrl {
        passo: PassoId,
        url: String,
    },
    /// A IA parou com perguntas; a UI abre o diálogo e o bin notifica.
    Perguntas {
        id: String,
        titulo: String,
    },
    /// Fim de qualquer ação longa; o bin sempre notifica.
    Fim {
        id: String,
        titulo: String,
        acao: Acao,
        /// Em caixa: o `PopResult` inteiro deixaria todo `Evento` grande.
        pop: Option<Box<PopResult>>,
        erro: Option<String>,
        /// `kind` do `ApiError` quando há erro: com `login` a UI mostra "Fazer login", com
        /// `ambiente` reabre a configuração inicial, com `cancelada` só avisa.
        kind: Option<&'static str>,
    },
}

/// Erro serializável para a UI. `kind`: login | ambiente | cancelada | configuracao | ocupado |
/// estado_invalido | outro.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ApiError {
    pub kind: &'static str,
    pub mensagem: String,
}

impl ApiError {
    pub fn new(kind: &'static str, mensagem: impl Into<String>) -> Self {
        Self {
            kind,
            mensagem: mensagem.into(),
        }
    }
}

/// Config vinda da UI: atalho inválido é recusado com a frase do atalho, nunca trocado em silêncio.
pub fn config_da_ui(valor: serde_json::Value) -> Result<AppConfig, ApiError> {
    let texto = |k: &str| {
        valor
            .pointer(&format!("/captura/atalhos/{k}"))
            .and_then(|v| v.as_str())
            .map(str::to_owned)
    };
    for k in ["pausar", "marcar"] {
        if let Some(t) = texto(k) {
            screenmanual_core::domain::Atalho::parse(&t).map_err(|m| ApiError::new("outro", m))?;
        }
    }
    serde_json::from_value(valor).map_err(|_| {
        ApiError::new(
            "outro",
            "Não consegui salvar: as configurações estão incompletas.",
        )
    })
}

/// O id vira nome de pasta (`FsStore::dir`): exatamente um componente normal, sem `..`, barras
/// nem prefixos como `C:`.
pub fn validar_id(id: &str) -> Result<(), ApiError> {
    let mut comps = Path::new(id).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) => Ok(()),
        _ => Err(ApiError::new("estado_invalido", "sessão inválida")),
    }
}

/// `T` em qualquer ponto da cadeia de erros (raiz ou contexto).
fn tem<T: std::error::Error + 'static>(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.downcast_ref::<T>().is_some())
}

impl From<CommandError> for ApiError {
    fn from(e: CommandError) -> Self {
        match e {
            CommandError::Unknown(inner) => Self::from(inner),
            CommandError::Ambiente(m) => Self::new("ambiente", m),
            e @ CommandError::InvalidState(_) => Self::new("estado_invalido", e.to_string()),
        }
    }
}

/// `{:#}` mostra a cadeia inteira de contextos (o agente já sobe só a frase simples);
/// `LoginRequired` vira `login`, `AmbienteFaltando` (a skill acusou falta de wiki, Python...)
/// vira `ambiente` e o Cancelar vira `cancelada`.
impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        let kind = if tem::<LoginRequired>(&e) {
            "login"
        } else if tem::<AmbienteFaltando>(&e) {
            "ambiente"
        } else if tem::<Cancelada>(&e) {
            "cancelada"
        } else {
            "outro"
        };
        Self::new(kind, format!("{e:#}"))
    }
}

/// O que a UI precisa ao abrir.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Inicio {
    pub claude_versao: Option<String>,
    pub claude_erro: Option<String>,
    /// Todos os passos da configuração inicial estão ok (pronto para gravar e gerar); `None`
    /// enquanto não houve conferência (a UI pede `configuracao` em seguida).
    pub configurado: Option<bool>,
    pub gravacao: EstadoGravacao,
    pub gravando: Option<String>,
    pub gerando: Option<String>,
    pub skill: SkillStatus,
}

/// `tipo` vem no `resumo` (achatado no JSON).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Detalhe {
    #[serde(flatten)]
    pub resumo: SessionSummary,
    pub candidatos: Option<usize>,
    /// Último resultado bem-sucedido da skill (`pop.json`).
    pub pop: Option<PopResult>,
    pub alvo: Option<String>,
    pub escopo: Option<Escopo>,
    pub o_que_mudou: Option<String>,
    pub pasta: String,
    /// Criação que terminou com a pessoa preferindo atualizar uma página que já existe: o nome
    /// dela, para o botão que usa a gravação nessa edição.
    pub pagina_existente: Option<String>,
}

type Handle<D> = <<D as Deps>::Recorder as Recorder>::Handle;

struct Gravando<H> {
    id: String,
    handle: H,
    pausado: bool,
}

struct Estado<H> {
    atividade: HashMap<String, Activity>,
    gravacao: Option<Gravando<H>>,
    /// Lock global da skill (spec §7.1): sessão e o Cancelar do agente.
    geracao: Option<(String, Arc<AtomicBool>)>,
    /// `tudo_ok` da última conferência da configuração; `None` = ainda não conferiu, ou um
    /// erro de ambiente pediu conferir de novo.
    configurado: Option<bool>,
    /// Cancelar da busca da lista de POPs em andamento (o `encerrar` interrompe).
    busca_pops: Option<Arc<AtomicBool>>,
}

pub struct App<D: Deps> {
    deps: D,
    config_file: PathBuf,
    emit: Box<dyn Fn(Evento) + Send + Sync>,
    st: Mutex<Estado<Handle<D>>>,
    /// Um login por vez: o navegador e o retorno em localhost são de um só.
    login: Mutex<()>,
    /// Para onde vai o código colado, enquanto um login roda.
    codigo_login: Mutex<Option<mpsc::Sender<String>>>,
    /// Uma busca da lista de POPs por vez.
    busca_pops: Mutex<()>,
}

fn nome(a: Activity) -> &'static str {
    match a {
        Activity::Recording => "gravando",
        Activity::Processing => "processando",
        Activity::Generating => "com a IA trabalhando",
    }
}

fn estado_gravacao(pausado: Option<bool>) -> EstadoGravacao {
    match pausado {
        None => EstadoGravacao::Parado,
        Some(true) => EstadoGravacao::Pausado,
        Some(false) => EstadoGravacao::Gravando,
    }
}

/// Print ou recorte da sessão, pela mesma regra da pergunta de prints.
fn validar_print(rel: &str) -> Result<(), ApiError> {
    if caminho_de_print_valido(rel) {
        Ok(())
    } else {
        Err(ApiError::new("estado_invalido", "imagem inválida"))
    }
}

impl<D: Deps> App<D> {
    pub fn new(deps: D, config_file: PathBuf, emit: Box<dyn Fn(Evento) + Send + Sync>) -> Self {
        Self {
            deps,
            config_file,
            emit,
            st: Mutex::new(Estado {
                atividade: HashMap::new(),
                gravacao: None,
                geracao: None,
                configurado: None,
                busca_pops: None,
            }),
            login: Mutex::new(()),
            codigo_login: Mutex::new(None),
            busca_pops: Mutex::new(()),
        }
    }

    pub fn deps(&self) -> &D {
        &self.deps
    }

    fn st(&self) -> MutexGuard<'_, Estado<Handle<D>>> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn codigo_login(&self) -> MutexGuard<'_, Option<mpsc::Sender<String>>> {
        self.codigo_login.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn progresso(&self, id: &str, texto: &str) {
        (self.emit)(Evento::Progresso {
            id: id.into(),
            texto: texto.into(),
        });
    }

    fn titulo(&self, id: &str) -> String {
        self.deps
            .store()
            .meta(id)
            .map(|m| m.title)
            .unwrap_or_else(|_| id.to_string())
    }

    pub fn config(&self) -> Result<AppConfig, ApiError> {
        Ok(AppConfig::load(&self.config_file)?)
    }

    pub fn salvar_config(&self, cfg: &AppConfig) -> Result<(), ApiError> {
        cfg.captura
            .atalhos
            .validar()
            .map_err(|m| ApiError::new("outro", m))?;
        // o agregador e o registro global guardam os atalhos da hora em que a gravação começou
        if self.st().gravacao.is_some() && cfg.captura.atalhos != self.config()?.captura.atalhos {
            return Err(ApiError::new(
                "ocupado",
                "Pare a gravação antes de trocar os atalhos.",
            ));
        }
        Ok(cfg.save(&self.config_file)?)
    }

    pub fn ocupado(&self) -> bool {
        let st = self.st();
        st.gravacao.is_some()
            || st.geracao.is_some()
            || st.atividade.values().any(|a| *a == Activity::Processing)
    }

    /// Confere os cinco passos e guarda se está tudo ok.
    pub fn configuracao(&self) -> Vec<Passo> {
        let passos = conferir_todos(|p| self.deps.conferir(p));
        self.st().configurado = Some(tudo_ok(&passos));
        passos
    }

    /// Resultado da última conferência; confere agora se ainda não houve nenhuma.
    fn configurado(&self) -> bool {
        let guardado = self.st().configurado;
        guardado.unwrap_or_else(|| tudo_ok(&self.configuracao()))
    }

    /// Faz o que o botão do passo promete e confere tudo de novo.
    pub fn executar_passo(&self, p: PassoId) -> Result<Vec<Passo>, ApiError> {
        let atual = self.configuracao();
        let estado = atual.iter().find(|x| x.id == p).map(|x| &x.estado);
        let feito = match estado {
            Some(EstadoPasso::Falta {
                acao: AcaoPasso::Instalar | AcaoPasso::Conectar,
                ..
            }) => self.deps.instalar(p),
            Some(EstadoPasso::Falta {
                acao: AcaoPasso::Entrar,
                ..
            }) => self.entrar(p),
            Some(EstadoPasso::Bloqueado) => {
                return Err(ApiError::new(
                    "configuracao",
                    "Termine o passo anterior primeiro.",
                ))
            }
            _ => return Ok(atual),
        };
        // só a mensagem de cima: o detalhe (caminhos, comandos) fica nos adapters
        feito.map_err(|e| ApiError::new("configuracao", e.to_string()))?;
        Ok(self.configuracao())
    }

    /// Login da wiki ou do Claude; volta quando a pessoa termina no navegador. Com outro login
    /// aberto, espera ele terminar sem abrir outro: quem chamou só reconfere depois.
    pub fn entrar(&self, p: PassoId) -> anyhow::Result<()> {
        let _vez = match self.login.try_lock() {
            Ok(vez) => vez,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => {
                drop(self.login.lock());
                return Ok(());
            }
        };
        let (tx, rx) = mpsc::channel();
        *self.codigo_login() = Some(tx);
        let r = self.deps.entrar(
            p,
            &|url| {
                (self.emit)(Evento::LoginUrl {
                    passo: p,
                    url: url.into(),
                })
            },
            rx,
        );
        *self.codigo_login() = None;
        r
    }

    /// Manda ao login aberto o código que a pessoa copiou do navegador. Vai para um terminal:
    /// caractere de controle (Enter, ESC) não passa.
    pub fn colar_codigo(&self, codigo: &str) -> Result<(), ApiError> {
        let codigo = codigo.trim();
        if codigo.is_empty() || codigo.len() > 2048 || codigo.chars().any(char::is_control) {
            return Err(ApiError::new(
                "estado_invalido",
                "Cole o código que apareceu no navegador.",
            ));
        }
        let tx = self.codigo_login().clone();
        match tx {
            Some(tx) if tx.send(codigo.into()).is_ok() => Ok(()),
            _ => Err(ApiError::new(
                "estado_invalido",
                "O login já terminou. Clique em Entrar de novo.",
            )),
        }
    }

    /// Não confere a configuração (`claude mcp get` sem VPN leva segundos): devolve a última
    /// conferência, se houve.
    pub fn inicio(&self) -> Result<Inicio, ApiError> {
        let claude = self.deps.claude();
        let st = self.st();
        Ok(Inicio {
            claude_versao: claude.as_ref().ok().cloned(),
            configurado: st.configurado,
            claude_erro: claude.err(),
            gravacao: estado_gravacao(st.gravacao.as_ref().map(|g| g.pausado)),
            gravando: st.gravacao.as_ref().map(|g| g.id.clone()),
            gerando: st.geracao.as_ref().map(|g| g.0.clone()),
            skill: self.deps.skill_status(),
        })
    }

    /// Os POPs da wiki para escolher qual atualizar. Sem `forcar`, devolve o cache na hora (se
    /// houver); com `forcar` ou sem cache, busca na wiki e grava o cache. Uma busca por vez:
    /// quem chega durante uma busca espera e fica com o resultado dela.
    pub fn pops_wiki(&self, forcar: bool) -> Result<ListaPops, ApiError> {
        let arquivo = self.config_file.with_file_name("pops-wiki.json");
        let antes = ler_cache(&arquivo);
        if let (false, Some(lista)) = (forcar, &antes) {
            return Ok(lista.clone());
        }
        let _vez = self.busca_pops.lock().unwrap_or_else(|e| e.into_inner());
        let agora = ler_cache(&arquivo);
        if let Some(lista) = agora.filter(|l| antes.as_ref() != Some(l)) {
            return Ok(lista);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.st().busca_pops = Some(cancel.clone());
        let r = self.deps.listar_pops(cancel);
        self.st().busca_pops = None;
        let pops = r.map_err(|e| {
            if tem::<Cancelada>(&e) {
                return ApiError::new("cancelada", Cancelada.to_string());
            }
            eprintln!("lista de POPs da wiki falhou: {e:#}");
            // a UI recebe só a frase; o detalhe fica no log
            ApiError::new("outro", NAO_LISTOU)
        })?;
        let lista = ListaPops {
            pops,
            atualizado_em: Some(agora_utc()),
        };
        if let Err(e) = gravar_cache(&arquivo, &lista) {
            eprintln!("cache da lista de POPs não gravado: {e:#}");
        }
        Ok(lista)
    }

    pub fn editar_skill(&self) -> Result<(), ApiError> {
        Ok(self.deps.editar_skill()?)
    }

    pub fn restaurar_skill(&self) -> Result<(), ApiError> {
        Ok(self.deps.restaurar_skill()?)
    }

    pub fn sessoes(&self) -> Result<Vec<SessionSummary>, ApiError> {
        let atividade = self.st().atividade.clone();
        Ok(list_sessions(self.deps.store(), &|id| {
            atividade.get(id).copied()
        })?)
    }

    pub fn detalhe(&self, id: &str) -> Result<Detalhe, ApiError> {
        validar_id(id)?;
        let store = self.deps.store();
        let atividade = self.st().atividade.get(id).copied();
        let resumo = get_session(store, id, atividade)?;
        let meta = store.meta(id)?;
        let facts = store.facts(id)?;
        let candidatos = if facts.has_candidates {
            Some(store.candidates(id)?.len())
        } else {
            None
        };
        Ok(Detalhe {
            resumo,
            candidatos,
            pop: facts.pop,
            alvo: meta.alvo,
            escopo: meta.escopo,
            o_que_mudou: meta.o_que_mudou,
            pasta: store.dir(id).display().to_string(),
            pagina_existente: pagina_para_editar(store, id)?
                .map(|p| p.titulo.unwrap_or_else(|| "a página da wiki".into())),
        })
    }

    /// Os passos montados da gravação; vazio enquanto a sessão não foi processada.
    pub fn registro(&self, id: &str) -> Result<Vec<Candidate>, ApiError> {
        validar_id(id)?;
        let store = self.deps.store();
        if !store.facts(id)?.has_candidates {
            return Ok(vec![]);
        }
        Ok(store.candidates(id)?)
    }

    /// O texto do POP escrito pela skill (`pop.md`).
    pub fn texto_pop(&self, id: &str) -> Result<Option<String>, ApiError> {
        validar_id(id)?;
        Ok(self.deps.store().pop_md(id)?)
    }

    /// Bytes de um print ou recorte (`shots/` ou `crops/`).
    pub fn print(&self, id: &str, rel: &str) -> Result<Vec<u8>, ApiError> {
        validar_id(id)?;
        validar_print(rel)?;
        Ok(self.deps.store().read_file(id, rel)?)
    }

    /// Recorta ou tarja um print numa cópia nova (`crops/u###.png`) e devolve o caminho dela.
    pub fn editar_print(
        &self,
        id: &str,
        origem: &str,
        edicao: &EdicaoPrint,
    ) -> Result<String, ApiError> {
        validar_id(id)?;
        validar_print(origem)?;
        self.deps
            .store()
            .salvar_print_editado(id, origem, edicao)
            // a tela recebe uma frase simples, sem caminho nem erro do sistema
            .map_err(|e| {
                if let Some(a) = e.downcast_ref::<AreaForaDoPrint>() {
                    ApiError::new("estado_invalido", a.to_string())
                } else if let Some(p) = e.downcast_ref::<PrintIlegivel>() {
                    eprintln!("print {origem} não abriu: {e:#}");
                    ApiError::new("outro", p.to_string())
                } else {
                    eprintln!("cópia do print {origem} falhou: {e:#}");
                    ApiError::new("outro", "Não consegui salvar a cópia do print.")
                }
            })
    }

    /// Prints e recortes da sessão, para escolher outro no "Trocar".
    pub fn prints(&self, id: &str) -> Result<Vec<String>, ApiError> {
        validar_id(id)?;
        Ok(self.deps.store().prints(id)?)
    }

    pub fn gravar(&self, nova: &NovaGravacao, quando: &str) -> Result<String, ApiError> {
        nova.validar()
            .map_err(|m| ApiError::new("estado_invalido", m))?;
        if !self.configurado() {
            return Err(ApiError::new(
                "configuracao",
                "Termine a configuração inicial antes de gravar.",
            ));
        }
        let cfg = self.config()?;
        let mut st = self.st();
        if st.gravacao.is_some() {
            return Err(ApiError::new("ocupado", "já há uma gravação em andamento"));
        }
        let (id, handle) = start_recording(
            self.deps.store(),
            self.deps.recorder(),
            nova,
            quando,
            &cfg.captura,
        )?;
        st.atividade.insert(id.clone(), Activity::Recording);
        st.gravacao = Some(Gravando {
            id: id.clone(),
            handle,
            pausado: false,
        });
        drop(st);
        (self.emit)(Evento::Gravacao {
            estado: EstadoGravacao::Gravando,
            id: id.clone(),
        });
        (self.emit)(Evento::Sessao { id: id.clone() });
        Ok(id)
    }

    fn sem_gravacao() -> ApiError {
        ApiError::new("estado_invalido", "nenhuma gravação em andamento")
    }

    /// Alterna pausa e retomada.
    pub fn pausar(&self) -> Result<EstadoGravacao, ApiError> {
        let mut st = self.st();
        let g = st.gravacao.as_mut().ok_or_else(Self::sem_gravacao)?;
        if g.pausado {
            g.handle.resume();
        } else {
            g.handle.pause();
        }
        g.pausado = !g.pausado;
        let (estado, id) = (estado_gravacao(Some(g.pausado)), g.id.clone());
        drop(st);
        (self.emit)(Evento::Gravacao { estado, id });
        Ok(estado)
    }

    pub fn marcar(&self) -> Result<(), ApiError> {
        match self.st().gravacao.as_ref() {
            Some(g) if !g.pausado => {
                g.handle.marker();
                Ok(())
            }
            Some(_) => Err(ApiError::new("estado_invalido", "a gravação está pausada")),
            None => Err(Self::sem_gravacao()),
        }
    }

    /// Para, processa e gera o POP em seguida, na mesma thread: só devolve o id depois de
    /// parar, processar e a IA terminar. Falha da geração não vira `Err` aqui; chega pelo
    /// evento `Fim`.
    pub fn parar(&self) -> Result<String, ApiError> {
        // Recording -> Processing -> Generating sem instante livre: a sessão nunca fica sem Activity.
        let id = self.parar_gravacao(Some(Activity::Processing))?;
        if let Err(e) = self.processar_dentro(&id) {
            self.liberar(&id, Acao::Processar, Some(&e), None);
            return Err(e);
        }
        if let Err(e) = self.gerar_com(&id, Some(Activity::Processing)) {
            // falhou antes de reservar a IA (outra geração rodando, config ilegível)
            if self.st().atividade.get(&id) == Some(&Activity::Processing) {
                self.liberar(&id, Acao::Gerar, Some(&e), None);
            }
        }
        Ok(id)
    }

    /// Para a gravação; `depois` é a Activity que substitui `Recording` sob o mesmo lock
    /// (`None` = sem Activity). Se o stop falhar, a sessão é liberada.
    fn parar_gravacao(&self, depois: Option<Activity>) -> Result<String, ApiError> {
        let g = {
            let mut st = self.st();
            let g = st.gravacao.take().ok_or_else(Self::sem_gravacao)?;
            match depois {
                Some(a) => st.atividade.insert(g.id.clone(), a),
                None => st.atividade.remove(&g.id),
            };
            g
        };
        (self.emit)(Evento::Gravacao {
            estado: EstadoGravacao::Parado,
            id: g.id.clone(),
        });
        let r = stop_recording(self.deps.store(), &g.id, g.handle).map_err(ApiError::from);
        if r.is_err() {
            self.st().atividade.remove(&g.id);
        }
        (self.emit)(Evento::Sessao { id: g.id.clone() });
        if let Err(e) = &r {
            // A UI só fica sabendo da falha por aqui (a bandeja descarta o resultado).
            (self.emit)(Evento::Fim {
                id: g.id.clone(),
                titulo: self.titulo(&g.id),
                acao: Acao::Parar,
                pop: None,
                erro: Some(e.mensagem.clone()),
                kind: Some(e.kind),
            });
        }
        r?;
        Ok(g.id)
    }

    fn ocupar(&self, id: &str, a: Activity) -> Result<(), ApiError> {
        let mut st = self.st();
        if let Some(atual) = st.atividade.get(id) {
            return Err(ApiError::new(
                "ocupado",
                format!("a sessão já está {}", nome(*atual)),
            ));
        }
        st.atividade.insert(id.to_string(), a);
        drop(st);
        (self.emit)(Evento::Sessao { id: id.into() });
        Ok(())
    }

    /// Solta a sessão (e o lock da IA, se for dela) e emite `Fim`. Erro de ambiente (wiki fora,
    /// login da wiki vencido, Claude sumiu) invalida a última conferência da configuração.
    fn liberar(&self, id: &str, acao: Acao, erro: Option<&ApiError>, pop: Option<PopResult>) {
        {
            let mut st = self.st();
            st.atividade.remove(id);
            if st.geracao.as_ref().is_some_and(|g| g.0 == id) {
                st.geracao = None;
            }
            if erro.is_some_and(|e| e.kind == "ambiente") {
                st.configurado = None;
            }
        }
        (self.emit)(Evento::Sessao { id: id.into() });
        (self.emit)(Evento::Fim {
            id: id.into(),
            titulo: self.titulo(id),
            acao,
            pop: pop.map(Box::new),
            erro: erro.map(|e| e.mensagem.clone()),
            kind: erro.map(|e| e.kind),
        });
    }

    /// Monta candidatos, crops e o registro.
    pub fn processar(&self, id: &str) -> Result<usize, ApiError> {
        validar_id(id)?;
        self.ocupar(id, Activity::Processing)?;
        let r = self.processar_dentro(id);
        self.liberar(id, Acao::Processar, r.as_ref().err(), None);
        r
    }

    fn processar_dentro(&self, id: &str) -> Result<usize, ApiError> {
        let cfg = self.config()?;
        self.progresso(id, "montando os passos");
        Ok(process_session(
            self.deps.store(),
            self.deps.imaging(),
            id,
            &cfg.build,
        )?)
    }

    /// Reserva o lock global da IA. `vindo_de` é a Activity que a sessão pode já ter (o
    /// processamento do `parar`), trocada por `Generating` sob o mesmo lock.
    fn ocupar_geracao(
        &self,
        id: &str,
        vindo_de: Option<Activity>,
    ) -> Result<Arc<AtomicBool>, ApiError> {
        let mut st = self.st();
        if let Some((outra, _)) = &st.geracao {
            return Err(ApiError::new(
                "ocupado",
                format!("aguarde a IA terminar \"{}\"", self.titulo(outra)),
            ));
        }
        if let Some(atual) = st.atividade.get(id) {
            if Some(*atual) != vindo_de {
                return Err(ApiError::new(
                    "ocupado",
                    format!("a sessão já está {}", nome(*atual)),
                ));
            }
        }
        let cancel = Arc::new(AtomicBool::new(false));
        st.atividade.insert(id.to_string(), Activity::Generating);
        st.geracao = Some((id.to_string(), cancel.clone()));
        drop(st);
        (self.emit)(Evento::Sessao { id: id.into() });
        Ok(cancel)
    }

    /// Roda a skill com o lock da IA: reserva, cria o agente, chama `f` e solta.
    fn com_ia(
        &self,
        id: &str,
        acao: Acao,
        vindo_de: Option<Activity>,
        f: impl FnOnce(&D::Agent, &mut dyn FnMut(&str)) -> Result<AgentOutcome, CommandError>,
    ) -> Result<AgentOutcome, ApiError> {
        let cfg = self.config()?;
        let cancel = self.ocupar_geracao(id, vindo_de)?;
        let r = (|| -> Result<AgentOutcome, ApiError> {
            let agent = self.deps.agent(&cfg, cancel)?;
            Ok(f(&agent, &mut |p| self.progresso(id, p))?)
        })();
        self.concluir_geracao(id, acao, &r);
        r
    }

    fn gerar_com(&self, id: &str, vindo_de: Option<Activity>) -> Result<AgentOutcome, ApiError> {
        self.com_ia(id, Acao::Gerar, vindo_de, |agent, p| {
            gerar_pop(self.deps.store(), agent, id, p)
        })
    }

    /// Gera o POP (criar ou editar, pelo tipo da gravação).
    pub fn gerar(&self, id: &str) -> Result<AgentOutcome, ApiError> {
        validar_id(id)?;
        self.gerar_com(id, None)
    }

    pub fn ajustar(&self, id: &str, texto: &str) -> Result<AgentOutcome, ApiError> {
        validar_id(id)?;
        if texto.trim().is_empty() {
            return Err(ApiError::new(
                "estado_invalido",
                "descreva o ajuste desejado",
            ));
        }
        self.com_ia(id, Acao::Ajustar, None, |agent, p| {
            ajustar_pop(self.deps.store(), agent, id, texto, p)
        })
    }

    /// "Aprovar e publicar" (rascunho) ou "Aplicar na wiki" (edição pronta).
    pub fn publicar(&self, id: &str) -> Result<AgentOutcome, ApiError> {
        validar_id(id)?;
        self.com_ia(id, Acao::Publicar, None, |agent, p| {
            publicar_pop(self.deps.store(), agent, id, p)
        })
    }

    /// Descarta o que a IA produziu e gera de novo a partir da gravação.
    pub fn refazer(&self, id: &str) -> Result<AgentOutcome, ApiError> {
        validar_id(id)?;
        self.com_ia(id, Acao::Gerar, None, |agent, p| {
            refazer_pop(self.deps.store(), agent, id, p)
        })
    }

    /// Usa a gravação de uma criação para atualizar a página que a pessoa escolheu.
    pub fn converter_em_edicao(&self, id: &str) -> Result<AgentOutcome, ApiError> {
        validar_id(id)?;
        self.com_ia(id, Acao::Gerar, None, |agent, p| {
            converter_em_edicao(self.deps.store(), agent, id, p)
        })
    }

    /// Solta a trava; com perguntas emite `Perguntas` em vez de `Fim`.
    fn concluir_geracao(&self, id: &str, acao: Acao, r: &Result<AgentOutcome, ApiError>) {
        let pop = match r {
            Ok(AgentOutcome::Perguntas(_)) => {
                {
                    let mut st = self.st();
                    st.atividade.remove(id);
                    if st.geracao.as_ref().is_some_and(|g| g.0 == id) {
                        st.geracao = None;
                    }
                }
                (self.emit)(Evento::Sessao { id: id.into() });
                (self.emit)(Evento::Perguntas {
                    id: id.into(),
                    titulo: self.titulo(id),
                });
                return;
            }
            Ok(AgentOutcome::Pronto(p)) => Some(p.clone()),
            Err(_) => None,
        };
        self.liberar(id, acao, r.as_ref().err(), pop);
    }

    pub fn perguntas(&self, id: &str) -> Result<Option<Perguntas>, ApiError> {
        validar_id(id)?;
        Ok(self.deps.store().perguntas(id)?)
    }

    pub fn responder(&self, id: &str, respostas: &Respostas) -> Result<AgentOutcome, ApiError> {
        validar_id(id)?;
        let p = self
            .deps
            .store()
            .perguntas(id)?
            .ok_or_else(|| ApiError::new("estado_invalido", "não há perguntas pendentes"))?;
        respostas
            .validar(&p)
            .map_err(|e| ApiError::new("outro", e))?;
        self.com_ia(id, Acao::Responder, None, |agent, pr| {
            answer_questions(self.deps.store(), agent, id, respostas, pr)
        })
    }

    pub fn pular(&self, id: &str) -> Result<AgentOutcome, ApiError> {
        self.responder(
            id,
            &Respostas {
                pular: true,
                ..Respostas::default()
            },
        )
    }

    pub fn cancelar_perguntas(&self, id: &str) -> Result<(), ApiError> {
        validar_id(id)?;
        if self.detalhe(id)?.resumo.status != SessionStatus::Awaiting {
            return Err(ApiError::new(
                "estado_invalido",
                "não há perguntas pendentes",
            ));
        }
        cancel_questions(self.deps.store(), id)?;
        (self.emit)(Evento::Sessao { id: id.into() });
        Ok(())
    }

    /// Apaga só a pasta local; o rascunho na wiki fica (nada é apagado na wiki).
    pub fn excluir(&self, id: &str) -> Result<(), ApiError> {
        validar_id(id)?;
        self.ocupar(id, Activity::Processing)?;
        let r = delete_session(self.deps.store(), id).map_err(ApiError::from);
        self.st().atividade.remove(id);
        (self.emit)(Evento::Sessao { id: id.into() });
        r
    }

    pub fn cancelar(&self) {
        if let Some((_, cancel)) = &self.st().geracao {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Para tudo antes de sair: cancela a IA e a busca da lista de POPs (o agente mata a árvore
    /// do claude em até ~200 ms) e encerra a gravação sem processar.
    pub fn encerrar(&self) -> Result<(), ApiError> {
        self.cancelar();
        if let Some(cancel) = &self.st().busca_pops {
            cancel.store(true, Ordering::Relaxed);
        }
        for _ in 0..50 {
            let st = self.st();
            if st.geracao.is_none() && st.busca_pops.is_none() {
                break;
            }
            drop(st);
            std::thread::sleep(Duration::from_millis(100));
        }
        if self.st().gravacao.is_some() {
            self.parar_gravacao(None)?;
        }
        Ok(())
    }
}
