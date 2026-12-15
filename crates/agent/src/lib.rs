//! Adapter `PopAgent`: roda o Claude Code headless (`claude -p`) na pasta da sessão (spec §7.2).
mod pops_wiki;
mod skill;
mod skill_files;

pub use pops_wiki::{args_lista_pops, codigo_e_nome, LeituraPops};
pub use skill::CustomSkill;
pub use skill_files::{install_skill_dir, SKILL_FILES, SKILL_MD};

use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Context, Result};
use screenmanual_core::domain::Perguntas;
use screenmanual_core::domain::{PopAcao, PopFase, PopResult, PopWiki};
pub use screenmanual_core::ports::Cancelada;
use screenmanual_core::ports::{AgentOutcome, PopAgent, PortResult};
use serde_json::Value;

/// Ferramentas liberadas (spec §7.2). `Write(...)` não libera escrita: a regra de arquivo é
/// `Edit` (validação de 2026-10-04). Na wiki só leitura, criar e atualizar: nada é apagado.
const ALLOWED_TOOLS: [&str; 30] = [
    "Read(./**)",
    "Read(~/.claude/skills/criar-pop/**)",
    "Glob",
    "Edit(./pop.md)",
    "Edit(./estado.json)",
    "Edit(./perguntas.json)",
    "Edit(./result.json)",
    "Edit(./enviado.md)",
    "Edit(./original.md)",
    "Edit(./pops.json)",
    "Edit(./resposta.json)",
    "Edit(./comparar-wiki.md)",
    "Edit(./comparar-skill.md)",
    "Edit(./material/**)",
    "mcp__Wiki_Auster__list_collections",
    "mcp__Wiki_Auster__list_collection_documents",
    "mcp__Wiki_Auster__list_documents",
    "mcp__Wiki_Auster__fetch",
    // histórico de versões da página: "como era antes" numa edição
    "mcp__Wiki_Auster__get_document_changes",
    "mcp__Wiki_Auster__create_document",
    "mcp__Wiki_Auster__update_document",
    "mcp__Wiki_Auster__create_attachment",
    "PowerShell(pops-cli py:*)",
    "PowerShell(pops-cli baixar:*)",
    "PowerShell(pops-cli tamanho:*)",
    "PowerShell(pops-cli tarjar:*)",
    "Bash(pops-cli py:*)",
    "Bash(pops-cli baixar:*)",
    "Bash(pops-cli tamanho:*)",
    "Bash(pops-cli tarjar:*)",
];

/// Só o MCP da wiki (validação de 2026-12-04); gravado em `logs/mcp.json` a cada execução.
pub const MCP_CONFIG: &str =
    r#"{"mcpServers":{"Wiki_Auster":{"type":"http","url":"https://wiki.auster.local/mcp"}}}"#;

// Frases para o funcionário: sem nome de arquivo, programa, caminho nem código de saída.
const LOGIN: &str = "Sua sessão do Claude expirou. Clique em Fazer login.";
const NAO_TERMINOU: &str = "A IA não terminou o POP. Tente de novo.";
const NAO_ABRIU: &str = "Não consegui abrir o Claude. Refaça a configuração inicial.";
const DEMOROU: &str = "A IA demorou demais. Tente de novo.";
const PERGUNTAS_DEMAIS: &str = "A IA fez perguntas demais. Tente refazer o POP.";
pub const NAO_LISTOU: &str = "Não consegui buscar os POPs da wiki agora.";

/// Limite da busca da lista de POPs (validação de 2026-12-07: ~20 s com 9 collections).
const LIMITE_LISTA: Duration = Duration::from_secs(3 * 60);

/// Rodadas de perguntas numa mesma execução; passou disso, a IA está andando em círculos.
const MAX_RODADAS: u32 = 10;

/// O Claude Code não está logado; a UI oferece "Fazer login" (spec §7.2).
#[derive(Debug)]
pub struct LoginRequired;

impl std::fmt::Display for LoginRequired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(LOGIN)
    }
}

impl std::error::Error for LoginRequired {}

/// A skill terminou com `fase: "erro-ambiente"` (wiki fora do ar, VPN, Python ausente...);
/// a mensagem já é para a pessoa.
#[derive(Debug)]
pub struct AmbienteFaltando(pub String);

