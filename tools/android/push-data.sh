#!/usr/bin/env bash
# Заливка данных игры (с Community Remaster) в OBB приложения Ferrum Machina на Android.
# Данные игры в APK не входят (лицензия): папка `data` кладётся в OBB, а при первом запуске
# приложение копирует её во внутренний `files/game` (OBB доступен только на чтение).
#
# Использование:
#   tools/android/push-data.sh <папка игры с data> [serial]
#     например: tools/android/push-data.sh /home/cheviiot/Project/Games/hta-comrem emulator-5580
# После заливки, чтобы приложение перечитало данные:
#   adb [-s serial] shell pm clear org.ferrummachina.game   # сотрёт и сохранения/профили игры!
#   adb [-s serial] shell am start -n org.ferrummachina.game/android.app.NativeActivity
set -euo pipefail
GAME="${1:?нужна папка игры с data}"
SERIAL="${2:-}"
if [ ! -f "$GAME/data/config.cfg" ]; then
    echo "нет $GAME/data/config.cfg" >&2
    exit 2
fi
ADB=(adb)
[ -n "$SERIAL" ] && ADB+=( -s "$SERIAL" )
OBB="/sdcard/Android/obb/org.ferrummachina.game/game"
# Потоковый tar быстрее adb push на тысячах мелких файлов; tar есть в toybox на Android 7+.
"${ADB[@]}" shell "rm -rf '$OBB/data' && mkdir -p '$OBB/data'"
tar -C "$GAME" -cf - data | "${ADB[@]}" shell "tar -xf - -C '$OBB'"
"${ADB[@]}" shell "chmod -R a+rX '$OBB/data'"
echo "Данные залиты в $OBB/data."
echo "Чтобы приложение скопировало их заново: ${ADB[*]} shell pm clear org.ferrummachina.game (сотрёт сохранения/профили)."
