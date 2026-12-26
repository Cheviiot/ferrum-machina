# Linux-порт (форк `Cheviiot/exm-rust`, ветка `linux-port`)

Апстрим `Gnome627/exm-rust` собирается только под Windows (`master`/`dev`). В этом форке движок
адаптируется для запуска и разработки на Linux. Основа — `dev` версии 0.2.4.0.

## Что изменено для Linux

- **Ролики WMV** (`src/video.rs`). На Windows остаётся Media Foundation; на Unix/`not(windows)`
  ролик декодируется через `ffmpeg` (кадры `rawvideo` RGBA, звук `f32le` 48 кГц стерео).
  Нужен `ffmpeg` в `PATH` или путь в переменной `EXM_FFMPEG`. Без `ffmpeg` ручное «Вступление»
  и `PlayVideo` не работают (ошибка в лог), остальное работает.
- **Системные шрифты** (`src/ui/text/unix_font.rs`, `src/ui/text.rs`). На Windows шрифты
  растеризует GDI; на Linux файл шрифта подбирает fontconfig (`fc-match` по имени, весу и
  наклону: Arial, Tahoma, Lucida Console, Impact…), растрирует `ab_glyph` в те же страницы
  `mem:font/…`. Если `fc-match` недоступен — запасной поиск Liberation/DejaVu/Noto в
  `/usr/share/fonts`, `~/.local/share/fonts`, `~/.fonts`. Вариативные шрифты получают вес
  `wght` (bold) и `ital`/`slnt`.
- **Пути данных без учёта регистра** (`src/ci.rs`). XML игры и моды пишут `uiSchema2.xml` там,
  где на диске `uischema2.xml`, и т. п. `ci::resolve` подбирает компоненты пути без учёта
  регистра, как Windows. Используется в `Game::resolve`, `xml::load`, `dds::load`,
  `gam::Model::load`; остальные загрузчики получают пути уже через `Game::resolve`.
- **Иконка окна** (`src/main.rs`): на `not(windows)` окно получает иконку из `exm-rust.ico`
  (на Windows она встроена в exe через `exm-rust.rc`).
- **Буфер обмена консоли** (`src/console.rs`): на Unix — `arboard` (X11/XWayland).

## Сборка

Нужны Rust (stable, `cargo`), C-компилятор и `pkg-config`, а также:

- **ALSA dev** (для `cpal`/`alsa-sys`): Debian/Ubuntu — `libasound2-dev`, Fedora — `alsa-lib-devel`,
  ALT Linux — `libalsa-devel`;
- **Vulkan-загрузчик и драйвер**: `libvulkan1` + `mesa-vulkan-drivers` (или проприетарный драйвер);
- **X11/Wayland** (winit грузит их через dlopen, но библиотеки должны быть в системе):
  `libx11`, `libxkbcommon`, `libwayland-client`; для сборки могут понадобиться `libx11-dev`,
  `libxkbcommon-dev`, `libwayland-dev`;
- **`ffmpeg`** — для роликов WMV;
- **fontconfig + шрифты** (`fonts-liberation`, `fonts-dejavu-core` или аналоги; `fc-match`);
- `pkg-config` для поиска библиотек.

Пример для Debian/Ubuntu:

```sh
sudo apt-get install build-essential pkg-config libasound2-dev libx11-dev libxkbcommon-dev \
    libwayland-dev libvulkan1 mesa-vulkan-drivers ffmpeg fontconfig fonts-liberation fonts-dejavu-core
```

Сборка и тесты (профиль `fast` — как рекомендует `CLAUDE.md`, без LTO):

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --profile fast --target-dir target/agent
cargo test --profile fast --target-dir target/agent -- --test-threads=1
```

Тесты на Linux гонять **в один поток**: параллельный запуск падает SIGSEGV (похоже на
одновременное создание GPU-устройств в тестах рендера).

## Запуск

```sh
./target/agent/fast/exm-rust --game "<папка игры, где лежит data>" r1m1 --skip-intro --shot кадр.png
./target/agent/fast/exm-rust --game "<папка игры>"          # окно, главное меню
```

Пути в аргументах — обычные Linux. Внутри данных игры пути с `\` и любым регистром
преобразуются движком.

## Что проверено на Linux

Машина: ALT Linux 11.2, Rust 1.100.1, AMD Radeon 780M (RADV, Vulkan), GNOME Wayland
(сессия пользователя; запуски ниже — без окна, `--shot`). Данные — лицензионная копия
оригинальной Hard Truck Apocalypse из Steam (без Community Remaster).

- `cargo test -- --test-threads=1`: **198 прошли, 230 пропущено** (пропущенные — снимок ComRem).
  В параллельном режиме тестовый бинарник падает SIGSEGV — гонять в один поток.
- `r1m1 --info`: карта, рельеф, дороги, 6240 моделей, скрипты и Lua читаются.
- `r1m1 --shot --cam 3355 400 3250 0 -15`: кадр отрисован Vulkan (RADV), 169 моделей, 100
  текстур, без ошибок шейдеров.
- `r1m1 --skip-intro --shot … --drive 4`: машина едет, физика, триггеры, квесты, ящики и
  динамические поручения работают; HUD и сообщения рисуются.
- Главное меню (`--shot` без карты): окно «Новый профиль» и меню, системные шрифты
  (Arial → Liberation Sans) отрисованы кириллицей.
- `--video 'data\video\intro_rus_field.wmv' --shot … --drive 30`: ffmpeg-декодер отдал
  кадр 850×638 на 30-й секунде; `logotargem.wmv` открылся с звуком 48 кГц стерео.
- `--help` и сборка `--profile fast` работают.

Ещё не проверено: живое окно (ввод, захват мыши, Wayland/X11), звук через устройство,
ролики в окне через `PlayVideo`, долгие прогоны и моды.

## Ограничения текущего состояния

- **DX9-материалы `.fx` модов и игровой шейдер блума** (`render/dx9.rs`) пока только под
  Windows: на Linux материалы с именами вне встроенного набора получают встроенный материал,
  а вместо игрового `post_composite_ps20.asm` работает встроенный блум.
- **Звук**: только через `cpal`/ALSA; выбор устройства — как в движке.
- **Снимки ComRem-тестов** (`#[ignore]`): нужен снимок `target/test-snapshot-v1`
  (`python tools/freeze_tests.py <папка ComRem>`).
- Исходные данные игры (2005) без CR: нет лайтмапов `lightmap_*.dds` под имена, которые ищет
  движок, поэтому ландшафт в `--shot` светлый; на ComRem проверять отдельно.
