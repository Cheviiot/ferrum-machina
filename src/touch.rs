//! Сенсорное управление (Android и тачскрины): касания в меню работают как мышь, в езде — экранные
//! органы управления. Состояния игры меняются штатными импульсами (`Impulses::set_impulse`), поэтому
//! сохраняются все механики оригинала (ручник, гул, переключение камеры, двери/кузов, карта, меню).
//!
//! Экранные кнопки рисуются белыми текстурами из памяти (`mem:touch/...`) и спрайтами интерфейса,
//! поэтому видят их только `Renderer::ui` и снимки (`--shot` с эмуляцией касаний).

use crate::input::Impulses;
use crate::ui::text;
use crate::ui::{Rect, Sprite};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/touch_assets.rs"));

/// Зарегистрированные спрайты из `assets/ui/touch/*.png` (имена без расширения). Пусто — рисуем
/// процедурные кружки-заглушки.
static ASSETS: OnceLock<HashSet<String>> = OnceLock::new();

fn asset_texture(name: &str) -> Option<PathBuf> {
    let loaded = ASSETS.get_or_init(|| {
        let mut set = HashSet::new();
        for &(name, bytes) in TOUCH_ASSETS {
            match image::load_from_memory_with_format(bytes, image::ImageFormat::Png) {
                Ok(image) => {
                    let rgba = image.to_rgba8();
                    let (w, h) = rgba.dimensions();
                    let texture = crate::formats::dds::Texture::from_rgba(w, h, rgba.into_raw());
                    let path = PathBuf::from(format!("mem:touch/{name}"));
                    crate::render::ui::register_memory_texture(path, texture);
                    set.insert(name.to_string());
                }
                Err(error) => eprintln!("touch: {name}.png: {error}"),
            }
        }
        set
    });
    loaded.contains(name).then(|| PathBuf::from(format!("mem:touch/{name}")))
}

fn textured(sprites: &mut Vec<Sprite>, texture: PathBuf, center: (f32, f32), radius: f32, color: u32) {
    sprites.push(Sprite {
        texture: Some(texture),
        rect: Rect::new(center.0 - radius, center.1 - radius, radius * 2.0, radius * 2.0),
        uv: [0.0, 0.0, 1.0, 1.0],
        color,
        quad: None,
    });
}

pub const DISC_TEXTURE: &str = "mem:touch/disc";
pub const RING_TEXTURE: &str = "mem:touch/ring";

/// Кнопки экранного управления. Удерживаемые — `Fire`, `Horn`, `Handbrake`; остальные срабатывают разово.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Fire,
    Horn,
    Handbrake,
    Camera,
    Inventory,
    Map,
    Menu,
}

impl Button {
    pub const ALL: [Button; 7] = [Button::Fire, Button::Horn, Button::Handbrake, Button::Camera, Button::Inventory, Button::Map, Button::Menu];

    /// Имя спрайта в `assets/ui/touch/` (без расширения) и его активного варианта.
    pub fn sprite(self) -> &'static str {
        match self {
            Button::Fire => "btn_fire",
            Button::Horn => "btn_horn",
            Button::Handbrake => "btn_handbrake",
            Button::Camera => "btn_camera",
            Button::Inventory => "btn_inventory",
            Button::Map => "btn_map",
            Button::Menu => "btn_menu",
        }
    }

    pub fn impulse(self) -> &'static str {
        match self {
            Button::Fire => "IM_CAR_FIRE_ALL",
            Button::Horn => "IM_CAR_HORN",
            Button::Handbrake => "IM_CAR_HAND_BREAK",
            Button::Camera => "IM_CAR_SWITCHCAMERA",
            Button::Inventory => "IM_UI_INVENTORY",
            Button::Map => "IM_UI_MAP",
            Button::Menu => "IM_MODE_GAME_MENU",
        }
    }

    pub fn held(self) -> bool {
        matches!(self, Button::Fire | Button::Horn | Button::Handbrake)
    }

    pub fn label(self) -> &'static str {
        match self {
            Button::Fire => "ОГОНЬ",
            Button::Horn => "ГУДОК",
            Button::Handbrake => "РУЧНИК",
            Button::Camera => "КАМЕРА",
            Button::Inventory => "КУЗОВ",
            Button::Map => "КАРТА",
            Button::Menu => "МЕНЮ",
        }
    }
}

