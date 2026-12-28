# Ferrum Machina — кроссплатформенный движок для Ex Machina / Hard Truck Apocalypse

**Ferrum Machina** — собственный форк движка `exm-rust` (основа — `dev` 0.2.4.0), цель которого —
один полноценный кроссплатформенный движок для **Linux, Windows, macOS и Android**: без Windows-заглушек,
ломающих функциональность, и без привязки к Windows API в общем коде.

Разработка идёт в единственной ветке **`main`**. Ветки апстрима (`master`/`dev`/`agent/*`) в форке не
ведутся; `upstream` остаётся только как источник синхронизации и референс.

Целевые платформы: **Linux, Windows, macOS и Android**. Единый стек библиотек и план Android — в
[STACK.md](STACK.md).

## Единые подсистемы (без разделения «Windows умеет — остальные нет»)

- **Ролики WMV** (`src/video.rs`) — `ffmpeg` на всех ОС: кадры `rawvideo` RGBA, звук `f32le` 48 кГц
  стерео. Media Foundation удалён. Нужен `ffmpeg` в `PATH` (или путь в `EXM_FFMPEG`); без него
  ролики пропускаются с ошибкой в лог, остальное работает.
- **Системные шрифты** (`src/ui/text/system_font.rs`) — `ab_glyph` на всех ОС. Файл шрифта:
  `fc-match` (fontconfig, Linux) → `fontdb` (системные шрифты Linux/macOS/Windows, на Android дополнительно
  `/system/fonts`, `/product/fonts`) → запасной обход каталогов шрифтов. Алиасы: Arial → Liberation
  Sans/Helvetica, Lucida Console → DejaVu Sans Mono/Menlo, Roboto/Noto/Droid Sans, Impact, Comic Sans,
  Times New Roman и т. п. GDI-растеризация удалена.
- **Буфер обмена консоли** (`src/console.rs`) — `arboard` на десктопных ОС (X11/XWayland, Win32, macOS);
  Win32 Clipboard API удалён. На Android — JNI `ClipboardManager` через `ndk_context`.
- **Сенсорное управление** (`src/touch.rs`) — на Android/тачскринах: касания в меню/окнах работают как мышь;
  в езде рисуются экранный стик (газ/тормоз/руль) и кнопки ОГОНЬ/ГУДОК/РУЧНИК/КАМЕРА/КУЗОВ/КАРТА/МЕНЮ.
  Стик — **аналоговый** (решение пользователя 27.12.2026: порог 0,28 сразу давал полный газ/руль): отклонение
  идёт в `physics::Input.throttle/steer` с мёртвой зоной 0,12, кривой (руль `t^1.6`, газ `t^1.25`) и сглаживанием
  (руль 45 мс, газ 60 мс), при отпускании плавно в ноль; цифровые импульсы `IM_CAR_ACC/BREAK/LEFT/RIGHT` по-прежнему
  ставятся для совместимости, а клавиатура идёт ими как раньше (`lib.rs`, `touch::drive_axes`). Кнопки ОГОНЬ/ГУДОК/
  РУЧНИК/КУЗОВ/КАРТА/МЕНЮ ставят штатные импульсы; КАМЕРА переключает режим напрямую (`Drive::cycle_camera`) в
  обход `g_switchCameraAllow` (у оригинала в `config.cfg` `false`, и кнопка не работала). Прицеливание при зажатой
  атаке — ведение пальца по кнопке ОГОНЬ (`Touch::aim_touch`): тот же палец держит огонь и поворачивает камеру/прицел,
  второй остаётся на стике (два пальца на экране). Спрайты — собственные:
  `assets/ui/touch/*.png` (17 PNG: 7 кнопок, 7 активных состояний с янтарным свечением, стик из 3 частей),
  сгенерированы встроенным `image_gen` Codex по `docs/ui/TOUCH_UI_PROMPTS.md`; `build.rs` встраивает их в
  бинарник (`TOUCH_ASSETS`), без них — процедурные кружки. Раскладка — в пропорциях экрана (высота 1080,
  ширина 1080×aspect), поэтому круги не растягиваются в овалы при интерфейсе 4:3 на 16:9 экране: стик слева
  внизу, ОГОНЬ крупно справа внизу, КАМЕРА/РУЧНИК/ГУДОК — дугой вокруг него, КУЗОВ/КАРТА/МЕНЮ — рядком слева
  под миникартой (размеры под палец: ~203/~130/~116 px в 1080p). Спрайты приглушены (S×0.78, V×0.86) под HUD.
  Обзор камеры — перетаскивание по свободному месту экрана (как движение мыши, `OnGameMouse`): тот же
  `Drive::turn_camera`, оси и чувствительность профиля (`PP_MOUSE_SENSITIVITY`, переворот осей); масштаб касания
  `touch::LOOK_GAIN = 1.5` (свайп 500 px ≈ 65° при чувствительности 0,5). На карте без машины — обзор свободной
  камеры. На десктопе модуль активен только после касания.
