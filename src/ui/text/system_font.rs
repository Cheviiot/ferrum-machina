//! Системные шрифты (`Font::CreateFromTtf` оригинала) на всех ОС: файл шрифта ищется через fontconfig
//! (`fc-match`, Linux) и `fontdb` (системные шрифты Windows/macOS/Linux), знаки растеризует `ab_glyph` в
//! страницы `mem:font/…`. Метрики — как у `GetCharABCWidthsW`/`GetTextExtentPoint32W`: целые пиксели
//! экрана, обратно в единицы интерфейса делятся на `raster_scale()`.

use super::{Font, Glyph};
use crate::formats::dds::Texture;
use crate::render::ui::register_memory_texture;
use ab_glyph::{point, Font as _, FontVec, PxScale, ScaleFont, VariableFont};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

/// Прозрачный зазор между знаками в атласе (как у GDI-растра).
const GUTTER: i32 = 4;
/// Размер страницы атласа в пикселях экрана.
const PAGE: i32 = 512;

/// Найденный файл шрифта: данные и номер лица в коллекции.
#[derive(Clone)]
struct Resolved {
    data: Arc<Vec<u8>>,
    index: u32,
}

fn font_has_latin_and_cyrillic(font: &FontVec) -> bool {
    font.glyph_id('A').0 != 0 && font.glyph_id('а').0 != 0
}

/// Кандидат от fontconfig (`fc-match`) с учётом его алиасов (Arial → Liberation Sans и т. п.).
fn fc_match_candidates(face: &str, style: u32) -> Vec<Resolved> {
    let mut out = Vec::new();
    let weight = if style & 1 != 0 { 200 } else { 80 };
    let slant = if style & 2 != 0 { 100 } else { 0 };
    let pattern = format!("{face}:weight={weight}:slant={slant}");
    if let Ok(result) = std::process::Command::new("fc-match").args(["-f", "%{file}\n%{index}\n"]).arg(&pattern).output() {
        if result.status.success() {
            let text = String::from_utf8_lossy(&result.stdout);
            let mut lines = text.lines();
            if let (Some(file), Some(index)) = (lines.next(), lines.next()) {
                let file = file.trim();
                let index = index.trim().parse::<u32>().unwrap_or(0) & 0xFFFF;
                if !file.is_empty() {
                    if let Ok(data) = std::fs::read(file) {
                        out.push(Resolved { data: Arc::new(data), index });
                    }
                }
            }
        }
    }
    out
}

/// Семейства для запасного поиска в `fontdb`: само имя, затем типичные замены.
fn alias_families(face: &str) -> Vec<String> {
    let lower = face.to_ascii_lowercase();
    let mut names = vec![face.to_string()];
    let aliases: &[&str] = if lower.contains("impact") {
        &["Impact", "Haettenschweiler", "Arial Black", "Liberation Sans Narrow", "DejaVu Sans Condensed", "sans-serif"]
    } else if lower.contains("mono") || lower.contains("console") || lower.contains("courier") || lower.contains("consolas") {
        &["Lucida Console", "Consolas", "Courier New", "Liberation Mono", "DejaVu Sans Mono", "Noto Sans Mono", "Roboto Mono", "Cutive Mono", "Droid Sans Mono", "Menlo", "Monaco", "monospace"]
    } else if lower.contains("times") || lower.contains("serif") || lower.contains("georgia") || lower.contains("cambria") {
        &["Times New Roman", "Liberation Serif", "DejaVu Serif", "Noto Serif", "Georgia", "serif"]
    } else if lower.contains("comic") || lower.contains("script") {
        &["Comic Sans MS", "Comic Neue", "DejaVu Sans", "Liberation Sans", "sans-serif"]
    } else {
        &["Arial", "Liberation Sans", "Helvetica", "Helvetica Neue", "Roboto", "DejaVu Sans", "Noto Sans", "Droid Sans", "FreeSans", "sans-serif"]
    };
    for alias in aliases {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(alias)) {
            names.push((*alias).to_string());
        }
    }
    names
}