impl std::fmt::Display for AmbienteFaltando {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AmbienteFaltando {}

/// Falhas com frase própria em `simplificar`; o `Display` é o detalhe que vai para o log.
#[derive(Debug)]
enum Falha {
    NaoAbriu,
    Demorou(u64),
    /// Já é frase para a pessoa (mensagem de erro da skill, perguntas demais).
    Aviso(String),
}

impl std::fmt::Display for Falha {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NaoAbriu => f.write_str("o Claude Code não abriu"),
            Self::Demorou(s) => write!(f, "passou do tempo limite ({s} s); geração interrompida"),
            Self::Aviso(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for Falha {}

/// O único lugar que decide o que o funcionário lê de uma falha da IA: sobe uma frase simples
/// (com o tipo que a UI usa para "Fazer login" ou para reabrir a configuração inicial) e o
/// detalhe técnico vai para `logs/erros.log`.
fn simplificar(dir: &Path, e: anyhow::Error) -> anyhow::Error {
    if e.downcast_ref::<Cancelada>().is_some() {
        return Cancelada.into();
    }
    registrar(dir, &e);
    if e.downcast_ref::<LoginRequired>().is_some() {
        return LoginRequired.into();
    }
    if let Some(AmbienteFaltando(m)) = e.downcast_ref() {
        return AmbienteFaltando(m.clone()).into();
    }
    match e.downcast_ref::<Falha>() {
        Some(Falha::NaoAbriu) => AmbienteFaltando(NAO_ABRIU.into()).into(),
        Some(Falha::Demorou(_)) => anyhow!(DEMOROU),
        Some(Falha::Aviso(m)) => anyhow!(m.clone()),
        None => anyhow!(NAO_TERMINOU),
    }
}

/// Acrescenta a cadeia inteira do erro a `logs/erros.log` (se a pasta já existe: um cancelar
/// antes de começar não cria nada) e ao stderr.
fn registrar(dir: &Path, e: &anyhow::Error) {
    eprintln!("falha da IA em {}: {e:#}", dir.display());
    let logs = dir.join("logs");
    if logs.is_dir() {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(logs.join("erros.log"))
        {
            let _ = writeln!(f, "{} {e:#}", stamp());
        }
    }
}

/// Saída de um comando curto (conferências e instalações da configuração inicial).
#[derive(Debug, Clone)]
pub struct Saida {
    pub stdout: String,
    pub stderr: String,
    pub code: i32,
}

fn ler_tudo<R: Read + Send + 'static>(r: Option<R>) -> Receiver<Vec<u8>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut r) = r {
            let _ = r.read_to_end(&mut buf);
        }
        let _ = tx.send(buf);
    });
    rx
}

/// Roda sem janela, com stdout e stderr separados. Passado o `limite`, mata a árvore do processo
/// (`taskkill /T /F`) e devolve erro: um `claude mcp get` sem VPN ou um instalador travado não
/// seguram o app.
pub fn saida_com_limite(cmd: &mut Command, limite: Duration) -> Result<Saida> {
    let mut child = no_window(
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .spawn()?;
    let (out, err) = (ler_tudo(child.stdout.take()), ler_tudo(child.stderr.take()));
    let fim = Instant::now() + limite;
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if Instant::now() >= fim {
            kill_tree(&mut child);
            bail!("demorou demais ({} s) e foi interrompido", limite.as_secs());
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    // neto segurando o pipe não trava: passado o GRACE, fica o que veio
    let texto = |rx: Receiver<Vec<u8>>| {
        String::from_utf8_lossy(&rx.recv_timeout(GRACE).unwrap_or_default()).into_owned()
    };
    Ok(Saida {
        stdout: texto(out),
        stderr: texto(err),
        code: status.code().unwrap_or(-1),
    })
}

/// `claude.exe` ou `claude.cmd` (npm) no PATH; senão o instalador nativo (`~/.local/bin`).
pub fn find_claude(path_var: &OsStr, home: &Path) -> Option<PathBuf> {
    std::env::split_paths(path_var)
        .flat_map(|d| [d.join("claude.exe"), d.join("claude.cmd")])
        .chain([home.join(".local").join("bin").join("claude.exe")])
        .find(|p| p.is_file())
}

/// `claude --version`; falha = Claude Code ausente (spec §7.2).
pub fn check_claude(claude: &Path) -> Result<String> {
    match saida_com_limite(
        Command::new(claude).arg("--version"),
        Duration::from_secs(20),
    ) {
        Ok(o) if o.code == 0 => Ok(o.stdout.trim().to_string()),
        _ => bail!(
            "Claude Code não instalado ou não encontrado ({}); instale e faça login com `claude`",
            claude.display()
        ),
    }
}

pub fn prompt_of(acao: PopAcao) -> String {
    format!("/criar-pop app {}", acao.as_str())
}

fn prompt_continuar(modo: &str) -> String {
    format!("As respostas do funcionário estão em respostas.json e o histórico em conversa.jsonl. Continue o /criar-pop app {modo} de onde parou, sem repetir perguntas já respondidas.")
}

pub fn claude_args(
    prompt: &str,
    resume: Option<&str>,
    model: &str,
    mcp_config: &Path,
) -> Vec<String> {
    let mut a: Vec<String> = vec!["-p".into(), prompt.into()];
    if let Some(s) = resume {
        a.extend(["--resume".to_string(), s.to_string()]);
    }
    a.extend(
        [
            "--output-format",
            "stream-json",
            "--verbose",
            "--max-turns",
            "150",
            "--strict-mcp-config",
            "--mcp-config",
        ]
        .map(String::from),
    );
    a.push(mcp_config.to_string_lossy().into_owned());
    if !model.is_empty() {
        a.extend(["--model".to_string(), model.to_string()]);
    }
    a.push("--allowedTools".into());
    a.extend(ALLOWED_TOOLS.map(String::from));
    a.extend(["--disallowedTools", "WebFetch", "WebSearch"].map(String::from));
    a
}

#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    /// O que o Claude está fazendo, em português, para a barra de progresso.
    Progress(String),
    /// Última linha do `stream-json` (`type: result`).
    Done {
        is_error: bool,
        subtype: String,
        text: String,
    },
    /// `session_id` do `system`/`init` ou do `result`, para o `--resume`.
    Session(String),
}

/// Uma linha do `--output-format stream-json`; linhas desconhecidas são ignoradas.
pub fn parse_line(line: &str) -> Vec<StreamEvent> {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return vec![];
    };
    let mut out: Vec<StreamEvent> = match v["type"].as_str() {
        Some("assistant") => v["message"]["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| c["type"] == "tool_use")
            .filter_map(|c| describe(c["name"].as_str()?, &c["input"]))
            .map(StreamEvent::Progress)
            .collect(),
        Some("result") => vec![StreamEvent::Done {
            subtype: v["subtype"].as_str().unwrap_or("").to_string(),
            is_error: v["is_error"].as_bool().unwrap_or(false),
            text: v["result"].as_str().unwrap_or("").to_string(),
        }],
        _ => vec![],
    };
    if matches!(v["type"].as_str(), Some("system" | "result")) {
        if let Some(s) = v["session_id"].as_str() {
            out.push(StreamEvent::Session(s.to_string()));
        }
    }
    out
}

/// Fallback do progresso: o funcionário nunca vê nome de arquivo nem comando.
const PREPARANDO: &str = "preparando o POP";

fn describe(tool: &str, input: &Value) -> Option<String> {
    let file = input["file_path"]
        .as_str()
        .map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p));
    let texto = match tool {
        "Read" => match file? {
            // prints da gravação ou do material
            f if f.ends_with(".png") => "lendo as imagens",
            "registro.md" | "candidates.json" => "lendo o registro da gravação",
            "respostas.json" | "conversa.jsonl" => "lendo as suas respostas",
            "ajustes.jsonl" => "lendo o ajuste pedido",
            _ => PREPARANDO,
        },
        "Write" | "Edit" => match file? {
            "pop.md" => "escrevendo o POP",
            "result.json" => "registrando o resultado",
            "perguntas.json" => "preparando perguntas para você",
            _ => PREPARANDO,
        },
        "Bash" | "PowerShell" => {
            let mut words = input["command"].as_str()?.split_whitespace();
            match (words.next(), words.next()) {
                (Some("pops-cli"), Some("py")) => "montando o documento do POP",
                (Some("pops-cli"), Some("baixar")) => "baixando um arquivo",
                _ => PREPARANDO,
            }
        }
        // `mcp__<servidor>__<ferramenta>`: só a wiki está configurada
        t if t.starts_with("mcp__") => match t.rsplit("__").next() {
            Some("create_document" | "update_document" | "create_attachment") => {
                "publicando na wiki"
            }
            _ => "consultando a wiki",
        },
        _ => return None,
    };
    Some(texto.to_string())
}

