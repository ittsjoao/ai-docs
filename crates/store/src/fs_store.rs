use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
use image::DynamicImage;
use screenmanual_core::domain::{
    caminho_de_print_valido, Candidate, EdicaoPrint, Event, MaterialInfo, Perguntas, PopResult,
    Respostas, SessionFacts, SessionMeta,
};
use screenmanual_core::ports::{PrintIlegivel, SessionStore};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::imaging::editar;

const META: &str = "session.json";
const EVENTS: &str = "events.jsonl";
const CANDIDATES: &str = "candidates.json";
const REGISTRO: &str = "registro.md";
const POP: &str = "pop.json";
const POP_MD: &str = "pop.md";
const RESULT: &str = "result.json";
const CONVERSA: &str = "conversa.jsonl";
const AJUSTES: &str = "ajustes.jsonl";
const ERROR: &str = "error.txt";
const PERGUNTAS: &str = "perguntas.json";
const RESPOSTAS: &str = "respostas.json";
const ESTADO: &str = "estado.json";
const MATERIAL: &str = "material.json";

/// Pasta de sessões em disco (spec §3). Cada sessão é uma subpasta com `session.json`.
pub struct FsStore {
    root: PathBuf,
}

impl FsStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn file(&self, id: &str, name: &str) -> PathBuf {
        self.dir(id).join(name)
    }
}

/// Grava num `.tmp` e renomeia: um crash no meio não deixa JSON pela metade.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("falha ao criar {}", parent.display()))?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).with_context(|| format!("falha ao gravar {}", tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| format!("falha ao gravar {}", path.display()))
}

/// Grava `img` como PNG pelo mesmo caminho atômico, com compressão rápida (o print é lido logo
/// e só fica na pasta da sessão).
pub(crate) fn gravar_png(path: &Path, img: &DynamicImage) -> Result<()> {
    let mut png = Vec::new();
    img.write_with_encoder(PngEncoder::new_with_quality(
        &mut png,
        CompressionType::Fast,
        PngFilter::Adaptive,
    ))?;
    write_atomic(path, &png)
}

fn write_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<()> {
    write_atomic(path, &serde_json::to_vec_pretty(value)?)
}

fn read_bytes(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("falha ao ler {}", path.display())),
    }
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let Some(bytes) = read_bytes(path)? else {
        return Ok(None);
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .with_context(|| format!("{} inválido", path.display()))
}

/// JSON Lines. A última linha pode ter ficado pela metade num crash (spec §5) e é ignorada;
/// uma linha inválida no meio é erro.
fn read_jsonl<T: DeserializeOwned>(path: &Path) -> Result<Option<Vec<T>>> {
    let Some(bytes) = read_bytes(path)? else {
        return Ok(None);
    };
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut out = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        match serde_json::from_str(line) {
            Ok(v) => out.push(v),
            Err(_) if i + 1 == lines.len() => break,
            Err(e) => bail!("{} linha {}: {e}", path.display(), i + 1),
        }
    }
    Ok(Some(out))
}

/// Acrescenta uma linha JSON a um .jsonl, criando o arquivo se preciso.
fn append_line(path: &Path, value: &serde_json::Value) -> Result<()> {
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("falha ao abrir {}", path.display()))?;
    file.write_all(&line)?;
    Ok(())
}

/// Resolve `rel` dentro de `dir`, recusando `..`, raiz e unidade (os caminhos vêm do steps.json).
fn inside(dir: &Path, rel: &str) -> Result<PathBuf> {
    let p = Path::new(rel);
    if rel.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
        bail!("caminho fora da pasta da sessão: {rel:?}");
    }
    Ok(dir.join(p))
}

/// Resolve um caminho relativo dentro da pasta da sessão, recusando `..`, raiz e unidade.
pub fn session_path(dir: &Path, rel: &str) -> Result<PathBuf> {
    inside(dir, rel)
}

