//! `pops-cli`: roda os scripts Python da skill, baixa arquivos para a pasta da sessão, mede o
//! tamanho deles e tarja prints.
//! Existe porque a permissão do Claude casa por prefixo do comando: `pops-cli py:*` vale,
//! um caminho longo de python entre aspas foi negado.
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use screenmanual_core::domain::{caminho_de_print_valido, EdicaoPrint, RetPrint};
use screenmanual_core::ports::PrintIlegivel;

const USO: &str = "uso: pops-cli py <script> [args] | baixar <url> <arquivo> | tamanho <arquivo> \
                   | tarjar <print> <x,y,w,h> [<x,y,w,h> ...]";

pub struct CliEnv {
    pub python: Option<PathBuf>,
    pub skill_dir: Option<PathBuf>,
    pub cwd: PathBuf,
}

fn uso() -> (i32, String) {
    (2, USO.to_string())
}

fn erro(msg: impl std::fmt::Display) -> (i32, String) {
    (1, format!("erro: {msg}"))
}

pub fn run(args: &[String], env: &CliEnv) -> (i32, String) {
    match args.first().map(String::as_str) {
        Some("py") if args.len() >= 2 => run_py(env, &args[1], &args[2..]),
        Some("baixar") if args.len() == 3 => baixar(env, &args[1], &args[2]),
        Some("tamanho") if args.len() == 2 => tamanho(env, &args[1]),
        Some("tarjar") if args.len() >= 3 => tarjar(env, &args[1], &args[2..]),
        _ => uso(),
    }
}

/// Argumento que sairia da pasta da sessão: caminho absoluto (`C:`, `\\servidor`, `\x`, `/x`)
/// ou com `..`. Os scripts recebem caminhos relativos à pasta atual (SKILL.md, "Modo app").
fn fora_da_pasta(arg: &str) -> bool {
    let b = arg.as_bytes();
    let unidade = b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':';
    let sai = unidade || arg.starts_with(['\\', '/']) || arg.split(['\\', '/']).any(|p| p == "..");
    // `--opcao=valor` (argparse): o valor depois do primeiro `=` também não pode sair
    sai || arg
        .split_once('=')
        .is_some_and(|(_, valor)| fora_da_pasta(valor))
}

/// Monta `python <skill>\scripts\<script>.py <args>`; o nome do script só aceita `[a-z_]+` e
/// nenhum argumento aponta para fora da pasta da sessão.
pub fn comando_py(
    env: &CliEnv,
    script: &str,
    args: &[String],
) -> Result<(PathBuf, Vec<OsString>), (i32, String)> {
    if script.is_empty() || !script.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
        return Err(uso());
    }
    if args.iter().any(|a| fora_da_pasta(a)) {
        return Err(uso());
    }
    let python = env
        .python
        .clone()
        .ok_or_else(|| erro("Python não configurado; refaça a configuração inicial do Pops"))?;
    let skill = env.skill_dir.as_ref().ok_or_else(|| {
        erro("pasta da skill não configurada; refaça a configuração inicial do Pops")
    })?;
    let arquivo = skill.join("scripts").join(format!("{script}.py"));
    if !arquivo.is_file() {
        return Err(erro(format!("script {script} não existe")));
    }
    let mut v: Vec<OsString> = vec![arquivo.into_os_string()];
    v.extend(args.iter().map(OsString::from));
    Ok((python, v))
}

fn run_py(env: &CliEnv, script: &str, args: &[String]) -> (i32, String) {
    let (python, argv) = match comando_py(env, script, args) {
        Ok(c) => c,
        Err(e) => return e,
    };
    let saida = Command::new(&python)
        .args(&argv)
        .current_dir(&env.cwd)
        .env("PYTHONIOENCODING", "utf-8")
        .output();
    match saida {
        Ok(o) => {
            let mut texto = String::from_utf8_lossy(&o.stdout).into_owned();
            texto.push_str(&String::from_utf8_lossy(&o.stderr));
            (o.status.code().unwrap_or(1), texto.trim_end().to_string())
        }
        Err(e) => erro(format!("não consegui rodar o Python: {e}")),
    }
}

/// Só caminho relativo, sem `..`, sem unidade (`C:`) e sem raiz.
fn destino_seguro(cwd: &Path, arquivo: &str) -> Option<PathBuf> {
    let rel = Path::new(arquivo);
    let ok = !arquivo.is_empty()
        && !arquivo.contains(':')
        && rel.components().all(|c| matches!(c, Component::Normal(_)));
    ok.then(|| cwd.join(rel))
}

fn baixar(env: &CliEnv, url: &str, arquivo: &str) -> (i32, String) {
    if !url.starts_with("https://") {
        return uso();
    }
    let Some(destino) = destino_seguro(&env.cwd, arquivo) else {
        return uso();
    };
    let corpo = match reqwest::blocking::get(url).and_then(|r| r.error_for_status()) {
        Ok(r) => match r.bytes() {
            Ok(b) => b,
            Err(e) => return erro(format!("falha ao baixar: {e}")),
        },
        Err(e) => return erro(format!("falha ao baixar: {e}")),
    };
    if let Some(pai) = destino.parent() {
        if let Err(e) = std::fs::create_dir_all(pai) {
            return erro(format!("não consegui criar a pasta: {e}"));
        }
    }
    if let Err(e) = std::fs::write(&destino, &corpo) {
        return erro(format!("não consegui gravar {arquivo}: {e}"));
    }
    (0, format!("ok: {} bytes", corpo.len()))
}