const OMITTED_IMAGE: &str = r#"{"type":"user","omitido":"imagem"}"#;

/// Linha do `stream-json` como vai para `logs/`: mensagem `user` com imagem vira um resumo,
/// porque o base64 dos prints levava o log a ~10 MB por geração (validação de 2026-10-04).
pub fn log_line(line: &str) -> &str {
    if line.contains("\"image\"")
        && serde_json::from_str::<Value>(line).is_ok_and(|v| v["type"] == "user")
    {
        return OMITTED_IMAGE;
    }
    line
}

fn is_login_error(text: &str) -> bool {
    let t = text.to_lowercase();
    [
        "not logged in",
        "/login",
        "invalid api key",
        "oauth token has expired",
        "authentication_error",
    ]
    .iter()
    .any(|k| t.contains(k))
}

/// Tolerância depois que o Claude terminou (evento `result` ou processo encerrado): netos que
/// herdaram o stdout/stderr podem segurar os pipes, então passado isso paramos de esperar o EOF.
const GRACE: Duration = Duration::from_secs(2);

/// Adapter da porta `PopAgent` (spec §7.2).
pub struct ClaudeAgent {
    /// `claude.exe`/`claude.cmd` (veja `find_claude`).
    pub claude: PathBuf,
    /// Pasta do `pops-cli.exe`; vai na frente do PATH do Claude.
    pub cli_dir: PathBuf,
    /// Python que o `pops-cli py` usa (`POPS_PYTHON`).
    pub python: PathBuf,
    /// Pasta da skill instalada (`POPS_SKILL_DIR`).
    pub skill_dir: PathBuf,
    /// `--model`; vazio = padrão da conta.
    pub model: String,
    pub timeout: Duration,
    /// Cancelar da UI. O chamador passa uma flag nova a cada execução; uma flag já ligada
    /// cancela antes de começar.
    pub cancel: Arc<AtomicBool>,
}