/// Maior `<prefixo>###.png` já gravado em `crops/` mais um (1 se não há nenhum): `u` para os
/// prints editados, `m` para os que vêm do material.
pub(crate) fn proximo_numero(crops: &Path, prefixo: char) -> Result<u32> {
    let entries = match fs::read_dir(crops) {
        Ok(e) => e,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(1),
        Err(e) => return Err(e).with_context(|| format!("falha ao listar {}", crops.display())),
    };
    let maior = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| {
            n.strip_prefix(prefixo)?
                .strip_suffix(".png")?
                .parse::<u32>()
                .ok()
        })
        .max();
    Ok(maior.map_or(1, |n| n + 1))
}

/// Edita `origem` (`crops/…` ou `shots/…`) numa cópia nova `crops/u###.png` da pasta `dir` e
/// devolve o caminho relativo dela; o original fica intacto. Usado pelo app e pelo `pops-cli tarjar`.
pub fn salvar_print_editado_na_pasta(
    dir: &Path,
    origem: &str,
    edicao: &EdicaoPrint,
) -> Result<String> {
    if !caminho_de_print_valido(origem) {
        bail!("imagem inválida: {origem:?}");
    }
    let img = image::open(inside(dir, origem)?)
        .context(PrintIlegivel)?
        .to_rgba8();
    let nova = editar(&img, edicao)?;
    let rel = format!("crops/u{:03}.png", proximo_numero(&dir.join("crops"), 'u')?);
    gravar_png(&dir.join(&rel), &DynamicImage::ImageRgba8(nova))?;
    Ok(rel)
}

fn remove_if_exists<F>(path: &Path, remove: F) -> Result<()>
where
    F: Fn(&Path) -> std::io::Result<()>,
{
    match remove(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).with_context(|| format!("falha ao remover {}", path.display())),
    }
}

/// Hora atual em RFC 3339 UTC (ex.: `2026-09-30T14:03:05Z`), para carimbar as linhas de conversa e ajustes.
pub fn utc_now_rfc3339() -> String {
    rfc3339_utc(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    )
}

/// Dias desde 1970 → data civil (algoritmo de Howard Hinnant), sem depender de crate de datas.
fn rfc3339_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

