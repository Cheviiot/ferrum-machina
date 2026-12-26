//! Системные шрифты (`Font::CreateFromTtf` оригинала) на Linux/Unix: файл шрифта подбирает fontconfig
//! (`fc-match`, с запасным поиском по каталогам шрифтов), знаки растеризует `ab_glyph` в те же страницы
//! `mem:font/…`, что и GDI на Windows. Метрики — как у `GetCharABCWidthsW`/`GetTextExtentPoint32W`:
//! целые пиксели экрана, обратно в единицы интерфейса делятся на `raster_scale()`.

use super::{Font, Glyph};
use crate::formats::dds::Texture;
use crate::render::ui::register_memory_texture;
use ab_glyph::{point, Font as _, FontVec, PxScale, ScaleFont, VariableFont};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};

/// Прозрачный зазор между знаками в атласе (как у GDI-растра).
const GUTTER: i32 = 4;
/// Размер страницы атласа в пикселях экрана.
const PAGE: i32 = 512;

type Resolved = Option<(Arc<Vec<u8>>, u32)>;

fn resolve_font(face: &str, style: u32) -> Resolved {
    static CACHE: OnceLock<Mutex<HashMap<(String, u32), Resolved>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (face.to_string(), style);
    if let Ok(map) = cache.lock() {
        if let Some(found) = map.get(&key) {
            return found.clone();
        }
    }
    let found = resolve_uncached(face, style).map(|(data, index)| (Arc::new(data), index));
    if let Ok(mut map) = cache.lock() {
        map.insert(key, found.clone());
    }
    found
}

/// Файл и номер лица в коллекции шрифтов (старшие биты `index` у fontconfig — именованный экземпляр
/// вариативного шрифта, его заменяет `set_variation`).
fn resolve_uncached(face: &str, style: u32) -> Option<(Vec<u8>, u32)> {
    let mut candidates = Vec::new();
    let weight = if style & 1 != 0 { 200 } else { 80 };
    let slant = if style & 2 != 0 { 100 } else { 0 };
    let pattern = format!("{face}:weight={weight}:slant={slant}");
    if let Ok(out) = Command::new("fc-match").args(["-f", "%{file}\n%{index}\n"]).arg(&pattern).output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut lines = text.lines();
            if let (Some(file), Some(index)) = (lines.next(), lines.next()) {
                let file = file.trim();
                let index = index.trim().parse::<u32>().unwrap_or(0);
                if !file.is_empty() {
                    candidates.push((PathBuf::from(file), index & 0xFFFF));
                }
            }
        }
    }
    let lower = face.to_ascii_lowercase();
    let family = if lower.contains("mono") || lower.contains("console") || lower.contains("courier") || lower.contains("lucida") {
        &["DejaVuSansMono", "LiberationMono", "NotoSansMono", "FreeMono"][..]
    } else if lower.contains("times") || lower.contains("serif") || lower.contains("georgia") {
        &["LiberationSerif", "DejaVuSerif", "NotoSerif", "FreeSerif"][..]
    } else {
        &["LiberationSans", "DejaVuSans", "NotoSans", "FreeSans"][..]
    };
    let suffixes: &[&str] = match style & 3 {
        1 => &["-Bold", "Bold"],
        2 => &["-Italic", "Italic"],
        3 => &["-BoldItalic", "BoldItalic"],
        _ => &["-Regular", ""],
    };
    let mut files = Vec::new();
    for dir in font_dirs() {
        collect_fonts(&dir, &mut files, 4);
    }
    for family in family {
        for suffix in suffixes {
            if let Some(path) = files.iter().find(|p| {
                p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case(&format!("{family}{suffix}")))
            }) {
                candidates.push((path.clone(), 0));
            }
        }
    }
    for (path, index) in candidates {
        if let Ok(data) = std::fs::read(&path) {
            let parsed = FontVec::try_from_vec_and_index(data.clone(), index)
                .or_else(|_| FontVec::try_from_vec_and_index(data.clone(), 0));
            if let Ok(parsed) = parsed {
                // Для интерфейса оригинала нужны латиница и кириллица: шрифт без них пропускаем.
                if parsed.glyph_id('A').0 != 0 && parsed.glyph_id('а').0 != 0 {
                    return Some((data, index));
                }
            }
        }
    }
    None
}

fn font_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![PathBuf::from("/usr/share/fonts"), PathBuf::from("/usr/local/share/fonts")];
    if let Ok(home) = std::env::var("HOME") {
        dirs.push(Path::new(&home).join(".local/share/fonts"));
        dirs.push(Path::new(&home).join(".fonts"));
    }
    dirs
}

fn collect_fonts(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_fonts(&path, out, depth - 1);
        } else if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf")) {
            out.push(path);
        }
    }
}

