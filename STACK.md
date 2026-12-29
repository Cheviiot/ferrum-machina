# Стек Ferrum Machina: десктоп (Linux / Windows / macOS) и Android

Цель — один код и один набор библиотек на всех платформах, без «на Windows работает, на остальных
заглушка». Всё, что специфично для ОС, изолировано в маленьких платформенных адаптерах.

## Ядро и сборка

- **Rust** (edition 2021, stable), единая ветка `main`.
- Крейт разделён на **`lib` + тонкий `bin`**:
  - `ferrum_machina` (`src/lib.rs`, `crate-type = ["cdylib", "rlib"]`) — всё ядро и `pub fn run()`;
  - `ferrum-machina` (`src/main.rs`) — тонкая десктопная точка входа (`ferrum_machina::run()`);
  - `android_main` (в `src/lib.rs`, `cdylib`) — точка входа Android NativeActivity.
- Версия/подпись — `RELEASE` в `src/lib.rs`; правила форка — `CLAUDE.md`, статусы — `CROSSPLATFORM.md`.
- Профили: `fast` (без LTO, для проверок и CI), `release` (LTO, для релизов).
- Штатная сборка: `cargo build --profile fast --target-dir target/agent`,
  тесты: `cargo test --profile fast --target-dir target/agent -- --test-threads=1`.

## Кроссплатформенные подсистемы

| Подсистема | Библиотека / решение | Linux | Windows | macOS | Android |
|---|---|---|---|---|---|
| Окно, ввод, жизненный цикл | `winit 0.30` (+ `android-activity 0.6` через фичу `android-native-activity`) | X11/Wayland | Win32 | AppKit | NativeActivity |
| Графика | `wgpu 24` + WGSL (Vulkan/GLES/DX12/Metal) | Vulkan | DX12/Vulkan | Metal | Vulkan/GLES |
| Физика | `rapier3d 0.22` (вендорен, патч трения ODE) | да | да | да | да |
| Скрипты | `mlua 0.10` (Lua 5.1, vendored C) | да | да | да | да (NDK clang) |
| Звук | `cpal 0.15` (ALSA / WASAPI / CoreAudio / AAudio через `oboe`) + `lewton` (Vorbis) | ALSA | WASAPI | CoreAudio | AAudio/Oboe |
| Шрифты | `fontdb` (системные шрифты) + `ab_glyph`; на Linux сначала `fc-match` | да | да | да | `/system/fonts` (Roboto/Noto) + алиасы |
| Ввод | `winit` клавиатура/мышь; на Android/тачскринах — `src/touch.rs` (касание → мышь в меню; стик и кнопки в езде) | да | да | да | да (тач) |
| Графика кнопок тача | свои спрайты `assets/ui/touch/*.png` (17 PNG v2: 4 круглые кнопки действий + 4 активных, 3 квадратные плиты верхнего бара + 3 активных, стик 3; сгенерированы встроенным `image_gen` Codex по HUD-референсу и `docs/ui/TOUCH_UI_PROMPTS.md`): `build.rs` встраивает их (`TOUCH_ASSETS`), `src/touch.rs` лениво декодирует и рисует кнопки/стик и активные состояния; без файлов — процедурные кружки | да | да | да | да |
| Буфер обмена | `arboard 3` (десктоп), JNI `ClipboardManager` (Android) | X11/XWayland | Win32 | AppKit | JNI `ClipboardManager` |
| Шейдеры данных игры (DX9) | MojoShader (C, `cc` везде) + `naga`; `.fx` — `libvkd3d-shader` через `dlopen` | `.so.1` | `vkd3d-shader.dll` | `.dylib` | `libvkd3d-shader.so` в APK (опц.) |
| Блум | свой `ps_1_1`-ассемблер + MojoShader/Naga | да | да | да | да |
| Видео (WMV) | `ffmpeg` CLI на десктопе (`EXM_FFMPEG`) | да | да | да | пока пропускается (план: libav/FFmpeg .so) |
| Пути данных | `Game::locate` + `ci::resolve` (регистронезависимо) | `--game`, `EXM_GAME`, cwd/pre.exe | да | да | `Android/data/<pkg>/files/game`, internal `files/game` |
| Логи | `exm_perf.log`/`exm_crash.log` в корне игры; `android_logger` на Android | да | да | да | logcat + файлы |
| Аллокатор | `mimalloc` | да | да | да | проверить с NDK (при проблемах отключается) |

## Android: как собирать и запускать

Инструменты: Rust targets `aarch64-linux-android` (и `x86_64-linux-android` для эмулятора),
Android NDK r27+ (clang для C-зависимостей: Lua, Oboe, MojoShader), `cargo-ndk`, Gradle/AGP.