impl SessionStore for FsStore {
    fn dir(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    fn list_ids(&self) -> Result<Vec<String>> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => {
                return Err(e).with_context(|| format!("falha ao listar {}", self.root.display()))
            }
        };
        let mut ids = Vec::new();
        for entry in entries {
            let path = entry?.path();
            if path.join(META).is_file() {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    ids.push(name.to_string());
                }
            }
        }
        ids.sort();
        Ok(ids)
    }

    fn create(&self, meta: &SessionMeta) -> Result<()> {
        let path = self.file(&meta.id, META);
        if path.exists() {
            bail!("a sessão {} já existe", meta.id);
        }
        write_json(&path, meta)
    }

    fn meta(&self, id: &str) -> Result<SessionMeta> {
        read_json(&self.file(id, META))?
            .with_context(|| format!("session.json ausente em {}", self.dir(id).display()))
    }

    fn save_meta(&self, meta: &SessionMeta) -> Result<()> {
        write_json(&self.file(&meta.id, META), meta)
    }

    fn events(&self, id: &str) -> Result<Vec<Event>> {
        Ok(read_jsonl(&self.file(id, EVENTS))?.unwrap_or_default())
    }

    fn candidates(&self, id: &str) -> Result<Vec<Candidate>> {
        read_json(&self.file(id, CANDIDATES))?
            .context("candidates.json ausente; processe a sessão primeiro")
    }

    fn save_candidates(&self, id: &str, candidates: &[Candidate]) -> Result<()> {
        write_json(&self.file(id, CANDIDATES), candidates)
    }

    fn save_registro(&self, id: &str, md: &str) -> Result<()> {
        write_atomic(&self.file(id, REGISTRO), md.as_bytes())
    }

    fn read_file(&self, id: &str, rel: &str) -> Result<Vec<u8>> {
        let path = inside(&self.dir(id), rel)?;
        fs::read(&path).with_context(|| format!("arquivo ausente: {rel}"))
    }

    fn salvar_print_editado(&self, id: &str, origem: &str, edicao: &EdicaoPrint) -> Result<String> {
        salvar_print_editado_na_pasta(&self.dir(id), origem, edicao)
    }

    fn prints(&self, id: &str) -> Result<Vec<String>> {
        let mut out = Vec::new();
        for pasta in ["crops", "shots"] {
            let entries = match fs::read_dir(self.file(id, pasta)) {
                Ok(e) => e,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(e).with_context(|| format!("falha ao listar {pasta}")),
            };
            let mut nomes: Vec<String> = entries
                .filter_map(|e| e.ok()?.file_name().into_string().ok())
                .filter(|n| n.ends_with(".png"))
                .collect();
            nomes.sort();
            out.extend(nomes.into_iter().map(|n| format!("{pasta}/{n}")));
        }
        Ok(out)
    }

    fn pop(&self, id: &str) -> Result<Option<PopResult>> {
        read_json(&self.file(id, POP))
    }

    fn pop_md(&self, id: &str) -> Result<Option<String>> {
        Ok(read_bytes(&self.file(id, POP_MD))?.map(|b| String::from_utf8_lossy(&b).into_owned()))
    }

    fn append_conversa(&self, id: &str, p: &Perguntas, r: &Respostas) -> Result<()> {
        append_line(
            &self.file(id, CONVERSA),
            &serde_json::json!({ "t": utc_now_rfc3339(), "perguntas": p, "respostas": r }),
        )
    }

    fn append_ajuste(&self, id: &str, texto: &str) -> Result<()> {
        append_line(
            &self.file(id, AJUSTES),
            &serde_json::json!({ "t": utc_now_rfc3339(), "texto": texto }),
        )
    }

    fn perguntas(&self, id: &str) -> Result<Option<Perguntas>> {
        read_json(&self.file(id, PERGUNTAS))
    }

    fn save_respostas(&self, id: &str, respostas: &Respostas) -> Result<()> {
        write_json(&self.file(id, RESPOSTAS), respostas)
    }

    fn clear_perguntas(&self, id: &str) -> Result<()> {
        for f in [PERGUNTAS, RESPOSTAS] {
            remove_if_exists(&self.file(id, f), |p| fs::remove_file(p))?;
        }
        Ok(())
    }

    fn material(&self, id: &str) -> Result<Option<MaterialInfo>> {
        read_json(&self.file(id, MATERIAL))
    }

    fn save_material(&self, id: &str, m: &MaterialInfo) -> Result<()> {
        write_json(&self.file(id, MATERIAL), m)
    }

    fn clear_ia(&self, id: &str) -> Result<()> {
        for f in [POP_MD, PERGUNTAS, RESPOSTAS, CONVERSA, AJUSTES, RESULT, POP] {
            remove_if_exists(&self.file(id, f), |p| fs::remove_file(p))?;
        }
        Ok(())
    }

    fn clear_estado(&self, id: &str) -> Result<()> {
        remove_if_exists(&self.file(id, ESTADO), |p| fs::remove_file(p))
    }

    fn delete(&self, id: &str) -> Result<()> {
        let mut c = Path::new(id).components();
        if !matches!((c.next(), c.next()), (Some(Component::Normal(_)), None)) {
            bail!("sessão inválida: {id:?}");
        }
        remove_if_exists(&self.dir(id), |p| fs::remove_dir_all(p))
    }

    fn facts(&self, id: &str) -> Result<SessionFacts> {
        Ok(SessionFacts {
            ended: self
                .events(id)?
                .iter()
                .any(|e| matches!(e, Event::SessionEnd { .. })),
            has_candidates: self.file(id, CANDIDATES).is_file(),
            pop: self.pop(id)?,
            error: read_bytes(&self.file(id, ERROR))?
                .map(|b| String::from_utf8_lossy(&b).into_owned()),
            perguntas_pendentes: self.file(id, PERGUNTAS).is_file()
                && !self.file(id, RESPOSTAS).is_file(),
            material: self.file(id, MATERIAL).is_file(),
        })
    }

    fn set_error(&self, id: &str, message: Option<&str>) -> Result<()> {
        let path = self.file(id, ERROR);
        match message {
            Some(m) => write_atomic(&path, m.as_bytes()),
            None => remove_if_exists(&path, |p| fs::remove_file(p)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use screenmanual_core::domain::{
        derive_status, PopFase, PopTipo, RetPrint, SessionStatus, SCHEMA_VERSION,
    };
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("smstore-{name}-{nanos}"))
    }

    fn meta(id: &str) -> SessionMeta {
        SessionMeta {
            schema_version: SCHEMA_VERSION,
            id: id.into(),
            title: "Emitir NFS-e".into(),
            started_at: "2026-09-30T14:03:05-03:00".into(),
            duration_ms: None,
            tipo: PopTipo::default(),
            alvo: None,
            alvo_id: None,
            escopo: None,
            o_que_mudou: None,
            origem: Default::default(),
        }
    }

    fn sessao_com_print(nome: &str) -> (PathBuf, FsStore) {
        let root = temp_root(nome);
        let store = FsStore::new(&root);
        store.create(&meta("s")).unwrap();
        fs::create_dir_all(root.join("s/shots")).unwrap();
        image::RgbaImage::from_pixel(40, 20, image::Rgba([255, 255, 255, 255]))
            .save(root.join("s/shots/001.png"))
            .unwrap();
        (root, store)
    }

    fn abrir(root: &Path, rel: &str) -> image::RgbaImage {
        image::open(root.join("s").join(rel)).unwrap().to_rgba8()
    }

    #[test]
    fn recortar_grava_copia_nova() {
        let (root, store) = sessao_com_print("recorte");
        let e = EdicaoPrint::Recortar {
            x: 10,
            y: 5,
            w: 15,
            h: 8,
        };
        let rel = store
            .salvar_print_editado("s", "shots/001.png", &e)
            .unwrap();
        assert_eq!(rel, "crops/u001.png");
        assert_eq!(abrir(&root, &rel).dimensions(), (15, 8));
        assert_eq!(
            abrir(&root, "shots/001.png").dimensions(),
            (40, 20),
            "original intacto"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn tarjar_pinta_de_preto_e_preserva_original() {
        let (root, store) = sessao_com_print("tarja");
        let ret = |x, y, w, h| RetPrint { x, y, w, h };
        let e = EdicaoPrint::Tarjar {
            retangulos: vec![ret(2, 2, 4, 3), ret(30, 15, 50, 50)],
        };
        let rel = store
            .salvar_print_editado("s", "shots/001.png", &e)
            .unwrap();
        let img = abrir(&root, &rel);
        let preto = image::Rgba([0, 0, 0, 255]);
        let branco = image::Rgba([255, 255, 255, 255]);
        assert_eq!(*img.get_pixel(2, 2), preto);
        assert_eq!(*img.get_pixel(5, 4), preto);
        assert_eq!(*img.get_pixel(1, 2), branco, "sem margem");
        assert_eq!(*img.get_pixel(6, 4), branco, "sem margem");
        assert_eq!(
            *img.get_pixel(39, 19),
            preto,
            "o que passa da borda é cortado"
        );
        assert_eq!(*abrir(&root, "shots/001.png").get_pixel(2, 2), branco);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn editar_print_recusa_retangulo_invalido() {
        let (root, store) = sessao_com_print("invalido");
        let ret = |x, y, w, h| RetPrint { x, y, w, h };
        let ruins = [
            EdicaoPrint::Recortar {
                x: 0,
                y: 0,
                w: 0,
                h: 5,
            },
            EdicaoPrint::Recortar {
                x: 40,
                y: 0,
                w: 5,
                h: 5,
            },
            EdicaoPrint::Tarjar { retangulos: vec![] },
            EdicaoPrint::Tarjar {
                retangulos: vec![ret(1, 1, 2, 2), ret(0, 0, 3, 0)],
            },
            EdicaoPrint::Tarjar {
                retangulos: vec![ret(0, 20, 3, 3)],
            },
        ];
        for e in ruins {
            let err = store
                .salvar_print_editado("s", "shots/001.png", &e)
                .unwrap_err();
            assert_eq!(
                err.to_string(),
                "A área marcada está fora do print.",
                "{e:?}"
            );
        }
        assert!(!root.join("s/crops").exists(), "nada gravado");
        for origem in ["../session.json", "session.json", "crops/../session.json"] {
            let e = EdicaoPrint::Recortar {
                x: 0,
                y: 0,
                w: 5,
                h: 5,
            };
            assert!(
                store.salvar_print_editado("s", origem, &e).is_err(),
                "{origem}"
            );
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn numero_do_print_editado_e_o_proximo_livre() {
        let (root, store) = sessao_com_print("numero");
        fs::create_dir_all(root.join("s/crops")).unwrap();
        fs::write(root.join("s/crops/u007.png"), "x").unwrap();
        fs::write(root.join("s/crops/c001.png"), "x").unwrap();
        let e = EdicaoPrint::Recortar {
            x: 0,
            y: 0,
            w: 5,
            h: 5,
        };
        assert_eq!(
            store
                .salvar_print_editado("s", "shots/001.png", &e)
                .unwrap(),
            "crops/u008.png"
        );
        assert_eq!(
            store
                .salvar_print_editado("s", "crops/u008.png", &e)
                .unwrap(),
            "crops/u009.png"
        );
        assert_eq!(
            store.prints("s").unwrap(),
            [
                "crops/c001.png",
                "crops/u007.png",
                "crops/u008.png",
                "crops/u009.png",
                "shots/001.png"
            ]
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn creates_lists_and_updates_meta() {
        let root = temp_root("meta");
        let store = FsStore::new(&root);
        assert!(
            store.list_ids().unwrap().is_empty(),
            "raiz inexistente = nenhuma sessão"
        );
        store.create(&meta("b")).unwrap();
        store.create(&meta("a")).unwrap();
        fs::create_dir_all(root.join("sem-session-json")).unwrap();
        assert_eq!(store.list_ids().unwrap(), vec!["a", "b"]);
        assert!(
            store.create(&meta("a")).is_err(),
            "sessão existente não é sobrescrita"
        );
        let mut m = store.meta("a").unwrap();
        m.duration_ms = Some(9000);
        store.save_meta(&m).unwrap();
        assert_eq!(store.meta("a").unwrap().duration_ms, Some(9000));
        assert!(store
            .meta("zzz")
            .unwrap_err()
            .to_string()
            .contains("session.json"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn events_tolerate_truncated_last_line_but_not_corruption_in_the_middle() {
        let root = temp_root("events");
        let store = FsStore::new(&root);
        store.create(&meta("s")).unwrap();
        assert!(
            store.events("s").unwrap().is_empty(),
            "sem events.jsonl ainda"
        );
        let path = root.join("s").join("events.jsonl");
        fs::write(
            &path,
            "{\"type\":\"session_start\",\"t\":0}\n{\"type\":\"marker\",\"t\":10}\n{\"type\":\"cli",
        )
        .unwrap();
        assert_eq!(
            store.events("s").unwrap(),
            vec![Event::SessionStart { t: 0 }, Event::Marker { t: 10 }]
        );
        fs::write(
            &path,
            "{\"type\":\"session_start\",\"t\":0}\nlixo\n{\"type\":\"marker\",\"t\":10}\n",
        )
        .unwrap();
        assert!(store
            .events("s")
            .unwrap_err()
            .to_string()
            .contains("linha 2"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn facts_and_error_follow_the_files() {
        let root = temp_root("facts");
        let store = FsStore::new(&root);
        store.create(&meta("s")).unwrap();
        assert_eq!(store.facts("s").unwrap(), SessionFacts::default());
        fs::write(
            root.join("s").join("events.jsonl"),
            "{\"type\":\"session_end\",\"t\":900}\n",
        )
        .unwrap();
        store.save_candidates("s", &[]).unwrap();
        store.set_error("s", Some("falhou")).unwrap();
        let f = store.facts("s").unwrap();
        assert!(f.ended && f.has_candidates);
        fs::write(root.join("s/perguntas.json"), "{}").unwrap();
        assert!(store.facts("s").unwrap().perguntas_pendentes);
        fs::write(root.join("s/respostas.json"), "{}").unwrap();
        assert!(!store.facts("s").unwrap().perguntas_pendentes);
        store.clear_perguntas("s").unwrap();
        assert!(!root.join("s/perguntas.json").exists());
        assert_eq!(f.error.as_deref(), Some("falhou"));
        store.set_error("s", None).unwrap();
        store.set_error("s", None).unwrap(); // limpar duas vezes não falha
        assert_eq!(store.facts("s").unwrap().error, None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn candidates_e_pop_roundtrip() {
        let root = temp_root("roundtrip");
        let store = FsStore::new(&root);
        store.create(&meta("s")).unwrap();
        assert!(store
            .candidates("s")
            .unwrap_err()
            .to_string()
            .contains("candidates.json"));
        store.save_candidates("s", &[]).unwrap();
        assert!(store.candidates("s").unwrap().is_empty());
        assert_eq!(store.pop("s").unwrap(), None);
        assert_eq!(store.pop_md("s").unwrap(), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rfc3339_utc_formats_known_instants() {
        assert_eq!(rfc3339_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339_utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(rfc3339_utc(1_790_776_985), "2026-09-30T14:03:05Z");
    }

    #[test]
    fn session_path_is_the_public_face_of_inside() {
        let dir = Path::new("sessao");
        assert_eq!(
            session_path(dir, "crops/c001.png").unwrap(),
            dir.join("crops/c001.png")
        );
        assert!(session_path(dir, "../fora.png")
            .unwrap_err()
            .to_string()
            .contains("fora da pasta"));
    }

    #[test]
    fn delete_apaga_a_pasta_e_recusa_caminhos_estranhos() {
        let root = temp_root("delete");
        let store = FsStore::new(&root);
        store.create(&meta("s")).unwrap();
        fs::write(root.join("s/x.txt"), "x").unwrap();
        store.delete("s").unwrap();
        assert!(!root.join("s").exists());
        store.delete("s").unwrap(); // pasta que não existe mais: ok
        assert!(store.delete("..").is_err());
        assert!(store.delete("a/b").is_err());
        assert!(store.delete("").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn pop_le_pop_json() {
        let root = temp_root("pop");
        let store = FsStore::new(&root);
        store.create(&meta("s")).unwrap();
        fs::write(
            root.join("s/pop.json"),
            r#"{"fase":"publicado","doc_id":"d","url":"https://wiki.auster.local/doc/x","codigo":"FIS-33"}"#,
        )
        .unwrap();
        fs::write(root.join("s/pop.md"), "# POP\n").unwrap();
        let p = store.pop("s").unwrap().unwrap();
        assert_eq!(p.fase, PopFase::Publicado);
        assert_eq!(p.codigo.as_deref(), Some("FIS-33"));
        assert_eq!(store.facts("s").unwrap().pop, Some(p));
        assert_eq!(store.pop_md("s").unwrap().as_deref(), Some("# POP\n"));
        fs::remove_dir_all(root).unwrap();
    }

    fn perguntas() -> Perguntas {
        serde_json::from_str(
            r#"{"perguntas":[{"id":"q1","pergunta":"Qual sistema?","opcoes":["ERP","CRM"]}]}"#,
        )
        .unwrap()
    }

    fn respostas() -> Respostas {
        serde_json::from_str(r#"{"respostas":[{"id":"q1","escolhas":["ERP"]}]}"#).unwrap()
    }

    #[test]
    fn conversa_acumula_linhas() {
        let root = temp_root("conversa");
        let store = FsStore::new(&root);
        store.create(&meta("s")).unwrap();
        store
            .append_conversa("s", &perguntas(), &respostas())
            .unwrap();
        store
            .append_conversa("s", &perguntas(), &respostas())
            .unwrap();
        store.append_ajuste("s", "linha\ncom quebra").unwrap();
        let text = fs::read_to_string(root.join("s/conversa.jsonl")).unwrap();
        let linhas: Vec<serde_json::Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(linhas.len(), 2);
        assert!(linhas[0]["t"].as_str().unwrap().ends_with('Z'));
        assert_eq!(linhas[1]["perguntas"]["perguntas"][0]["id"], "q1");
        assert_eq!(linhas[1]["respostas"]["respostas"][0]["escolhas"][0], "ERP");
        let ajuste: serde_json::Value = serde_json::from_str(
            fs::read_to_string(root.join("s/ajustes.jsonl"))
                .unwrap()
                .trim(),
        )
        .unwrap();
        assert_eq!(ajuste["texto"], "linha\ncom quebra");
        fs::remove_dir_all(root).unwrap();
    }

    fn material_exemplo() -> MaterialInfo {
        use screenmanual_core::domain::{ArquivoMaterial, TipoMaterial};
        MaterialInfo {
            arquivos: vec![ArquivoMaterial {
                nome: "guia.pdf".into(),
                tipo: TipoMaterial::Pdf,
                bytes: 10,
                paginas: Some(2),
                partes: vec![],
                texto: None,
                prints: vec!["crops/m001.png".into()],
                falha: None,
            }],
            texto: Some("anotacao".into()),
        }
    }

    #[test]
    fn material_salva_le_e_aparece_nos_facts() {
        let root = temp_root("material");
        let store = FsStore::new(&root);
        store.create(&meta("s")).unwrap();
        assert_eq!(store.material("s").unwrap(), None);
        assert!(!store.facts("s").unwrap().material);
        store.save_material("s", &material_exemplo()).unwrap();
        assert_eq!(store.material("s").unwrap(), Some(material_exemplo()));
        let facts = store.facts("s").unwrap();
        assert!(facts.material);
        assert_eq!(derive_status(&facts, None), SessionStatus::Ready);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn clear_ia_mantem_o_material_e_delete_apaga() {
        let root = temp_root("material-clear");
        let store = FsStore::new(&root);
        store.create(&meta("s")).unwrap();
        store.save_material("s", &material_exemplo()).unwrap();
        fs::create_dir_all(root.join("s/material/enviado")).unwrap();
        fs::write(root.join("s/material/enviado/texto.md"), "x").unwrap();
        fs::create_dir_all(root.join("s/crops")).unwrap();
        fs::write(root.join("s/crops/m001.png"), "x").unwrap();
        fs::write(root.join("s/pop.md"), "x").unwrap();
        store.clear_ia("s").unwrap();
        assert!(!root.join("s/pop.md").exists());
        assert!(root.join("s/material.json").is_file());
        assert!(root.join("s/material/enviado/texto.md").is_file());
        assert!(root.join("s/crops/m001.png").is_file());
        store.delete("s").unwrap();
        assert!(!root.join("s").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn clear_ia_mantem_estado_json() {
        let root = temp_root("clear-ia");
        let store = FsStore::new(&root);
        store.create(&meta("s")).unwrap();
        for f in [
            "pop.md",
            "perguntas.json",
            "respostas.json",
            "conversa.jsonl",
            "ajustes.jsonl",
            "result.json",
            "pop.json",
            "estado.json",
        ] {
            fs::write(root.join("s").join(f), "x").unwrap();
        }
        store.clear_ia("s").unwrap();
        store.clear_ia("s").unwrap(); // limpar duas vezes não falha
        let mut restam: Vec<String> = fs::read_dir(root.join("s"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        restam.sort();
        assert_eq!(restam, vec!["estado.json", "session.json"]);
        store.clear_estado("s").unwrap();
        store.clear_estado("s").unwrap(); // ausente não é erro
        assert!(!root.join("s").join("estado.json").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