/// Экранные координаты органов управления в пространстве интерфейса (`ui::layout::space()`).
pub struct Layout {
    pub space: (f32, f32),
    pub stick_center: (f32, f32),
    pub stick_radius: f32,
    pub buttons: Vec<(Button, (f32, f32), f32)>,
}

impl Layout {
    pub fn new(w: f32, h: f32) -> Self {
        let w = w.max(1.0);
        let h = h.max(1.0);
        Self {
            space: (w, h),
            // Стик слева внизу; справа — огонь, гудок, ручник и камера; сверху справа — служебные кнопки.
            stick_center: (w * 0.13, h * 0.70),
            stick_radius: h * 0.085,
            buttons: vec![
                (Button::Fire, (w * 0.87, h * 0.72), h * 0.075),
                (Button::Horn, (w * 0.75, h * 0.79), h * 0.048),
                (Button::Handbrake, (w * 0.75, h * 0.64), h * 0.048),
                (Button::Camera, (w * 0.63, h * 0.72), h * 0.048),
                // Служебные кнопки — столбцом слева под миникартой: справа сверху их перекрывал спидометр HUD.
                (Button::Inventory, (w * 0.065, h * 0.225), h * 0.040),
                (Button::Map, (w * 0.065, h * 0.315), h * 0.040),
                (Button::Menu, (w * 0.065, h * 0.405), h * 0.040),
            ],
        }
    }

    pub fn stick_hit(&self, p: (f32, f32)) -> bool {
        dist2(p, self.stick_center) <= (self.stick_radius * 1.7).powi(2)
    }

    pub fn button_at(&self, p: (f32, f32)) -> Option<Button> {
        self.buttons.iter().find(|(_, c, r)| dist2(p, *c) <= (r * 1.25).powi(2)).map(|(b, _, _)| *b)
    }
}

fn dist2(a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (a.0 - b.0, a.1 - b.1);
    dx * dx + dy * dy
}

/// Состояние касаний и экранных органов управления.
pub struct Touch {
    /// Касание уже было (или это Android) — экранные кнопки показываются в езде.
    pub used: bool,
    /// Активное касание интерфейса (меню, окно, сообщение): работает как мышь.
    pub ui_touch: Option<u64>,
    pub stick_id: Option<u64>,
    pub stick_origin: (f32, f32),
    /// Нормализованное отклонение стика: x — руль, y — газ/тормоз (вверх экрана — газ).
    pub stick_vec: (f32, f32),
    /// Активные касания кнопок: номер касания и кнопка.
    pub buttons: Vec<(u64, Button)>,
    /// Момент касания в катсцене: короткое — следующая реплика, долгое — пропуск катсцены.
    pub cine_down: Option<std::time::Instant>,
    /// Какие удерживаемые импульсы сейчас нажаты нашими кнопками/стиком.
    held: Vec<&'static str>,
    last_space: (f32, f32),
    font: Option<text::Font>,
}

impl Default for Touch {
    fn default() -> Self {
        Self::new()
    }
}

impl Touch {
    pub fn new() -> Self {
        Self {
            used: cfg!(target_os = "android"),
            ui_touch: None,
            stick_id: None,
            stick_origin: (0.0, 0.0),
            stick_vec: (0.0, 0.0),
            buttons: Vec::new(),
            cine_down: None,
            held: Vec::new(),
            last_space: (0.0, 0.0),
            font: None,
        }
    }

    /// Есть ли активные элементы управления ездой (стик или кнопки).
    pub fn controls_active(&self) -> bool {
        self.stick_id.is_some() || !self.buttons.is_empty() || !self.held.is_empty()
    }

    /// Сбросить локальное состояние органов управления (при открытии модального окна, меню, катсцены).
    /// Сами импульсы сбрасывает вызывающий (`Impulses::reset_all` или `cancel_into`).
    pub fn cancel_controls(&mut self) {
        self.stick_id = None;
        self.stick_vec = (0.0, 0.0);
        self.buttons.clear();
        self.held.clear();
    }

    /// Снять удерживаемые импульсы без разбора очереди событий (безопасно внутри заимствования состояния).
    pub fn cancel_into(&mut self, imp: &mut Impulses, mode: usize) -> bool {
        let had = self.controls_active();
        for name in self.held.drain(..) {
            imp.set_impulse(name, false, mode);
        }
        self.stick_id = None;
        self.stick_vec = (0.0, 0.0);
        self.buttons.clear();
        had
    }