- **Жизненный цикл Android** (`src/lib.rs`): `suspended` — автосейв в `auto_00000000`, метка `.android_resume`,
  сброс ввода; окно, поверхность wgpu и звук отпускаются, а мир, рендер (`device`, текстуры, буферы), камера и меню
  **остаются в памяти**; `resumed` возвращает только окно и поверхность на том же устройстве (`App::restore_window`)
  — возврат из фона мгновенный, без перезагрузки карты (проверено на эмуляторе: кадр игры через ~1 с после
  `am start` вместо 16–20 с с заставками). Если Android убил процесс в фоне, при следующем запуске метка
  `.android_resume` продолжает игру с автосейва (`auto_00000000`); метка снимается после возврата/загрузки, при
  выходе в главное меню/новой игре/выходе.
- **Шейдеры из данных игры (формат DX9)** (`src/render/dx9.rs`) — это формат шейдеров игры и модов
  (`.fx`, `.asm`), а не Windows API: DirectX нигде не вызывается. MojoShader (C) собирается на всех ОС
  и переводит DX9-байткод в SPIR-V, Naga — в WGSL; рендер идёт через Vulkan/Metal/wgpu.
  - `.fx` компилирует `libvkd3d-shader` через `dlopen` на всех ОС (Linux/Unix — `libvkd3d-shader.so.1`/
    `.dylib`, Windows — `vkd3d-shader.dll`/`libvkd3d-shader.dll`, либо путь в `EXM_VKD3D_SHADER`);
    если библиотеки нет — материал остаётся встроенным (как и было для неподдерживаемых `.fx`).
  - `.asm` (игровой `post_composite_ps20.asm`, `ps_1_1`) собирается собственным мини-ассемблером
    на всех ОС; блум работает и на Linux.
  - Материалы `.fx` (`render/game_material.rs`) и блум (`render/post/game_bloom.rs`) включены на
    всех ОС. `d3dcompiler_47.dll` и crate `windows` удалены полностью.