/// Bytes do arquivo, para o `size` do `create_attachment` (o `Get-Item` seria negado).
fn tamanho(env: &CliEnv, arquivo: &str) -> (i32, String) {
    let Some(caminho) = destino_seguro(&env.cwd, arquivo) else {
        return uso();
    };
    match std::fs::metadata(&caminho) {
        Ok(m) if m.is_file() => (0, m.len().to_string()),
        Ok(_) => erro(format!("{arquivo} não é um arquivo")),
        Err(e) => erro(format!("não consegui ler {arquivo}: {e}")),
    }
}

/// Área da tarja: em pixels (`10,20,300,40`) ou em fração da largura e da altura
/// (`0.12,0.40,0.55,0.06`), que não depende do tamanho em que o agente viu o print.
#[derive(Debug, Clone, Copy)]
enum Area {
    Pixels(RetPrint),
    Fracao([f64; 4]),
}

/// `x,y,w,h` só com inteiros (pixels) ou só com números com ponto entre 0 e 1 (fração);
/// qualquer outra forma é `None`.
fn area(arg: &str) -> Option<Area> {
    let partes: Vec<&str> = arg.split(',').collect();
    if partes.len() != 4 {
        return None;
    }
    if partes.iter().all(|p| p.contains('.')) {
        let v: Vec<f64> = partes
            .iter()
            .map(|p| p.parse().ok().filter(|f| (0.0..=1.0).contains(f)))
            .collect::<Option<_>>()?;
        return Some(Area::Fracao([v[0], v[1], v[2], v[3]]));
    }
    let v: Vec<u32> = partes
        .iter()
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    Some(Area::Pixels(RetPrint {
        x: v[0],
        y: v[1],
        w: v[2],
        h: v[3],
    }))
}

const AREA_AMBIGUA: &str = "uso: área só com 0 e 1 é ambígua (o PowerShell tira o ponto de uma \
                            fração sem aspas); para fração use números com ponto, sempre entre \
                            aspas, ex.: \"0.0,0.0,1.0,1.0\"";

/// Área em pixels só com 0 e 1 (`0,0,1,1`): é o que o PowerShell 5.1 entrega quando recebe
/// `0.0,0.0,1.0,1.0` sem aspas, e daria uma tarja de 1 pixel em vez da imagem toda.
fn ambigua(a: &Area) -> bool {
    matches!(a, Area::Pixels(r) if [r.x, r.y, r.w, r.h].iter().all(|&v| v <= 1))
}

/// Pixels de uma imagem `iw`x`ih`; a fração é arredondada para fora (a tarja nunca encolhe).
/// O que passar da borda é cortado depois, como na área em pixels.
fn em_pixels(a: Area, iw: u32, ih: u32) -> RetPrint {
    let [x, y, w, h] = match a {
        Area::Pixels(r) => return r,
        Area::Fracao(f) => f,
    };
    let (iw, ih) = (f64::from(iw), f64::from(ih));
    let (x0, y0) = ((x * iw).floor(), (y * ih).floor());
    let (x1, y1) = (((x + w) * iw).ceil(), ((y + h) * ih).ceil());
    RetPrint {
        x: x0 as u32,
        y: y0 as u32,
        w: (x1 - x0) as u32,
        h: (y1 - y0) as u32,
    }
}

/// Cópia de `origem` com tarjas pretas sólidas em `crops/u###.png` (a mesma regra da tarja feita
/// pela pessoa no app). Imprime o caminho novo na primeira linha e `tamanho: <largura>x<altura>`
/// na segunda. O agente não tem outro jeito de editar imagem.
fn tarjar(env: &CliEnv, origem: &str, args: &[String]) -> (i32, String) {
    if !caminho_de_print_valido(origem) {
        return uso();
    }
    let Some(areas) = args.iter().map(|a| area(a)).collect::<Option<Vec<_>>>() else {
        return uso();
    };
    if areas.iter().any(ambigua) {
        return (2, AREA_AMBIGUA.to_string());
    }
    let Ok((iw, ih)) = image::image_dimensions(env.cwd.join(origem)) else {
        return erro(format!("{origem}: {PrintIlegivel}"));
    };
    let retangulos = areas.into_iter().map(|a| em_pixels(a, iw, ih)).collect();
    let edicao = EdicaoPrint::Tarjar { retangulos };
    match screenmanual_store::salvar_print_editado_na_pasta(&env.cwd, origem, &edicao) {
        Ok(rel) => (0, format!("{rel}\ntamanho: {iw}x{ih}")),
        Err(e) => erro(format!("{origem}: {e}")),
    }
}
