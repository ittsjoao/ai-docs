//! Roda a /criar-pop numa pasta de sessão real, fora de uma sessão do Claude Code:
//! `cargo build -p pops-cli --release` e depois
//! `cargo run -p screenmanual-agent --example pop -- <pasta> <criar|editar|ajustar|publicar|aplicar>`
//! `POPS_CLI_DIR` (padrão `target/release`) e `POPS_PYTHON` (padrão `python`) trocam os caminhos.
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use screenmanual_agent::{find_claude, install_skill_dir, ClaudeAgent, SKILL_MD};
use screenmanual_core::domain::PopAcao;
use screenmanual_core::ports::{AgentOutcome, PopAgent};

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(pasta), Some(acao)) = (args.next(), args.next()) else {
        bail!("uso: pop <pasta-da-sessão> <criar|editar|ajustar|publicar|aplicar>");
    };
    let acao = PopAcao::from_str(&acao).with_context(|| format!("ação desconhecida: {acao}"))?;
    let home = PathBuf::from(std::env::var_os("USERPROFILE").context("USERPROFILE não definida")?);
    let claude = find_claude(&std::env::var_os("PATH").unwrap_or_default(), &home)
        .context("Claude Code não encontrado")?;
    if install_skill_dir(&home, SKILL_MD)? {
        eprintln!("skill /criar-pop instalada em {}", home.display());
    }
    let cli_dir = std::env::var_os("POPS_CLI_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/release"));
    let python = std::env::var_os("POPS_PYTHON").map_or_else(|| "python".into(), PathBuf::from);
    let skill_dir = home.join(".claude").join("skills").join("criar-pop");
    let agent = ClaudeAgent::new(claude, cli_dir, python, skill_dir, "");
    let r = agent.run(Path::new(&pasta), acao, &mut |p| eprintln!("- {p}"))?;
    match r {
        AgentOutcome::Pronto(r) => println!("{}", serde_json::to_string_pretty(&r)?),
        AgentOutcome::Perguntas(p) => println!("perguntas:\n{}", serde_json::to_string_pretty(&p)?),
    }
    Ok(())
}