impl ClaudeAgent {
    /// Padrões do spec: 20 min de limite, sem cancelamento pedido.
    pub fn new(
        claude: PathBuf,
        cli_dir: PathBuf,
        python: PathBuf,
        skill_dir: PathBuf,
        model: &str,
    ) -> Self {
        Self {
            claude,
            cli_dir,
            python,
            skill_dir,
            model: model.to_string(),
            timeout: Duration::from_secs(20 * 60),
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }
}

/// O `Read` do Claude Code recusa caminhos 8.3 como `JOAO~1.SIL` (validação de 2026-10-04).
fn long_dir(dir: &Path) -> PathBuf {
    std::fs::canonicalize(dir)
        .map(|p| strip_verbatim(&p))
        .unwrap_or_else(|_| dir.to_path_buf())
}

/// Tira o prefixo verbatim do Windows: `\\?\C:\x` vira `C:\x` e `\\?\UNC\s\x` vira `\\s\x`.
fn strip_verbatim(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p.to_path_buf()
    }
}

/// O que sobrou de uma execução do `claude`.
struct Exec {
    is_error: bool,
    subtype: String,
    text: Option<String>,
    stderr: String,
    status: String,
    session: Option<String>,
}

impl ClaudeAgent {
    /// Uma execução da skill, com log próprio em `logs/`. `logs/` já deve existir.
    fn exec(
        &self,
        dir: &Path,
        prompt: &str,
        resume: Option<&str>,
        progress: &mut dyn FnMut(&str),
    ) -> Result<Exec> {
        let args = claude_args(prompt, resume, &self.model, &gravar_mcp(dir)?);
        let log = dir.join("logs").join(format!("claude-{}.jsonl", stamp()));
        self.exec_com(dir, &args, &log, self.timeout, progress, &mut |_| {})
    }

    /// Spawn + leitura do stream + limite/cancelar; `linha` recebe cada linha crua do stream.
    fn exec_com(
        &self,
        dir: &Path,
        args: &[String],
        log: &Path,
        limite: Duration,
        progress: &mut dyn FnMut(&str),
        linha: &mut dyn FnMut(&str),
    ) -> Result<Exec> {
        let mut log = std::fs::File::create(log).context("falha ao criar o log do Claude")?;

        let inherited = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(
            std::iter::once(self.cli_dir.clone()).chain(std::env::split_paths(&inherited)),
        )
        .context("PATH inválido")?;
        let mut child = no_window(
            Command::new(&self.claude)
                .args(args)
                .current_dir(dir)
                .env("PATH", path)
                .env("POPS_PYTHON", &self.python)
                .env("POPS_SKILL_DIR", &self.skill_dir)
                .env("PYTHONIOENCODING", "utf-8")
                // a skill fala com a wiki só pelo MCP; um token do Outline herdado não vaza
                .env_remove("OUTLINE_URL")
                .env_remove("OUTLINE_API_TOKEN")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped()),
        )
        .spawn()
        .with_context(|| format!("falha ao iniciar o Claude Code ({})", self.claude.display()))
        .context(Falha::NaoAbriu)?;

