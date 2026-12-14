//! PDF do material: confere, divide em partes que a skill consegue ler e tira as imagens
//! embutidas como prints `crops/m###.png`.
use std::collections::HashSet;
use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};
use image::{DynamicImage, GrayImage, RgbImage};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use sha2::{Digest, Sha256};

use crate::fs_store::{proximo_numero, write_atomic};

/// Imagem menor que isso (ícone, marcador) não vira print.
pub const LARGURA_MIN: u32 = 120;
pub const ALTURA_MIN: u32 = 80;

const PDF_ILEGIVEL: &str = "Não consegui abrir este PDF. Salve sem senha e tente de novo.";

/// Teto do que uma imagem descomprimida pode ocupar (uma bomba de zlib não derruba o app).
const MAX_IMAGEM_BYTES: usize = 256 * 1024 * 1024;

/// Form XObjects aninhados além disso são ignorados (PDF malicioso ou em ciclo).
const MAX_PROFUNDIDADE_FORM: usize = 8;

/// Carrega o PDF sem deixar o `lopdf` derrubar o app: entrada malformada pode dar pânico lá dentro.
/// PDF que pede senha para abrir é recusado; o que só tem senha de dono (abre sem pedir) o
/// `lopdf` já devolve decifrado.
fn carregar(bytes: &[u8]) -> Option<Document> {
    let doc = catch_unwind(AssertUnwindSafe(|| Document::load_mem(bytes)))
        .ok()?
        .ok()?;
    (!doc.is_encrypted()).then_some(doc)
}

/// Número de páginas do PDF; erro com a frase da UI quando tem senha, está corrompido ou vazio.
pub fn conferir_pdf(bytes: &[u8]) -> Result<u32, &'static str> {
    let paginas = carregar(bytes).map_or(0, |doc| doc.get_pages().len());
    match u32::try_from(paginas) {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(PDF_ILEGIVEL),
    }
}

fn abrir(pdf: &Path) -> Result<Document> {
    let bytes = fs::read(pdf).with_context(|| format!("falha ao ler {}", pdf.display()))?;
    carregar(&bytes).ok_or_else(|| anyhow!("{PDF_ILEGIVEL} ({})", pdf.display()))
}

/// PDF com senha só de dono é regravado decifrado no mesmo lugar (a leitura da IA não lida com
/// `/Encrypt`); devolve `true` quando regravou, `false` quando já estava sem proteção.
pub fn regravar_sem_protecao(pdf: &Path) -> Result<bool> {
    let mut doc = abrir(pdf)?;
    if !doc.was_encrypted() {
        return Ok(false);
    }
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes)
        .with_context(|| format!("falha ao regravar {}", pdf.display()))?;
    write_atomic(pdf, &bytes)?;
    Ok(true)
}

/// Páginas por parte: `max_paginas`, ou menos quando o arquivo passa de `max_bytes`, na
/// proporção do tamanho. `None` quando não precisa dividir ou daria uma parte só.
fn paginas_por_parte(paginas: u32, tamanho: u64, max_paginas: u32, max_bytes: u64) -> Option<u32> {
    if paginas <= max_paginas && tamanho <= max_bytes {
        return None;
    }
    let por_parte = if tamanho > max_bytes {
        let proporcional = u128::from(paginas) * u128::from(max_bytes) / u128::from(tamanho);
        let proporcional = u32::try_from(proporcional).unwrap_or(u32::MAX);
        max_paginas.min(proporcional.max(1))
    } else {
        max_paginas
    }
    .max(1);
    (paginas > por_parte).then_some(por_parte)
}