- **Пути данных** (`src/ci.rs`) — регистронезависимый поиск (как Windows) в `Game::resolve`,
  `xml::load`, `dds::load`, `gam::Model::load`, загрузчиках карт; пути с `\` и любым регистром из данных
  игры и модов работают на Linux. `Game::locate` ищет игру в `EXM_GAME`, `--game`, текущей папке/предках
  exe (десктоп) и в app-specific каталогах Android (`android_game_dirs`).
- **Иконка окна** — из `ferrum-machina.ico` на всех ОС (на Windows также встроена в exe ресурсом).
- **Строки оригинала**: подпись выхода в меню игры из данных (`Quit to Windows` — «Выйти в Windows») заменяется
  своей строкой движка `fm.quit_to_desktop` — «Выйти из игры» (англ. «Quit Game»).
- **Имя машины** для Lua `GetComputerName` — `COMPUTERNAME` (Windows) / `HOSTNAME` (Unix), без
  Win32 API.
- **Зависимости**: crate `windows` и `windows-sys` удалены из Cargo.toml совсем. На Windows остались
  только две сырые функции `kernel32` в `main.rs` (мгновенный выход `TerminateProcess` и определение
  запуска под Wine/Proton); всё остальное — кроссплатформенные крейты.

## Имя и совместимость

- Движок: **Ferrum Machina**, исполняемый файл `ferrum-machina` (`Cargo.toml`, `src/main.rs` — тонкий
  десктопный вход; ядро — библиотека `ferrum_machina` в `src/lib.rs`, для Android — `cdylib` с `android_main`),
  подпись версии — `RELEASE` в `src/lib.rs` (`Ferrum Machina v0.2.4.0`), заголовок окна `Ferrum Machina — <карта>`.
- Строки движка: `ferrum-machina_strings.xml` в корне игры и `lang/ferrum-machina_strings_en.xml`;
  старый `exm-rust_strings.xml` читается как запасной, если нового файла ещё нет.
- Сохранения, профили, `data/config.cfg`, `data/exm_config.xml`, `exm_settings.xml` и логи остаются
  совместимыми с существующими установками и модами (имена файлов не ломаем).
- Данные игры (лицензионная копия) в репозиторий не входят.

## Сборка

Нужны Rust stable, C-компилятор, `pkg-config` (Linux) и:

- **Linux**: `libasound2-dev` (Debian/Ubuntu) / `libalsa-devel` (ALT) / `alsa-lib-devel` (Fedora),
  `libx11-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libvulkan1` + `mesa-vulkan-drivers`,
  `ffmpeg`, `fontconfig`, шрифты (`fonts-liberation`, `fonts-dejavu-core`). Для `.fx` модов —
  `libvkd3d1` (vkd3d-shader) по желанию.
- **macOS**: `brew install ffmpeg`; остальное — системные фреймворки (CoreAudio, Metal, AppKit).
- **Windows**: Rust MSVC toolchain, `ffmpeg.exe` в `PATH` для роликов; `.fx` — `libvkd3d-shader`
  (`vkd3d-shader.dll`/`libvkd3d-shader.dll` или `EXM_VKD3D_SHADER`) по желанию, без неё — встроенный материал.
- **Android**: Rust targets `aarch64-linux-android` (+ `x86_64-linux-android`), Android NDK r27+, `cargo-ndk`;
  подробности и Gradle-план — в `STACK.md`.

```sh
cargo build --profile fast --target-dir target/agent
cargo test  --profile fast --target-dir target/agent -- --test-threads=1
```

Запуск:

```sh
./target/agent/fast/ferrum-machina --game "<папка игры с data>" r1m1 --skip-intro --shot кадр.png
./target/agent/fast/ferrum-machina --game "<папка игры с data>"      # окно, главное меню
```

Тесты гонять в один поток (`--test-threads=1`): параллельный запуск на Linux падал SIGSEGV
(одновременное создание GPU-устройств в тестах рендера).

## Проверено на Linux (ALT 11.2, Rust 1.100, AMD Radeon 780M / RADV Vulkan)

Данные — лицензионная копия оригинальной Hard Truck Apocalypse из Steam (без ComRem).

- `cargo test -- --test-threads=1`: **201 прошёл, 230 пропущено** (пропущенные требуют снимок ComRem).
- `cargo build --profile fast` — бинарник `ferrum-machina` собирается и запускается.
- `r1m1 --info`, `--shot --cam …` (Vulkan, RADV), `--skip-intro --drive 4` (физика, Lua, квесты,
  HUD), главное меню (кириллица системными шрифтами), `--video intro_rus_field.wmv --drive 30`
  (ffmpeg-кадр 850×638), сохранение/загрузка — работают.
- Блум загружен игровым шейдером: `блум: …/post_composite_ps20.asm` (собственный ps_1_1-ассемблер).
- Шрифт: `Arial` → Liberation Sans, `Lucida Console` → моноширинный fallback; консоль рисуется.
- **Android (cdylib + APK):** `tools/android/build-lib.sh fast` с NDK r27c собирает `libferrum_machina.so`
  (ELF 64-bit ARM aarch64, выравнивание страниц 16 КБ; страницы 16 КБ — Android 15+). В CI джоба `android arm64`
  собирает **debug APK** (~45 МБ, артефакт `ferrum-machina-android-debug`). Локально Gradle не запускался (нет JDK/SDK);
  на устройстве/эмуляторе APK ещё не проверялся.
- **CI:** все четыре джобы зелёные на одном прогоне — `ubuntu-latest`, `macos-latest`, `windows-latest`
  (сборка `fast` + **207 тестов**) и `android arm64` (cdylib + Gradle `assembleDebug`, APK в артефакте);
  `continue-on-error` снят, джобы обязательные.

- **Android (эмулятор Android 16, API 36, x86_64 + ARM-трансляция, Androidbox):** debug APK из CI установлен
  и запущен; меню, новая игра (`r1m1`), вступление (тап — реплика, удержание — пропуск), HUD, экранный стик
  (газ/тормоз/руль), кнопки КУЗОВ/КАМЕРА/МЕНЮ, кнопка «Назад» = Esc, сворачивание с автосейвом и возврат с
  загрузкой автосейва, подпись «Выйти из игры» — проверены. Данные из `Android/obb/org.ferrummachina.game/game/data`
  при первом запуске переносятся во внутренний `files/game`. **Community Remaster 1.14.1** (ComRem): данные
  собраны `tools/comrem/apply.py` (вариант Remaster + HD-модели/оружие/OST, HD-интерфейс 16:9 1920×1080,
  шрифты схемы Arial 16/14) и залиты в OBB через `tools/android/push-data.sh`; проверены HD-главное меню,
  «Новая игра», вступление, HUD 16:9, `r1m1`, HD-КУЗОВ, HD-КАРТА, игровое меню, стик, кнопки и обзор камеры.
  **Единый APK** (`-PgameAssetsDir=...`, данные ComRem в `assets/game/data` + `game_files.txt`, 872 МБ):
  чистая установка без OBB, распаковка 7972 файлов ~6–7 с, «Новый профиль» → «Создать», HD-меню, `r1m1`,
  HD-HUD и тач-управление — проверены. Обычная сборка из CI без данных — ~28 МБ (`.so` без отладочных
  символов). **Видеокарты без BC (Adreno/Mali):** DXT-текстуры распаковываются на CPU
  (`dds::decode_rgba_mips`), BC запрашивается только если адаптер умеет; распакованные уровни пишутся как
  `Rgba8Unorm` с разметкой 1×1×4 (`upload_level_layout`) — исправлен незапуск на Poco X8 Pro Max (Mali-G925,
  Android 16): главное меню и `r1m1` проверены на реальном телефоне. Release APK подписывается тем же ключом,
  что и debug. Не проверены: звук на
  слух, буфер обмена JNI, видео (нет `ffmpeg` CLI), реальное устройство (кроме этого исправления), моды (SDP,
  Absque Nota, Booster Mod и др. — нужны их данные). **Фон и возврат:** HOME → возврат — кадр игры через ~1 с
  (лог `возврат из фона без перезагрузки карты`), состояние и позиция сохранены; убийство процесса в фоне
  (`am kill`) → запуск продолжает с автосейва `r1m1` (~14 с холодный старт), метка снимается. **ОГОНЬ+прицел:**
  удержание ОГНЯ и ведение пальца по кнопке поворачивает камеру (снимки до/после, средняя разница 30,6).
  **Скорость (эмулятор):** распаковка данных 6–7 → 1,8–2,6 с; загрузка `r1m1` из меню **1,69 с** (в начале работы 3,3 с,
  A/B 4,76 → 3,61/4,31 с), от «Новая игра» до катсцены **2,26 с**; меню от `видеокарта` до «игрок пересел» 5,10 → **2,91 с**
  (от чтения уровня 4,11 → **3,51 с**). Меры: кэш WGSL-модулей, перенос `UiPass` и независимых от карты проходов/конвейеров/
  кэшей моделей и частиц в `for_level` (`RendererCarry` + `Reusable`), параллельные статические модели/трава/11 задач
  проходов, общие таблицы мира (`WorldStatic`), кэш `SharedShape` и статичные коллайдеры карты без родительского тела,
  параллельный `Level::load`, кэши XML/таблиц имён (включая звук и скрипты), системные шрифты Android напрямую без
  `fontdb`, кэши `.psys` и текстур частиц (в меню — фоновый поток), общий кэш GAM (`gam::Model::shared`) и
  `effects::Library`, заставка и сборка рендера меню параллельно, Vulkan-инициализация параллельно меню и звуку,
  `Hud::new` параллельно карте, фоновое освобождение старого рендера/уровня/HUD, запись уровней текстур без склейки,
  кэш мипов тайлов между картами, параллельный `soil_texture`, иконки HUD через фоновый загрузчик, ленивые конвейеры
  SSR и параллельная подготовка частей машины игрока вместе с `add_statics`. Цель ≤1 с на эмуляторе
  пока не достигнута (осталось: первый `Renderer::new` меню — шейдеры/проходы, `Drive::new` — `add_statics` и модель машины,
  `World::load::collect`, `preload_interface` меню, первый шаг/кадр после загрузки, старт GPU/аудио/заставки); на реальном
  устройстве скорость не измерялась.

Ещё не проверено вживую: окно/ввод/захват мыши и звук на Linux (Wayland/X11), живые окна Windows/macOS,
реальное Android-устройство.

## План дальнейшей доработки

- [x] Ubuntu CI (сборка + 199 тестов) — зелёный; [ ] прогон macOS/Windows/Android до зелёного и добавление
      Android-джобы в `.github/workflows/ci.yml`.
- [x] Каркас Android: `lib`+`bin`, `android_main`, поиск данных, шрифты `/system/fonts`, сборка `libferrum_machina.so`
      с NDK r27c; [x] touch-ввод и экранные органы управления (`src/touch.rs`), жизненный цикл с автосейвом,
      буфер обмена JNI, Gradle-проект и debug APK в CI, единый APK с данными ComRem (проверено на эмуляторе);
      [ ] реальное устройство, видео Android, IME, x86_64, release-подпись/AAB (`STACK.md`).
- [x] Убрать `windows` crate и `d3dcompiler_47.dll`: `.fx` на всех ОС идёт через `libvkd3d-shader`.
- [ ] Поддержка `.fx` в полном объёме: vkd3d-shader 1.11 не тянет `sampler_state` и
      `uniform initializer` — нужна версия 2.x или вендоринг; тесты на реальных `.fx` модов.
      (Либо собственный кроссплатформенный компилятор `.fx`/HLSL.)
- [ ] Аудит оставшихся прямых `std::fs::read` в загрузчиках данных — провести через `ci::resolve`.
- [ ] Живое окно и звук: Wayland, X11, Windows; проверить `Locked`-захват мыши на Wayland.
- [x] Community Remaster 1.14.1: интеграция данных (`tools/comrem/apply.py`), проверка на Android-эмуляторе
      (HD-интерфейс 16:9, модели, карта, снаряжение, стик/камера/кнопки); [ ] моды (SDP, Absque Nota, Booster Mod
      и др. — нужны данные).
- [ ] Собственные имена для остальных файлов движка при необходимости (без потери совместимости
      сейвов/профилей).
- [ ] Кроссплатформенные релизные сборки (Linux tar.gz/AppImage, macOS bundle, Windows zip).