        let (tx, rx) = channel::<String>();
        let stdout = child
            .stdout
            .take()
            .context("stdout do Claude indisponível")?;
        std::thread::spawn(move || {
            for line in BufReader::new(stdout)
                .lines()
                .map_while(std::io::Result::ok)
            {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut stderr = child
            .stderr
            .take()
            .context("stderr do Claude indisponível")?;
        let (err_tx, err_rx) = channel::<String>();
        std::thread::spawn(move || {
            let mut s = String::new();
            let _ = stderr.read_to_string(&mut s);
            let _ = err_tx.send(s);
        });

        let deadline = Instant::now() + limite;
        let (mut done, mut last) = (None, String::new());
        let mut finished_at: Option<Instant> = None;
        let mut session = None;
        loop {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(line) => {
                    let _ = writeln!(log, "{}", log_line(&line)); // log é auxiliar: falha ao gravar não derruba a geração
                    linha(&line);
                    for ev in parse_line(&line) {
                        match ev {
                            StreamEvent::Progress(p) if p != last => {
                                progress(&p);
                                last = p;
                            }
                            StreamEvent::Progress(_) => {}
                            d @ StreamEvent::Done { .. } => {
                                done = Some(d);
                                finished_at.get_or_insert_with(Instant::now);
                            }
                            StreamEvent::Session(s) => session = Some(s),
                        }
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            if finished_at.is_none() && matches!(child.try_wait(), Ok(Some(_))) {
                finished_at = Some(Instant::now());
            }
            if finished_at.is_some_and(|t| t.elapsed() >= GRACE) {
                break;
            }
            if self.cancel.load(Ordering::Relaxed) {
                kill_tree(&mut child);
                return Err(Cancelada.into());
            }
            if Instant::now() >= deadline {
                kill_tree(&mut child);
                return Err(Falha::Demorou(limite.as_secs()).into());
            }
        }
        // sobrou processo (neto segurando o pipe, claude lento para sair): mata a árvore, que também espera
        if !matches!(child.try_wait(), Ok(Some(_))) {
            kill_tree(&mut child);
        }
        let status = match child.try_wait() {
            Ok(Some(s)) => s.to_string(),
            _ => "sem status".to_string(),
        };
        let stderr = err_rx
            .recv_timeout(Duration::from_secs(2))
            .unwrap_or_default();

        let (is_error, subtype, text) = match done {
            Some(StreamEvent::Done {
                is_error,
                subtype,
                text,
            }) => (is_error, subtype, Some(text)),
            _ => (false, String::new(), None),
        };
        Ok(Exec {
            is_error,
            subtype,
            text,
            stderr,
            status,
            session,
        })
    }
}

/// Grava `logs/mcp.json` (só o MCP da wiki) e devolve o caminho.
fn gravar_mcp(dir: &Path) -> Result<PathBuf> {
    let mcp = dir.join("logs").join("mcp.json");
    std::fs::write(&mcp, MCP_CONFIG).context("falha ao gravar logs/mcp.json")?;
    Ok(mcp)
}

impl ClaudeAgent {
    /// Os POPs que a pessoa vê na wiki (todas as collections não pessoais), pelo MCP. Roda em
    /// `dir_trabalho` (criada se faltar), com o log em `logs/lista-pops.jsonl`. Falha sobe como
    /// `NAO_LISTOU` (o detalhe vai para `logs/erros.log`); o Cancelar sobe como `Cancelada`.
    pub fn listar_pops(&self, dir_trabalho: &Path) -> Result<Vec<PopWiki>> {
        let r = std::fs::create_dir_all(dir_trabalho.join("logs"))
            .context("falha ao criar logs/")
            .and_then(|_| self.listar_em(&long_dir(dir_trabalho)));
        r.map_err(|e| {
            if e.downcast_ref::<Cancelada>().is_some() {
                return Cancelada.into();
            }
            registrar(&long_dir(dir_trabalho), &e);
            anyhow!(NAO_LISTOU)
        })
    }

    fn listar_em(&self, dir: &Path) -> Result<Vec<PopWiki>> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(Cancelada.into());
        }
        let args = args_lista_pops(&gravar_mcp(dir)?);
        let log = dir.join("logs").join("lista-pops.jsonl");
        let mut leitura = LeituraPops::default();
        let e = self.exec_com(dir, &args, &log, LIMITE_LISTA, &mut |_| {}, &mut |l| {
            leitura.linha(l)
        })?;
        if e.is_error || e.text.is_none() {
            bail!(
                "o Claude Code parou sem listar ({} {}): {} {}",
                e.status,
                e.subtype,
                e.text.unwrap_or_default(),
                tail(&e.stderr)
            );
        }
        leitura.pops()
    }
}

const PERGUNTAS: &str = "perguntas.json";
const RESPOSTAS: &str = "respostas.json";

fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Move perguntas.json/respostas.json para logs/ (histórico), se existirem.
fn arquivar(dir: &Path) {
    let s = stamp();
    for f in [PERGUNTAS, RESPOSTAS] {
        mover_para_logs(dir, f, s);
    }
}

/// `perguntas.json` vira `logs/perguntas-<s>.json`; arquivo ausente não é erro.
fn mover_para_logs(dir: &Path, arquivo: &str, s: u128) {
    let from = dir.join(arquivo);
    if from.is_file() {
        let nome = arquivo.trim_end_matches(".json");
        let _ = std::fs::rename(&from, dir.join("logs").join(format!("{nome}-{s}.json")));
    }
}

fn remover_result(dir: &Path) -> Result<()> {
    match std::fs::remove_file(dir.join("result.json")) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).context("falha ao apagar o result.json anterior")
        }
        _ => Ok(()),
    }
}

/// Só resultado de sucesso vira `pop.json`: um erro não apaga o POP bom de uma rodada anterior.
fn ler_resultado(dir: &Path, bytes: &[u8]) -> Result<AgentOutcome> {
    let r: PopResult = serde_json::from_slice(bytes).context("result.json inválido")?;
    let mensagem = || {
        r.mensagem
            .clone()
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| "Não consegui concluir. Tente de novo.".into())
    };
    match r.fase {
        PopFase::ErroAmbiente => Err(AmbienteFaltando(mensagem()).into()),
        PopFase::Erro => Err(Falha::Aviso(mensagem()).into()),
        PopFase::Rascunho | PopFase::Publicado | PopFase::EdicaoPronta | PopFase::Aplicado => {
            std::fs::write(dir.join("pop.json"), bytes).context("falha ao gravar pop.json")?;
            Ok(AgentOutcome::Pronto(r))
        }
    }
}

/// result.json → Pronto; perguntas.json novo → Perguntas (com sessão, modo e `rodada`, a
/// contagem desta execução); senão, erro.
fn concluir(dir: &Path, modo: &str, e: Exec, rodada: u32) -> Result<AgentOutcome> {
    if (e.is_error || e.text.is_none())
        && (is_login_error(e.text.as_deref().unwrap_or("")) || is_login_error(&e.stderr))
    {
        return Err(LoginRequired.into());
    }
    let Some(text) = e.text else {
        bail!(
            "o Claude Code saiu ({}) sem resultado: {}",
            e.status,
            tail(&e.stderr)
        );
    };
    if e.is_error || text.trim().is_empty() {
        bail!("o Claude Code parou ({}): {text}", e.subtype);
    }
    match std::fs::read(dir.join("result.json")) {
        Ok(b) => {
            arquivar(dir);
            return ler_resultado(dir, &b);
        }
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => {
            return Err(err).context("falha ao ler o result.json");
        }
        Err(_) => {}
    }
    let Ok(b) = std::fs::read(dir.join(PERGUNTAS)) else {
        bail!("a skill terminou sem gravar result.json: {text}");
    };
    if rodada > MAX_RODADAS {
        arquivar(dir);
        return Err(Falha::Aviso(PERGUNTAS_DEMAIS.into()).into());
    }
    let mut p: Perguntas = match serde_json::from_slice(&b) {
        Ok(p) => p,
        Err(_) => {
            arquivar(dir);
            bail!("a IA escreveu perguntas inválidas");
        }
    };
    if let Err(motivo) = p.validar() {
        arquivar(dir);
        bail!("a IA escreveu perguntas inválidas: {motivo}");
    }
    p.session_id = e.session;
    p.modo = Some(modo.to_string());
    p.rodada = rodada;
    std::fs::write(dir.join(PERGUNTAS), serde_json::to_vec_pretty(&p)?)
        .context("falha ao gravar perguntas.json")?;
    // as respostas da rodada anterior já estão em conversa.jsonl; sem elas a sessão volta a
    // esperar respostas
    mover_para_logs(dir, RESPOSTAS, stamp());
    Ok(AgentOutcome::Perguntas(p))
}