```sh
rustup target add aarch64-linux-android
export ANDROID_NDK_HOME=$PWD/target/local/android-ndk/android-ndk-r27c   # или $HOME/Android/Sdk/ndk/...
tools/android/build-lib.sh fast            # cargo build --lib + копия в android/app/src/main/jniLibs/arm64-v8a/
# → target/android/aarch64-linux-android/fast/libferrum_machina.so (ELF 64-bit ARM aarch64)

# Debug APK (нужны JDK 17 и Android SDK с build-tools 34; Gradle 8.9):
gradle -p android assembleDebug
# → android/app/build/outputs/apk/debug/app-debug.apk
```

Скрипт `tools/android/build-lib.sh [fast|debug|release] [arm64-v8a|x86_64]` сам выставляет переменные NDK
(`CC_*_linux_android`, `AR_*`, линкер) и `build.rs` добавляет `-Wl,-z,max-page-size=16384` (Android 15+, страницы 16 КБ).
**Проверено на эмуляторе Android 16 (API 36, x86_64 + ARM-трансляция, Androidbox):**
- CI собирает **debug APK** без данных (артефакт `ferrum-machina-android-debug`, ~28 МБ: `.so` после
  `llvm-strip --strip-unneeded` 25,6 МБ вместо 201 МБ с отладочными символами), установка `adb install -r
  app-debug.apk` работает (постоянный `android/app/debug.keystore`), запуск `NativeActivity` — ок.
- Данные игры: `data` лежит в `Android/obb/org.ferrummachina.game/game/data` (OBB читается приложением);
  при первом запуске движок копирует их во внутренний `files/game` (6985 файлов, 0.9 ГБ за ~2.5 с на эмуляторе) —
  туда же пишутся профили, сейвы и настройки (OBB только для чтения: запись туда даёт `Permission denied`).
- Главное меню с лайтмапами, «Новая игра» → выбор сложности → загрузка `r1m1` (~5.3 с), вступление с репликами,
  тап по экрану — следующая реплика, удержание ≥0.7 с — пропуск катсцены, окно помощи, HUD.
- Экранные органы управления: стик (вверх — газ, вниз — тормоз, влево/вправо — руль — машина едет и
  поворачивает), кнопки КУЗОВ (открывает снаряжение), КАМЕРА, МЕНЮ (игровое меню), «Назад» (Android) = Esc.
- Меню игры: подпись «Выйти из игры» (замена «Выйти в Windows»).
- Сворачивание (HOME): автосейв `auto_00000000` во внутренний каталог; возврат в приложение: окно/мир
  пересоздаются и автосейв загружается (продолжение с того же места).
- **Community Remaster 1.14.1** (ComRem, `CommunityRemaster-1.14.1-250112a.zip` с GitHub
  `DeusExMachinaTeam/EM-CommunityPatch`): данные игры собраны скриптом `tools/comrem/apply.py` (копия
  оригинала 1.02 + `patch/`, `remaster/data/`, опции `hd_gun_models`/`hd_vehicle_models`/`ost_remaster` +
  правки ComMod для HD-интерфейса: пути `dialogs_16_9`/`ico_hd`/`frames_hd`/`levelinfo_hd` в `config.cfg`,
  `g_impostorThreshold=1000`, `r_width/r_height=1920x1080`, `globalproperties.xml` 18×300/70/422×422/0.2,
  шрифты схемы `uischema2.xml` Arial 16/14 вместо SM_Tahoma 12/10). Бинарные патчи `hta.exe` (гравитация
  -19,62, friendly fire, лимит скинов) движку не нужны — механики уже по ComRem. На эмуляторе проверены:
  HD-главное меню 1920×1080, «Новая игра», вступление, HUD 16:9, `r1m1` (динамические квесты, караваны),
  КУЗОВ (HD-снаряжение), КАРТА (HD-карта), игровое меню («Выйти из игры»), стик, кнопки, обзор камеры.
  Заливка данных в OBB: `tools/android/push-data.sh <папка игры> <serial>` (потоковый tar), затем
  `adb shell pm clear org.ferrummachina.game` для повторного переноса OBB → `files/game`.