/// Divide o PDF em `<stem>-parte-1.pdf`, `-parte-2.pdf`… dentro de `destino` (criada só quando
/// divide) quando passa de `max_paginas` ou de `max_bytes`; devolve vazio quando não precisa
/// dividir. Pasta própria: as partes nunca sobrescrevem um arquivo ao lado do original.
pub fn dividir_pdf(
    pdf: &Path,
    destino: &Path,
    max_paginas: u32,
    max_bytes: u64,
) -> Result<Vec<PathBuf>> {
    let tamanho = fs::metadata(pdf)
        .with_context(|| format!("falha ao ler {}", pdf.display()))?
        .len();
    let doc = abrir(pdf)?;
    let paginas = u32::try_from(doc.get_pages().len()).unwrap_or(u32::MAX);
    let Some(por_parte) = paginas_por_parte(paginas, tamanho, max_paginas, max_bytes) else {
        return Ok(Vec::new());
    };
    let stem = pdf
        .file_stem()
        .ok_or_else(|| anyhow!("PDF sem nome: {}", pdf.display()))?
        .to_string_lossy();
    let mut partes = Vec::new();
    for (i, inicio) in (1..=paginas).step_by(por_parte as usize).enumerate() {
        let fim = inicio.saturating_add(por_parte - 1).min(paginas);
        let fora: Vec<u32> = (1..=paginas)
            .filter(|p| !(inicio..=fim).contains(p))
            .collect();
        let mut parte = doc.clone();
        parte.delete_pages(&fora);
        parte.prune_objects();
        let mut bytes = Vec::new();
        parte
            .save_to(&mut bytes)
            .with_context(|| format!("falha ao montar a parte {} de {}", i + 1, pdf.display()))?;
        let arquivo = destino.join(format!("{stem}-parte-{}.pdf", i + 1));
        write_atomic(&arquivo, &bytes)?;
        partes.push(arquivo);
    }
    Ok(partes)
}

/// Imagens embutidas no PDF, em ordem de página, gravadas como `crops/m###.png`. Imagem
/// repetida (mesmo stream) entra uma vez; filtro ou cor que não sabemos ler fica de fora.
pub fn extrair_imagens_pdf(pdf: &Path, crops: &Path) -> Result<Vec<String>> {
    let doc = abrir(pdf)?;
    let mut vistas = HashSet::new();
    let mut prints = Vec::new();
    for page_id in doc.get_pages().into_values() {
        let mut streams = Vec::new();
        if let Ok(pagina) = doc.get_dictionary(page_id) {
            imagens_da_pagina(&doc, pagina, &mut streams);
        }
        for stream in streams {
            if !vistas.insert(Sha256::digest(&stream.content)) {
                continue;
            }
            let salvo = match decodificar(&doc, stream) {
                Some(Imagem::Jpeg(bytes)) => salvar_como_print(bytes, crops)?,
                Some(Imagem::Pixels(img)) => gravar_se_grande(&img, crops)?,
                None => None,
            };
            prints.extend(salvo);
        }
    }
    Ok(prints)
}

/// Os XObjects de imagem da página (com os `/Resources` herdados da árvore de páginas).
fn imagens_da_pagina<'a>(doc: &'a Document, pagina: &'a Dictionary, saida: &mut Vec<&'a Stream>) {
    let mut no = pagina;
    let mut pais = HashSet::new();
    while !no.has(b"Resources") {
        let Ok(pai) = no.get(b"Parent").and_then(Object::as_reference) else {
            return;
        };
        if !pais.insert(pai) {
            return; // árvore de páginas em ciclo
        }
        let Ok(pai) = doc.get_dictionary(pai) else {
            return;
        };
        no = pai;
    }
    if let Ok(recursos) = doc.get_dict_in_dict(no, b"Resources") {
        imagens_dos_recursos(doc, recursos, &mut HashSet::new(), 0, saida);
    }
}

/// Percorre `/XObject` dos recursos: imagens entram, Form XObjects são abertos (até um limite).
fn imagens_dos_recursos<'a>(
    doc: &'a Document,
    recursos: &'a Dictionary,
    forms: &mut HashSet<ObjectId>,
    profundidade: usize,
    saida: &mut Vec<&'a Stream>,
) {
    let Ok(xobjects) = doc.get_dict_in_dict(recursos, b"XObject") else {
        return;
    };
    for (_, valor) in xobjects.iter() {
        let Ok(id) = valor.as_reference() else {
            continue;
        };
        let Ok(stream) = doc.get_object(id).and_then(Object::as_stream) else {
            continue;
        };
        match stream.dict.get(b"Subtype").and_then(Object::as_name) {
            Ok(b"Image") => saida.push(stream),
            Ok(b"Form") if profundidade < MAX_PROFUNDIDADE_FORM && forms.insert(id) => {
                if let Ok(sub) = doc.get_dict_in_dict(&stream.dict, b"Resources") {
                    imagens_dos_recursos(doc, sub, forms, profundidade + 1, saida);
                }
            }
            _ => {}
        }
    }
}

enum Imagem<'a> {
    Jpeg(&'a [u8]),
    Pixels(DynamicImage),
}

