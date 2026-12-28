# Экранные кнопки в стиле HUD Ex Machina: промпты v2 (круглые и квадратные, верхний бар)

> **Статус:** v2 сгенерированы и встроены (задача 622): 23 PNG в `assets/ui/touch/` получены встроенным
> `image_gen` Codex по этим промптам и HUD-референсу (контактные листы `target/local/touch_v2_round_contact.png`
> и `target/local/touch_v2_square_contact.png`; папка генерации `assets/ui/touch_v2/` в `.gitignore`).
> Круглые кнопки и стик заменили v1; квадратные `btn_*_sq` — служебные КУЗОВ/КАРТА/МЕНЮ. `src/touch.rs`:
> квадратные плиты стоят плотным рядком почти у верхней кромки в правом крыле верхнего бара (между центральной
> панелью и спидометром), круглые кнопки действий — как приборы внизу, стик — слева внизу.

**Цель:** заменить экранные кнопки на спрайты, которые на 100% продолжают оригинальный HUD Ex Machina / Hard Truck
Apocalypse (2005): тёмный замасленный металл, потёртая оливково-коричневая краска, латунно-оливковая гравировка,
заклёпки, многослойные фаски, чернёные панели. Кнопки должны выглядеть не «украшением поверх игры», а вынутыми из
атласа верхнего бара: квадратные — модульные плиты, встающие в ряд в верхний бар (как центральная панель с
индикаторами), круглые — такие же приборы/шайбы, как правый спидометр и кольцо миникарты.

**Референс для генератора:** приложить скрин верхнего бара (миникарта слева, центральная панель с зелёными/синими
сегментами и силуэтом грузовика, круглый спидометр справа). Если генератор умеет `reference image` — приложить его к
каждому промпту; после первой удачной кнопки прикладывать и её как референс стиля для остальных.

## 1. Палитра (снята с HUD)

- чёрное железо `#1b1a17`, тёмная сталь `#2b2823`, оливково-коричневый грунт `#3d382f`, `#51493b`
- потёртая латунь `#8a7350`, хаки-золото гравировки `#c9b26a`, `#b29a62`
- патина `#6f7a63`, ржавчина `#8a4a2a` (только в щелях и на кромках)
- янтарное свечение нажатия `#e0a63a` (в референсе — янтарные цифры и зелёные/синие сегменты индикаторов)
- свет всегда сверху-слева, тень снизу-справа; без перспективы, без внешней падающей тени.

## 2. Технические параметры

- PNG RGBA с прозрачностью, 1:1, **512×512** (стик — 1024×1024). Круг/плита занимает 88–92% кадра, поля 4–6%.
- Если генератор не умеет альфу: в конец промпта добавить `isolated on solid pure black background` (не белый —
  тёмный металл на белом даёт светлую кайму), потом вырезать фон маской/скриптом; или сгенерировать на ровном
  `#00ff00` и убрать хромакеем.
- Иконка — 48–56% площади, без букв и цифр, читается в 96–128 px. Подписи движок не рисует (иконка самодостаточна).
- Активное состояние **не генерировать заново**: сделать edit/вариацию из обычного файла тем же сидом/референсом —
  геометрия, ободок, заклёпки и иконка должны совпасть пиксель в пиксель.

## 3. Негативный промпт (в поле Negative / «чего избегать»)

```
text, letters, words, digits, numbers, logo, watermark, caption, typography, neon, cyberpunk, steampunk gears, fantasy ornament, pirate coin, bright yellow gold, glitter, glossy plastic, glassmorphism, clean flat vector, emoji, cartoon, cute, 3D render, photorealistic, white background, opaque background, drop shadow outside the sprite, perspective, tilt, cropped edges, bright saturated colors, blurry, low contrast
```

## 4. Готовые промпты: круглые кнопки (основные действия)

Файлы: `btn_fire.png`, `btn_horn.png`, `btn_handbrake.png`, `btn_camera.png`, `btn_inventory.png`, `btn_map.png`,
`btn_menu.png` (+ `_active.png` для нажатого состояния). В движке круглые спрайты рисуются как сейчас
(`Layout::buttons`, квадратный спрайт вписан в квадрат радиуса).

