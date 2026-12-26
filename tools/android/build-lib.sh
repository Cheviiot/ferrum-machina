#!/usr/bin/env bash
# Сборка libferrum_machina.so под Android (arm64-v8a) и раскладка в android/app/src/main/jniLibs.
# Использование: tools/android/build-lib.sh [fast|debug|release] [abi]
#   ANDROID_NDK_HOME=/path/to/android-ndk-r27c tools/android/build-lib.sh fast
set -euo pipefail

PROFILE="${1:-fast}"
ABI="${2:-arm64-v8a}"
case "$ABI" in
    arm64-v8a) TARGET=aarch64-linux-android ;;
    x86_64)    TARGET=x86_64-linux-android ;;
    *) echo "Неизвестный ABI: $ABI (ожидается arm64-v8a или x86_64)" >&2; exit 2 ;;
esac
case "$PROFILE" in
    fast|debug|release) ;;
    *) echo "Профиль: fast|debug|release" >&2; exit 2 ;;
esac

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
NDK="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
if [ -z "$NDK" ] || [ ! -d "$NDK" ]; then
    echo "Не задан ANDROID_NDK_HOME (нужен Android NDK r27+)" >&2
    exit 2
fi
TOOL="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
if [ ! -d "$TOOL" ]; then
    TOOL="$NDK/toolchains/llvm/prebuilt/darwin-x86_64/bin"
fi
if [ ! -d "$TOOL" ]; then
    echo "Не найден toolchain NDK в $NDK/toolchains/llvm/prebuilt" >&2
    exit 2
fi

case "$TARGET" in
    aarch64-linux-android)
        UND=$(echo "$TARGET" | tr 'a-z-' 'A-Z_')
        export CC_aarch64_linux_android="$TOOL/aarch64-linux-android26-clang"
        export CXX_aarch64_linux_android="$TOOL/aarch64-linux-android26-clang++"
        export AR_aarch64_linux_android="$TOOL/llvm-ar"
        export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TOOL/aarch64-linux-android26-clang"
        ;;
    x86_64-linux-android)
        export CC_x86_64_linux_android="$TOOL/x86_64-linux-android26-clang"
        export CXX_x86_64_linux_android="$TOOL/x86_64-linux-android26-clang++"
        export AR_x86_64_linux_android="$TOOL/llvm-ar"
        export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$TOOL/x86_64-linux-android26-clang"
        ;;
esac

cd "$ROOT"
cargo build --lib --target "$TARGET" --profile "$PROFILE" --target-dir target/android
OUT_DIR="$ROOT/target/android/$TARGET"
if [ "$PROFILE" = "release" ]; then
    SO="$OUT_DIR/release/libferrum_machina.so"
else
    SO="$OUT_DIR/$PROFILE/libferrum_machina.so"
fi
if [ ! -f "$SO" ]; then
    echo "Не найден $SO" >&2
    exit 1
fi
mkdir -p "$ROOT/android/app/src/main/jniLibs/$ABI"
cp -f "$SO" "$ROOT/android/app/src/main/jniLibs/$ABI/libferrum_machina.so"
# libc++_shared.so из NDK sysroot: C++-зависимости (Oboe/AAudio, Lua, MojoShader) — рядом с движком.
SYSROOT_LIB="$(dirname "$TOOL")/sysroot/usr/lib/$TARGET/libc++_shared.so"
if [ -f "$SYSROOT_LIB" ]; then
    cp -f "$SYSROOT_LIB" "$ROOT/android/app/src/main/jniLibs/$ABI/libc++_shared.so"
else
    echo "Внимание: не найден $SYSROOT_LIB (libc++_shared.so)" >&2
fi
# Отладочные символы (профиль fast наследует debug=1 от release) раздувают .so до ~200 МБ — снимаем их,
# как это делает Gradle для release; динамические символы остаются, .so ~26 МБ.
if [ -x "$TOOL/llvm-strip" ]; then
    "$TOOL/llvm-strip" --strip-unneeded "$ROOT/android/app/src/main/jniLibs/$ABI/libferrum_machina.so"
fi
echo "Готово: android/app/src/main/jniLibs/$ABI/libferrum_machina.so (+ libc++_shared.so)"