- **Единый APK** (данные игры + ComRem внутри APK, OBB не нужен):
  - `tools/android/make-bundle-assets.py <папка игры> <assets>` делает жёсткие ссылки `game/data/...`
    (без `profiles`, `exm_config.xml`, `config.cfg_`, `mod_manifest.yaml`) и список `game_files.txt`
    (7972 файла, 1,12 ГБ). Папки с именем на `_` пропускаются: aapt2 их в APK не кладёт (в данных это
    только неиспользуемая `models/roads/_road_country`), список совпадает с содержимым APK.
  - Сборка: `gradle -p android assembleDebug -PgameAssetsDir=<assets>` (без свойства — обычный APK без
    данных, как в CI). `src/lib.rs::copy_bundled_game` читает `assets/game_files.txt` (AAssetDir не
    перечисляет подпапки) и при первом запуске распаковывает `assets/game/data` во внутренний
    `files/game` (на эмуляторе 7972 файла за ~6–7 с, Toast о распаковке); если данных в APK нет —
    прежний путь OBB/внешнего каталога. Профили и сейвы не вшиваются: при чистой установке игра
    предлагает создать профиль.
  - Проверено на эмуляторе Android 16: чистая установка `adb uninstall` + `install -r`, OBB удалён,
    распаковка 0 пропусков, HD-меню, «Новый профиль» → «Создать», «Новая игра» → `r1m1` (~7,6 с), HD-HUD,
    стик/кнопки/обзор камеры; APK 872 МБ (debug-подпись, `sha256 0bcfb534…`), сохранён как
    `target/local/ferrum-machina-android-release.apk` (825 603 232 байт / 825,6 МБ, `sha256 f884ce7c…`, debug-ключ; внутри репозитория, `target/` в `.gitignore`;
    копия — umbrel `/Home/Downloads/ferrum-machina-android-release.apk`). В APK входят
    лицензионные данные игры и ComRem — только для личного использования, не для публикации.
  - **Видеокарты без сжатых текстур BC (Adreno/Mali на реальных телефонах):** `render::create_device` больше не
    требует `TEXTURE_COMPRESSION_BC` (раньше `request_device` падал на телефоне — «не запускается» на Poco X8 Pro
    Max); если адаптер BC не умеет, DXT1/3/5 распаковываются на CPU (`dds::Texture::decode_rgba_mips` → RGBA8, все
    мипы), на эмуляторе/десктопе BC используется как раньше. Проверка: тест `decode_rgba_mips_covers_every_level`,
    снимок `r1m1` с `EXM_NO_BC=1` против обычного (средняя разница 0,11 из 255). Разметка уровня для
    `Queue::write_texture` — `upload_level_layout`: распакованная на CPU BC-текстура лежит как `Rgba8Unorm`
    (блоки 1×1×4, а не 4×4 DDS), иначе wgpu паникует на `write_texture` (незапуск на Mali/Adreno); тест
    `upload_layout_matches_texture_format_when_bc_decoded_on_cpu`. Проверено на реальном Poco X8 Pro Max.
  - Локальная сборка (на машине владельца): JDK 17, Android SDK platform 34 + build-tools 34.0.0, Gradle 8.9
    в `target/local/android-build-tools/{jdk,sdk,gradle-8.9}` (кэш Gradle — `GRADLE_USER_HOME=target/local/gradle-home`):
    `JAVA_HOME=target/local/android-build-tools/jdk ANDROID_HOME=target/local/android-build-tools/sdk
    GRADLE_USER_HOME=target/local/gradle-home target/local/android-build-tools/gradle-8.9/bin/gradle -p android
    assembleDebug -PgameAssetsDir=target/local/android-assets`.
  - Все рабочие артефакты (данные игры/ComRem, NDK, assets, тулзы, APK) держим в `target/local/`, а не в
    родительских папках: `target/local/{hta-test,hta-comrem,android-ndk,android-assets,android-build-tools,gradle-home,comrem-dl,ferrum-machina-android-release.apk}`.
