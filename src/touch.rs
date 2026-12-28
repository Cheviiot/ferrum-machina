//! Сенсорное управление (Android и тачскрины): касания в меню работают как мышь, в езде — экранные
//! органы управления. Состояния игры меняются штатными импульсами (`Impulses::set_impulse`), поэтому
//! сохраняются все механики оригинала (ручник, гул, переключение камеры, двери/кузов, карта, меню).
//!
//! Экранные кнопки рисуются спрайтами из памяти (`mem:touch/...`, PNG из `assets/ui/touch/` — в стиле
//! атласов HUD: круглые как приборы, квадратные плиты верхнего бара), поэтому видят их только `Renderer::ui`
//! и снимки (`--shot` с эмуляцией касаний).

use crate::input::Impulses;
use crate::ui::text;
use crate::ui::{Rect, Sprite};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/touch_assets.rs"));

/// Зарегистрированные спрайты из `assets/ui/touch/*.png` (имя → удалось ли декодировать). Декодируем лениво,
/// только запрошенные в кадре: активные варианты и неиспользуемые спрайты не тратят CPU/память зря.
/// `None`/ошибка — рисуем процедурный кружок-заглушку.
fn asset_texture(name: &str) -> Option<PathBuf> {
    static CACHE: OnceLock<std::sync::Mutex<HashMap<String, bool>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    {
        let map = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&ok) = map.get(name) {
            return ok.then(|| PathBuf::from(format!("mem:touch/{name}")));
        }
    }
    let ok = match TOUCH_ASSETS.iter().find(|(n, _)| *n == name) {
        Some((_, bytes)) => match image::load_from_memory_with_format(bytes, image::ImageFormat::Png) {
            Ok(image) => {
                let rgba = image.to_rgba8();
                let (w, h) = rgba.dimensions();
                let texture = crate::formats::dds::Texture::from_rgba(w, h, rgba.into_raw());
                crate::render::ui::register_memory_texture(PathBuf::from(format!("mem:touch/{name}")), texture);
                true
            }
            Err(error) => {
                eprintln!("touch: {name}.png: {error}");
                false
            }
        },
        None => false,
    };
    cache.lock().unwrap_or_else(|e| e.into_inner()).insert(name.to_string(), ok);
    ok.then(|| PathBuf::from(format!("mem:touch/{name}")))
}

/// Перевод пикселей касания-обзора в «отсчёты мыши» (как `DeviceEvent::MouseMotion`): при чувствительности
/// по умолчанию (0,5) свайп ~500 px поворачивает камеру примерно на 65° (`500 × 1,5 × 0,5 × 0,172 ≈ 64,5°`).
pub const LOOK_GAIN: f32 = 1.5;

/// Управление стиком (решение пользователя 27.12.2026: стик был слишком чувствительным — порог 0,28 сразу
/// давал полный газ/руль). Теперь газ и руль аналоговые: мёртвая зона, кривая (степень) и лёгкое сглаживание.
pub const STICK_DEADZONE: f32 = 0.12;
pub const STEER_EXPO: f32 = 1.6;
pub const THROTTLE_EXPO: f32 = 1.25;
const STEER_TAU: f32 = 0.045;
const THROTTLE_TAU: f32 = 0.06;

