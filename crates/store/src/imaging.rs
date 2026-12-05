use std::path::Path;

use anyhow::Context;
use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use imageproc::drawing::{draw_hollow_circle_mut, draw_hollow_rect_mut};
use screenmanual_core::domain::{CropSpec, EdicaoPrint, Mark, Rect};
use screenmanual_core::ports::{AreaForaDoPrint, Imaging, PortResult};

const RED: Rgba<u8> = Rgba([220, 38, 38, 255]);
const STROKE: i32 = 3;

/// Recortes dos prints com destaque vermelho (spec §6.2).
pub struct ImageCrops;

impl Imaging for ImageCrops {
    fn render_crops(&self, dir: &Path, specs: &[CropSpec]) -> PortResult<()> {
        for spec in specs {
            let source = dir.join(&spec.source);
            if !source.is_file() {
                // ponytail: a captura pode perder um PNG (R9 do plano 02); o passo fica sem imagem
                eprintln!("print ausente, recorte pulado: {}", spec.source);
                continue;
            }
            let shot = match image::open(&source) {
                Ok(img) => img.to_rgba8(),
                Err(e) => {
                    // ponytail: PNG truncado após uma queda não pode travar a sessão inteira
                    eprintln!("print ilegível, recorte pulado: {} ({e})", spec.source);
                    continue;
                }
            };
            let out = dir.join(&spec.out);
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            render(&shot, spec)
                .save(&out)
                .with_context(|| format!("falha ao gravar {}", spec.out))?;
        }
        Ok(())
    }
}

/// Recorta `spec.region` (pixels de tela) do print de `spec.monitor`, desenha a marca
/// e reduz para o lado maior caber em `spec.max_side`.
pub(crate) fn render(shot: &RgbaImage, spec: &CropSpec) -> RgbaImage {
    let (w, h) = (shot.width() as i32, shot.height() as i32);
    let (ox, oy) = (spec.monitor.left, spec.monitor.top);
    let (mut x0, mut y0) = (
        (spec.region.left - ox).clamp(0, w),
        (spec.region.top - oy).clamp(0, h),
    );
    let (mut x1, mut y1) = (
        (spec.region.right - ox).clamp(x0, w),
        (spec.region.bottom - oy).clamp(y0, h),
    );
    if x1 <= x0 || y1 <= y0 {
        (x0, y0, x1, y1) = (0, 0, w, h); // região fora do print: usa o print inteiro
    }
    let mut crop = imageops::crop_imm(
        shot,
        x0 as u32,
        y0 as u32,
        (x1 - x0) as u32,
        (y1 - y0) as u32,
    )
    .to_image();
    let (dx, dy) = (ox + x0, oy + y0);
    match &spec.mark {
        Mark::Rect { rect } => draw_rect(&mut crop, *rect, dx, dy),
        Mark::Circle { x, y, r } => {
            for i in 0..STROKE {
                draw_hollow_circle_mut(&mut crop, (x - dx, y - dy), r + i, RED);
            }
        }
    }
    let side = crop.width().max(crop.height());
    if side <= spec.max_side {
        return crop;
    }
    let k = spec.max_side as f32 / side as f32;
    let (nw, nh) = (
        ((crop.width() as f32 * k).round() as u32).max(1),
        ((crop.height() as f32 * k).round() as u32).max(1),
    );
    imageops::resize(&crop, nw, nh, FilterType::Triangle)
}

fn draw_rect(img: &mut RgbaImage, r: Rect, dx: i32, dy: i32) {
    for i in 0..STROKE {
        let (l, t, rr, b) = (
            r.left - dx - i,
            r.top - dy - i,
            r.right - dx + i,
            r.bottom - dy + i,
        );
        if rr > l && b > t {
            draw_hollow_rect_mut(
                img,
                imageproc::rect::Rect::at(l, t).of_size((rr - l) as u32, (b - t) as u32),
                RED,
            );
        }
    }
}

/// Tarja preta em `x,y,w,h` (pixels do recorte), com `margin` px a mais de cada lado (spec §7.3, `redact`).
pub fn redact(path: &Path, x: u32, y: u32, w: u32, h: u32, margin: u32) -> anyhow::Result<()> {
    let mut img = image::open(path)
        .with_context(|| format!("falha ao abrir {}", path.display()))?
        .to_rgba8();
    let (iw, ih) = img.dimensions();
    let (x0, y0) = (x.saturating_sub(margin), y.saturating_sub(margin));
    let x1 = x.saturating_add(w).saturating_add(margin).min(iw);
    let y1 = y.saturating_add(h).saturating_add(margin).min(ih);
    for yy in y0..y1 {
        for xx in x0..x1 {
            img.put_pixel(xx, yy, Rgba([0, 0, 0, 255]));
        }
    }
    img.save(path)
        .with_context(|| format!("falha ao gravar {}", path.display()))
}

/// Limita `x,y,w,h` à imagem; `None` se começa fora dela ou não tem área.
fn dentro(iw: u32, ih: u32, x: u32, y: u32, w: u32, h: u32) -> Option<(u32, u32, u32, u32)> {
    if w == 0 || h == 0 || x >= iw || y >= ih {
        return None;
    }
    Some((x, y, w.min(iw - x), h.min(ih - y)))
}

