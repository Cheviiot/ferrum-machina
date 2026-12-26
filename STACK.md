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
| Буфер обмена | `arboard 3` (десктоп) | X11/XWayland | Win32 | AppKit | заглушка (план: JNI `ClipboardManager`) |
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
export ANDROID_NDK_HOME=$HOME/Project/Games/android-ndk/android-ndk-r27c   # или $HOME/Android/Sdk/ndk/...
TOOL=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin
export CC_aarch64_linux_android=$TOOL/aarch64-linux-android26-clang
export CXX_aarch64_linux_android=$TOOL/aarch64-linux-android26-clang++
export AR_aarch64_linux_android=$TOOL/llvm-ar
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$TOOL/aarch64-linux-android26-clang
cargo build --lib --target aarch64-linux-android --target-dir target/android
# → target/android/aarch64-linux-android/debug/libferrum_machina.so (ELF 64-bit ARM aarch64)
```

То же через `cargo-ndk`: `cargo ndk -t arm64-v8a -p 26 build --lib --profile fast`. **Проверено:** сборка
`libferrum_machina.so` (debug, NDK r27c) проходит; .so не проверялся на устройстве/эмуляторе, APK ещё не собирается.

Структура APK (план, Gradle-проект в `android/`):

- `lib/arm64-v8a/libferrum_machina.so` — cdylib;
- `AndroidManifest.xml`: `android.app.NativeActivity`, `android:screenOrientation="landscape"`,
  `android:configChanges="orientation|keyboardHidden|screenSize"`, тема без ActionBar;
- `minSdkVersion 26`, `targetSdkVersion 34+`; пакет, например `org.ferrummachina.game`;
- данные игры в APK не входят: пользователь кладёт папку `data` (лицензионная копия) в
  `Android/data/<pkg>/files/game/data` (или `files/game/data` внутри приложения) — движок найдёт её
  сам через `android_game_dirs()`; в будущем — импорт zip через SAF.

Что уже сделано для Android в коде:

- `src/lib.rs`: `android_main(app)`, `create_event_loop()` с `with_android_app`, `android_logger`;
- сборка `cargo build --lib --target aarch64-linux-android` с NDK r27c проходит — получен `libferrum_machina.so`
  (ELF 64-bit ARM aarch64; проверено на этой машине); на устройстве/эмуляторе ещё не запускалось;
- `Game::locate`: поиск игры в `external_data_path()/game`, `external_data_path()`,
  `internal_data_path()/game`, `internal_data_path()`, плюс `EXM_GAME` на всех ОС;
- шрифты: `fontdb` сканирует `/system/fonts`, `/product/fonts`, алиасы Roboto/Noto/Droid;
- звук: `cpal` на Android собирается с Oboe/AAudio (нужен NDK при сборке);
- буфер обмена: на Android временная заглушка (arboard не поддерживает Android).

Осталось для полноценного Android-релиза:

- [ ] touch-ввод: преобразование касаний в мышь + экранные органы управления (виртуальный стик,
      газ/тормоз/руль, кнопки огня/гудка/карты) — без этого игра управляется только с внешней
      клавиатуры/мыши/геймпада;
- [ ] жизненный цикл: `resumed`/`suspended`/`destroyed` — пересоздание поверхности wgpu и
      восстановление состояния при сворачивании;
- [ ] видео: заменить `ffmpeg` CLI на библиотеку (FFmpeg `.so` или MediaCodec; WMV MediaCodec
      обычно не умеет, поэтому скорее FFmpeg);
- [ ] буфер обмена через JNI `ClipboardManager` (и, при желании, системная клавиатура IME);
- [ ] Gradle-проект, иконка, splash, подпись, сборка APK/AAB в CI;
- [ ] проверить `mimalloc` под NDK и производительность на Mali/Adreno;
- [ ] хранилище: импорт данных игры через SAF/архив.

## Десктопная упаковка (план)

- **Windows**: `cargo build --release` → `ferrum-machina.exe` + `ferrum-machina.pdb` рядом; установщик
  через `cargo-packager` (NSIS/MSI) или zip; `ffmpeg.exe` рядом или в `EXM_FFMPEG`.
- **macOS**: `cargo build --release` → `.app`-бандл (`cargo-packager`/`cargo-bundle`), подпись и
  notarization; `ffmpeg` через Homebrew или в бандле.
- **Linux**: бинарник + `.desktop` + иконка; пакеты `.deb`/`.rpm`/AppImage (`cargo-packager`);
  зависимости: Vulkan, ALSA, X11/Wayland, fontconfig, шрифты, `ffmpeg`, опционально `libvkd3d1`.
- **CI** (`.github/workflows/ci.yml`): Ubuntu — обязательный; macOS, Windows и Android (`android arm64`,
  `cargo build --lib --target aarch64-linux-android`) — пока experimental (`continue-on-error`); после стабилизации
  сделать обязательными. Правила/статусы — `CLAUDE.md` и `CROSSPLATFORM.md`, задачи — `TASKS.md`.