fn fontdb_candidates(face: &str, style: u32) -> Vec<Resolved> {
    static DB: OnceLock<Mutex<fontdb::Database>> = OnceLock::new();
    let db = DB.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        // Android: системные шрифты лежат в /system/fonts (Roboto/Noto); fontdb сам этот каталог не знает.
        #[cfg(target_os = "android")]
        for dir in ["/system/fonts", "/product/fonts", "/system/product/fonts"] {
            if std::path::Path::new(dir).is_dir() {
                db.load_fonts_dir(dir);
            }
        }
        Mutex::new(db)
    });
    let Ok(db) = db.lock() else { return Vec::new() };
    let weight = if style & 1 != 0 { fontdb::Weight::BOLD } else { fontdb::Weight::NORMAL };
    let slant = if style & 2 != 0 { fontdb::Style::Italic } else { fontdb::Style::Normal };
    let mut out = Vec::new();
    for family in alias_families(face) {
        let generic = match family.as_str() {
            "sans-serif" => Some(fontdb::Family::SansSerif),
            "serif" => Some(fontdb::Family::Serif),
            "monospace" => Some(fontdb::Family::Monospace),
            _ => None,
        };
        let families = [generic.unwrap_or(fontdb::Family::Name(&family))];
        let query = fontdb::Query { families: &families, weight, stretch: fontdb::Stretch::Normal, style: slant };
        let Some(id) = db.query(&query) else { continue };
        let Some((data, index)) = db.with_face_data(id, |data, index| (data.to_vec(), index)) else { continue };
        let resolved = Resolved { data: Arc::new(data), index };
        if let Ok(parsed) = FontVec::try_from_vec_and_index((*resolved.data).clone(), resolved.index) {
            if font_has_latin_and_cyrillic(&parsed) {
                out.push(resolved);
                break;
            }
        }
    }
    out
}

/// Android: прямые файлы системных шрифтов без сканирования всего `/system/fonts` через fontdb (200+ файлов и
/// разбор их таблиц на первом обращении занимали ~0,4 с на эмуляторе). Порядок — как у подстановок `alias_families`:
/// Roboto (если есть), затем Droid Sans; кириллица проверяется до выбора.
#[cfg(target_os = "android")]
fn android_font_candidates(face: &str, style: u32) -> Vec<Resolved> {
    let lower = face.to_ascii_lowercase();
    let bold = style & 1 != 0;
    let italic = style & 2 != 0;
    let names: &[&str] = if lower.contains("mono") || lower.contains("console") || lower.contains("courier") || lower.contains("consolas") {
        &["RobotoMono-Regular.ttf", "DroidSansMono.ttf", "CutiveMono.ttf", "Roboto-Regular.ttf", "DroidSans.ttf"]
    } else if lower.contains("impact") || lower.contains("black") {
        &["RobotoCondensed-Bold.ttf", "Roboto-Bold.ttf", "RobotoStatic-Bold.ttf", "DroidSans-Bold.ttf", "DroidSans.ttf"]
    } else {
        match (bold, italic) {
            (false, false) => &["Roboto-Regular.ttf", "RobotoStatic-Regular.ttf", "DroidSans.ttf"],
            (true, false) => &["Roboto-Bold.ttf", "RobotoStatic-Bold.ttf", "DroidSans-Bold.ttf", "DroidSans.ttf"],
            (false, true) => &["Roboto-Italic.ttf", "RobotoStatic-Italic.ttf", "DroidSans.ttf"],
            (true, true) => &["Roboto-BoldItalic.ttf", "RobotoStatic-BoldItalic.ttf", "DroidSans-Bold.ttf", "DroidSans.ttf"],
        }
    };
    for dir in ["/system/fonts", "/product/fonts", "/system/product/fonts", "/system/font"] {
        for name in names {
            let path = std::path::Path::new(dir).join(name);
            let Ok(data) = std::fs::read(&path) else { continue };
            let Ok(parsed) = FontVec::try_from_vec_and_index(data.clone(), 0) else { continue };
            if !font_has_latin_and_cyrillic(&parsed) {
                continue;
            }
            return vec![Resolved { data: Arc::new(data), index: 0 }];
        }
    }
    Vec::new()
}

fn resolve_font(face: &str, style: u32) -> Option<Resolved> {
    static CACHE: OnceLock<Mutex<HashMap<(String, u32), Option<Resolved>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (face.to_string(), style);
    if let Ok(map) = cache.lock() {
        if let Some(found) = map.get(&key) {
            return found.clone();
        }
    }
    let mut candidates = Vec::new();
    #[cfg(target_os = "android")]
    candidates.extend(android_font_candidates(face, style));
    #[cfg(target_os = "linux")]
    candidates.extend(fc_match_candidates(face, style));
    if !(cfg!(target_os = "android") && !candidates.is_empty()) {
        candidates.extend(fontdb_candidates(face, style));
    }
    #[cfg(target_os = "linux")]
    if candidates.is_empty() {
        // Совсем без fontconfig и fontdb — хотя бы встроенный поиск по каталогам шрифтов.
        candidates.extend(fs_candidates(face, style));
    }
    let found = candidates.into_iter().find(|candidate| {
        FontVec::try_from_vec_and_index((*candidate.data).clone(), candidate.index)
            .map(|font| font_has_latin_and_cyrillic(&font))
            .unwrap_or(false)
    });
    if let Ok(mut map) = cache.lock() {
        map.insert(key, found.clone());
    }
    found
}

