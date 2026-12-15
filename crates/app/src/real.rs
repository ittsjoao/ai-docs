//! Adapters reais do app (composition root, spec §4).
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use screenmanual_agent::{
    check_claude, find_claude, install_skill_dir, saida_com_limite, AmbienteFaltando, ClaudeAgent,
    CustomSkill, Saida,
};
use screenmanual_app::{
    ler_mcp_get, python_valido, url_de_autorizacao, wiki_sem_rede, AcaoPasso, Deps, DocxExtraido,
    EstadoPasso, PassoId,
};
use screenmanual_capture::WinRecorder;
use screenmanual_core::domain::{PopWiki, SkillStatus};
use screenmanual_settings::{AppConfig, Paths};
use screenmanual_store::{FsStore, ImageCrops};

const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Limite de cada conferência da configuração inicial (`claude mcp get` sem VPN demora).
const CONFERIR: Duration = Duration::from_secs(20);
/// Tempo para a pessoa entrar no navegador (`claude mcp login`, `claude auth login`).
const ENTRAR: Duration = Duration::from_secs(5 * 60);
/// O login da wiki só vale com o endereço dela.
const WIKI_URL: &str = "https://wiki.auster.local/";
/// Saída guardada do terminal do login: a URL vem nas primeiras linhas.
const SAIDA_MAX: usize = 256 * 1024;