- **Скорость загрузки (эмулятор Android 16, ARM-трансляция; до → после):** распаковка данных 7972 файла/1,12 ГБ —
  ~6–7 с → **1,8–2,6 с** (`copy_bundled_game`, 8 потоков); кэш модулей WGSL на устройство `cached_shader_module` (разбор Naga
  вне блокировки); `Renderer::for_level` переносит из старого рендера всё, что не зависит от карты: `UiPass`, проходы и
  конвейеры (`RendererCarry` + `Reusable`: SSR, AO, froxel, vclouds, god_rays, contour, post/film/grade, envcube, planar +
  refraction, тени, конвейеры сцены, `ParticlePass`), кэши подвижных моделей и частиц (`dynamic_cache`, `dynamic_parts`,
  логотипы). Корректность переноса держится на дедупликации `BindGroupLayout` в wgpu (одинаковые разметки групп дают один
  ресурс). В `Renderer::new`: статические модели готовятся параллельно (`TextureCache` и `game_fx` под мьютексами, DDS и
  загрузка вне блокировки), 11 задач в `thread::scope` (SSR/AO, небо/эффекты, свет/пост, вода, envcube, тени, сцена, частицы,
  ландшафт×2, логотипы), трава (`grass::load`) считается в общем пуле и виды травы готовятся параллельно. `Hud::new` идёт
  параллельно загрузке карты; старый рендер/уровень/HUD освобождаются в фоне (`spawn_drop`). Общие на запуск таблицы мира
  (`WorldStatic`: `Catalog`, аффиксы, гаджеты, слоты, `load_points`, `default_parts`, привязки, `walker_props`,
  `prefab_children`, `property_defaults`…); общий кэш разобранных GAM `gam::Model::shared` для статики, физики и подвижных
  моделей; общий кэш `effects::Library`. `Physics::add_statics` строит формы столкновений (тримеш + геомы) один раз на
  (модель, масштаб) как `SharedShape`, ломаемые ставятся одним проходом (`grounded_breakable_places`,
  `Renderer::set_placements` — один `queue.write_buffer` на модель). `Level::load` параллельно читает воду, тайлы, дороги,
  `world.xml`, сцену и служебные списки. XML интерфейса/схем/скриптов/квестов кэшируется `xml::load_shared` (проверка размера
  и времени файла), `load_names`/`load_forms` — готовые таблицы. Частицы: кэш разобранных `.psys` (`System::load` по
  файлу) и глобальный кэш загруженных текстур (`cached_particle_texture` на устройство). Android: системные шрифты ищутся
  прямыми файлами `/system/fonts` (`android_font_candidates`: Roboto/Droid Sans/…) без сканирования всего каталога через
  `fontdb` (~0,4 с на эмуляторе). Заставка перерисовывается не чаще раза в 250 мс; `World::collect` ищет `Runtime` один раз
  на объект. Дальше: заставка и первый `Renderer::new` меню идут параллельно, инициализация Vulkan — параллельно меню и
  звуку; статичные коллайдеры карты вставляются без родительского тела (`ColliderSet::insert`), `upload_texture` пишет
  уровни напрямую без склейки в один `Vec`, `has_alpha` BC1 проверяет индексы блока битовой маской; мипы тайлов ландшафта
  кэшируются на процесс (палитры карт общие: у mainmenu и r1m1 15 тайлов из 20), `soil_texture` считается по строкам в
  потоках; в главном меню ни определения, ни текстуры, ни модели частиц не разбираются до первого кадра — `Renderer::preload_step`
  собирает их порциями после показа (в карту кэш переносится `RendererCarry`); иконки HUD (~41 МБ) не грузятся синхронно
  (их читает фоновый загрузчик при первом показе), XML звука/скриптов — через `load_shared`, `World::collect` берёт класс
  из таблицы мира и ищет `Runtime` один раз; конвейеры SSR и `EnvCube` (нужен только для «Динамические отражения») создаются
  лениво, конвейеры теней источников — при первом источнике (`LightPass::ensure_pipelines`); в `Renderer::new` и `preload_interface`
  грузятся только текстуры первого экрана меню/HUD (`Menu::screen_texture_paths`, спрайты HUD), остальные окна меню читаются
  фоном после первого кадра; `GameBloom` кэширует собранный из DX9 `.asm` WGSL и регистры в `bloom_<хеш>.txt`; `Game::open`
  параллелит разбор `animmodels.xml` и прототипов, уровень/раскладка/консоль/цикл событий идут одновременно в `run`, `Hud::new`
  — параллельно старту скриптов меню, `Replies::shared` (`Arc`) не перечитывает 1332 реплики, `LevelInfos` кэшируется,
  `read_scene_raw` использует общий `load_shared`; в главном меню не строятся твёрдые тела и ломаемые (`Physics::add_statics_menu`),
  `Physics::add_statics` считает уникальные формы столкновений параллельно, `Unit::new` прогревает модели частей параллельно;
  обработанная сцена карты (`read_scene_shared`) кэшируется как `Arc<Element>` (её читают уровень, реестр, города, странники и
  зоны без повторной копии 9 тыс. объектов), `Planar` (зеркало воды) создаётся только для `Ssr`/`Dynamic` отражений,
  конвейеры звёзд/трассеров сцены — по надобности, `World::load` идёт на главном потоке, пока в соседнем собирается
  `Renderer::new`/`Renderer::for_level` (`start_scripts_with_world`).