/// Запасной поиск файла шрифта по стандартным каталогам Linux (если fontconfig и fontdb недоступны).
#[cfg(target_os = "linux")]
fn fs_candidates(face: &str, style: u32) -> Vec<Resolved> {
    fn collect(dir: &std::path::Path, out: &mut Vec<PathBuf>, depth: u32) {
        if depth == 0 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect(&path, out, depth - 1);
            } else if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf")) {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    let mut dirs = vec![PathBuf::from("/usr/share/fonts"), PathBuf::from("/usr/local/share/fonts")];
    if let Ok(home) = std::env::var("HOME") {
        dirs.push(std::path::Path::new(&home).join(".local/share/fonts"));
        dirs.push(std::path::Path::new(&home).join(".fonts"));
    }
    for dir in dirs {
        collect(&dir, &mut files, 4);
    }
    let lower = face.to_ascii_lowercase();
    let stems: &[&str] = if lower.contains("mono") || lower.contains("console") || lower.contains("courier") || lower.contains("consolas") {
        &["DejaVuSansMono", "LiberationMono", "NotoSansMono", "FreeMono"]
    } else if lower.contains("times") || lower.contains("serif") || lower.contains("georgia") {
        &["LiberationSerif", "DejaVuSerif", "NotoSerif", "FreeSerif"]
    } else {
        &["LiberationSans", "DejaVuSans", "NotoSans", "FreeSans"]
    };
    let suffixes: &[&str] = match style & 3 {
        1 => &["-Bold", "Bold"],
        2 => &["-Italic", "Italic"],
        3 => &["-BoldItalic", "BoldItalic"],
        _ => &["-Regular", ""],
    };
    let mut out = Vec::new();
    for stem in stems {
        for suffix in suffixes {
            let wanted = format!("{stem}{suffix}");
            if let Some(path) = files.iter().find(|p| p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case(&wanted))) {
                if let Ok(data) = std::fs::read(path) {
                    out.push(Resolved { data: Arc::new(data), index: 0 });
                }
            }
        }
    }
    out
}