/// `Font::CreateFromTtf`: кегль — высота × 96/72 пикселей (GDI видит 96 точек на дюйм), растры — в
/// пикселях экрана (`raster_scale()`), метрики — обратно в единицы интерфейса.
pub(super) fn ttf(face: &str, height: f32, style: u32) -> Option<Font> {
    let k = super::raster_scale();
    let y = height * k;
    let pixel = (96.0 * y * 0.013_888_889f32).round_ties_even().max(1.0);
    let (data, index) = resolve_font(face, style)?;
    let mut font = FontVec::try_from_vec_and_index((*data).clone(), index)
        .or_else(|_| FontVec::try_from_vec_and_index((*data).clone(), 0))
        .ok()?;
    if style & 1 != 0 && font.variations().iter().any(|a| &a.tag == b"wght") {
        font.set_variation(b"wght", 700.0);
    }
    if style & 2 != 0 {
        if font.variations().iter().any(|a| &a.tag == b"ital") {
            font.set_variation(b"ital", 1.0);
        } else if font.variations().iter().any(|a| &a.tag == b"slnt") {
            font.set_variation(b"slnt", -12.0);
        }
    }
    let scale = PxScale::from(pixel);
    let sf = font.as_scaled(scale);
    let line_h = ((sf.ascent() - sf.descent()).ceil() as i32).max(1);
    let baseline = sf.ascent().round().max(0.0) as i32;
    let cell_h = line_h + 1;
    // Знаки — всё, что есть в кодировке 1251 (как charset RUSSIAN_CHARSET у GDI).
    let mut chars: Vec<char> = (0x20u8..=0xFF).filter_map(|b| encoding_rs::WINDOWS_1251.decode_without_bom_handling(&[b]).0.chars().next()).collect();
    chars.dedup();

    let mut glyphs = HashMap::new();
    let mut pages: Vec<PathBuf> = Vec::new();
    let mut alpha = vec![0u8; (PAGE * PAGE) as usize];
    let (mut pen_x, mut pen_y, mut row_h) = (GUTTER, GUTTER, 0i32);
    let key = format!("mem:font/{face}_{style}_{height}_x{k}");
    let flush = |alpha: &mut Vec<u8>, pages: &mut Vec<PathBuf>| {
        if pages.is_empty() && alpha.iter().all(|&a| a == 0) {
            return;
        }
        let mut rgba = vec![255u8; (PAGE * PAGE) as usize * 4];
        for (i, &a) in alpha.iter().enumerate() {
            rgba[i * 4 + 3] = a;
        }
        let path = PathBuf::from(format!("{key}_{:02}", pages.len()));
        register_memory_texture(path.clone(), Texture::from_rgba(PAGE as u32, PAGE as u32, rgba));
        pages.push(path);
        alpha.fill(0);
    };
    for c in chars {
        let id = font.glyph_id(c);
        if id.0 == 0 {
            continue;
        }
        let advance = sf.h_advance(id);
        let lsb = sf.h_side_bearing(id);
        let ink = font
            .outline_glyph(id.with_scale_and_position(scale, point(0.0, 0.0)))
            .map(|o| o.px_bounds())
            .filter(|b| b.max.x > b.min.x && b.max.y > b.min.y);
        let (a_px, ink_w) = match ink {
            Some(b) => (b.min.x.floor() as i32, (b.max.x.ceil() - b.min.x.floor()) as i32),
            None => (lsb.floor() as i32, 0),
        };
        let adv = advance.round() as i32;
        let body = if ink_w > 0 { ink_w } else { adv };
        let c_px = adv - a_px - body;
        if body <= 0 {
            continue;
        }
        let cell_w = body + 2;
        if cell_w + 2 * GUTTER > PAGE || cell_h + 2 * GUTTER > PAGE {
            continue;
        }
        if pen_x + cell_w + GUTTER > PAGE {
            pen_y += row_h + GUTTER;
            pen_x = GUTTER;
            row_h = 0;
        }
        if pen_y + cell_h + GUTTER > PAGE {
            flush(&mut alpha, &mut pages);
            (pen_x, pen_y, row_h) = (GUTTER, GUTTER, 0);
        }
        row_h = row_h.max(cell_h);
        let page = pages.len();
        // Начало знака в атласе: левый край его клетки; чернила ставим с отступом в 1 пиксель.
        let ox = pen_x as f32 + 1.0 - a_px as f32;
        let oy = pen_y as f32 + 1.0 + baseline as f32;
        if let Some(outlined) = font.outline_glyph(id.with_scale_and_position(scale, point(ox, oy))) {
            let bounds = outlined.px_bounds();
            let bx = bounds.min.x as i32;
            let by = bounds.min.y as i32;
            outlined.draw(|gx, gy, coverage| {
                let (px, py) = (bx + gx as i32, by + gy as i32);
                if px >= pen_x && px < pen_x + cell_w && py >= pen_y && py < pen_y + cell_h {
                    let alpha_px = (coverage.clamp(0.0, 1.0) * 255.0).round() as u8;
                    let idx = (py * PAGE + px) as usize;
                    alpha[idx] = alpha[idx].max(alpha_px);
                }
            });
        }
        let (iw, ih) = (1.0 / PAGE as f32, 1.0 / PAGE as f32);
        let uv = [pen_x as f32 * iw, pen_y as f32 * ih, (pen_x + cell_w) as f32 * iw, (pen_y + cell_h) as f32 * ih];
        glyphs.insert(c, Glyph {
            a: a_px as f32 / k,
            b: body as f32 / k,
            c: c_px as f32 / k,
            page,
            uv,
            size: (cell_w as f32, cell_h as f32),
        });
        pen_x += cell_w + GUTTER;
    }
    flush(&mut alpha, &mut pages);
    Some(Font { ttf: None, pages, glyphs, texels: k, bitmap: None, derived: false })
}
