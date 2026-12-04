//! Adapters reais do app (composition root, spec §4).
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, bail, Context, Result};
use screenmanual_agent::{check_claude, find_claude, install_skill_dir, ClaudeAgent, CustomSkill};
use screenmanual_app::{ler_mcp_get, python_valido, AcaoPasso, Deps, EstadoPasso, PassoId};
use screenmanual_capture::WinRecorder;
use screenmanual_core::domain::SkillStatus;
use screenmanual_settings::{AppConfig, Paths};
use screenmanual_store::{FsStore, ImageCrops};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
const MCP_URL: &str = "https://wiki.auster.local/mcp";
const MCP_NOME: &str = "Wiki_Auster";
/// Código do winget para "já instalado": para a pessoa, o passo está feito.
const WINGET_JA_INSTALADO: i32 = 0x8A15_0061_u32 as i32;

/// Roda sem janela e devolve (stdout + stderr, código de saída).
fn rodar(cmd: &mut Command) -> Result<(String, i32)> {
    let o = cmd.creation_flags(CREATE_NO_WINDOW).output()?;
    let mut texto = String::from_utf8_lossy(&o.stdout).into_owned();
    texto.push_str(&String::from_utf8_lossy(&o.stderr));
    Ok((texto, o.status.code().unwrap_or(-1)))
}

fn winget(id: &str) -> Result<()> {
    let (saida, code) = rodar(Command::new("winget").args([
        "install",
        "--id",
        id,
        "-e",
        "--silent",
        "--accept-package-agreements",
        "--accept-source-agreements",
    ]))
    .context("winget indisponível")?;
    if code != 0 && code != WINGET_JA_INSTALADO {
        eprintln!("winget install {id} falhou ({code}): {saida}");
        bail!("Não consegui instalar. Peça ajuda ao suporte de TI.");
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
        match rodar(Command::new(exe).args(["auth", "status"])) {
            Ok((_, 0)) => EstadoPasso::Ok { detalhe: versao },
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
        match rodar(Command::new(exe).args(["mcp", "get", MCP_NOME])) {
            Ok((saida, code)) => ler_mcp_get(&saida, code),
            Err(e) => {
                eprintln!("claude mcp get falhou: {e:#}");
                ler_mcp_get("", 1)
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
            let (saida, code) = rodar(Command::new(exe).args(args).args(["-c", SONDA])).ok()?;
            if code != 0 {
                return None;
            }
            python_valido(saida.lines().last()?)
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
        let script = self
            .home
            .join(".claude")
            .join("skills")
            .join("criar-pop")
            .join("scripts")
            .join("ambiente.py");
        let faltando = rodar(Command::new(py).arg(script))
            .ok()
            .and_then(|(saida, _)| serde_json::from_str::<serde_json::Value>(&saida).ok())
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
    fn agent(&self, cfg: &AppConfig, cancel: Arc<AtomicBool>) -> Result<ClaudeAgent> {
        self.claude().map_err(|e| anyhow!("{e}"))?;
        // a cada execução: a edição ou a restauração da skill vale sem reiniciar o app
        install_skill_dir(&self.home, &self.skill.content()?)?;
        let exe = self.claude_exe().context("Claude Code não encontrado")?;
        if !self.cli_dir.join("pops-cli.exe").is_file() {
            eprintln!("pops-cli.exe não está em {}", self.cli_dir.display());
            bail!("O Pops está incompleto. Reinstale o aplicativo.");
        }
        // ponytail: sem `python` na config cai no do PATH; a configuração inicial grava o caminho
        let python = cfg.python.as_deref().unwrap_or("python");
        let skill_dir = self.home.join(".claude").join("skills").join("criar-pop");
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
                let (saida, code) = rodar(Command::new("powershell").args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-Command",
                    "irm https://claude.ai/install.ps1 | iex",
                ]))?;
                self.procurar_claude();
                if code != 0 || self.claude_exe().is_none() {
                    eprintln!("instalador do Claude falhou ({code}): {saida}");
                    bail!("Não consegui instalar o Claude. Confira a internet e tente de novo.");
                }
                Ok(())
            }
            PassoId::Skill => Ok(()),
            PassoId::Wiki => {
                let exe = self.claude_exe().context("Claude Code não encontrado")?;
                let (saida, code) = rodar(Command::new(exe).args([
                    "mcp",
                    "add",
                    "--transport",
                    "http",
                    "--scope",
                    "user",
                    MCP_NOME,
                    MCP_URL,
                ]))?;
                if code != 0 {
                    eprintln!("claude mcp add falhou ({code}): {saida}");
                    bail!("Não consegui conectar à wiki. Tente de novo.");
                }
                Ok(())
            }
            PassoId::Python => winget("Python.Python.3.12"),
            PassoId::Libreoffice => winget("TheDocumentFoundation.LibreOffice"),
        }
    }
    fn abrir_login(&self) -> Result<()> {
        let exe = self.claude_exe().context("Claude Code não instalado")?;
        Command::new("cmd")
            .arg("/k")
            .arg(exe)
            .creation_flags(CREATE_NEW_CONSOLE)
            .spawn()
            .context("falha ao abrir o terminal")?;
        Ok(())
    }
}