impl PopAgent for ClaudeAgent {
    fn run(
        &self,
        dir: &Path,
        acao: PopAcao,
        progress: &mut dyn FnMut(&str),
    ) -> PortResult<AgentOutcome> {
        let dir = long_dir(dir);
        self.rodar(&dir, acao, progress)
            .map_err(|e| simplificar(&dir, e))
    }

    fn continuar(&self, dir: &Path, progress: &mut dyn FnMut(&str)) -> PortResult<AgentOutcome> {
        let dir = long_dir(dir);
        self.continuar_em(&dir, progress)
            .map_err(|e| simplificar(&dir, e))
    }
}

impl ClaudeAgent {
    fn rodar(
        &self,
        dir: &Path,
        acao: PopAcao,
        progress: &mut dyn FnMut(&str),
    ) -> Result<AgentOutcome> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(Cancelada.into());
        }
        remover_result(dir)?;
        std::fs::create_dir_all(dir.join("logs")).context("falha ao criar logs/")?;
        arquivar(dir); // perguntas de uma rodada anterior não valem para esta
        let e = self.exec(dir, &prompt_of(acao), None, progress)?;
        concluir(dir, acao.as_str(), e, 1)
    }

    fn continuar_em(&self, dir: &Path, progress: &mut dyn FnMut(&str)) -> Result<AgentOutcome> {
        let bytes = std::fs::read(dir.join(PERGUNTAS)).context("não há perguntas pendentes")?;
        let p: Perguntas = serde_json::from_slice(&bytes).context("perguntas.json inválido")?;
        let modo = p.modo.clone().unwrap_or_else(|| "criar".into());
        let acao = PopAcao::from_str(&modo).unwrap_or(PopAcao::Criar);
        // perguntas.json de antes da contagem conta como a 1ª rodada
        let rodada = p.rodada.max(1) + 1;
        let r = (|| {
            if self.cancel.load(Ordering::Relaxed) {
                return Err(Cancelada.into());
            }
            remover_result(dir)?;
            std::fs::create_dir_all(dir.join("logs")).context("falha ao criar logs/")?;
            // as perguntas já foram lidas; um perguntas.json depois disto é pergunta nova
            std::fs::rename(
                dir.join(PERGUNTAS),
                dir.join("logs").join(format!("perguntas-{}.json", stamp())),
            )
            .context("falha ao arquivar perguntas.json")?;
            if let Some(sid) = p.session_id.as_deref() {
                let e = self.exec(dir, &prompt_continuar(&modo), Some(sid), progress)?;
                // `--resume` recusado: erro no result ou saída sem result (só stderr)
                let falhou_resume = (e.is_error || e.text.is_none())
                    && !dir.join("result.json").exists()
                    && !dir.join(PERGUNTAS).exists()
                    && !is_login_error(e.text.as_deref().unwrap_or(""))
                    && !is_login_error(&e.stderr);
                if !falhou_resume {
                    return concluir(dir, &modo, e, rodada);
                }
            }
            // sem sessão ou resume recusado: do zero, no mesmo modo; a skill lê respostas.json
            let e = self.exec(dir, &prompt_of(acao), None, progress)?;
            concluir(dir, &modo, e, rodada)
        })();
        if let Err(err) = &r {
            // falhou com as respostas ainda lá: as perguntas voltam e "Tentar de novo" responde de novo
            if !dir.join(PERGUNTAS).exists() && dir.join(RESPOSTAS).exists() {
                let _ = std::fs::write(dir.join(PERGUNTAS), &bytes);
            }
            // cancelado: a sessão volta a esperar respostas (as dadas ficam no histórico)
            if err.downcast_ref::<Cancelada>().is_some() {
                let _ = std::fs::create_dir_all(dir.join("logs"));
                mover_para_logs(dir, RESPOSTAS, stamp());
            }
        }
        r
    }
}

#[cfg(windows)]
fn taskkill_path() -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    PathBuf::from(root).join("System32").join("taskkill.exe")
}