/// `Font::CreateFromTtf`: кегль — высота × 96/72 пикселей (GDI видит 96 точек на дюйм), растры — в
/// пикселях экрана (`raster_scale()`), метрики — обратно в единицы интерфейса.
pub(super) fn ttf(face: &str, height: f32, style: u32) -> Option<Font> {
    let k = super::raster_scale();
    // Каждое `Ui::new` (меню, HUD, заставка) просит одни и те же шрифты схемы; растеризация всех знаков
    // в атласы повторялась на каждый экран. Атласы лежат в памяти по ключу `mem:font/...`, поэтому готовый
    // `Font` можно вернуть копией.
    let cache_key = (face.to_string(), height.to_bits(), style, k.to_bits());
    static CACHE: OnceLock<Mutex<HashMap<(String, u32, u32, u32), Option<Font>>>> = OnceLock::new();
    if let Some(hit) = CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap_or_else(|e| e.into_inner()).get(&cache_key) {
        return hit.clone();
    }
    let page_prefix = format!("mem:font/{face}_{style}_{height}_x{k}");
    // Тёплый запуск: готовые атласы и метрики шрифтов — с диска (на эмуляторе растеризация Arial 16/14
    // занимает ~0,14 с). Ключ — версия формата, имя/кегль/начертание и масштаб растра.
    let mut hash = crate::render::fnv1a64(b"fmfont-v1");
    for part in [face.as_bytes(), &height.to_bits().to_le_bytes(), &style.to_le_bytes(), &k.to_bits().to_le_bytes()] {
        hash ^= crate::render::fnv1a64(part);
        hash = hash.rotate_left(13).wrapping_mul(0x0000_0100_0000_01b3);
    }
    let cache_path = super::font_cache_dir().map(|d| d.join(format!("font_{hash:016x}.bin")));
    if let Some(path) = &cache_path {
        if let Some(font) = load_font_cache(path, &page_prefix, k) {
            CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap_or_else(|e| e.into_inner()).insert(cache_key, Some(font.clone()));
            return Some(font);
        }
    }
    let render = || -> Option<(Font, Vec<Vec<u8>>)> {
    let y = height * k;
    let pixel = (96.0 * y * 0.013_888_889f32).round_ties_even().max(1.0);
    let resolved = resolve_font(face, style)?;
    let mut font = FontVec::try_from_vec_and_index((*resolved.data).clone(), resolved.index)
        .or_else(|_| FontVec::try_from_vec_and_index((*resolved.data).clone(), 0))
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
    let mut page_pixels: Vec<Vec<u8>> = Vec::new();
    let mut alpha = vec![0u8; (PAGE * PAGE) as usize];
    let (mut pen_x, mut pen_y, mut row_h) = (GUTTER, GUTTER, 0i32);
    let flush = |alpha: &mut Vec<u8>, pages: &mut Vec<PathBuf>, page_pixels: &mut Vec<Vec<u8>>| {
        if pages.is_empty() && alpha.iter().all(|&a| a == 0) {
            return;
        }
        let mut rgba = vec![255u8; (PAGE * PAGE) as usize * 4];
        for (i, &a) in alpha.iter().enumerate() {
            rgba[i * 4 + 3] = a;
        }
        let path = PathBuf::from(format!("{page_prefix}_{:02}", pages.len()));
        register_memory_texture(path.clone(), Texture::from_rgba(PAGE as u32, PAGE as u32, rgba.clone()));
        page_pixels.push(rgba);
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
            flush(&mut alpha, &mut pages, &mut page_pixels);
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
    flush(&mut alpha, &mut pages, &mut page_pixels);
    Some((Font { ttf: None, pages, glyphs, texels: k, bitmap: None, derived: false }, page_pixels))
    };
    let result = render();
    if let (Some((font, pages)), Some(path)) = (&result, &cache_path) {
        save_font_cache(path, font, pages);
    }
    let result = result.map(|(font, _)| font);
    CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap_or_else(|e| e.into_inner()).insert(cache_key, result.clone());
    result
}

const FONT_CACHE_MAGIC: &[u8; 8] = b"FMFONT01";

fn load_font_cache(path: &std::path::Path, page_prefix: &str, k: f32) -> Option<Font> {
    let bytes = std::fs::read(path).ok()?;
    let mut at = 0usize;
    let take = |at: &mut usize, n: usize| -> Option<&[u8]> {
        let end = at.checked_add(n)?;
        let part = bytes.get(*at..end)?;
        *at = end;
        Some(part)
    };
    if take(&mut at, 8)? != FONT_CACHE_MAGIC {
        return None;
    }
    let u32_at = |part: &[u8]| u32::from_le_bytes(part.try_into().ok().unwrap_or([0; 4]));
    let f32_at = |part: &[u8]| f32::from_le_bytes(part.try_into().ok().unwrap_or([0; 4]));
    let n = u32_at(take(&mut at, 4)?) as usize;
    if n > 4096 {
        return None;
    }
    let mut glyphs = HashMap::with_capacity(n);
    for _ in 0..n {
        let c = char::from_u32(u32_at(take(&mut at, 4)?))?;
        let a = f32_at(take(&mut at, 4)?);
        let b = f32_at(take(&mut at, 4)?);
        let cw = f32_at(take(&mut at, 4)?);
        let page = u32_at(take(&mut at, 4)?) as usize;
        let uv = [f32_at(take(&mut at, 4)?), f32_at(take(&mut at, 4)?), f32_at(take(&mut at, 4)?), f32_at(take(&mut at, 4)?)];
        let size = (f32_at(take(&mut at, 4)?), f32_at(take(&mut at, 4)?));
        glyphs.insert(c, Glyph { a, b, c: cw, page, uv, size });
    }
    let page_count = u32_at(take(&mut at, 4)?) as usize;
    if page_count > 64 {
        return None;
    }
    let expect = (PAGE as usize) * (PAGE as usize) * 4;
    let mut pages = Vec::with_capacity(page_count);
    for i in 0..page_count {
        let len = u32_at(take(&mut at, 4)?) as usize;
        if len != expect {
            return None;
        }
        let pixels = take(&mut at, len)?.to_vec();
        let path = PathBuf::from(format!("{page_prefix}_{i:02}"));
        register_memory_texture(path.clone(), Texture::from_rgba(PAGE as u32, PAGE as u32, pixels));
        pages.push(path);
    }
    if at != bytes.len() {
        return None;
    }
    Some(Font { ttf: None, pages, glyphs, texels: k, bitmap: None, derived: false })
}

fn save_font_cache(path: &std::path::Path, font: &Font, pages: &[Vec<u8>]) {
    let mut out = Vec::new();
    out.extend_from_slice(FONT_CACHE_MAGIC);
    let mut glyphs: Vec<(&char, &Glyph)> = font.glyphs.iter().collect();
    glyphs.sort_by_key(|(c, _)| **c as u32);
    out.extend_from_slice(&(glyphs.len() as u32).to_le_bytes());
    for (c, g) in glyphs {
        out.extend_from_slice(&(*c as u32).to_le_bytes());
        out.extend_from_slice(&g.a.to_le_bytes());
        out.extend_from_slice(&g.b.to_le_bytes());
        out.extend_from_slice(&g.c.to_le_bytes());
        out.extend_from_slice(&(g.page as u32).to_le_bytes());
        for v in g.uv {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&g.size.0.to_le_bytes());
        out.extend_from_slice(&g.size.1.to_le_bytes());
    }
    out.extend_from_slice(&(pages.len() as u32).to_le_bytes());
    for pixels in pages {
        out.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
        out.extend_from_slice(pixels);
    }
    let Some(dir) = path.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    if std::fs::write(&tmp, &out).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}