/// `DCTDecode` vai como JPEG; `FlateDecode` (ou sem filtro) de 8 bits em RGB ou cinza vira
/// pixels. O resto (JBIG2, JPX, CCITT, indexada, CMYK, máscara de 1 bit…) é ignorado.
fn decodificar<'a>(doc: &Document, stream: &'a Stream) -> Option<Imagem<'a>> {
    let dict = &stream.dict;
    let filtros = match dict.get(b"Filter") {
        Err(_) => Vec::new(),
        Ok(_) => stream.filters().ok()?,
    };
    match filtros.as_slice() {
        [b"DCTDecode" | b"DCT"] => return Some(Imagem::Jpeg(&stream.content)),
        [] | [b"FlateDecode" | b"Fl"] => {}
        _ => return None,
    }
    let inteiro = |chave: &[u8]| {
        let valor = doc.dereference(dict.get(chave).ok()?).ok()?.1;
        u32::try_from(valor.as_i64().ok()?).ok()
    };
    if inteiro(b"BitsPerComponent")? != 8 {
        return None;
    }
    let (largura, altura) = (inteiro(b"Width")?, inteiro(b"Height")?);
    if largura < LARGURA_MIN || altura < ALTURA_MIN {
        return None; // nem descomprime o ícone
    }
    let canais = canais(doc, dict.get(b"ColorSpace").ok()?)?;
    let esperado = (largura as usize)
        .checked_mul(altura as usize)?
        .checked_mul(canais)?;
    if esperado > MAX_IMAGEM_BYTES {
        return None;
    }
    let mut pixels = stream.get_plain_content_with_limit(MAX_IMAGEM_BYTES).ok()?;
    if pixels.len() < esperado {
        return None;
    }
    pixels.truncate(esperado);
    let img = if canais == 3 {
        DynamicImage::ImageRgb8(RgbImage::from_raw(largura, altura, pixels)?)
    } else {
        DynamicImage::ImageLuma8(GrayImage::from_raw(largura, altura, pixels)?)
    };
    Some(Imagem::Pixels(img))
}

/// Canais do espaço de cor: 3 (`DeviceRGB`, `ICCBased` com `/N 3`), 1 (`DeviceGray`,
/// `ICCBased` com `/N 1`); `None` para os demais.
fn canais(doc: &Document, espaco: &Object) -> Option<usize> {
    let espaco = doc.dereference(espaco).ok()?.1;
    match espaco {
        Object::Name(nome) => match nome.as_slice() {
            b"DeviceRGB" | b"RGB" => Some(3),
            b"DeviceGray" | b"G" => Some(1),
            _ => None,
        },
        Object::Array(partes) => match partes.as_slice() {
            [Object::Name(nome), perfil] if nome == b"ICCBased" => {
                let perfil = doc.dereference(perfil).ok()?.1.as_stream().ok()?;
                match perfil.dict.get(b"N").and_then(Object::as_i64).ok()? {
                    3 => Some(3),
                    1 => Some(1),
                    _ => None,
                }
            }
            _ => None,
        },
        _ => None,
    }
}

/// Decodifica a imagem (PNG/JPEG/BMP/GIF) e grava como `crops/m###.png`; `None` quando não dá
/// para ler ou é menor que `LARGURA_MIN`×`ALTURA_MIN`.
pub fn salvar_como_print(imagem: &[u8], crops: &Path) -> Result<Option<String>> {
    match image::load_from_memory(imagem) {
        Ok(img) => gravar_se_grande(&img, crops),
        Err(_) => Ok(None),
    }
}