/// Mata o processo e os filhos (o `claude.cmd` do npm roda o node por baixo do cmd).
fn matar_arvore(pid: u32) {
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

/// Roda `exe` num pseudo-terminal (ConPTY), sem janela, até sair ou passar `limite` (aí mata a
/// árvore). `ao_ler` recebe a saída lida até ali a cada pedaço novo, até devolver `true`; cada
/// texto de `entrada` é digitado no terminal, seguido de Enter. Quando o programa sai, `entrada`
/// é solta: quem manda depois fica sabendo que ninguém mais lê.
/// `Err`: o terminal não abriu e nada rodou.
fn rodar_no_pty(
    exe: &Path,
    args: &[&str],
    limite: Duration,
    entrada: mpsc::Receiver<String>,
    mut ao_ler: impl FnMut(&str) -> bool,
) -> Result<()> {
    const ESPERA: Duration = Duration::from_millis(100);
    // largo: a URL do login não quebra em linhas
    let tamanho = PtySize {
        rows: 40,
        cols: 1000,
        pixel_width: 0,
        pixel_height: 0,
    };
    let par = native_pty_system().openpty(tamanho)?;
    let mut leitor = par.master.try_clone_reader()?;
    let mut escritor = par.master.take_writer()?;
    let mut cmd = CommandBuilder::new(exe);
    cmd.args(args);
    let mut filho = par.slave.spawn_command(cmd)?;
    drop(par.slave);
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n @ 1..) = leitor.read(&mut buf) {
            if tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let mut saida = Vec::new();
    let mut entrada = Some(entrada);
    let mut satisfeito = false;
    let mut saiu = false;
    let fim = Instant::now() + limite;
    loop {
        let r = rx.recv_timeout(ESPERA);
        match &r {
            Ok(pedaco) => {
                // o ConPTY pergunta a posição do cursor ao abrir e só segue com a resposta
                for _ in 0..pedaco.windows(4).filter(|w| w == b"\x1b[6n").count() {
                    let _ = escritor.write_all(b"\x1b[1;1R");
                }
                if !satisfeito && saida.len() < SAIDA_MAX {
                    saida.extend_from_slice(pedaco);
                    satisfeito = ao_ler(&String::from_utf8_lossy(&saida));
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) if !saiu => std::thread::sleep(ESPERA),
            Err(_) => {}
        }
        // depois do fim, lê o que ainda vem até a saída silenciar
        if saiu {
            entrada = None;
            if r.is_err() {
                break;
            }
            continue;
        }
        for texto in entrada.iter().flat_map(|e| e.try_iter()) {
            // o Enter num pedaço à parte: junto do texto, o campo da CLI o toma como colagem
            let _ = escritor.write_all(texto.as_bytes());
            let _ = escritor.flush();
            std::thread::sleep(ESPERA);
            let _ = escritor.write_all(b"\r");
            let _ = escritor.flush();
        }
        match filho.try_wait() {
            Ok(Some(s)) => {
                // saída diferente de 0 não é erro aqui: a reconferência decide o passo
                if !s.success() {
                    eprintln!("{} {} saiu com {s}", exe.display(), args.join(" "));
                }
                saiu = true;
            }
            Ok(None) if Instant::now() < fim => {}
            // limite ou erro ao esperar: a reconferência decide o passo
            r => {
                if let Err(e) = r {
                    eprintln!("esperar {} falhou: {e}", exe.display());
                }
                if let Some(pid) = filho.process_id() {
                    matar_arvore(pid);
                }
                let _ = filho.kill();
                let _ = filho.wait();
                saiu = true;
            }
        }
    }
    // fecha o terminal com o leitor ainda lendo: o ClosePseudoConsole espera a saída esvaziar
    drop(escritor);
    drop(par.master);
    Ok(())
}

/// Reserva quando o terminal invisível não abre: console visível; a CLI abre o navegador sozinha
/// e espera o retorno em localhost.
fn login_em_console(exe: &Path, args: &[&str]) -> Result<()> {
    let mut filho = Command::new(exe)
        .args(args)
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map_err(|e| {
            eprintln!("console do login não abriu: {e}");
            anyhow!("Não consegui abrir a janela de login. Tente de novo.")
        })?;
    let fim = Instant::now() + ENTRAR;
    loop {
        match filho.try_wait() {
            Ok(Some(s)) => {
                if !s.success() {
                    eprintln!("claude {} saiu com {s}", args.join(" "));
                }
                return Ok(());
            }
            Ok(None) if Instant::now() < fim => std::thread::sleep(Duration::from_millis(200)),
            // limite ou erro ao esperar: fecha a janela; a reconferência decide o passo
            r => {
                if let Err(e) = r {
                    eprintln!("esperar o login falhou: {e}");
                }
                matar_arvore(filho.id());
                let _ = filho.kill();
                let _ = filho.wait();
                return Ok(());
            }
        }
    }
}

/// Limite de uma instalação (winget, instalador do Claude).
const INSTALAR: Duration = Duration::from_secs(15 * 60);
/// A IA não abre sem o Claude: a UI reabre a configuração inicial.
const SEM_CLAUDE: &str = "Não consegui abrir o Claude. Refaça a configuração inicial.";
const MCP_URL: &str = "https://wiki.auster.local/mcp";
const MCP_NOME: &str = "Wiki_Auster";
/// Código do winget para "já instalado": para a pessoa, o passo está feito.
const WINGET_JA_INSTALADO: i32 = 0x8A15_0061_u32 as i32;

/// Roda sem janela, com limite de tempo; o stderr só vai para o log.
fn rodar(cmd: &mut Command, limite: Duration) -> Result<Saida> {
    let o = saida_com_limite(cmd, limite).with_context(|| format!("{cmd:?}"))?;
    if !o.stderr.trim().is_empty() {
        eprintln!("{cmd:?} ({}): {}", o.code, o.stderr.trim());
    }
    Ok(o)
}

/// Instalação com frase simples na falha (o detalhe vai para o log).
fn instalacao(cmd: &mut Command, frase: &'static str) -> Result<Saida> {
    rodar(cmd, INSTALAR).map_err(|e| {
        eprintln!("instalação falhou: {e:#}");
        anyhow!(frase)
    })
}

fn winget(id: &str) -> Result<()> {
    const FALHOU: &str = "Não consegui instalar. Peça ajuda ao suporte de TI.";
    let o = instalacao(
        Command::new("winget").args([
            "install",
            "--id",
            id,
            "-e",
            "--silent",
            "--accept-package-agreements",
            "--accept-source-agreements",
        ]),
        FALHOU,
    )?;
    if o.code != 0 && o.code != WINGET_JA_INSTALADO {
        eprintln!("winget install {id} falhou ({}): {}", o.code, o.stdout);
        bail!(FALHOU);
    }
    Ok(())
}

pub struct RealDeps {
    pub paths: Paths,
    store: FsStore,
    /// `claude.exe` achado no PATH ou em ~/.local/bin (para o "Fazer login").
    claude_exe: Mutex<Option<PathBuf>>,
    /// Versão, ou o motivo de o Claude Code não estar disponível.
    claude: Mutex<Result<String, String>>,
    /// Pasta do pops-cli.exe: a mesma do executável do app (resource do bundle).
    cli_dir: PathBuf,
    /// `%USERPROFILE%`, onde fica `.claude\skills\`.
    home: PathBuf,
    /// Cópia da skill do operador (spec 2026-10-14 §3).
    skill: CustomSkill,
}

impl RealDeps {
    /// Instala a skill e procura o Claude Code.
    pub fn new() -> Result<Self> {
        let paths = Paths::from_env()?;
        std::fs::create_dir_all(&paths.sessions)
            .with_context(|| format!("falha ao criar {}", paths.sessions.display()))?;
        let home =
            PathBuf::from(std::env::var_os("USERPROFILE").context("USERPROFILE não definida")?);
        let skill = CustomSkill::new(paths.skill_dir());
        // melhor esforço: a geração reinstala a skill e reporta o erro, então uma
        // skill inválida não trava o app depois de "Restaurar padrão"
        if let Err(e) = skill.content().and_then(|c| install_skill_dir(&home, &c)) {
            eprintln!("skill /criar-pop não instalada na abertura: {e:#}");
        }
        let cli_dir = std::env::current_exe()?
            .parent()
            .context("pasta do executável inesperada")?
            .to_path_buf();
        let deps = Self {
            store: FsStore::new(&paths.sessions),
            paths,
            claude_exe: Mutex::new(None),
            claude: Mutex::new(Err(String::new())),
            cli_dir,
            home,
            skill,
        };
        deps.procurar_claude();
        Ok(deps)
    }

    /// `~/.claude/skills/criar-pop`, onde a skill fica instalada (com os scripts dela).
    fn skill_instalada(&self) -> PathBuf {
        self.home.join(".claude").join("skills").join("criar-pop")
    }

    fn claude_exe(&self) -> Option<PathBuf> {
        self.claude_exe
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Procura o Claude Code de novo (o instalador pode ter acabado de colocá-lo).
    fn procurar_claude(&self) {
        let exe = find_claude(&std::env::var_os("PATH").unwrap_or_default(), &self.home);
        let versao = match &exe {
            None => Err("Claude Code não encontrado no PATH nem em ~/.local/bin".into()),
            Some(exe) => check_claude(exe).map_err(|e| format!("{e:#}")),
        };
        *self.claude_exe.lock().unwrap_or_else(|e| e.into_inner()) = exe;
        *self.claude.lock().unwrap_or_else(|e| e.into_inner()) = versao;
    }

    fn conferir_claude(&self) -> EstadoPasso {
        self.procurar_claude();
        let (Some(exe), Ok(versao)) = (self.claude_exe(), self.claude()) else {
            return EstadoPasso::Falta {
                detalhe: "Não instalado".into(),
                acao: AcaoPasso::Instalar,
            };
        };
        match rodar(Command::new(exe).args(["auth", "status"]), CONFERIR) {
            Ok(o) if o.code == 0 => EstadoPasso::Ok { detalhe: versao },
            _ => EstadoPasso::Falta {
                detalhe: "Falta entrar na sua conta".into(),
                acao: AcaoPasso::Entrar,
            },
        }
    }

    /// A skill se instala sozinha na conferência: a spec não pede clique nesse passo.
    fn conferir_skill(&self) -> EstadoPasso {
        match self
            .skill
            .content()
            .and_then(|c| install_skill_dir(&self.home, &c))
        {
            Ok(_) => EstadoPasso::Ok {
                detalhe: "Instalada".into(),
            },
            Err(e) => {
                eprintln!("skill /criar-pop não instalada: {e:#}");
                EstadoPasso::Erro {
                    mensagem: "Não consegui preparar o Pops. Reinstale o aplicativo.".into(),
                }
            }
        }
    }

    fn conferir_wiki(&self) -> EstadoPasso {
        let Some(exe) = self.claude_exe() else {
            return EstadoPasso::Bloqueado;
        };
        match saida_com_limite(Command::new(exe).args(["mcp", "get", MCP_NOME]), CONFERIR) {
            // o "No MCP server found" pode vir pelo stderr
            Ok(o) => ler_mcp_get(&format!("{}\n{}", o.stdout, o.stderr), o.code),
            Err(e) => {
                eprintln!("claude mcp get falhou: {e:#}");
                wiki_sem_rede()
            }
        }
    }

    /// Primeiro Python 3.10+ de verdade entre os candidatos (o `python` do PATH pode ser o
    /// atalho da Loja).
    fn achar_python(&self) -> Option<PathBuf> {
        const SONDA: &str =
            "import sys;print(f'{sys.version_info[0]}.{sys.version_info[1]}|{sys.executable}')";
        let mut candidatos: Vec<(PathBuf, Vec<&str>)> =
            vec![("python".into(), vec![]), ("py".into(), vec!["-3"])];
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            candidatos.push((
                PathBuf::from(local).join(r"Programs\Python\Python312\python.exe"),
                vec![],
            ));
        }
        candidatos.push((r"C:\Program Files\Python312\python.exe".into(), vec![]));
        candidatos.into_iter().find_map(|(exe, args)| {
            // só o stdout: um aviso do Python no stderr não estraga a leitura
            let o = rodar(Command::new(exe).args(args).args(["-c", SONDA]), CONFERIR).ok()?;
            if o.code != 0 {
                return None;
            }
            python_valido(o.stdout.lines().last()?)
        })
    }

    fn conferir_python(&self) -> EstadoPasso {
        let Some(py) = self.achar_python() else {
            return EstadoPasso::Falta {
                detalhe: "Não instalado".into(),
                acao: AcaoPasso::Instalar,
            };
        };
        // o agente lê o caminho daqui; o `python` do PATH pode nem existir nesta sessão
        let arquivo = self.paths.config_file();
        let gravado = AppConfig::load(&arquivo).and_then(|mut cfg| {
            let novo = py.display().to_string();
            if cfg.python.as_deref() != Some(&novo) {
                cfg.python = Some(novo);
                cfg.save(&arquivo)?;
            }
            Ok(())
        });
        match gravado {
            Ok(()) => EstadoPasso::Ok {
                detalhe: "Instalado".into(),
            },
            Err(e) => {
                eprintln!("config.json não gravado: {e:#}");
                EstadoPasso::Erro {
                    mensagem: "Não consegui guardar as configurações. Reinicie o Pops.".into(),
                }
            }
        }
    }

    fn conferir_libreoffice(&self) -> EstadoPasso {
        let Some(py) = AppConfig::load(&self.paths.config_file())
            .ok()
            .and_then(|c| c.python)
        else {
            return EstadoPasso::Bloqueado;
        };
        let script = self.skill_instalada().join("scripts").join("ambiente.py");
        let faltando = rodar(Command::new(py).arg(script), CONFERIR)
            .ok()
            .and_then(|o| serde_json::from_str::<serde_json::Value>(&o.stdout).ok())
            .and_then(|v| v["faltando"].as_array().cloned());
        match faltando {
            Some(f) if f.iter().any(|x| x == "libreoffice") => EstadoPasso::Falta {
                detalhe: "Não instalado".into(),
                acao: AcaoPasso::Instalar,
            },
            Some(_) => EstadoPasso::Ok {
                detalhe: "Instalado".into(),
            },
            None => EstadoPasso::Erro {
                mensagem: "Não consegui conferir o LibreOffice. Tente de novo.".into(),
            },
        }
    }
}

impl Deps for RealDeps {
    type Store = FsStore;
    type Recorder = WinRecorder;
    type Imaging = ImageCrops;
    type Agent = ClaudeAgent;

    fn store(&self) -> &FsStore {
        &self.store
    }
    fn recorder(&self) -> &WinRecorder {
        &WinRecorder
    }
    fn imaging(&self) -> &ImageCrops {
        &ImageCrops
    }
    fn claude(&self) -> Result<String, String> {
        self.claude
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
    /// Falhas aqui são de ambiente (a UI reabre a configuração inicial), em frase simples.
    fn agent(&self, cfg: &AppConfig, cancel: Arc<AtomicBool>) -> Result<ClaudeAgent> {
        let (Some(exe), Ok(_)) = (self.claude_exe(), self.claude()) else {
            eprintln!("Claude Code indisponível: {:?}", self.claude());
            return Err(AmbienteFaltando(SEM_CLAUDE.into()).into());
        };
        // a cada execução: a edição ou a restauração da skill vale sem reiniciar o app
        if let Err(e) = self
            .skill
            .content()
            .and_then(|c| install_skill_dir(&self.home, &c))
        {
            eprintln!("skill /criar-pop não instalada: {e:#}");
            return Err(AmbienteFaltando(
                "Não consegui preparar o Pops. Refaça a configuração inicial.".into(),
            )
            .into());
        }
        if !self.cli_dir.join("pops-cli.exe").is_file() {
            eprintln!("pops-cli.exe não está em {}", self.cli_dir.display());
            bail!("O Pops está incompleto. Reinstale o aplicativo.");
        }
        // ponytail: sem `python` na config cai no do PATH; a configuração inicial grava o caminho
        let python = cfg.python.as_deref().unwrap_or("python");
        let skill_dir = self.skill_instalada();
        let mut agent = ClaudeAgent::new(
            exe,
            self.cli_dir.clone(),
            PathBuf::from(python),
            skill_dir,
            &cfg.modelo_claude,
        );
        agent.cancel = cancel;
        Ok(agent)
    }
    fn listar_pops(&self, cancel: Arc<AtomicBool>) -> Result<Vec<PopWiki>> {
        let exe = self.claude_exe().ok_or_else(|| anyhow!(SEM_CLAUDE))?;
        // a lista só usa o MCP da wiki: sem Python, sem skill e sem o pops-cli
        let mut agent = ClaudeAgent::new(
            exe,
            self.cli_dir.clone(),
            PathBuf::new(),
            PathBuf::new(),
            "",
        );
        agent.cancel = cancel;
        agent.listar_pops(&self.paths.data.join("cache"))
    }
    fn skill_status(&self) -> SkillStatus {
        self.skill.status()
    }
    fn editar_skill(&self) -> Result<()> {
        let path = self.skill.editar()?;
        // sem programa associado a .md o Windows recusa; o Bloco de Notas sempre existe
        if open::that(&path).is_err() {
            std::process::Command::new("notepad.exe")
                .arg(&path)
                .spawn()
                .with_context(|| format!("falha ao abrir {}", path.display()))?;
        }
        Ok(())
    }
    fn restaurar_skill(&self) -> Result<()> {
        self.skill.restaurar()
    }
    fn conferir(&self, p: PassoId) -> EstadoPasso {
        match p {
            PassoId::Claude => self.conferir_claude(),
            PassoId::Skill => self.conferir_skill(),
            PassoId::Wiki => self.conferir_wiki(),
            PassoId::Python => self.conferir_python(),
            PassoId::Libreoffice => self.conferir_libreoffice(),
        }
    }
    fn instalar(&self, p: PassoId) -> Result<()> {
        match p {
            PassoId::Claude => {
                const FALHOU: &str =
                    "Não consegui instalar o Claude. Confira a internet e tente de novo.";
                let o = instalacao(
                    Command::new("powershell").args([
                        "-NoProfile",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-Command",
                        "irm https://claude.ai/install.ps1 | iex",
                    ]),
                    FALHOU,
                )?;
                self.procurar_claude();
                if o.code != 0 || self.claude_exe().is_none() {
                    eprintln!("instalador do Claude falhou ({}): {}", o.code, o.stdout);
                    bail!(FALHOU);
                }
                Ok(())
            }
            PassoId::Skill => Ok(()),
            PassoId::Wiki => {
                const FALHOU: &str = "Não consegui conectar à wiki. Tente de novo.";
                let exe = self.claude_exe().ok_or_else(|| anyhow!(SEM_CLAUDE))?;
                let o = rodar(
                    Command::new(exe).args([
                        "mcp",
                        "add",
                        "--transport",
                        "http",
                        "--scope",
                        "user",
                        MCP_NOME,
                        MCP_URL,
                    ]),
                    CONFERIR,
                )
                .map_err(|e| {
                    eprintln!("claude mcp add falhou: {e:#}");
                    anyhow!(FALHOU)
                })?;
                if o.code != 0 {
                    eprintln!("claude mcp add falhou ({}): {}", o.code, o.stdout);
                    bail!(FALHOU);
                }
                Ok(())
            }
            PassoId::Python => winget("Python.Python.3.12"),
            PassoId::Libreoffice => winget("TheDocumentFoundation.LibreOffice"),
        }
    }
    fn entrar(
        &self,
        p: PassoId,
        endereco: &dyn Fn(&str),
        codigo: mpsc::Receiver<String>,
    ) -> Result<()> {
        let exe = self.claude_exe().ok_or_else(|| anyhow!(SEM_CLAUDE))?;
        let (args, prefixo): (&[&str], &str) = match p {
            PassoId::Wiki => (&["mcp", "login", MCP_NOME], WIKI_URL),
            PassoId::Claude => (&["auth", "login"], "https://"),
            outro => bail!("{outro:?} não tem login"),
        };
        // o `claude` só faz login com terminal: um terminal invisível, e quem abre o navegador
        // é o Pops (pela CLI ele às vezes não abre). A URL que ela mostra é a do código: a página
        // dá um código que a pessoa cola no Pops e vai para o terminal pelo `codigo`
        let invisivel = rodar_no_pty(&exe, args, ENTRAR, codigo, |saida| {
            let Some(url) = url_de_autorizacao(saida, prefixo) else {
                return false;
            };
            if let Err(e) = open::that(&url) {
                eprintln!("navegador do login não abriu: {e}");
            }
            endereco(&url);
            true
        });
        if let Err(e) = invisivel {
            eprintln!("terminal invisível do login não abriu: {e:#}");
            login_em_console(&exe, args)?;
        }
        Ok(())
    }
    /// `extrair_docx.py` da skill instalada, com o Python da configuração inicial.
    fn extrair_docx(&self, docx: &Path, saida: &Path) -> Result<DocxExtraido> {
        let python = AppConfig::load(&self.paths.config_file())?
            .python
            .unwrap_or_else(|| "python".into());
        let script = self
            .skill_instalada()
            .join("scripts")
            .join("extrair_docx.py");
        let o = rodar(
            Command::new(python).arg(script).arg(docx).arg(saida),
            CONFERIR,
        )?;
        if o.code != 0 {
            bail!("extrair_docx.py saiu com {}", o.code);
        }
        serde_json::from_str(o.stdout.trim()).context("saída do extrair_docx.py ilegível")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prova que o terminal invisível lê a saída no Windows (fora do sandbox, que pode barrar o
    /// ConPTY): `cargo test -p screenmanual-app --bin Pops -- --ignored pty`.
    #[test]
    #[ignore]
    fn pty_le_a_url_sem_janela() {
        let url = "https://wiki.auster.local/oauth/authorize?x=1";
        let mut lida = None;
        let (_tx, sem_entrada) = mpsc::channel();
        rodar_no_pty(
            Path::new("cmd.exe"),
            &["/c", "echo", url],
            Duration::from_secs(20),
            sem_entrada,
            |saida| {
                lida = url_de_autorizacao(saida, WIKI_URL);
                lida.is_some()
            },
        )
        .unwrap();
        assert_eq!(lida.as_deref(), Some(url));
    }

    /// O código colado chega ao programa que espera no terminal, como o `claude auth login`.
    #[test]
    #[ignore]
    fn pty_digita_o_codigo() {
        let (tx, entrada) = mpsc::channel();
        let mut pediu = false;
        let mut lido = false;
        rodar_no_pty(
            Path::new("powershell.exe"),
            &[
                "-NoProfile",
                "-Command",
                "$c = Read-Host 'Paste code here'; Write-Output \"lido=[$c]\"",
            ],
            Duration::from_secs(30),
            entrada,
            |saida| {
                if !pediu && saida.contains("Paste code here") {
                    pediu = true;
                    tx.send("abc123#def456".into()).unwrap();
                }
                lido = saida.contains("lido=[abc123#def456]");
                lido
            },
        )
        .unwrap();
        assert!(lido);
        // o programa saiu: um código atrasado é recusado, não some calado
        assert!(tx.send("tarde".into()).is_err());
    }
}
