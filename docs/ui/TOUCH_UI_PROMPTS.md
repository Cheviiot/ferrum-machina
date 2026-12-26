# Атлас экранных кнопок (тач-управление): промпты для генерации

> **Статус:** спрайты сгенерированы встроенным `image_gen` Codex (ChatGPT-подписка) по этим промптам и лежат
> в `assets/ui/touch/` (17 PNG: 7 кнопок, 7 активных состояний, стик из 3 частей). `build.rs` встраивает их в
> бинарник (`TOUCH_ASSETS`), `src/touch.rs` рисует кнопки/стик этими спрайтами (без файлов — процедурные кружки).
> Спрайты приглушены (S×0.78, V×0.86), чтобы не спорить с HUD. Раскладка (`Layout::new`) считается в
> пропорциях экрана (высота 1080, ширина 1080×aspect), поэтому круги остаются круглыми при растяжении
> интерфейса 4:3 на 16:9: стик — слева внизу; ОГОНЬ — крупная справа внизу, КАМЕРА/РУЧНИК/ГУДОК — дугой
> вокруг неё (183°/222°/261°); КУЗОВ/КАРТА/МЕНЮ — ровным рядком слева под миникартой. Размеры под палец:
> ОГОНЬ ~203 px, малые ~130 px, служебные ~116 px (в 1080p). Промпты ниже — исходные, по ним генерировалось;
> при перегенерации кладите новые PNG с теми же именами.

Цель — заменить процедурные серые кружки экранных кнопок (`src/touch.rs`: `mem:touch/disc|ring` + подписи
шрифтом) на собственные спрайты в стиле интерфейса Ex Machina / Hard Truck Apocalypse: тёмный потёртый
металл, ржавчина, латунь, гравировка, мягкий блик сверху-слева.

## 1. Единый стиль (вставлять в каждый промпт)