- **Реальное устройство Poco X8 Pro Max (Dimensity 9500s, Mali-G925-Immortalis MC11, Android 16 / HyperOS 3):** BC-текстур
  нет (DXT распаковываются на CPU, `upload_level_layout` — блоки 1×1×4 для `Rgba8Unorm`), лучи (`ray_query`) есть.
  **Кэш конвейеров Vulkan на диске** (`render::init_pipeline_cache`/`save_pipeline_cache`, `Features::PIPELINE_CACHE`):
  Mali/Adreno компилируют шейдеры при каждом запуске; с `VkPipelineCache` в `game.root/shader_cache/<версия>/<ключ>.bin`
  тёплый `Renderer::new` меню на Poco: ~6,3 → **0,46 с** (замер до разряда батареи телефона). **Кэш разобранного Naga IR**
  (`cached_shader_module`, `wgpu` feature `naga-ir`, `naga` features `serialize`/`deserialize`, `bincode`): рядом
  `naga_<хеш>.bin` (магия/длина/контрольная сумма FNV-1a; битый файл ловится областью ошибок и разбирается заново);
  на десктопе 36 файлов/2,4 МБ, снимок `r1m1` байт-в-байт; нативный `Renderer::new` 0,29 → 0,23 с. **Звук**: `Audio::new`
  читает SoundGroups/sounds/music/effects/radio/схему UI параллельно (`thread::scope`), `Library::shared` общий с рендером;
  `Sound` открывает `cpal`/AAudio-поток в фоновом `StreamThread` (`cpal::Stream` не `Send`), поэтому ~0,2–0,6 с открытия
  устройства и разбор XML не в критическом пути. **Лучи**: первый кадр после загрузки BLAS не строит (`RayTrace::update`,
  `build_budget`/`build_models`: 12 тыс. треугольников и 3 модели на кадр, адаптация под 3–8 мс сборки), недостающие
  модели собираются следующими кадрами; первый кадр меню с лучами на Poco ~92 мс вместо ~620 мс в фазе 9 (снимок
  `--shot` дорисовывает до готовности, хеш `502a7bc6…` тот же). Дополнительно: Vulkan-инстанс и поверхность
  создаются в потоке видеокарты (на Poco ~0,1 с ушло с главного потока), дороги/обрывы строятся параллельно, формы
  ломаемых кэшируются по (модель, масштаб, размер), модели частиц предзагружаются параллельно (кэш переносится
  в карту через `RendererCarry`), иконка окна на Android не разбирается; текстуры первого экрана меню/HUD предзагружаются в `UiPass`/`preload_interface` (остальные окна меню — фоновым загрузчиком после первого кадра); `xml::load_shared` — общий кэш на процесс (`Arc<Element>`), XML окон меню разбираются параллельно с `Ui::new`, таблица рамок/фонов/панелей (`load_frames`) кэшируется на процесс; `animmodels.xml`, `globalproperties.xml`, `PostEffects.xml` читаются через общий `load_shared` (не переразбираются в потоках); `Ground::new` — в параллельной сборке рендера; фоновый прогрев файлов отложен на 2 с после показа; `LevelInfos::load` кэшируется на процесс; ускорен CPU-декодер BC (полные блоки без проверок на пиксель) и убрана лишняя копия мипов RGBA8 в `upload_texture`. На Poco тёплый старт меню (до этих мер)
  ~1,5–2 с, загрузка сейва `r1m1` из меню **1,64 с**; замеры после разряда батареи (6 %) идут под троттлингом и для
  оценки не годятся. Замеры: загрузка `r1m1` из меню **1,68–1,69 с** на эмуляторе под нагрузкой хоста
  7–10 (в начале работы 3,3 с; A/B старого и нового APK 4,76 → 3,61/4,31 с), от «Новая игра» до катсцены **2,26 с**
  (хвост после карты 0,52 с); меню от `видеокарта` до «игрок пересел» 5,10 → **2,91 с**, от чтения уровня до меню
  4,11 → **3,51 с**. На реальном устройстве скорость не измерялась — нативный CPU там быстрее ARM-трансляции эмулятора.
  **Меры 29.12 (эмулятор Android 16):** тёплый первый кадр меню 4,07 → **2,80–2,84 с** (с временными метками), затем
  **~2,6 с** (чистая сборка: «каталог→игрок пересел» 2,29 с + ~0,33 с до кадра); загрузка `r1m1` из меню **1,60–1,66 с**;
  нативный тёплый `Renderer::new` с кэшем `GameBloom` 0,39 → 0,25 с; 209 тестов, `--shot r1m1` `502a7bc6…`. Финальный APK:
  `sha256 f884ce7c243485ae1975e8cd7dc0ed936aef295320346a6e795f8aacbce9cb15`, 825 603 232 байт, обновлён в umbrel.
  На Poco новые меры **не проверялись** (телефон не подключён, `adb devices` пуст); цель ≤1 с на устройстве не подтверждена.
  Осталось тяжёлым (после мер 29.12): первый `Renderer::new` меню (шейдеры/проходы, статика и текстуры ~0,9–1,0 с на
  эмуляторе), `World::load`/`start_scripts` (после `read_scene_shared` и переноса `World::load` под рендер — ~0,3–0,4 с),
  первый `Drive::sync` (~0,25 с), первый кадр (~0,22 с), старт GPU/меню (~0,33 с вместе с Vulkan) и путь до
  `Renderer::new` (~0,7 с); на Poco новые меры не проверялись.
  **Меры 29.12 (третья серия, эмулятор Android 16):** `Game::open` с раскладкой и настройками ушёл в фоновый поток до `run_app`
  (`GameSlot`), а окно/меню/звук/GPU/уровень/консоль готовятся параллельно; `Game::open` ускорен параллельным разбором
  XML прототипов, одним разбором `globalproperties.xml`, `prototype_attr` без промежуточного `Vec`, предрасчётом свойств
  прототипов в `Catalog::load` и списком имён `world_static`; `World` и `Script::new` стартовой карты собираются на главном
  потоке, пока `Renderer::new` доделывает статику (`drive::prebuild_start`, `start_scripts_prebuilt`), отношения — общий `Rc`;
  `ci::resolve` кэширует результаты и листинги каталогов (медленный `read_dir` без удержания мьютекса); `roads::load_sets`
  разбирает уникальные `.gam` дорог параллельно; `ui::model::register` резолвит пути только нужных окон; `TextureCache`
  через `OnceLock` исключает двойную загрузку текстур; `spawn_scripted` параллельно греет модели пустышек/людей
  (`prefetch_looks`), границы берутся из `gam::Model::shared`; потоки кадра (`worker::prewarm`) и XML постэффектов/тайлов
  греются заранее. Дисковый кэш разобранного XML (бинарное дерево) проверялся и отменён: на эмуляторе чтение и декодирование
  вышло медленнее разбора cp1251. Замеры: тёплый первый кадр меню ~2,1–2,2 с (профильная сборка 2,14–2,19 с; метка
  «каталог→игрок пересел» 1,74–1,76 с), `am start -W` 463–489 мс против 570–620, `r1m1` из меню **1,45 с**; 209 тестов,
  `--shot r1m1` `502a7bc6…`. Взаимодействие на эмуляторе: ленивые окна меню (настройки с вкладками, загрузка, профиль,
  титры) открываются без ошибок в logcat, `r1m1` из «Новая игра», HUD `КУЗОВ`/`КАРТА`/`МЕНЮ` реагируют; звук в логе
  `звук: default, 44100 Гц, каналов 2`, на слух не проверялся. Финальный APK:
  `sha256 1e93ac7de238f16ab0f6344d7e414879870ae6676a844bd4eee080acc1d2db72`, 825 608 608 байт, в `target/local` и umbrel.
  На Poco не проверялся (телефон не подключён, `adb devices` пуст); цель ≤1 с на устройстве не подтверждена.
  **Меры 29.12 (четвёртая серия, эмулятор Android 16):** `GameBloom` и `Ocean` — явные группы привязки и SPIR-V-кэш
  (`spv_<хеш>.bin`), без Naga-разметки на запуске; статика моделей собирается в общем `thread::scope` с проходами (общие
  текстуры/сэмплеры и `Particles`/вложения кадра — отдельными задачами); кэш конвейеров сохраняется фоновым потоком;
  добавлены кэши `game_registry_<хеш>.bin` (`animmodels.xml`), `cloud_noise_64_v1.bin` (шум объёмных облаков, греется в
  фоновом `warmup`) и `puddles_<хеш>.bin` (карты луж); тайлы ландшафта грузятся одним промежуточным буфером и одной
  отправкой вместо 280 `write_texture` (~0,32 с); `roads::load_sets` пропускает наборы, не упомянутые картой; на Android
  стартовая заставка не строится (системный экран запуска), пиксели `grasspress` выделяются лениво. Тёплый запуск меню:
  `am start -W` 466–481 мс, «каталог→видеокарта» 378–408 мс, «каталог→загружено» 1,27–1,32 с, «каталог→игрок пересел»
  **1,47–1,52 с** (было 1,74–1,76), «каталог→t=0.0» 2,08–2,15 с; `r1m1` из меню **1,40 с**; интерактивно пройдены новая
  игра/сложность/справка/пропуск катсцены и HUD `КУЗОВ`/`МЕНЮ`/`КАРТА`, ошибок wgpu/panic нет (звук на слух не проверялся);
  209 тестов, `--shot r1m1` `502a7bc6…`; финальный APK `68f1f8e8125db1144c82934a081d27f97facd2852046074539cf2bd236d9f62f`
  (825 645 856 байт) в `target/local` и umbrel; на Poco не проверялся (adb пуст), цель ≤1 с на устройстве не подтверждена.
  **Проверка на реальном Poco X8 Pro Max (29.12, HyperOS 3.0/Android 16, Mali-G925, 1280×2772@120, без BC):**
  исправлен холодный запуск после kill в фоне: `resumed` читает имя карты из `currentmap.xml` автосейва (`resume_map_name`),
  а не оставляет `args.map` пустым (было падение `data/maps/.ssl`); первый запуск после установки продолжил автосейв `r1m1`
  за 0,54 с. Тёплый запуск меню: «каталог игры»→видеокарта 71–92 мс, →«загружено» 416–434 мс, →«игрок пересел»
  429–449 мс, →`t=0.0` 538–575 мс; `am start -W` 139–210 мс после прогрева; `r1m1` из меню — **0,47 с**. Интерактивно:
  новая игра/сложность/r1m1, пропуск катсцены, помощь «Нет», HUD `КУЗОВ`/`МЕНЮ`/`КАРТА`, настройки; ошибок wgpu/panic нет;
  звук открыт (`default, 44100 Гц, 2 канала`), на слух не проверялся. 209 тестов; финальный APK
  `859dd3d2c8e1fbc91d4f6fbd626151d521d0a79705bc47b1d770c8d237cf935a` (825 647 392 байт) в `target/local` и umbrel;
  цель ≤1 с на устройстве подтверждена.
  **29.12, вид земли и травы:** `weatherdetail.xml` карт пишет имена лайтмапов/облаков в виндовом регистре
  (`lightmap_dayTime_r1m1.dds`), а файлы на диске — `lightmap_daytime_r1m1.dds`; `is_file()` на Android/Linux отбрасывал
  их, лайтмап не грузился (`лайтмап карты не найден — ландшафт будет без цвета`) и земля выглядела выцветшей/зимней.
  Пути в `Level::load` и `Weather::lightmap_at`/`clouds_at`/`stars` разрешаются через `ci::resolve`; на эмуляторе лайтмап
  находится, нативный `--shot r1m1` `b87e84e9…`, 209 тестов. APK
  `400423062a0b207c5e24e2488da31efa7e8828b694c508e8bb389638e7352da6` (825 647 904 байт) в `target/local` и umbrel;
  на Poco установка не завершилась — телефон отключился, вид на устройстве не проверен.