    /// Обновить вектор стика по положению пальца в координатах интерфейса.
    pub fn update_stick(&mut self, p: (f32, f32), radius: f32) {
        let (dx, dy) = (p.0 - self.stick_origin.0, p.1 - self.stick_origin.1);
        let len = (dx * dx + dy * dy).sqrt();
        let (nx, ny) = if len > radius && len > 0.0 { (dx / len, dy / len) } else if radius > 0.0 { (dx / radius, dy / radius) } else { (0.0, 0.0) };
        self.stick_vec = (nx.clamp(-1.0, 1.0), ny.clamp(-1.0, 1.0));
    }

    /// Набор удерживаемых импульсов по текущему состоянию: стик (газ/тормоз/руль) и удерживаемые кнопки.
    fn wanted(&self) -> Vec<&'static str> {
        let mut want = Vec::new();
        let (x, y) = self.stick_vec;
        if y < -0.28 {
            want.push("IM_CAR_ACC");
        }
        if y > 0.28 {
            want.push("IM_CAR_BREAK");
        }
        if x < -0.28 {
            want.push("IM_CAR_LEFT");
        }
        if x > 0.28 {
            want.push("IM_CAR_RIGHT");
        }
        for &(_, button) in &self.buttons {
            if button.held() {
                want.push(button.impulse());
            }
        }
        want
    }

    /// Применить удерживаемые импульсы к `Impulses`; `true` — были смены (нужен `dispatch_impulses`).
    pub fn apply(&mut self, imp: &mut Impulses, mode: usize) -> bool {
        let want = self.wanted();
        if want == self.held {
            return false;
        }
        for name in &self.held {
            if !want.contains(name) {
                imp.set_impulse(name, false, mode);
            }
        }
        for name in &want {
            if !self.held.contains(name) {
                imp.set_impulse(name, true, mode);
            }
        }
        self.held = want;
        true
    }

    /// Разовое нажатие кнопки: импульс true → разбор событий → false. Возвращает `true`, если кнопка была
    /// удерживаемой или требовала разбора (вызывающий сам решает, когда звать `dispatch_impulses`).
    pub fn tap_impulse(button: Button) -> Option<&'static str> {
        (!button.held()).then(|| button.impulse())
    }

    /// Создать текстуры круга и кольца в памяти (один раз на процесс).
    pub fn ensure_textures() {
        static ONCE: OnceLock<()> = OnceLock::new();
        let _ = ONCE.get_or_init(|| {
            const N: usize = 96;
            let mut disc = vec![255u8; N * N * 4];
            let mut ring = vec![255u8; N * N * 4];
            let r = N as f32 * 0.5;
            for y in 0..N {
                for x in 0..N {
                    let d = (((x as f32 + 0.5 - r).powi(2) + (y as f32 + 0.5 - r).powi(2)).sqrt()) / r;
                    let edge = |d: f32, inner: f32| ((1.0 - d) * r).clamp(0.0, 1.0).min(((d - inner) * r).clamp(0.0, 1.0));
                    let i = (y * N + x) * 4;
                    disc[i + 3] = (edge(d, 0.0) * 255.0).round() as u8;
                    // Кольцо: внешний радиус 0.95, внутренний 0.72.
                    let outer = ((0.95 - d) * r).clamp(0.0, 1.0);
                    let inner = ((d - 0.72) * r).clamp(0.0, 1.0);
                    ring[i + 3] = (outer.min(inner) * 255.0).round() as u8;
                }
            }
            let tex = crate::formats::dds::Texture::from_rgba(N as u32, N as u32, disc);
            crate::render::ui::register_memory_texture(PathBuf::from(DISC_TEXTURE), tex);
            let tex = crate::formats::dds::Texture::from_rgba(N as u32, N as u32, ring);
            crate::render::ui::register_memory_texture(PathBuf::from(RING_TEXTURE), tex);
        });
    }

    fn font(&mut self, space: (f32, f32)) -> Option<&text::Font> {
        if self.last_space != space {
            self.last_space = space;
            let size = (space.1 / 1080.0 * 12.5).max(7.5);
            self.font = text::system_font("Arial", size, 1).or_else(|| text::system_font("Tahoma", size, 1));
        }
        self.font.as_ref()
    }

    fn circle(sprites: &mut Vec<Sprite>, texture: &str, center: (f32, f32), radius: f32, color: u32) {
        sprites.push(Sprite {
            texture: Some(PathBuf::from(texture)),
            rect: Rect::new(center.0 - radius, center.1 - radius, radius * 2.0, radius * 2.0),
            uv: [0.0, 0.0, 1.0, 1.0],
            color,
            quad: None,
        });
    }

    fn label(font: Option<&text::Font>, sprites: &mut Vec<Sprite>, space: (f32, f32), center: (f32, f32), text: &str, color: u32) {
        let Some(font) = font else { return };
        let lh = text::line_height(font);
        let line = text::Line { x: center.0, y: center.1 - lh * 0.5, text: text.to_string(), color };
        let clip = Rect::new(0.0, 0.0, space.0, space.1);
        text::draw_line(font, &line, text::TF_CENTER, &clip, sprites);
    }

    /// Нарисовать экранные органы управления поверх интерфейса.
    pub fn draw(&mut self, sprites: &mut Vec<Sprite>, space: (f32, f32)) {
        Self::ensure_textures();
        let layout = Layout::new(space.0, space.1);
        // Шрифт подписей зависит от space; берём после ensure_textures.
        let font = self.font(space).cloned();
        let font = font.as_ref();

        // Стик: основание и ручка в отклонённом положении. Со спрайтами — PNG из assets/ui/touch,
        // без них — процедурные круги.
        let (cx, cy) = layout.stick_center;
        let r = layout.stick_radius;
        let knob = (cx + self.stick_vec.0 * r * 0.85, cy + self.stick_vec.1 * r * 0.85);
        let active = self.stick_id.is_some();
        if let Some(base) = asset_texture("stick_base") {
            textured(sprites, base, (cx, cy), r * 1.42, 0xFFFFFFFF);
            let knob_tex = if active { asset_texture("stick_knob_active") } else { None }.or_else(|| asset_texture("stick_knob"));
            if let Some(knob_tex) = knob_tex {
                textured(sprites, knob_tex, knob, r * 0.62, 0xFFFFFFFF);
            }
        } else {
            Self::circle(sprites, DISC_TEXTURE, (cx, cy), r * 1.25, 0x55202020);
            Self::circle(sprites, RING_TEXTURE, (cx, cy), r * 1.25, 0x66FFFFFF);
            Self::circle(sprites, DISC_TEXTURE, knob, r * 0.55, if active { 0xE6FFFFFF } else { 0x99FFFFFF });
        }

        // Кнопки.
        for &(button, center, radius) in &layout.buttons {
            let pressed = self.buttons.iter().any(|&(_, b)| b == button);
            let sprite = button.sprite();
            let tex = if pressed { asset_texture(&format!("{sprite}_active")) } else { None }.or_else(|| asset_texture(sprite));
            if let Some(tex) = tex {
                textured(sprites, tex, center, radius * 1.12, 0xFFFFFFFF);
            } else {
                Self::circle(sprites, DISC_TEXTURE, center, radius, if pressed { 0xCC4A90D9 } else { 0x99202020 });
                Self::circle(sprites, RING_TEXTURE, center, radius, if pressed { 0xFFFFFFFF } else { 0x88FFFFFF });
                Self::label(font, sprites, space, center, button.label(), if pressed { 0xFFFFFFFF } else { 0xE6FFFFFF });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_hits_controls() {
        let l = Layout::new(1920.0, 1080.0);
        assert!(l.stick_hit(l.stick_center));
        assert_eq!(l.button_at(l.buttons[0].1), Some(Button::Fire));
        assert_eq!(l.button_at((960.0, 300.0)), None);
    }

    #[test]
    fn stick_wanted_impulses() {
        let mut t = Touch::new();
        t.stick_vec = (0.0, -0.6);
        assert_eq!(t.wanted(), vec!["IM_CAR_ACC"]);
        t.stick_vec = (0.7, 0.5);
        assert_eq!(t.wanted(), vec!["IM_CAR_BREAK", "IM_CAR_RIGHT"]);
        t.stick_vec = (0.0, 0.0);
        assert!(t.wanted().is_empty());
    }
}