**Art direction (EN, для моделей):**

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic game UI style, weathered wasteland machinery:
dark gunmetal steel disc with a thick worn rusty-brass beveled rim, chipped olive and rust paint, pitted
metal texture, small rivets around the edge, engraved icon in worn mustard-khaki paint (like the main menu
lettering), fine scratches and dirt in crevices, soft top-left bevel highlight and bottom-right inner shadow,
muted dirty palette (dark iron #23201c, rusty brown #4a3524, aged brass #8a6a36, khaki #c9b458, steel #6b7076),
2D game sprite, slight bevel relief, hand-painted 2000s game interface texture, crisp at small size,
centered, perfectly circular, front view, isolated on transparent background
```

**Палитра (для сверки):**
- тёмное железо `#23201c`, ржаво-коричневый `#4a3524`, старая латунь `#8a6a36`,
  хаки-гравировка `#c9b458`, сталь `#6b7076`, тёмная фаска `#12100d`.
- Свет всегда сверху-слева, тень снизу-справа. Без перспективы и наклона.

**Negative prompt (обязательно):**

```
text, letters, words, numbers, watermark, logo, caption, typography, neon, cyberpunk, glossy plastic,
glassmorphism, clean modern flat design, emoji, cartoon, cute, 3D render, photorealistic, white background,
drop shadow outside the disc, perspective tilt, cropped edges, clutter, bright saturated colors, blurry
```

## 2. Параметры генерации

- Формат: PNG с прозрачностью (если модель не умеет альфу — генерировать на ровном чёрном фоне
  `isolated on solid pure black background`, потом вырезать по цвету/маске).
- Размер: кнопки — **512×512** (в интерфейсе рисуются 56–150 px в 1080p, запас для даунскейла),
  стик — **1024×1024** или 512×512. Квадрат 1:1.
- Круг занимает 88–92% кадра, по краям прозрачный запас 4–6%, ничего не обрезано.
- Один и тот же стиль/свет/толщина ободка у всех кнопок. Лучше всего: сгенерировать первую кнопку,
  затем использовать её как **reference image / image prompt** для остальных (или один лист 4×2).
- Иконка — без текста и букв (подписи движок рисует своим шрифтом поверх, если понадобится).
- Проверять в уменьшении до 96–128 px: силуэт иконы должен читаться.

## 3. Кнопки (7 основных)

Шаблон промпта: `[СТИЛЬ] + [ОПИСАНИЕ КНОПКИ] + [ФОН]`.

1. **ОГОНЬ** (`btn_fire.png`) — `three heavy artillery shells with a muzzle flash burst behind them,
   bold engraved silhouette, slightly worn khaki paint`.
2. **ГУДОК** (`btn_horn.png`) — `truck air horn / klaxon trumpet with three curved sound waves,
   bold engraved silhouette, worn khaki paint`.
3. **РУЧНИК** (`btn_handbrake.png`) — `handbrake lever with a round brake disc and a small padlock,
   bold engraved silhouette, worn khaki paint` (можно дугу ручника + букву «P» не буквой, а знаком).
4. **КАМЕРА** (`btn_camera.png`) — `vintage camera lens / viewfinder with an eye in the center and two small
   arrows around, bold engraved silhouette, worn khaki paint`.
5. **КУЗОВ** (`btn_inventory.png`) — `stacked wooden cargo crates with metal corners and a truck tarp roll,
   bold engraved silhouette, worn khaki paint`.
6. **КАРТА** (`btn_map.png`) — `folded worn paper map with a compass rose and a dotted route line,
   bold engraved silhouette, worn khaki paint`.
7. **МЕНЮ** (`btn_menu.png`) — `three thick riveted iron bars stacked vertically (hamburger menu),
   bold engraved silhouette, worn khaki paint`.

**Активное (нажатое) состояние** для каждой: тот же кадр/иконка, но `pressed state: the disc is slightly
darker and recessed, inner shadow at the top-left, the engraved icon and the inner rim glow with warm
amber-orange light (#ffb347), faint orange edge halo, same framing and silhouette as the normal state`.
Файлы: `btn_fire_active.png`, `btn_horn_active.png`, `btn_handbrake_active.png`, `btn_camera_active.png`,
`btn_inventory_active.png`, `btn_map_active.png`, `btn_menu_active.png`.
(Либо генерировать активное состояние только как вариант свечения, наложив его в движке вторым слоем.)

## 4. Стик (виртуальный джойстик)

- **Основание** (`stick_base.png`, 1024×1024): `large round tank hatch / truck wheel hub: wide worn dark steel
  ring with rusty-brass outer rim and 8 big rivets, inner area slightly recessed and darker, four small
  engraved khaki chevrons at top/bottom/left/right pointing outward, center empty, top-left bevel highlight,
  bottom-right shadow, isolated on transparent background`.
- **Ручка** (`stick_knob.png`, 512×512): `round steel cap knob with knurled ribbed edge, worn olive paint,
  brass rim, center engraved small four-point star / cross in khaki paint, top-left highlight, isolated on
  transparent background`.
- **Ручка активная** (`stick_knob_active.png`): `same knob, warm amber glow from the center cross and rim,
  pressed lighting, isolated on transparent background`.

### Вариант одним листом (4×2)

Если модель умеет сетки спрайтов, можно получить весь набор одним кадром (одинаковый стиль и свет):

```
Game UI sprite sheet, 4 columns by 2 rows grid on a transparent background, 8 equal cells, each cell
contains one round 512px button (the 8th cell is empty/transparent): row 1: (1) three artillery shells
with muzzle flash, (2) truck air horn with sound waves, (3) handbrake lever with brake disc and padlock,
(4) vintage camera lens with eye and arrows; row 2: (5) stacked wooden cargo crates, (6) folded worn map
with compass rose, (7) three riveted iron menu bars, (8) empty. All buttons: dark gunmetal steel disc,
thick worn rusty-brass beveled rim, rivets, engraved icons in worn mustard-khaki paint, chipped olive and
rust paint, top-left bevel highlight, bottom-right inner shadow, Ex Machina / Hard Truck Apocalypse
(2005) post-apocalyptic UI style, crisp 2D game sprites, centered, no text, no letters, no watermark.
```

После генерации лист разрезать на 7 файлов `btn_*.png` (по 512×512).

## 5. Дополнительно (опционально, если захочется полный набор)

- **Пауза** (`btn_pause.png`): две вертикальные рифлёные стальные полосы.
- **Фары** (`btn_lights.png`): фара-прожектор с тремя лучами.
- **Перезарядка** (`btn_reload.png`): гильза и круговая стрелка.
- **Прицел/обзор** (`btn_look.png`): перекрестие прицела с дугой.
- **Сброс/выход из игры** — не нужен, есть кнопка МЕНЮ.

## 6. Куда класть файлы (после генерации)

```
assets/ui/touch/
  btn_fire.png, btn_fire_active.png
  btn_horn.png, btn_horn_active.png
  btn_handbrake.png, btn_handbrake_active.png
  btn_camera.png, btn_camera_active.png
  btn_inventory.png, btn_inventory_active.png
  btn_map.png, btn_map_active.png
  btn_menu.png, btn_menu_active.png
  stick_base.png, stick_knob.png, stick_knob_active.png
```

Движок (`src/touch.rs`) подхватит их через `include_bytes!` → `formats::dds::Texture::from_rgba` →
`render::ui::register_memory_texture("mem:touch/…")`; пока файлов нет — остаются процедурные кружки.
Размер кнопки в интерфейсе — как сейчас (`Layout::buttons`, радиус `h*0.038…0.075`), подпись
(ОГОНЬ/ГУДОК/…) рисуется поверх/под кнопкой шрифтом движка либо убирается, если иконка читается сама.

## 7. Быстрый чек-лист приёмки

- [ ] 7 кнопок + 7 активных + стик (3 файла), PNG с альфой, квадратные.
- [ ] Круг по центру, поля 4–6%, край не обрезан.
- [ ] Один стиль: свет сверху-слева, одинаковая толщина ободка и палитра.
- [ ] Нет текста/букв/водяных знаков.
- [ ] В 96 px силуэт каждой иконки читается; активное состояние заметно отличается свечением.
