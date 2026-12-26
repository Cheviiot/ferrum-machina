#!/usr/bin/env python3
"""Собрать папку assets для единого APK: `game/data/...` (жёсткие ссылки) + список `game_files.txt`.

Gradle подхватывает её свойством `-PgameAssetsDir=<папка>` (см. `android/app/build.gradle`), и APK
становится самодостаточным: при первом запуске движок распаковывает `assets/game/data` во внутренний
`files/game` (см. `copy_bundled_game` в `src/lib.rs`). Данные игры и Community Remaster в репозиторий
не входят; профили, сейвы и локальные настройки из папки игры не пакуются.

Использование:
    tools/android/make-bundle-assets.py <папка игры с data> <выходная папка assets>
    gradle -p android assembleDebug -PgameAssetsDir=<выходная папка assets>
"""
import argparse
import os
import shutil
import sys
from pathlib import Path

# Не пакуем личные данные и локальные файлы движка/оригинала.
SKIP_ROOT_FILES = {"exm_config.xml", "config.cfg_", "mod_manifest.yaml", "exm_perf.log", "exm_crash.log"}
SKIP_DIRS = {"profiles"}


def link_or_copy(src: Path, dst: Path) -> None:
    dst.parent.mkdir(parents=True, exist_ok=True)
    try:
        os.link(src, dst)
    except OSError:
        shutil.copy2(src, dst)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("game", type=Path, help="папка игры с data (например, hta-comrem после tools/comrem/apply.py)")
    ap.add_argument("out", type=Path, help="выходная папка assets (сюда появятся game/ и game_files.txt)")
    a = ap.parse_args()
    game = a.game.resolve()
    data = game / "data"
    if not (data / "config.cfg").exists():
        sys.exit(f"нет {data / 'config.cfg'}")
    out = a.out.resolve()
    asset_game = out / "game"
    if asset_game.exists():
        shutil.rmtree(asset_game)
    (asset_game / "data").mkdir(parents=True, exist_ok=True)
    files = []
    total = 0
    for root, dirs, names in os.walk(data):
        rel_root = Path(root).relative_to(data)
        # aapt2 не пакует в APK папки, имя которых начинается с `_` (проверено: models/roads/_road_country);
        # в список файлов их тоже не берём, чтобы он совпадал с содержимым APK.
        dirs[:] = sorted(d for d in dirs if not d.startswith("_") and (rel_root != Path(".") or d.lower() not in SKIP_DIRS))
        for name in sorted(names):
            rel = rel_root / name if rel_root != Path(".") else Path(name)
            if rel_root == Path(".") and name.lower() in SKIP_ROOT_FILES:
                continue
            if name.startswith("."):
                continue
            src = Path(root) / name
            if not src.is_file():
                continue
            dst = asset_game / "data" / rel
            link_or_copy(src, dst)
            files.append("data/" + rel.as_posix())
            total += src.stat().st_size
    if not files:
        sys.exit("в data нет файлов")
    (out / "game_files.txt").write_text("\n".join(sorted(files)) + "\n", encoding="utf-8")
    print(f"assets готовы: {out} — файлов {len(files)}, {total / 1024**3:.2f} ГБ")


if __name__ == "__main__":
    main()
