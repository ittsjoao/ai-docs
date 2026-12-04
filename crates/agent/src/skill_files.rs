//! Skill /criar-pop embutida (spec 2026-12-04 §3): o app é quem instala e atualiza a cópia em
//! `~/.claude/skills/criar-pop`. Arquivo novo em `skill/criar-pop` precisa de uma linha aqui
//! (o teste `skill_files_cobre_a_pasta_do_repo` acusa o que faltar).
use std::path::Path;

use anyhow::{Context, Result};

/// `SKILL.md` embutido; o operador pode trocar por uma cópia própria (`CustomSkill`).
pub const SKILL_MD: &str = include_str!("../../../skill/criar-pop/SKILL.md");

macro_rules! arquivos {
    ($($rel:literal),* $(,)?) => {
        &[$(($rel, include_bytes!(concat!("../../../skill/criar-pop/", $rel)))),*]
    };
}

/// Os outros arquivos da skill: caminho relativo com `/` → conteúdo.
pub const SKILL_FILES: &[(&str, &[u8])] = arquivos![
    "dados/codigos_reservados.json",
    "modelo/modelo.json",
    "modelo/modelo_pop.docx",
    "referencias/ambiente.md",
    "referencias/entrevista.md",
    "referencias/padrao-pop.md",
    "scripts/ambiente.py",
    "scripts/anexar.py",
    "scripts/codigos.py",
    "scripts/extrair_docx.py",
    "scripts/gerar_pdf.py",
    "scripts/pop_docx.py",
    "scripts/pop_md.py",
];

/// Grava em `~/.claude/skills/criar-pop` o `skill_md` e os `SKILL_FILES`, só o que falta ou
/// difere. Devolve `true` se gravou algo.
pub fn install_skill_dir(home: &Path, skill_md: &str) -> Result<bool> {
    let dir = home.join(".claude").join("skills").join("criar-pop");
    let mut gravou = false;
    for (rel, bytes) in
        std::iter::once(("SKILL.md", skill_md.as_bytes())).chain(SKILL_FILES.iter().copied())
    {
        let path = rel.split('/').fold(dir.clone(), |p, parte| p.join(parte));
        if std::fs::read(&path).is_ok_and(|atual| atual == bytes) {
            continue;
        }
        if let Some(pai) = path.parent() {
            std::fs::create_dir_all(pai)
                .with_context(|| format!("falha ao criar {}", pai.display()))?;
        }
        std::fs::write(&path, bytes)
            .with_context(|| format!("falha ao gravar {}", path.display()))?;
        gravou = true;
    }
    Ok(gravou)
}