### ОГОНЬ — круглая (`btn_fire.png`)

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface sprite, 2D pre-rendered UI atlas art matching the attached HUD top-bar reference: blackened oily gunmetal and dark cold steel, chipped olive-drab and brown primer, worn bare-steel bevels, tarnished aged brass and olive-gold inlays, small flush rivets, riveted seams, multi-layer beveled metal frames, recessed dark pitted panel, fine scratches, rust and soot only in crevices, muted dirty industrial palette (dark iron #1b1a17, #2b2823, olive-brown #3d382f, #51493b, worn brass #8a7350, khaki-gold #c9b26a, patina #6f7a63, rust #8a4a2a), slightly embossed hand-painted 2005 PC game texture, crisp straight-on orthographic view, soft cool highlight from top-left, dark inner shadow at bottom-right, no modern gloss. perfectly circular HUD button occupying 92% of the canvas with a 4% transparent margin, layered dark-steel bezel like the round speedometer dial and minimap ring in the reference: thin worn-steel outer lip, blackened recessed ring with 8 small flush rivets, thin tarnished-brass inner lip, deep recessed face of dark pitted gunmetal with subtle grime, no thick fantasy coin rim, no ornate filigree. centered worn khaki-gold stencil-like pictogram with chipped paint and dark outline: three heavy artillery shells standing side by side in front of a sharp stylized muzzle-flash star burst, bold simple engraved silhouette. isolated on transparent background, centered, icon fills 52% of the face, bold readable silhouette at 96 px, no text, no letters, no numbers, no watermark.
```

### ГУДОК — круглая (`btn_horn.png`)

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface sprite, 2D pre-rendered UI atlas art matching the attached HUD top-bar reference: blackened oily gunmetal and dark cold steel, chipped olive-drab and brown primer, worn bare-steel bevels, tarnished aged brass and olive-gold inlays, small flush rivets, riveted seams, multi-layer beveled metal frames, recessed dark pitted panel, fine scratches, rust and soot only in crevices, muted dirty industrial palette (dark iron #1b1a17, #2b2823, olive-brown #3d382f, #51493b, worn brass #8a7350, khaki-gold #c9b26a, patina #6f7a63, rust #8a4a2a), slightly embossed hand-painted 2005 PC game texture, crisp straight-on orthographic view, soft cool highlight from top-left, dark inner shadow at bottom-right, no modern gloss. perfectly circular HUD button occupying 92% of the canvas with a 4% transparent margin, layered dark-steel bezel like the round speedometer dial and minimap ring in the reference: thin worn-steel outer lip, blackened recessed ring with 8 small flush rivets, thin tarnished-brass inner lip, deep recessed face of dark pitted gunmetal with subtle grime, no thick fantasy coin rim, no ornate filigree. centered worn khaki-gold stencil-like pictogram with chipped paint and dark outline: classic truck air-horn klaxon trumpet in side view with three curved sound-wave arcs on the right, bold simple engraved silhouette. isolated on transparent background, centered, icon fills 52% of the face, bold readable silhouette at 96 px, no text, no letters, no numbers, no watermark.
```

### РУЧНИК — круглая (`btn_handbrake.png`)

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface sprite, 2D pre-rendered UI atlas art matching the attached HUD top-bar reference: blackened oily gunmetal and dark cold steel, chipped olive-drab and brown primer, worn bare-steel bevels, tarnished aged brass and olive-gold inlays, small flush rivets, riveted seams, multi-layer beveled metal frames, recessed dark pitted panel, fine scratches, rust and soot only in crevices, muted dirty industrial palette (dark iron #1b1a17, #2b2823, olive-brown #3d382f, #51493b, worn brass #8a7350, khaki-gold #c9b26a, patina #6f7a63, rust #8a4a2a), slightly embossed hand-painted 2005 PC game texture, crisp straight-on orthographic view, soft cool highlight from top-left, dark inner shadow at bottom-right, no modern gloss. perfectly circular HUD button occupying 92% of the canvas with a 4% transparent margin, layered dark-steel bezel like the round speedometer dial and minimap ring in the reference: thin worn-steel outer lip, blackened recessed ring with 8 small flush rivets, thin tarnished-brass inner lip, deep recessed face of dark pitted gunmetal with subtle grime, no thick fantasy coin rim, no ornate filigree. centered worn khaki-gold stencil-like pictogram with chipped paint and dark outline: handbrake lever raised at an angle next to a round brake disc with caliper, bold simple engraved silhouette, no letters. isolated on transparent background, centered, icon fills 52% of the face, bold readable silhouette at 96 px, no text, no letters, no numbers, no watermark.
```

### КАМЕРА — круглая (`btn_camera.png`)

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface sprite, 2D pre-rendered UI atlas art matching the attached HUD top-bar reference: blackened oily gunmetal and dark cold steel, chipped olive-drab and brown primer, worn bare-steel bevels, tarnished aged brass and olive-gold inlays, small flush rivets, riveted seams, multi-layer beveled metal frames, recessed dark pitted panel, fine scratches, rust and soot only in crevices, muted dirty industrial palette (dark iron #1b1a17, #2b2823, olive-brown #3d382f, #51493b, worn brass #8a7350, khaki-gold #c9b26a, patina #6f7a63, rust #8a4a2a), slightly embossed hand-painted 2005 PC game texture, crisp straight-on orthographic view, soft cool highlight from top-left, dark inner shadow at bottom-right, no modern gloss. perfectly circular HUD button occupying 92% of the canvas with a 4% transparent margin, layered dark-steel bezel like the round speedometer dial and minimap ring in the reference: thin worn-steel outer lip, blackened recessed ring with 8 small flush rivets, thin tarnished-brass inner lip, deep recessed face of dark pitted gunmetal with subtle grime, no thick fantasy coin rim, no ornate filigree. centered worn khaki-gold stencil-like pictogram with chipped paint and dark outline: vintage camera viewfinder lens with an eye-shaped aperture in the center and two curved rotation arrows around it, bold simple engraved silhouette. isolated on transparent background, centered, icon fills 52% of the face, bold readable silhouette at 96 px, no text, no letters, no numbers, no watermark.
```

### КУЗОВ — круглая (`btn_inventory.png`)

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface sprite, 2D pre-rendered UI atlas art matching the attached HUD top-bar reference: blackened oily gunmetal and dark cold steel, chipped olive-drab and brown primer, worn bare-steel bevels, tarnished aged brass and olive-gold inlays, small flush rivets, riveted seams, multi-layer beveled metal frames, recessed dark pitted panel, fine scratches, rust and soot only in crevices, muted dirty industrial palette (dark iron #1b1a17, #2b2823, olive-brown #3d382f, #51493b, worn brass #8a7350, khaki-gold #c9b26a, patina #6f7a63, rust #8a4a2a), slightly embossed hand-painted 2005 PC game texture, crisp straight-on orthographic view, soft cool highlight from top-left, dark inner shadow at bottom-right, no modern gloss. perfectly circular HUD button occupying 92% of the canvas with a 4% transparent margin, layered dark-steel bezel like the round speedometer dial and minimap ring in the reference: thin worn-steel outer lip, blackened recessed ring with 8 small flush rivets, thin tarnished-brass inner lip, deep recessed face of dark pitted gunmetal with subtle grime, no thick fantasy coin rim, no ornate filigree. centered worn khaki-gold stencil-like pictogram with chipped paint and dark outline: three stacked wooden cargo crates reinforced with metal corners, two crates at the bottom and one on top, bold simple engraved silhouette. isolated on transparent background, centered, icon fills 52% of the face, bold readable silhouette at 96 px, no text, no letters, no numbers, no watermark.
```

### КАРТА — круглая (`btn_map.png`)

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface sprite, 2D pre-rendered UI atlas art matching the attached HUD top-bar reference: blackened oily gunmetal and dark cold steel, chipped olive-drab and brown primer, worn bare-steel bevels, tarnished aged brass and olive-gold inlays, small flush rivets, riveted seams, multi-layer beveled metal frames, recessed dark pitted panel, fine scratches, rust and soot only in crevices, muted dirty industrial palette (dark iron #1b1a17, #2b2823, olive-brown #3d382f, #51493b, worn brass #8a7350, khaki-gold #c9b26a, patina #6f7a63, rust #8a4a2a), slightly embossed hand-painted 2005 PC game texture, crisp straight-on orthographic view, soft cool highlight from top-left, dark inner shadow at bottom-right, no modern gloss. perfectly circular HUD button occupying 92% of the canvas with a 4% transparent margin, layered dark-steel bezel like the round speedometer dial and minimap ring in the reference: thin worn-steel outer lip, blackened recessed ring with 8 small flush rivets, thin tarnished-brass inner lip, deep recessed face of dark pitted gunmetal with subtle grime, no thick fantasy coin rim, no ornate filigree. centered worn khaki-gold stencil-like pictogram with chipped paint and dark outline: folded worn paper map with a compass rose and a dashed route line ending in a cross mark, bold simple engraved silhouette. isolated on transparent background, centered, icon fills 52% of the face, bold readable silhouette at 96 px, no text, no letters, no numbers, no watermark.
```

### МЕНЮ — круглая (`btn_menu.png`)

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface sprite, 2D pre-rendered UI atlas art matching the attached HUD top-bar reference: blackened oily gunmetal and dark cold steel, chipped olive-drab and brown primer, worn bare-steel bevels, tarnished aged brass and olive-gold inlays, small flush rivets, riveted seams, multi-layer beveled metal frames, recessed dark pitted panel, fine scratches, rust and soot only in crevices, muted dirty industrial palette (dark iron #1b1a17, #2b2823, olive-brown #3d382f, #51493b, worn brass #8a7350, khaki-gold #c9b26a, patina #6f7a63, rust #8a4a2a), slightly embossed hand-painted 2005 PC game texture, crisp straight-on orthographic view, soft cool highlight from top-left, dark inner shadow at bottom-right, no modern gloss. perfectly circular HUD button occupying 92% of the canvas with a 4% transparent margin, layered dark-steel bezel like the round speedometer dial and minimap ring in the reference: thin worn-steel outer lip, blackened recessed ring with 8 small flush rivets, thin tarnished-brass inner lip, deep recessed face of dark pitted gunmetal with subtle grime, no thick fantasy coin rim, no ornate filigree. centered worn khaki-gold stencil-like pictogram with chipped paint and dark outline: three thick horizontal riveted metal bars stacked vertically as a list menu icon, bold simple engraved silhouette. isolated on transparent background, centered, icon fills 52% of the face, bold readable silhouette at 96 px, no text, no letters, no numbers, no watermark.
```

## 5. Готовые промпты: квадратные кнопки (для верхнего бара)

Квадратные плиты с боковыми монтажными ушками: поставленные вплотную в ряд, они читаются как одна продолженная
панель верхнего бара. Базовые имена файлов — с суффиксом `_sq`; активные — `_sq_active.png`.
Для верхнего бара в первую очередь нужны квадратные **КУЗОВ / КАРТА / МЕНЮ** (служебные), но готовы промпты на все
семь — можно поставить в бар и действия (КАМЕРА/ГУДОК/РУЧНИК/ОГОНЬ) или сделать только один ряд.

### КУЗОВ — квадратная (`btn_inventory_sq.png`)

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface sprite, 2D pre-rendered UI atlas art matching the attached HUD top-bar reference: blackened oily gunmetal and dark cold steel, chipped olive-drab and brown primer, worn bare-steel bevels, tarnished aged brass and olive-gold inlays, small flush rivets, riveted seams, multi-layer beveled metal frames, recessed dark pitted panel, fine scratches, rust and soot only in crevices, muted dirty industrial palette (dark iron #1b1a17, #2b2823, olive-brown #3d382f, #51493b, worn brass #8a7350, khaki-gold #c9b26a, patina #6f7a63, rust #8a4a2a), slightly embossed hand-painted 2005 PC game texture, crisp straight-on orthographic view, soft cool highlight from top-left, dark inner shadow at bottom-right, no modern gloss. square HUD button plate with slightly rounded corners occupying 88% of the canvas with a 6% transparent margin, a modular piece designed to dock flush into the top HUD bar as in the reference: riveted dark gunmetal plate with beveled worn-steel edges, four flush corner screws, short flat horizontal mounting tabs on the left and right edges so neighbouring plates form one continuous bar, recessed blackened inner panel with pitted texture and grime, matching the central console panel of the reference HUD, no thick cartoon border. centered worn khaki-gold stencil-like pictogram with chipped paint and dark outline: three stacked wooden cargo crates reinforced with metal corners, two crates at the bottom and one on top, bold simple engraved silhouette. isolated on transparent background, centered, icon fills 52% of the face, bold readable silhouette at 96 px, no text, no letters, no numbers, no watermark.
```

### КАРТА — квадратная (`btn_map_sq.png`)

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface sprite, 2D pre-rendered UI atlas art matching the attached HUD top-bar reference: blackened oily gunmetal and dark cold steel, chipped olive-drab and brown primer, worn bare-steel bevels, tarnished aged brass and olive-gold inlays, small flush rivets, riveted seams, multi-layer beveled metal frames, recessed dark pitted panel, fine scratches, rust and soot only in crevices, muted dirty industrial palette (dark iron #1b1a17, #2b2823, olive-brown #3d382f, #51493b, worn brass #8a7350, khaki-gold #c9b26a, patina #6f7a63, rust #8a4a2a), slightly embossed hand-painted 2005 PC game texture, crisp straight-on orthographic view, soft cool highlight from top-left, dark inner shadow at bottom-right, no modern gloss. square HUD button plate with slightly rounded corners occupying 88% of the canvas with a 6% transparent margin, a modular piece designed to dock flush into the top HUD bar as in the reference: riveted dark gunmetal plate with beveled worn-steel edges, four flush corner screws, short flat horizontal mounting tabs on the left and right edges so neighbouring plates form one continuous bar, recessed blackened inner panel with pitted texture and grime, matching the central console panel of the reference HUD, no thick cartoon border. centered worn khaki-gold stencil-like pictogram with chipped paint and dark outline: folded worn paper map with a compass rose and a dashed route line ending in a cross mark, bold simple engraved silhouette. isolated on transparent background, centered, icon fills 52% of the face, bold readable silhouette at 96 px, no text, no letters, no numbers, no watermark.
```

### МЕНЮ — квадратная (`btn_menu_sq.png`)

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface sprite, 2D pre-rendered UI atlas art matching the attached HUD top-bar reference: blackened oily gunmetal and dark cold steel, chipped olive-drab and brown primer, worn bare-steel bevels, tarnished aged brass and olive-gold inlays, small flush rivets, riveted seams, multi-layer beveled metal frames, recessed dark pitted panel, fine scratches, rust and soot only in crevices, muted dirty industrial palette (dark iron #1b1a17, #2b2823, olive-brown #3d382f, #51493b, worn brass #8a7350, khaki-gold #c9b26a, patina #6f7a63, rust #8a4a2a), slightly embossed hand-painted 2005 PC game texture, crisp straight-on orthographic view, soft cool highlight from top-left, dark inner shadow at bottom-right, no modern gloss. square HUD button plate with slightly rounded corners occupying 88% of the canvas with a 6% transparent margin, a modular piece designed to dock flush into the top HUD bar as in the reference: riveted dark gunmetal plate with beveled worn-steel edges, four flush corner screws, short flat horizontal mounting tabs on the left and right edges so neighbouring plates form one continuous bar, recessed blackened inner panel with pitted texture and grime, matching the central console panel of the reference HUD, no thick cartoon border. centered worn khaki-gold stencil-like pictogram with chipped paint and dark outline: three thick horizontal riveted metal bars stacked vertically as a list menu icon, bold simple engraved silhouette. isolated on transparent background, centered, icon fills 52% of the face, bold readable silhouette at 96 px, no text, no letters, no numbers, no watermark.
```

### КАМЕРА — квадратная (`btn_camera_sq.png`)

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface sprite, 2D pre-rendered UI atlas art matching the attached HUD top-bar reference: blackened oily gunmetal and dark cold steel, chipped olive-drab and brown primer, worn bare-steel bevels, tarnished aged brass and olive-gold inlays, small flush rivets, riveted seams, multi-layer beveled metal frames, recessed dark pitted panel, fine scratches, rust and soot only in crevices, muted dirty industrial palette (dark iron #1b1a17, #2b2823, olive-brown #3d382f, #51493b, worn brass #8a7350, khaki-gold #c9b26a, patina #6f7a63, rust #8a4a2a), slightly embossed hand-painted 2005 PC game texture, crisp straight-on orthographic view, soft cool highlight from top-left, dark inner shadow at bottom-right, no modern gloss. square HUD button plate with slightly rounded corners occupying 88% of the canvas with a 6% transparent margin, a modular piece designed to dock flush into the top HUD bar as in the reference: riveted dark gunmetal plate with beveled worn-steel edges, four flush corner screws, short flat horizontal mounting tabs on the left and right edges so neighbouring plates form one continuous bar, recessed blackened inner panel with pitted texture and grime, matching the central console panel of the reference HUD, no thick cartoon border. centered worn khaki-gold stencil-like pictogram with chipped paint and dark outline: vintage camera viewfinder lens with an eye-shaped aperture in the center and two curved rotation arrows around it, bold simple engraved silhouette. isolated on transparent background, centered, icon fills 52% of the face, bold readable silhouette at 96 px, no text, no letters, no numbers, no watermark.
```

### ГУДОК — квадратная (`btn_horn_sq.png`)

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface sprite, 2D pre-rendered UI atlas art matching the attached HUD top-bar reference: blackened oily gunmetal and dark cold steel, chipped olive-drab and brown primer, worn bare-steel bevels, tarnished aged brass and olive-gold inlays, small flush rivets, riveted seams, multi-layer beveled metal frames, recessed dark pitted panel, fine scratches, rust and soot only in crevices, muted dirty industrial palette (dark iron #1b1a17, #2b2823, olive-brown #3d382f, #51493b, worn brass #8a7350, khaki-gold #c9b26a, patina #6f7a63, rust #8a4a2a), slightly embossed hand-painted 2005 PC game texture, crisp straight-on orthographic view, soft cool highlight from top-left, dark inner shadow at bottom-right, no modern gloss. square HUD button plate with slightly rounded corners occupying 88% of the canvas with a 6% transparent margin, a modular piece designed to dock flush into the top HUD bar as in the reference: riveted dark gunmetal plate with beveled worn-steel edges, four flush corner screws, short flat horizontal mounting tabs on the left and right edges so neighbouring plates form one continuous bar, recessed blackened inner panel with pitted texture and grime, matching the central console panel of the reference HUD, no thick cartoon border. centered worn khaki-gold stencil-like pictogram with chipped paint and dark outline: classic truck air-horn klaxon trumpet in side view with three curved sound-wave arcs on the right, bold simple engraved silhouette. isolated on transparent background, centered, icon fills 52% of the face, bold readable silhouette at 96 px, no text, no letters, no numbers, no watermark.
```

### РУЧНИК — квадратная (`btn_handbrake_sq.png`)

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface sprite, 2D pre-rendered UI atlas art matching the attached HUD top-bar reference: blackened oily gunmetal and dark cold steel, chipped olive-drab and brown primer, worn bare-steel bevels, tarnished aged brass and olive-gold inlays, small flush rivets, riveted seams, multi-layer beveled metal frames, recessed dark pitted panel, fine scratches, rust and soot only in crevices, muted dirty industrial palette (dark iron #1b1a17, #2b2823, olive-brown #3d382f, #51493b, worn brass #8a7350, khaki-gold #c9b26a, patina #6f7a63, rust #8a4a2a), slightly embossed hand-painted 2005 PC game texture, crisp straight-on orthographic view, soft cool highlight from top-left, dark inner shadow at bottom-right, no modern gloss. square HUD button plate with slightly rounded corners occupying 88% of the canvas with a 6% transparent margin, a modular piece designed to dock flush into the top HUD bar as in the reference: riveted dark gunmetal plate with beveled worn-steel edges, four flush corner screws, short flat horizontal mounting tabs on the left and right edges so neighbouring plates form one continuous bar, recessed blackened inner panel with pitted texture and grime, matching the central console panel of the reference HUD, no thick cartoon border. centered worn khaki-gold stencil-like pictogram with chipped paint and dark outline: handbrake lever raised at an angle next to a round brake disc with caliper, bold simple engraved silhouette, no letters. isolated on transparent background, centered, icon fills 52% of the face, bold readable silhouette at 96 px, no text, no letters, no numbers, no watermark.
```

### ОГОНЬ — квадратная (`btn_fire_sq.png`)

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface sprite, 2D pre-rendered UI atlas art matching the attached HUD top-bar reference: blackened oily gunmetal and dark cold steel, chipped olive-drab and brown primer, worn bare-steel bevels, tarnished aged brass and olive-gold inlays, small flush rivets, riveted seams, multi-layer beveled metal frames, recessed dark pitted panel, fine scratches, rust and soot only in crevices, muted dirty industrial palette (dark iron #1b1a17, #2b2823, olive-brown #3d382f, #51493b, worn brass #8a7350, khaki-gold #c9b26a, patina #6f7a63, rust #8a4a2a), slightly embossed hand-painted 2005 PC game texture, crisp straight-on orthographic view, soft cool highlight from top-left, dark inner shadow at bottom-right, no modern gloss. square HUD button plate with slightly rounded corners occupying 88% of the canvas with a 6% transparent margin, a modular piece designed to dock flush into the top HUD bar as in the reference: riveted dark gunmetal plate with beveled worn-steel edges, four flush corner screws, short flat horizontal mounting tabs on the left and right edges so neighbouring plates form one continuous bar, recessed blackened inner panel with pitted texture and grime, matching the central console panel of the reference HUD, no thick cartoon border. centered worn khaki-gold stencil-like pictogram with chipped paint and dark outline: three heavy artillery shells standing side by side in front of a sharp stylized muzzle-flash star burst, bold simple engraved silhouette. isolated on transparent background, centered, icon fills 52% of the face, bold readable silhouette at 96 px, no text, no letters, no numbers, no watermark.
```

## 6. Активное (нажатое) состояние — для любой кнопки

Приложить сгенерированный обычный PNG как референс изображения (image edit / variation):

```
Image edit of the provided normal button image, keep the exact same silhouette, size, framing, rim, rivets and icon geometry pixel-aligned; pressed/active state of the same HUD button: the recessed face is slightly darker and sits deeper, crisp inner shadow at the top-left and a tiny highlight at the bottom-right, the engraved khaki-gold icon glows warm amber (#e0a63a) from within with a faint amber inner rim glow and one small lit amber indicator lamp on the bezel; the glow stays inside the outer bezel, same palette and top-left lighting as the reference HUD, no redraw, no added objects, no new details, no text.
```

Файлы: `<имя>_active.png` рядом с обычным (`btn_fire_active.png`, `btn_inventory_sq_active.png`, …).
Если генератор не умеет edit по картинке — сгенерировать обычный и активный одним вызовом (два кадра рядом нельзя,
лучше сначала обычный, потом «тот же спрайт, только…» по референсу); в крайнем случае активный можно получить в
движке наложением янтарного свечения, но отдельный PNG предпочтительнее.

## 7. Стик (виртуальный джойстик) в том же стиле — опционально

- **Основание** (`stick_base.png`, 1024×1024): круглый узел как большой прибор/люк: широкое кольцо из тёмной
  потёртой стали с оливковой краской и латунной внутренней губой, 8 заклёпок, внутри утопленная чернёная
  поверхность, четыре коротких клиновидных насечки-указателя сверху/снизу/слева/справа, без текста, прозрачный фон.
- **Ручка** (`stick_knob.png`, 512×512): круглая рифлёная крышка-колесо, оливковая потёртая краска, латунный ободок,
  в центре хаки-золотая четырёхлучевая звезда, прозрачный фон.
- **Ручка активная** (`stick_knob_active.png`): та же ручка, звезда и внутренний ободок светятся янтарным `#e0a63a`.

## 8. Опционально: плита-док верхнего бара

Если хочется, чтобы квадратные кнопки вставали в готовое гнездо верхнего бара, можно сгенерировать одну
горизонтальную плиту-держатель (потом режется/растягивается под 3 кнопки):

```
Ex Machina / Hard Truck Apocalypse (2005) post-apocalyptic truck HUD game interface plate, 2D pre-rendered UI atlas
art matching the attached HUD top-bar reference: horizontal riveted blackened-steel docking strip with three equal
recessed square sockets in a row, each socket slightly smaller than a square HUD button plate, beveled worn-steel
edges, flush rivets and short mounting ears on both ends, chipped olive-drab paint, tarnished brass trim, soot and
rust in crevices, muted dirty palette (#1b1a17, #3d382f, #8a7350, #c9b26a), soft top-left highlight, bottom-right
shadow, straight-on orthographic view, isolated on transparent background, no buttons inside sockets, no icons, no
text, no letters, no numbers, no watermark.
```

## 9. Куда класть файлы и как встраиваем

```
assets/ui/touch/
  btn_fire.png, btn_fire_active.png                 # круглые (v2)
  btn_horn.png, btn_horn_active.png
  btn_handbrake.png, btn_handbrake_active.png
  btn_camera.png, btn_camera_active.png
  btn_inventory.png, btn_inventory_active.png
  btn_map.png, btn_map_active.png
  btn_menu.png, btn_menu_active.png
  btn_inventory_sq.png, btn_inventory_sq_active.png # квадратные для верхнего бара (v2)
  btn_map_sq.png, btn_map_sq_active.png
  btn_menu_sq.png, btn_menu_sq_active.png
  btn_fire_sq.png, btn_fire_sq_active.png           # опционально — квадратные на все действия
  btn_horn_sq.png, btn_horn_sq_active.png
  btn_handbrake_sq.png, btn_handbrake_sq_active.png
  btn_camera_sq.png, btn_camera_sq_active.png
  stick_base.png, stick_knob.png, stick_knob_active.png
```

`build.rs` сам встраивает все `assets/ui/touch/*.png` в бинарник, `src/touch.rs` ищет спрайты по именам
(`button.sprite()` + `_active`). После генерации:

1. Положить PNG с точными именами в `assets/ui/touch/` (лишние старые файлы можно оставить — движок берёт по имени).
2. В `Touch::draw` для квадратных кнопок рисовать квадратную плиту вместо круга (`Layout::new` уже даёт центр и
   радиус; для квадрата полуразмер = радиус; подобрать `radius * 1.10`, чтобы плита совпала по высоте с баром).
3. Раскладка под верхний бар (`Layout::new`): служебные КУЗОВ/КАРТА/МЕНЮ — квадратные плиты плотным рядком
   почти у верхней кромки в правом крыле верхнего бара, между центральной панелью и спидометром (x = 0.79/0.83/0.87
   ширины, y = 0.055 высоты, полуразмер 0.0178 ширины, попадание по квадрату плиты); действия — круглые, как приборы
   (ОГОНЬ ~200 px, КАМЕРА/РУЧНИК/ГУДОК ~128 px), визуально в той же стально-латунной оправе.
4. Обновить `docs/ui/TOUCH_UI_PROMPTS.md` (этот файл) отметкой, какие файлы сгенерированы, и `TASKS.md`.

## 10. Чек-лист приёмки

- [ ] Стиль 1:1 с HUD: тёмное железо + оливковая краска + латунь/хаки-гравировка, без яркого золота и «пиратских
      монет», без неона и пластика.
- [ ] Круглые — как спидометр/миникарта (тонкий стальной обод, 8 заклёпок, утопленное тёмное поле); квадратные — как
      центральная панель (фаска, 4 винта, монтажные ушки по бокам, утопленное поле).
- [ ] 512×512, прозрачный фон, поля 4–6%, ничего не обрезано.
- [ ] Иконка читается в 96–128 px, без букв/цифр/текста/водяных знаков.
- [ ] Активные состояния совпадают с обычными по геометрии, отличаются только утопленностью и янтарным свечением
      внутри ободка.
- [ ] Все кнопки собраны с одним светом (сверху-слева) и одной толщиной ободка.