/// Aplica a edição numa cópia da imagem: recorte ou tarjas pretas sólidas, sem margem.
pub(crate) fn editar(img: &RgbaImage, edicao: &EdicaoPrint) -> Result<RgbaImage, AreaForaDoPrint> {
    let (iw, ih) = img.dimensions();
    match edicao {
        EdicaoPrint::Recortar { x, y, w, h } => {
            let (x, y, w, h) = dentro(iw, ih, *x, *y, *w, *h).ok_or(AreaForaDoPrint)?;
            Ok(imageops::crop_imm(img, x, y, w, h).to_image())
        }
        EdicaoPrint::Tarjar { retangulos } => {
            if retangulos.is_empty() {
                return Err(AreaForaDoPrint);
            }
            let areas = retangulos
                .iter()
                .map(|r| dentro(iw, ih, r.x, r.y, r.w, r.h).ok_or(AreaForaDoPrint))
                .collect::<Result<Vec<_>, _>>()?;
            let mut out = img.clone();
            for (x, y, w, h) in areas {
                for yy in y..y + h {
                    for xx in x..x + w {
                        out.put_pixel(xx, yy, Rgba([0, 0, 0, 255]));
                    }
                }
            }
            Ok(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    fn spec(monitor: Rect, region: Rect, mark: Mark, max_side: u32) -> CropSpec {
        CropSpec {
            source: "shots/a.png".into(),
            monitor,
            region,
            mark,
            max_side,
            out: "crops/c001.png".into(),
        }
    }

    #[test]
    fn crops_in_screen_coordinates_of_a_monitor_left_of_the_primary() {
        let shot = RgbaImage::from_pixel(200, 100, WHITE);
        let s = spec(
            rect(-200, 0, 0, 100),
            rect(-150, 10, -50, 60),
            Mark::Rect {
                rect: rect(-120, 20, -80, 40),
            },
            1280,
        );
        let out = render(&shot, &s);
        assert_eq!(out.dimensions(), (100, 50));
        assert_eq!(
            *out.get_pixel(30, 10),
            RED,
            "canto da marca em coordenadas do recorte"
        );
        assert_eq!(*out.get_pixel(50, 20), WHITE, "retângulo é vazado");
    }

    #[test]
    fn circle_mark_is_drawn_around_the_click() {
        let shot = RgbaImage::from_pixel(200, 100, WHITE);
        let out = render(
            &shot,
            &spec(
                rect(0, 0, 200, 100),
                rect(0, 0, 200, 100),
                Mark::Circle {
                    x: 100,
                    y: 50,
                    r: 18,
                },
                1280,
            ),
        );
        assert_eq!(*out.get_pixel(118, 50), RED);
        assert_eq!(*out.get_pixel(100, 50), WHITE);
    }

    #[test]
    fn largest_side_is_reduced_to_max_side() {
        let shot = RgbaImage::from_pixel(400, 200, WHITE);
        let out = render(
            &shot,
            &spec(
                rect(0, 0, 400, 200),
                rect(0, 0, 400, 200),
                Mark::Circle {
                    x: 200,
                    y: 100,
                    r: 18,
                },
                100,
            ),
        );
        assert_eq!(out.dimensions(), (100, 50));
    }

    #[test]
    fn missing_shot_is_skipped_and_others_are_written() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("smimg-{nanos}"));
        std::fs::create_dir_all(dir.join("shots")).unwrap();
        RgbaImage::from_pixel(200, 100, WHITE)
            .save(dir.join("shots").join("a.png"))
            .unwrap();
        let ok = spec(
            rect(0, 0, 200, 100),
            rect(0, 0, 100, 50),
            Mark::Circle {
                x: 50,
                y: 25,
                r: 18,
            },
            1280,
        );
        let mut lost = ok.clone();
        lost.source = "shots/sumiu.png".into();
        lost.out = "crops/c002.png".into();
        ImageCrops.render_crops(&dir, &[ok, lost]).unwrap();
        assert_eq!(
            image::open(dir.join("crops").join("c001.png"))
                .unwrap()
                .width(),
            100
        );
        assert!(!dir.join("crops").join("c002.png").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unreadable_shot_is_skipped_and_others_are_written() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("smimg-bad-{nanos}"));
        std::fs::create_dir_all(dir.join("shots")).unwrap();
        RgbaImage::from_pixel(200, 100, WHITE)
            .save(dir.join("shots").join("a.png"))
            .unwrap();
        std::fs::write(dir.join("shots").join("quebrado.png"), []).unwrap();
        let ok = spec(
            rect(0, 0, 200, 100),
            rect(0, 0, 100, 50),
            Mark::Circle {
                x: 50,
                y: 25,
                r: 18,
            },
            1280,
        );
        let mut broken = ok.clone();
        broken.source = "shots/quebrado.png".into();
        broken.out = "crops/c002.png".into();
        ImageCrops.render_crops(&dir, &[broken, ok]).unwrap();
        assert!(dir.join("crops").join("c001.png").exists());
        assert!(!dir.join("crops").join("c002.png").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn redact_paints_the_rect_plus_margin_and_clamps_to_the_image() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("smredact-{nanos}.png"));
        RgbaImage::from_pixel(100, 50, WHITE).save(&path).unwrap();
        redact(&path, 10, 10, 20, 5, 6).unwrap();
        let img = image::open(&path).unwrap().to_rgba8();
        let black = Rgba([0, 0, 0, 255]);
        assert_eq!(
            *img.get_pixel(4, 4),
            black,
            "margem de 6 px antes do retângulo"
        );
        assert_eq!(*img.get_pixel(35, 20), black, "margem depois do retângulo");
        assert_eq!(*img.get_pixel(3, 4), WHITE);
        assert_eq!(*img.get_pixel(36, 20), WHITE);
        redact(&path, 90, 40, 500, 500, 6).unwrap(); // passa da borda: recorta, sem pânico
        assert_eq!(
            *image::open(&path).unwrap().to_rgba8().get_pixel(99, 49),
            black
        );
        std::fs::remove_file(path).unwrap();
    }
}