- Рендер: Vulkan (RADV Phoenix через ARM-трансляцию), ~30 мс/кадр на эмуляторе; блум и прибой загружаются.
- Не проверено на Android: звук на слух, буфер обмена JNI, видео (на Android нет `ffmpeg` CLI — ролики
  пропускаются, задача 607), реальное устройство (Mali/Adreno), моды (SDP, Absque Nota, Booster Mod и др.,
  задача 612 — нужны их данные).

Структура APK (план, Gradle-проект в `android/`):

- `lib/arm64-v8a/libferrum_machina.so` — cdylib;
- `AndroidManifest.xml`: `android.app.NativeActivity`, `android:screenOrientation="landscape"`,
  `android:configChanges="orientation|keyboardHidden|screenSize"`, тема без ActionBar;
- `minSdkVersion 26`, `targetSdkVersion 34+`; пакет, например `org.ferrummachina.game`;
- данные игры в обычном APK не входят: пользователь кладёт папку `data` (лицензионная копия; для
  ремастера — подготовленную `tools/comrem/apply.py`) в **`Android/obb/org.ferrummachina.game/game/data`**
  (`tools/android/push-data.sh <папка игры> <serial>` / файловый менеджер) — движок найдёт её сам
  (`obb_path()/game`); в едином APK (`-PgameAssetsDir=...`) данные лежат в `assets/game/data` и
  распаковываются при первом запуске. OBB доступен приложению только на чтение, поэтому при первом запуске `data`
  автоматически переносится во внутренний `files/game` (туда движок пишет профили, сейвы, настройки);
  прогресс — в logcat (`Ferrum Machina: перенос данных игры…`). Внутренний каталог также можно заполнить
  через `run-as` (debug) — `tools`/`adb`; внешний `Android/data/<pkg>/files` приложению на Android 11+
  может быть не виден. В будущем — импорт zip через SAF.