/// Значение оси стика в -1…1: мёртвая зона, затем кривая `t^expo` (меньше отклик у центра, полный — у края).
fn stick_axis(v: f32, expo: f32) -> f32 {
    let mag = v.abs();
    if mag <= STICK_DEADZONE {
        return 0.0;
    }
    let t = ((mag - STICK_DEADZONE) / (1.0 - STICK_DEADZONE)).clamp(0.0, 1.0);
    t.powf(expo).copysign(v)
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

    /// Служебная кнопка — квадратная плита (`*_sq.png`) для ряда в верхнем баре HUD; остальные — круглые
    /// приборы, как спидометр/миникарта.
    pub fn square(self) -> bool {
        matches!(self, Button::Inventory | Button::Map | Button::Menu)
    }

    /// Имя спрайта в `assets/ui/touch/` (без расширения) и его активного варианта.
    pub fn sprite(self) -> &'static str {
        match self {
            Button::Fire => "btn_fire",
            Button::Horn => "btn_horn",
            Button::Handbrake => "btn_handbrake",
            Button::Camera => "btn_camera",
            Button::Inventory => "btn_inventory_sq",
            Button::Map => "btn_map_sq",
            Button::Menu => "btn_menu_sq",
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

/// Раскладка экранных органов управления. Считается в виртуальном пространстве с пропорциями экрана
/// (высота 1080, ширина 1080×aspect): так круги остаются круглыми при любом растяжении интерфейса
/// (`ui_width`×`ui_height` оригинала 4:3 растягивается на 16:9 экран). Перед отрисовкой координаты
/// переводятся в пространство интерфейса (`ui::layout::space()`).
pub struct Layout {
    pub width: f32,
    pub height: f32,
    ui_scale: (f32, f32),
    pub stick_center: (f32, f32),
    pub stick_radius: f32,
    pub buttons: Vec<(Button, (f32, f32), f32)>,
}

impl Layout {
    pub fn new(space: (f32, f32), screen: (f32, f32)) -> Self {
        let aspect = (screen.0.max(1.0) / screen.1.max(1.0)).clamp(0.5, 4.0);
        let height = 1080.0f32;
        let width = height * aspect;
        let ui_scale = (space.0 / width, space.1 / height);
        // Стик — слева внизу.
        let stick_center = (width * 0.125, height * 0.735);
        let stick_radius = height * 0.082;
        // ОГОНЬ — крупная кнопка справа внизу; КАМЕРА/РУЧНИК/ГУДОК — ровной дугой вокруг неё (сверху-слева).
        let fire_center = (width - height * 0.155, height * 0.72);
        let fire_radius = height * 0.084;
        let arc = height * 0.215;
        let small = height * 0.054;
        let mut buttons = Vec::new();
        // Служебные — квадратные плиты плотным рядком в правом крыле верхнего бара (между центральной
        // панелью и спидометром), почти под самой верхней кромкой: продолжают HUD, а не висят отдельно.
        // Ширина ряда — доля ширины экрана, поэтому на 16:9 и на вытянутых 20:9 плиты одинаково вписываются
        // в свободное крыло бара; зазор между плитами — доли процента ширины (ушки почти смыкаются).
        let utility = width * 0.0178;
        for (i, button) in [Button::Inventory, Button::Map, Button::Menu].into_iter().enumerate() {
            buttons.push((button, (width * (0.79 + 0.04 * i as f32), height * 0.055), utility));
        }
        for (button, deg) in [(Button::Camera, 183.0f32), (Button::Handbrake, 222.0), (Button::Horn, 261.0)] {
            let a = deg.to_radians();
            buttons.push((button, (fire_center.0 + arc * a.cos(), fire_center.1 + arc * a.sin()), small));
        }
        buttons.push((Button::Fire, fire_center, fire_radius));
        Self { width, height, ui_scale, stick_center, stick_radius, buttons }
    }

    /// Виртуальная точка → пространство интерфейса.
    pub fn to_ui(&self, p: (f32, f32)) -> (f32, f32) {
        (p.0 * self.ui_scale.0, p.1 * self.ui_scale.1)
    }

    /// Прямоугольник спрайта в пространстве интерфейса: виртуальный центр и полуразмер (радиус).
    pub fn rect_ui(&self, center: (f32, f32), radius: f32) -> Rect {
        let (cx, cy) = self.to_ui(center);
        let (rx, ry) = (radius * self.ui_scale.0, radius * self.ui_scale.1);
        Rect::new(cx - rx, cy - ry, rx * 2.0, ry * 2.0)
    }

    pub fn stick_hit(&self, p: (f32, f32)) -> bool {
        dist2(p, self.stick_center) <= (self.stick_radius * 1.7).powi(2)
    }

    pub fn button_at(&self, p: (f32, f32)) -> Option<Button> {
        self.buttons
            .iter()
            .find(|(b, c, r)| {
                if b.square() {
                    // Квадратная плита: попадание по её квадрату (ушки ряда не перекрывают соседнюю кнопку).
                    let half = r * 1.12;
                    (p.0 - c.0).abs() <= half && (p.1 - c.1).abs() <= half
                } else {
                    dist2(p, *c) <= (r * 1.3).powi(2)
                }
            })
            .map(|(b, _, _)| *b)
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
    /// Сглаженные аналоговые педали и руль для физики (-1…1): газ вверх, тормоз/назад вниз, руль вправо +.
    pub drive_throttle: f32,
    pub drive_steer: f32,
    /// Активные касания кнопок: номер касания и кнопка.
    pub buttons: Vec<(u64, Button)>,
    /// Момент касания в катсцене: короткое — следующая реплика, долгое — пропуск катсцены.
    pub cine_down: Option<std::time::Instant>,
    /// Касание-обзор камеры (перетаскивание по свободному месту экрана): номер касания и прошлая точка в пикселях окна.
    pub camera_id: Option<u64>,
    pub camera_last: (f32, f32),
    /// Палец на кнопке ОГОНЬ: пока держит, ведение пальца поворачивает камеру/прицел (два пальца на экране:
    /// второй на стике). Номер касания и прошлая точка в пикселях окна.
    pub aim_touch: Option<(u64, (f32, f32))>,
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
            drive_throttle: 0.0,
            drive_steer: 0.0,
            buttons: Vec::new(),
            cine_down: None,
            camera_id: None,
            camera_last: (0.0, 0.0),
            aim_touch: None,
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
        self.drive_throttle = 0.0;
        self.drive_steer = 0.0;
        self.buttons.clear();
        self.held.clear();
        self.camera_id = None;
        self.aim_touch = None;
    }

    /// Снять удерживаемые импульсы без разбора очереди событий (безопасно внутри заимствования состояния).
    pub fn cancel_into(&mut self, imp: &mut Impulses, mode: usize) -> bool {
        let had = self.controls_active();
        for name in self.held.drain(..) {
            imp.set_impulse(name, false, mode);
        }
        self.stick_id = None;
        self.stick_vec = (0.0, 0.0);
        self.drive_throttle = 0.0;
        self.drive_steer = 0.0;
        self.buttons.clear();
        self.camera_id = None;
        self.aim_touch = None;
        had
    }

    /// Обновить вектор стика по положению пальца в координатах интерфейса.
    pub fn update_stick(&mut self, p: (f32, f32), radius: f32) {
        let (dx, dy) = (p.0 - self.stick_origin.0, p.1 - self.stick_origin.1);
        let len = (dx * dx + dy * dy).sqrt();
        let (nx, ny) = if len > radius && len > 0.0 { (dx / len, dy / len) } else if radius > 0.0 { (dx / radius, dy / radius) } else { (0.0, 0.0) };
        self.stick_vec = (nx.clamp(-1.0, 1.0), ny.clamp(-1.0, 1.0));
    }

    /// Аналоговые педали и руль для физики по положению стика (`physics::Input.throttle/steer`):
    /// пропорционально отклонению, с мёртвой зоной и кривой; сглаживаются по времени кадра. При отпущенном
    /// стике плавно возвращаются к нулю. `dt` — время кадра (с).
    pub fn drive_axes(&mut self, dt: f32) -> (f32, f32) {
        let (x, y) = if self.stick_id.is_some() { self.stick_vec } else { (0.0, 0.0) };
        let target_steer = stick_axis(x, STEER_EXPO);
        let target_throttle = stick_axis(-y, THROTTLE_EXPO);
        let dt = dt.clamp(0.0, 0.1);
        let k_steer = 1.0 - (-dt / STEER_TAU).exp();
        let k_throttle = 1.0 - (-dt / THROTTLE_TAU).exp();
        self.drive_steer += (target_steer - self.drive_steer) * k_steer;
        self.drive_throttle += (target_throttle - self.drive_throttle) * k_throttle;
        // Доводим хвост сглаживания до нуля, чтобы отпущенный стик не оставлял микро-газ/руль.
        if self.drive_steer.abs() < 0.003 {
            self.drive_steer = 0.0;
        }
        if self.drive_throttle.abs() < 0.003 {
            self.drive_throttle = 0.0;
        }
        (self.drive_throttle, self.drive_steer)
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
    /// КАМЕРА сюда не входит: она переключает режим камеры напрямую (`Drive::cycle_camera`) в обход
    /// `g_switchCameraAllow` (у оригинала в `config.cfg` он `false`, и импульс ничего не делал).
    pub fn tap_impulse(button: Button) -> Option<&'static str> {
        (!button.held() && button != Button::Camera).then(|| button.impulse())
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

    fn font(&mut self, screen: (f32, f32)) -> Option<&text::Font> {
        if self.last_space != screen {
            self.last_space = screen;
            let size = (screen.1 / 1080.0 * 12.5).max(7.5);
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

    /// Нарисовать экранные органы управления поверх интерфейса. `space` — пространство интерфейса
    /// (`ui::layout::space()`), `screen` — размер окна в пикселях.
    pub fn draw(&mut self, sprites: &mut Vec<Sprite>, space: (f32, f32), screen: (f32, f32)) {
        Self::ensure_textures();
        let layout = Layout::new(space, screen);
        // Шрифт подписей (только для запасных процедурных кружков) — по высоте экрана.
        let font = self.font(screen).cloned();
        let font = font.as_ref();
        let push = |sprites: &mut Vec<Sprite>, texture: PathBuf, center: (f32, f32), radius: f32, color: u32| {
            sprites.push(Sprite { texture: Some(texture), rect: layout.rect_ui(center, radius), uv: [0.0, 0.0, 1.0, 1.0], color, quad: None });
        };

        // Стик: основание и ручка в отклонённом положении. Со спрайтами — PNG из assets/ui/touch,
        // без них — процедурные круги.
        let (cx, cy) = layout.stick_center;
        let r = layout.stick_radius;
        let knob = (cx + self.stick_vec.0 * r * 0.85, cy + self.stick_vec.1 * r * 0.85);
        let active = self.stick_id.is_some();
        if let Some(base) = asset_texture("stick_base") {
            push(sprites, base, (cx, cy), r * 1.42, 0xFFFFFFFF);
            let knob_tex = if active { asset_texture("stick_knob_active") } else { None }.or_else(|| asset_texture("stick_knob"));
            if let Some(knob_tex) = knob_tex {
                push(sprites, knob_tex, knob, r * 0.62, 0xFFFFFFFF);
            }
        } else {
            push(sprites, PathBuf::from(DISC_TEXTURE), (cx, cy), r * 1.25, 0x55202020);
            push(sprites, PathBuf::from(RING_TEXTURE), (cx, cy), r * 1.25, 0x66FFFFFF);
            push(sprites, PathBuf::from(DISC_TEXTURE), knob, r * 0.55, if active { 0xE6FFFFFF } else { 0x99FFFFFF });
        }

        // Кнопки.
        for &(button, center, radius) in &layout.buttons {
            let pressed = self.buttons.iter().any(|&(_, b)| b == button);
            let sprite = button.sprite();
            let tex = if pressed { asset_texture(&format!("{sprite}_active")) } else { None }.or_else(|| asset_texture(sprite));
            if let Some(tex) = tex {
                push(sprites, tex, center, radius * 1.12, 0xFFFFFFFF);
            } else {
                push(sprites, PathBuf::from(DISC_TEXTURE), center, radius, if pressed { 0xCC4A90D9 } else { 0x99202020 });
                push(sprites, PathBuf::from(RING_TEXTURE), center, radius, if pressed { 0xFFFFFFFF } else { 0x88FFFFFF });
                let ui_center = layout.to_ui(center);
                Self::label(font, sprites, space, ui_center, button.label(), if pressed { 0xFFFFFFFF } else { 0xE6FFFFFF });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_gain_is_comfortable() {
        // Свайп 500 px при чувствительности профиля по умолчанию (0,5) — около 65° поворота камеры.
        let deg = 500.0 * LOOK_GAIN * 0.5 * crate::drive::MOUSE_SENSITIVITY;
        assert!((55.0..75.0).contains(&deg), "{deg}");
    }

    #[test]
    fn layout_hits_controls() {
        // 16:9 экран и растянутый 4:3-пространство интерфейса (как в оригинале HTA): круги остаются круглыми.
        let l = Layout::new((1024.0, 768.0), (1920.0, 1080.0));
        assert!((l.width - 1920.0).abs() < 1e-3);
        assert!(l.stick_hit(l.stick_center));
        let fire = l.buttons.iter().find(|(b, _, _)| *b == Button::Fire).expect("огонь").1;
        assert_eq!(l.button_at(fire), Some(Button::Fire));
        assert_eq!(l.button_at((960.0, 300.0)), None);
        // Квадратный спрайт в виртуальных единицах остаётся квадратом в пикселях экрана:
        // ширина/высота прямоугольника в пространстве интерфейса соотносятся как 1024/768.
        let rect = l.rect_ui((960.0, 540.0), 100.0);
        let screen_w = rect.w * 1920.0 / 1024.0;
        let screen_h = rect.h * 1080.0 / 768.0;
        assert!((screen_w - screen_h).abs() < 1e-2, "{screen_w} vs {screen_h}");
        // Кнопки не перекрывают друг друга и стик.
        for (i, (b, c, r)) in l.buttons.iter().enumerate() {
            assert!(dist2(*c, l.stick_center).sqrt() > r + l.stick_radius * 1.2, "кнопка {b:?} задевает стик");
            for (b2, c2, r2) in l.buttons.iter().skip(i + 1) {
                assert!(dist2(*c, *c2).sqrt() > r * 1.12 + r2 * 1.12, "кнопки {b:?} и {b2:?} перекрываются");
            }
            assert!(c.0 - r * 1.12 >= 0.0 && c.0 + r * 1.12 <= l.width && c.1 - r * 1.12 >= 0.0 && c.1 + r * 1.12 <= l.height, "кнопка {b:?} за краем экрана");
        }
    }

    #[test]
    fn utility_buttons_are_square_plates_in_top_bar() {
        for (space, screen) in [((1024.0, 768.0), (1920.0, 1080.0)), ((1920.0, 1080.0), (2772.0, 1280.0))] {
            let l = Layout::new(space, screen);
            let mut xs = Vec::new();
            for b in [Button::Inventory, Button::Map, Button::Menu] {
                assert!(b.square() && b.sprite().ends_with("_sq"));
                let &(_, c, r) = l.buttons.iter().find(|(btn, _, _)| *btn == b).unwrap();
                // Плиты почти у верхней кромки, в правой части верхнего бара (перед спидометром), плотным рядом.
                assert!(c.1 < l.height * 0.12 && c.0 > l.width * 0.72 && c.0 < l.width * 0.95, "{b:?}: {c:?}");
                assert!(c.1 - r * 1.12 >= 0.0, "{b:?} обрезана сверху: {c:?}");
                let half = r * 1.12;
                assert_eq!(l.button_at((c.0 - half + 1.0, c.1 + half - 1.0)), Some(b));
                // Ниже/выше квадрата плиты попадания нет (ушко ряда не расширяет цель далеко за плиту).
                assert_eq!(l.button_at((c.0, c.1 + half + 2.0)), None);
                xs.push(c.0);
            }
            assert!(xs.windows(2).all(|w| w[0] < w[1] && w[1] - w[0] <= l.width * 0.041), "не плотный ряд: {xs:?}");
        }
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

    #[test]
    fn stick_axis_deadzone_and_curve() {
        assert_eq!(stick_axis(0.0, STEER_EXPO), 0.0);
        assert_eq!(stick_axis(STICK_DEADZONE, STEER_EXPO), 0.0);
        assert_eq!(stick_axis(-STICK_DEADZONE, STEER_EXPO), 0.0);
        assert_eq!(stick_axis(1.0, STEER_EXPO), 1.0);
        assert_eq!(stick_axis(-1.0, STEER_EXPO), -1.0);
        // Кривая: середина хода заметно слабее половины полного отклонения, знак сохраняется.
        let half = stick_axis(0.5, STEER_EXPO);
        assert!(half > 0.2 && half < 0.45, "{half}");
        assert_eq!(stick_axis(-0.5, STEER_EXPO), -half);
        // Без прежнего порога 0,28: уже 0,3 хода — малый, но не полный отклик.
        let small = stick_axis(0.3, STEER_EXPO);
        assert!(small > 0.0 && small < 0.15, "{small}");
        assert!(stick_axis(0.4, STEER_EXPO) > small);
    }

    #[test]
    fn stick_drive_axes_analog_and_centers() {
        let mut t = Touch::new();
        t.stick_id = Some(1);
        t.stick_origin = (0.0, 0.0);
        let r = 102.0;
        // Полный газ вверх: отклик нарастает сглаженно и доходит почти до 1.
        t.update_stick((0.0, -r), r);
        let (first, steer) = t.drive_axes(1.0 / 60.0);
        assert!(first > 0.05 && first < 0.6, "резкий старт газа: {first}");
        assert_eq!(steer, 0.0);
        for _ in 0..120 {
            t.drive_axes(1.0 / 60.0);
        }
        assert!((t.drive_throttle - 1.0).abs() < 0.01, "{}", t.drive_throttle);
        // Половина вправо — руль пропорционально неполный, газ в ноль.
        t.update_stick((r * 0.5, 0.0), r);
        for _ in 0..120 {
            t.drive_axes(1.0 / 60.0);
        }
        assert!(t.drive_steer > 0.2 && t.drive_steer < 0.45, "{}", t.drive_steer);
        assert_eq!(t.drive_throttle, 0.0);
        // В мёртвой зоне — ровно ноль.
        t.update_stick((r * 0.05, r * 0.05), r);
        for _ in 0..120 {
            t.drive_axes(1.0 / 60.0);
        }
        assert_eq!((t.drive_throttle, t.drive_steer), (0.0, 0.0));
        // Отпустили стик — плавно в ноль.
        t.update_stick((0.0, -r), r);
        for _ in 0..120 {
            t.drive_axes(1.0 / 60.0);
        }
        assert!(t.drive_throttle > 0.9);
        t.stick_id = None;
        t.stick_vec = (0.0, 0.0);
        for _ in 0..120 {
            t.drive_axes(1.0 / 60.0);
        }
        assert_eq!((t.drive_throttle, t.drive_steer), (0.0, 0.0));
    }

    #[test]
    fn camera_button_is_direct_action() {
        assert_eq!(Touch::tap_impulse(Button::Camera), None);
        assert_eq!(Touch::tap_impulse(Button::Map), Some("IM_UI_MAP"));
        assert_eq!(Touch::tap_impulse(Button::Fire), None);
    }

    #[test]
    fn cancel_clears_fire_aim_touch() {
        let mut t = Touch::new();
        t.buttons.push((7, Button::Fire));
        t.aim_touch = Some((7, (100.0, 100.0)));
        t.stick_id = Some(3);
        let mut imp = Impulses::new(&crate::input::Bindings::default());
        t.held.push("IM_CAR_FIRE_ALL");
        imp.set_impulse("IM_CAR_FIRE_ALL", true, 0);
        assert!(t.cancel_into(&mut imp, 0));
        assert!(t.aim_touch.is_none());
        assert!(t.buttons.is_empty());
        assert!(t.stick_id.is_none());
        assert!(!imp.peek("IM_CAR_FIRE_ALL"));
    }
}