/// Mata o claude e os filhos (shell, pops-cli); `Child::kill` sozinho deixaria netos vivos.
fn kill_tree(child: &mut Child) {
    #[cfg(windows)]
    let _ = no_window(
        Command::new(taskkill_path())
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null()),
    )
    .status();
    let _ = child.kill();
    let _ = child.wait();
}

/// Últimos ~500 caracteres (sem cortar um caractere UTF-8 ao meio).
fn tail(s: &str) -> String {
    let chars: Vec<char> = s.trim().chars().collect();
    chars[chars.len().saturating_sub(500)..].iter().collect()
}

/// `CREATE_NO_WINDOW`: o app é GUI; sem isso cada `claude`/`taskkill` abriria um console.
fn no_window(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("smagentu-{name}-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn args_de(prompt: &str, model: &str) -> Vec<String> {
        claude_args(prompt, None, model, Path::new(r"C:\s\logs\mcp.json"))
    }

    #[test]
    fn args_carregam_so_o_mcp_da_wiki() {
        let a = args_de(&prompt_of(PopAcao::Criar), "sonnet");
        assert!(!a.contains(&"--resume".to_string()));
        assert_eq!(
            &a[..11],
            [
                "-p",
                "/criar-pop app criar",
                "--output-format",
                "stream-json",
                "--verbose",
                "--max-turns",
                "150",
                "--strict-mcp-config",
                "--mcp-config",
                r"C:\s\logs\mcp.json",
                "--model"
            ]
        );
        assert_eq!(a[11], "sonnet");
        assert!(!a.iter().any(|x| x.contains("screenmanual-cli")));
        let allowed = a.iter().position(|x| x == "--allowedTools").unwrap();
        assert_eq!(
            &a[allowed + 1..allowed + 4],
            ["Read(./**)", "Read(~/.claude/skills/criar-pop/**)", "Glob"]
        );
        assert_eq!(
            &a[a.len() - 3..],
            ["--disallowedTools", "WebFetch", "WebSearch"]
        );
        assert_eq!(a.len(), 12 + 1 + ALLOWED_TOOLS.len() + 3);

        let m = args_de(&prompt_of(PopAcao::Ajustar), "");
        assert_eq!(m[1], "/criar-pop app ajustar");
        assert!(!m.contains(&"--model".to_string()));
    }

    #[test]
    fn ferramentas_nao_incluem_apagar_na_wiki() {
        assert!(ALLOWED_TOOLS.iter().all(|t| !t.contains("delete")));
        assert!(ALLOWED_TOOLS
            .iter()
            .filter(|t| t.starts_with("mcp__"))
            .all(|t| t.starts_with("mcp__Wiki_Auster__")));
    }

    #[test]
    fn tamanho_de_anexo_esta_liberado() {
        for t in ["PowerShell(pops-cli tamanho:*)", "Bash(pops-cli tamanho:*)"] {
            assert!(ALLOWED_TOOLS.contains(&t), "{t}");
        }
    }

    #[test]
    fn tarja_de_print_esta_liberada() {
        for t in ["PowerShell(pops-cli tarjar:*)", "Bash(pops-cli tarjar:*)"] {
            assert!(ALLOWED_TOOLS.contains(&t), "{t}");
        }
    }

    #[test]
    fn prompt_de_cada_acao() {
        assert_eq!(prompt_of(PopAcao::Aplicar), "/criar-pop app aplicar");
        assert_eq!(prompt_of(PopAcao::Criar), "/criar-pop app criar");
        let c = prompt_continuar("editar");
        assert!(c.contains("respostas.json") && c.contains("conversa.jsonl"));
        assert!(c.contains("/criar-pop app editar"));
    }

    #[test]
    fn resume_entra_logo_depois_do_prompt() {
        let a = claude_args("continue", Some("sess-1"), "", Path::new("m.json"));
        assert_eq!(&a[..4], ["-p", "continue", "--resume", "sess-1"]);
    }

    #[test]
    fn session_id_vem_do_init_e_do_result() {
        assert_eq!(
            parse_line(r#"{"type":"system","subtype":"init","session_id":"s1"}"#),
            vec![StreamEvent::Session("s1".into())]
        );
        assert!(parse_line(r#"{"type":"result","subtype":"success","is_error":false,"result":"x","session_id":"s2"}"#)
            .contains(&StreamEvent::Session("s2".into())));
    }

    #[test]
    fn stream_lines_become_progress_and_done() {
        let tool = |name: &str, input: &str| {
            format!(
                r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","name":"{name}","input":{input}}}]}}}}"#
            )
        };
        let p = |s: &str| vec![StreamEvent::Progress(s.into())];
        assert_eq!(
            parse_line(&tool("Read", r#"{"file_path":"C:\\s\\crops\\c001.png"}"#)),
            p("lendo as imagens")
        );
        // a sessão de material também lê prints: a frase não fala em gravação
        assert_eq!(
            parse_line(&tool("Read", r#"{"file_path":"C:\\s\\crops\\m001.png"}"#)),
            p("lendo as imagens")
        );
        assert_eq!(
            parse_line(&tool("Read", r#"{"file_path":"C:\\s\\candidates.json"}"#)),
            p("lendo o registro da gravação")
        );
        assert_eq!(
            parse_line(&tool("Read", r#"{"file_path":"C:\\s\\registro.md"}"#)),
            p("lendo o registro da gravação")
        );
        assert_eq!(
            parse_line(&tool("Read", r#"{"file_path":"C:\\s\\conversa.jsonl"}"#)),
            p("lendo as suas respostas")
        );
        assert_eq!(
            parse_line(&tool("Write", r#"{"file_path":"C:/s/pop.md"}"#)),
            p("escrevendo o POP")
        );
        assert_eq!(
            parse_line(&tool("Edit", r#"{"file_path":"result.json"}"#)),
            p("registrando o resultado")
        );
        assert_eq!(
            parse_line(&tool(
                "PowerShell",
                r#"{"command":"pops-cli baixar https://x/a.png material/a.png"}"#
            )),
            p("baixando um arquivo")
        );
        assert_eq!(
            parse_line(&tool("Bash", r#"{"command":"pops-cli py pop_md pop.md"}"#)),
            p("montando o documento do POP")
        );
        assert_eq!(
            parse_line(&tool(
                "mcp__Wiki_Auster__create_document",
                r#"{"title":"x"}"#
            )),
            p("publicando na wiki")
        );
        assert_eq!(
            parse_line(&tool("mcp__Wiki_Auster__fetch", r#"{"id":"x"}"#)),
            p("consultando a wiki")
        );
        // arquivo ou comando sem frase própria: nunca aparece o nome para o funcionário
        for (nome, input) in [
            ("Bash", r#"{"command":"dir"}"#),
            ("PowerShell", r#"{"command":"pops-cli tamanho anexo.pdf"}"#),
            (
                "Read",
                r#"{"file_path":"C:\\skills\\criar-pop\\referencias\\padrao-pop.md"}"#,
            ),
            ("Edit", r#"{"file_path":"C:\\s\\estado.json"}"#),
        ] {
            assert_eq!(
                parse_line(&tool(nome, input)),
                p("preparando o POP"),
                "{input}"
            );
        }
        assert!(parse_line(&tool("Glob", r#"{"pattern":"crops/*"}"#)).is_empty());
        assert!(parse_line(
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"oi"}]}}"#
        )
        .is_empty());
        assert!(parse_line(r#"{"type":"system","subtype":"init"}"#).is_empty());
        assert!(parse_line("não é json").is_empty());
        assert_eq!(
            parse_line(
                r#"{"type":"result","subtype":"success","is_error":false,"result":"Publicado.","total_cost_usd":0.6}"#
            ),
            vec![StreamEvent::Done {
                is_error: false,
                subtype: "success".into(),
                text: "Publicado.".into()
            }]
        );
        assert_eq!(
            parse_line(r#"{"type":"result","subtype":"error_max_turns","is_error":true}"#),
            vec![StreamEvent::Done {
                is_error: true,
                subtype: "error_max_turns".into(),
                text: String::new()
            }]
        );
    }

    #[test]
    fn login_errors_are_recognized() {
        assert!(is_login_error("Not logged in · Please run /login"));
        assert!(is_login_error("Invalid API key · Fix external API key"));
        assert!(!is_login_error("Publicado como rascunho."));
    }

    #[test]
    fn strip_verbatim_handles_drive_unc_and_plain_paths() {
        let f = |s: &str| strip_verbatim(Path::new(s));
        assert_eq!(f(r"\\?\C:\x\y"), PathBuf::from(r"C:\x\y"));
        assert_eq!(f(r"\\?\UNC\srv\share\x"), PathBuf::from(r"\\srv\share\x"));
        assert_eq!(f(r"C:\x"), PathBuf::from(r"C:\x"));
        assert_eq!(f("rel/x"), PathBuf::from("rel/x"));
    }

    #[test]
    fn claude_is_found_in_path_then_in_the_native_install_dir() {
        let (a, b, home) = (temp("a"), temp("b"), temp("home"));
        std::fs::write(b.join("claude.cmd"), "").unwrap();
        let path = std::env::join_paths([&a, &b]).unwrap();
        assert_eq!(find_claude(&path, &home), Some(b.join("claude.cmd")));
        assert_eq!(
            find_claude(&std::env::join_paths([&a]).unwrap(), &home),
            None
        );
        let native = home.join(".local").join("bin");
        std::fs::create_dir_all(&native).unwrap();
        std::fs::write(native.join("claude.exe"), "").unwrap();
        assert_eq!(
            find_claude(&std::env::join_paths([&a]).unwrap(), &home),
            Some(native.join("claude.exe"))
        );
    }

    #[test]
    fn log_drops_base64_images_from_user_lines() {
        let img = r#"{"type":"user","message":{"content":[{"type":"tool_result","content":[{"type":"image","source":{"type":"base64","data":"iVBORw0KGgo"}}]}]}}"#;
        assert_eq!(log_line(img), r#"{"type":"user","omitido":"imagem"}"#);
        let txt =
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"ok"}]}}"#;
        assert_eq!(log_line(txt), txt);
        let asst = r#"{"type":"assistant","message":{"content":[{"type":"image","source":{}}]}}"#;
        assert_eq!(log_line(asst), asst);
        assert_eq!(log_line("não é json \"image\""), "não é json \"image\"");
    }
}