Что уже сделано для Android в коде:

- `src/lib.rs`: `android_main(app)`, `create_event_loop()` с `with_android_app`, `android_logger`;
- сборка `cargo build --lib --target aarch64-linux-android` с NDK r27c проходит — получен `libferrum_machina.so`
  (ELF 64-bit ARM aarch64; проверено на этой машине); на устройстве/эмуляторе ещё не запускалось;
- `Game::locate`: поиск игры в `external_data_path()/game`, `external_data_path()`,
  `internal_data_path()/game`, `internal_data_path()`, плюс `EXM_GAME` на всех ОС;
- шрифты: `fontdb` сканирует `/system/fonts`, `/product/fonts`, алиасы Roboto/Noto/Droid;
- звук: `cpal` на Android собирается с Oboe/AAudio (нужен NDK при сборке);
- прицеливание при зажатой атаке: ведение пальца по кнопке ОГОНЬ вращает камеру/прицел (`Touch::aim_touch`,
  `touch_look`) — второй палец остаётся на стике, хватает двух пальцев;
- ввод (`src/touch.rs`): касание в меню/окнах работает как мышь; в езде — экранный аналоговый стик
  (`touch::drive_axes`: мёртвая зона 0,12, кривая руля `t^1.6`/газа `t^1.25`, сглаживание 45/60 мс → `physics::Input`,
  при отпускании плавно в ноль; цифровые импульсы `IM_CAR_ACC/BREAK/LEFT/RIGHT` тоже ставятся) и кнопки
  ОГОНЬ/ГУДОК/РУЧНИК/КУЗОВ/КАРТА/МЕНЮ через штатные импульсы, КАМЕРА — `Drive::cycle_camera` в обход
  `g_switchCameraAllow`; рисуются спрайтами интерфейса;