fn gravar_se_grande(img: &DynamicImage, crops: &Path) -> Result<Option<String>> {
    if img.width() < LARGURA_MIN || img.height() < ALTURA_MIN {
        return Ok(None);
    }
    let nome = format!("m{:03}.png", proximo_numero(crops, 'm')?);
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png)?;
    write_atomic(&crops.join(&nome), png.get_ref())?;
    Ok(Some(format!("crops/{nome}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::dictionary;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("smmaterial-{name}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// PDF com uma página por item; cada página leva as imagens (XObjects) dadas.
    fn montar_pdf(paginas: Vec<Vec<Stream>>) -> Document {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let mut kids = Vec::new();
        for imagens in paginas {
            let mut xobjects = Dictionary::new();
            let mut ops = String::new();
            for (i, img) in imagens.into_iter().enumerate() {
                let nome = format!("Im{i}");
                ops.push_str(&format!("q 100 0 0 100 0 0 cm /{nome} Do Q\n"));
                xobjects.set(nome, doc.add_object(img));
            }
            let content = doc.add_object(Stream::new(Dictionary::new(), ops.into_bytes()));
            let page = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
                "Contents" => content,
                "Resources" => dictionary! { "XObject" => xobjects },
            });
            kids.push(page.into());
        }
        let count = kids.len() as i64;
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog);
        doc
    }

    fn bytes_de(mut doc: Document) -> Vec<u8> {
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        bytes
    }

    fn pdf_vazio(paginas: usize) -> Vec<u8> {
        bytes_de(montar_pdf(vec![Vec::new(); paginas]))
    }

    fn jpeg(largura: u32, altura: u32) -> Vec<u8> {
        let img = RgbImage::from_fn(largura, altura, |x, y| {
            image::Rgb([(x * 7) as u8, (y * 5) as u8, ((x + y) * 3) as u8])
        });
        let mut out = std::io::Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(img)
            .write_to(&mut out, image::ImageFormat::Jpeg)
            .unwrap();
        out.into_inner()
    }

    fn imagem_dct(largura: u32, altura: u32) -> Stream {
        let dict = dictionary! {
            "Type" => "XObject", "Subtype" => "Image",
            "Width" => largura as i64, "Height" => altura as i64,
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode",
        };
        Stream::new(dict, jpeg(largura, altura)).with_compression(false)
    }

    fn imagem_flate_rgb(largura: u32, altura: u32) -> Stream {
        let pixels: Vec<u8> = (0..largura * altura)
            .flat_map(|i| [(i % 251) as u8, (i / 300) as u8, 128])
            .collect();
        let dict = dictionary! {
            "Type" => "XObject", "Subtype" => "Image",
            "Width" => largura as i64, "Height" => altura as i64,
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
        };
        let mut stream = Stream::new(dict, pixels);
        stream.compress().unwrap();
        assert_eq!(stream.filters().unwrap(), vec![b"FlateDecode".as_slice()]);
        stream
    }

    fn contar_paginas(pdf: &Path) -> usize {
        Document::load(pdf).unwrap().get_pages().len()
    }

    #[test]
    fn material_conferir_pdf_conta_as_paginas() {
        assert_eq!(conferir_pdf(&pdf_vazio(3)), Ok(3));
    }

    #[test]
    fn material_conferir_pdf_recusa_o_que_nao_e_pdf() {
        assert_eq!(conferir_pdf(b"nao e pdf"), Err(PDF_ILEGIVEL));
        assert_eq!(conferir_pdf(b""), Err(PDF_ILEGIVEL));
        assert_eq!(conferir_pdf(&pdf_vazio(0)), Err(PDF_ILEGIVEL));
        let mut cortado = pdf_vazio(2);
        cortado.truncate(cortado.len() / 2);
        let _ = conferir_pdf(&cortado); // sem pânico; o lopdf pode até reparar
    }

    #[test]
    fn material_conferir_pdf_recusa_pdf_com_senha() {
        let mut doc = montar_pdf(vec![Vec::new()]);
        let encrypt = doc.add_object(dictionary! {
            "Filter" => "Standard", "V" => 1, "R" => 2, "P" => -4,
            "O" => Object::string_literal(vec![0u8; 32]),
            "U" => Object::string_literal(vec![1u8; 32]),
        });
        doc.trailer.set("Encrypt", encrypt);
        doc.trailer.set(
            "ID",
            vec![
                Object::string_literal(vec![2u8; 16]),
                Object::string_literal(vec![2u8; 16]),
            ],
        );
        assert_eq!(conferir_pdf(&bytes_de(doc)), Err(PDF_ILEGIVEL));
    }

    /// PDF cifrado de verdade (RC4 de 128 bits) com as senhas dadas; `usuario` vazio = só dono.
    fn pdf_protegido(paginas: usize, usuario: &str) -> Vec<u8> {
        let mut doc = montar_pdf(vec![Vec::new(); paginas]);
        doc.trailer.set(
            "ID",
            vec![
                Object::string_literal(vec![7u8; 16]),
                Object::string_literal(vec![7u8; 16]),
            ],
        );
        let estado = lopdf::EncryptionState::try_from(lopdf::EncryptionVersion::V2 {
            document: &doc,
            owner_password: "dono",
            user_password: usuario,
            key_length: 128,
            permissions: lopdf::Permissions::PRINTABLE,
        })
        .unwrap();
        doc.encrypt(&estado).unwrap();
        bytes_de(doc)
    }

    #[test]
    fn material_conferir_pdf_recusa_pdf_que_pede_senha() {
        let bytes = pdf_protegido(2, "abrir");
        assert!(Document::load_mem(&bytes).map_or(true, |d| d.is_encrypted()));
        assert_eq!(conferir_pdf(&bytes), Err(PDF_ILEGIVEL));
    }

    #[test]
    fn material_pdf_so_com_senha_de_dono_abre_e_e_regravado_sem_protecao() {
        let dir = temp_dir("dono");
        let pdf = dir.join("banco.pdf");
        let bytes = pdf_protegido(2, "");
        assert!(bytes.windows(8).any(|w| w == b"/Encrypt"));
        assert_eq!(conferir_pdf(&bytes), Ok(2));
        fs::write(&pdf, &bytes).unwrap();

        assert!(regravar_sem_protecao(&pdf).unwrap());
        let regravado = fs::read(&pdf).unwrap();
        assert!(!regravado.windows(8).any(|w| w == b"/Encrypt"));
        let doc = Document::load_mem(&regravado).unwrap();
        assert!(!doc.was_encrypted());
        assert_eq!(doc.get_pages().len(), 2);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "sem .tmp sobrando");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn material_regravar_sem_protecao_nao_mexe_em_pdf_comum() {
        let dir = temp_dir("comum");
        let pdf = dir.join("comum.pdf");
        let bytes = pdf_vazio(3);
        fs::write(&pdf, &bytes).unwrap();
        assert!(!regravar_sem_protecao(&pdf).unwrap());
        assert_eq!(fs::read(&pdf).unwrap(), bytes);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn material_dividir_pdf_em_partes_de_90_paginas() {
        let dir = temp_dir("dividir");
        let pdf = dir.join("manual.pdf");
        fs::write(&pdf, pdf_vazio(200)).unwrap();
        let destino = dir.join("partes-1");
        let partes = dividir_pdf(&pdf, &destino, 90, 25 * 1024 * 1024).unwrap();
        let nomes: Vec<_> = partes
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            nomes,
            [
                "manual-parte-1.pdf",
                "manual-parte-2.pdf",
                "manual-parte-3.pdf"
            ]
        );
        assert!(partes.iter().all(|p| p.parent() == Some(destino.as_path())));
        let paginas: Vec<_> = partes.iter().map(|p| contar_paginas(p)).collect();
        assert_eq!(paginas, [90, 90, 20]);
        assert_eq!(contar_paginas(&pdf), 200, "o original fica intacto");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn material_dividir_pdf_pequeno_nao_divide() {
        let dir = temp_dir("dividir-pequeno");
        let pdf = dir.join("curto.pdf");
        fs::write(&pdf, pdf_vazio(10)).unwrap();
        let destino = dir.join("partes-1");
        assert!(dividir_pdf(&pdf, &destino, 90, 25 * 1024 * 1024)
            .unwrap()
            .is_empty());
        assert!(
            !destino.exists(),
            "sem divisão, a pasta das partes nem é criada"
        );
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn material_dividir_pdf_pesado_divide_pelo_tamanho() {
        let dir = temp_dir("dividir-pesado");
        let pdf = dir.join("pesado.pdf");
        fs::write(&pdf, pdf_vazio(10)).unwrap();
        let tamanho = fs::metadata(&pdf).unwrap().len();
        // 10 * (tamanho / 3) / tamanho = 3 páginas por parte
        let partes = dividir_pdf(&pdf, &dir.join("partes"), 90, tamanho / 3).unwrap();
        let paginas: Vec<_> = partes.iter().map(|p| contar_paginas(p)).collect();
        assert_eq!(paginas, [3, 3, 3, 1]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn material_dividir_pdf_de_uma_pagina_pesada_nao_divide() {
        let dir = temp_dir("dividir-uma");
        let pdf = dir.join("uma.pdf");
        fs::write(&pdf, pdf_vazio(1)).unwrap();
        assert!(dividir_pdf(&pdf, &dir.join("partes"), 90, 10)
            .unwrap()
            .is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn material_paginas_por_parte_segue_a_regra() {
        assert_eq!(paginas_por_parte(200, 1, 90, 100), Some(90));
        assert_eq!(paginas_por_parte(90, 100, 90, 100), None);
        assert_eq!(paginas_por_parte(60, 300, 90, 100), Some(20));
        assert_eq!(paginas_por_parte(200, 200, 90, 100), Some(90));
        assert_eq!(paginas_por_parte(2, 1000, 90, 100), Some(1));
        assert_eq!(paginas_por_parte(1, 1000, 90, 100), None);
    }

    #[test]
    fn material_extrair_imagens_pdf_tira_jpeg_e_flate_sem_repetir_nem_icone() {
        let dir = temp_dir("extrair");
        let pdf = dir.join("material.pdf");
        let crops = dir.join("crops");
        let doc = montar_pdf(vec![
            vec![imagem_dct(200, 150)],
            vec![imagem_flate_rgb(300, 200), imagem_dct(16, 16)],
            vec![imagem_dct(200, 150)],
        ]);
        fs::write(&pdf, bytes_de(doc)).unwrap();
        let prints = extrair_imagens_pdf(&pdf, &crops).unwrap();
        assert_eq!(prints, ["crops/m001.png", "crops/m002.png"]);
        let m1 = image::open(crops.join("m001.png")).unwrap();
        assert_eq!((m1.width(), m1.height()), (200, 150));
        let m2 = image::open(crops.join("m002.png")).unwrap();
        assert_eq!((m2.width(), m2.height()), (300, 200));
        assert_eq!(m2.to_rgb8().get_pixel(1, 0).0, [1, 0, 128]);
        assert_eq!(fs::read_dir(&crops).unwrap().count(), 2);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn material_extrair_imagens_pdf_entra_em_form_xobject_e_ignora_o_que_nao_le() {
        let dir = temp_dir("extrair-form");
        let pdf = dir.join("material.pdf");
        let crops = dir.join("crops");
        let mut doc = montar_pdf(vec![Vec::new()]);
        let img = doc.add_object(imagem_dct(200, 150));
        let jbig2 = doc.add_object(Stream::new(
            dictionary! {
                "Subtype" => "Image", "Width" => 300, "Height" => 300,
                "ColorSpace" => "DeviceGray", "BitsPerComponent" => 1, "Filter" => "JBIG2Decode",
            },
            vec![0u8; 10],
        ));
        let form = doc.add_object(Stream::new(
            dictionary! {
                "Subtype" => "Form",
                "Resources" => dictionary! { "XObject" => dictionary! { "A" => img, "B" => jbig2 } },
            },
            b"/A Do /B Do".to_vec(),
        ));
        let page_id = *doc.get_pages().get(&1).unwrap();
        let page = doc.get_object_mut(page_id).unwrap().as_dict_mut().unwrap();
        page.set(
            "Resources",
            dictionary! { "XObject" => dictionary! { "F" => form } },
        );
        fs::write(&pdf, bytes_de(doc)).unwrap();
        assert_eq!(
            extrair_imagens_pdf(&pdf, &crops).unwrap(),
            ["crops/m001.png"]
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn material_salvar_como_print_continua_a_numeracao_e_ignora_editados() {
        let crops = temp_dir("numeracao").join("crops");
        fs::create_dir_all(&crops).unwrap();
        fs::write(crops.join("m001.png"), b"x").unwrap();
        fs::write(crops.join("u005.png"), b"x").unwrap();
        fs::write(crops.join("click_0001.png"), b"x").unwrap();
        assert_eq!(
            salvar_como_print(&jpeg(200, 150), &crops)
                .unwrap()
                .as_deref(),
            Some("crops/m002.png")
        );
        let salvo = image::open(crops.join("m002.png")).unwrap();
        assert_eq!((salvo.width(), salvo.height()), (200, 150));
        fs::remove_dir_all(crops.parent().unwrap()).unwrap();
    }

    #[test]
    fn material_salvar_como_print_recusa_pequena_e_ilegivel() {
        let crops = temp_dir("recusa").join("crops");
        assert_eq!(salvar_como_print(&jpeg(119, 200), &crops).unwrap(), None);
        assert_eq!(salvar_como_print(&jpeg(200, 79), &crops).unwrap(), None);
        assert_eq!(salvar_como_print(b"nao e imagem", &crops).unwrap(), None);
        assert!(!crops.exists());
        assert_eq!(
            salvar_como_print(&jpeg(120, 80), &crops)
                .unwrap()
                .as_deref(),
            Some("crops/m001.png")
        );
        fs::remove_dir_all(crops.parent().unwrap()).unwrap();
    }
}