- жизненный цикл: при `suspended` игра сохраняется в автосейв `auto_00000000` + метка `.android_resume`,
  окно/поверхность и звук отпускаются, мир/рендер/меню остаются в памяти; при `resumed` создаются только новое
  окно и поверхность на том же `wgpu::Instance`/`Adapter`/`Device` (`App::restore_window`) — возврат из фона
  без перезагрузки карты (~1 с до кадра на эмуляторе); если процесс убит в фоне, холодный старт читает метку и
  продолжает с автосейва; метка снимается после возврата/загрузки/выхода в меню/новой игры/выхода;
- буфер обмена: JNI `ClipboardManager` (`getSystemService("clipboard")`) через `ndk_context`;
- Gradle-проект `android/` (NativeActivity, `org.ferrummachina.game`, minSdk 26, targetSdk 34, иконки,
  тема без ActionBar), скрипт `tools/android/build-lib.sh`, CI-джоба `android arm64` собирает debug APK.

Осталось для полноценного Android-релиза:

- [ ] проверить на устройстве/эмуляторе: запуск APK, касания, автосейв при сворачивании, звук, буфер обмена;
- [ ] видео: заменить `ffmpeg` CLI на библиотеку (FFmpeg `.so`; WMV MediaCodec обычно не умеет);
- [ ] системная клавиатура IME для текстовых полей (имя профиля) — сейчас работает только экранная
      с экранными подсказками/внешней клавиатурой;
- [ ] `x86_64` ABI для эмулятора (скрипт поддерживает, в Gradle/CI пока только arm64-v8a);
- [ ] release-подпись и AAB, splash screen Android 12+;
- [ ] проверить `mimalloc`/производительность на Mali/Adreno;
- [ ] хранилище: импорт данных игры через SAF/архив (сейчас копирование в `Android/data/<pkg>/files/game`).

## Десктопная упаковка (план)

- **Windows**: `cargo build --release` → `ferrum-machina.exe` + `ferrum-machina.pdb` рядом; установщик
  через `cargo-packager` (NSIS/MSI) или zip; `ffmpeg.exe` рядом или в `EXM_FFMPEG`.
- **macOS**: `cargo build --release` → `.app`-бандл (`cargo-packager`/`cargo-bundle`), подпись и
  notarization; `ffmpeg` через Homebrew или в бандле.
- **Linux**: бинарник + `.desktop` + иконка; пакеты `.deb`/`.rpm`/AppImage (`cargo-packager`);
  зависимости: Vulkan, ALSA, X11/Wayland, fontconfig, шрифты, `ffmpeg`, опционально `libvkd3d1`.
- **CI** (`.github/workflows/ci.yml`): все четыре джобы обязательные — `ubuntu-latest`, `macos-latest`,
  `windows-latest` (сборка `fast` + тесты) и `android arm64` (сборка `libferrum_machina.so` + debug APK
  `gradle assembleDebug`, артефакт `ferrum-machina-android-debug`). Правила/статусы — `CLAUDE.md` и
  `CROSSPLATFORM.md`, задачи — `TASKS.md`.
