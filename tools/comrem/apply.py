#!/usr/bin/env python3
"""Поставить Community Remaster (ComRem) в папку игры без ComMod (он GUI под Windows/Linux).

ComMod, кроме копирования файлов, патчит hta.exe (гравитация, friendly fire, лимиты и т.п.) и правит
настройки под HD-интерфейс. Ferrum Machina `hta.exe` не запускает (свои механики и гравитация уже
по умолчанию как в ComRem), поэтому нужна только часть с данными — её и повторяет скрипт:

  * копирует в `data/` содержимое `patch/` и `remaster/data/` (вариант Community Remaster), затем
    выбранные опции (по умолчанию все штатные: hd_gun_models, hd_vehicle_models, ost_remaster);
  * переводит `data/config.cfg` на HD-интерфейс (`commod/game/hd_ui.py`): пути pathToUiWindows,
    pathToCredits, ui_pathToFrames, pathToSplashes, pathToUiIcons, pathToLevelInfo на HD-файлы,
    g_impostorThreshold = 1000, r_width/r_height = разрешению из --resolution;
  * правит `data/gamedata/globalproperties.xml` (`toggle_16_9_glob_prop`): GroundRepository
    Size="18 300", SmartCursor InfoAreaRadius="70", UnlockRegion="422 422",
    InfoObjUpdateTimeout="0.2";
  * шрифты схемы `data/if/frames/uiSchema2.xml` (`scale_fonts`): Arial 16/14/16/14, FontType="0".

Проверено с CommunityRemaster-1.14.1-250112a.zip (ComMod 3.0.7): результат байт в байт совпал с
ручной установкой, на которой движок проверен на Android-эмуляторе (HD-меню, HUD, карта, снаряжение).
Повторный запуск безопасен (файлы перезаписываются, поля настроек ставятся заново).

Использование:
    tools/comrem/apply.py --game <папка игры с data (оригинал 1.02)> --archive <CommunityRemaster.zip>
        [--options hd_gun_models,hd_vehicle_models,ost_remaster | --options '']
        [--resolution 1920x1080]
"""
import argparse
import re
import shutil
import sys
import tempfile
import zipfile
from pathlib import Path

DEFAULT_OPTIONS = ["hd_gun_models", "hd_vehicle_models", "ost_remaster"]

HD_PATHS = {
    "pathToUiWindows": r"data\if\dialogs_16_9\uiwindows.xml",
    "pathToCredits": r"data\if\dialogs_16_9\credits.xml",
    "ui_pathToFrames": r"data\if\frames\frames_hd.xml",
    "pathToSplashes": r"data\if\ico_hd\splashes.xml",
    "pathToUiIcons": r"data\if\ico_hd\uiicons.xml",
    "pathToLevelInfo": r"data\if\diz\levelinfo_hd.xml",
    "g_impostorThreshold": "1000",
}

# Шрифты схемы HD-интерфейса ComRem (было SM_Tahoma 12/10/12/10, FontType=1 — растры fonts.xml).
SCHEMA_FONTS = {"title": 16, "wnd": 14, "tooltip": 16, "misc": 14}


def find_ci(path: Path) -> Path:
    """Файл без учёта регистра имени (на Linux данные игры могут быть в любом регистре)."""
    if path.exists():
        return path
    parent, name = path.parent, path.name.lower()
    if parent.is_dir():
        for entry in parent.iterdir():
            if entry.name.lower() == name:
                return entry
    raise FileNotFoundError(path)


def set_config_key(text: bytes, key: str, value: str) -> bytes:
    pat = re.compile((r"(\b" + re.escape(key) + r'=")[^"]*(")').encode("ascii"), re.IGNORECASE)
    out, count = pat.subn(lambda m: m.group(1) + value.encode("ascii") + m.group(2), text, count=1)
    if count != 1:
        raise SystemExit(f"config.cfg: не найдено поле {key}")
    return out


def patch_config(game: Path, width: int, height: int) -> None:
    path = find_ci(game / "data" / "config.cfg")
    text = path.read_bytes()
    # Файл в windows-1251, но ключи и значения — ASCII; правим байты, кодировку не трогаем.
    for key, value in HD_PATHS.items():
        text = set_config_key(text, key, value)
    text = set_config_key(text, "r_width", str(width))
    text = set_config_key(text, "r_height", str(height))
    path.write_bytes(text)


def patch_global_properties(game: Path) -> None:
    path = find_ci(game / "data" / "gamedata" / "globalproperties.xml")
    # newline="" — сохранить исходные переводы строк (в данных игры CRLF).
    with open(path, encoding="utf-8", newline="") as f:
        text = f.read()
    text, n = re.subn(r'(<GroundRepository\b[^>]*?\bSize=")[^"]*(")', r"\g<1>18 300\g<2>", text, count=1, flags=re.DOTALL)
    if n != 1:
        raise SystemExit("globalproperties.xml: не найден GroundRepository Size")
    m = re.search(r"<SmartCursor\b[^>]*?/>", text, flags=re.DOTALL)
    if not m:
        raise SystemExit("globalproperties.xml: не найден SmartCursor")
    tag = m.group(0)
    for attr, value in [("InfoAreaRadius", "70"), ("UnlockRegion", "422 422"), ("InfoObjUpdateTimeout", "0.2")]:
        pat = re.compile(r'(\b' + attr + r'\s*=\s*")[^"]*(")')
        if pat.search(tag):
            tag = pat.sub(lambda mm: mm.group(1) + value + mm.group(2), tag, count=1)
        else:
            # Атрибута не было (InfoObjUpdateTimeout у оригинала отсутствует) — дописываем перед `/>`.
            insert_at = tag.rfind("</" ) if "</" in tag else tag.rfind("/>")
            if insert_at < 0:
                raise SystemExit(f"globalproperties.xml: некуда вставить {attr}")
            tag = tag[:insert_at].rstrip() + f'\n\t\t{attr}\t= "{value}"\n        ' + tag[insert_at:].lstrip()
    text = text[: m.start()] + tag + text[m.end():]
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write(text)


def patch_schema_fonts(game: Path) -> None:
    path = find_ci(game / "data" / "if" / "frames" / "uischema2.xml")
    with open(path, encoding="utf-8", newline="") as f:
        text = f.read()
    for kind, size in SCHEMA_FONTS.items():
        for attr, value in [("FontFace", "Arial"), ("FontSize", str(size)), ("FontType", "0")]:
            pat = re.compile(rf'({kind}{attr}=")[^"]*(")')
            text, n = pat.subn(lambda m: m.group(1) + value + m.group(2), text, count=1)
            if n != 1:
                raise SystemExit(f"uiSchema2.xml: не найдено {kind}{attr}")
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write(text)


def copy_tree(src: Path, dst: Path) -> int:
    files = 0
    for entry in src.rglob("*"):
        if entry.is_dir():
            continue
        target = dst / entry.relative_to(src)
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(entry, target)
        files += 1
    return files


def apply(game: Path, archive: Path | None, extracted: Path | None, options: list[str], width: int, height: int) -> None:
    data = game / "data"
    if not (data / "config.cfg").exists() and not find_ci(data / "config.cfg"):
        raise SystemExit(f"не похоже на папку игры (нет data/config.cfg): {game}")
    tmp = None
    if extracted is not None:
        root = extracted
    else:
        tmp = tempfile.TemporaryDirectory(prefix="comrem-")
        root = Path(tmp.name)
        with zipfile.ZipFile(archive) as z:
            z.extractall(root)
    try:
        if not (root / "manifest.yaml").exists():
            raise SystemExit(f"в архиве нет manifest.yaml: {root}")
        copied = 0
        copied += copy_tree(root / "patch", data)
        copied += copy_tree(root / "remaster" / "data", data)
        for name in options:
            opt = root / "options" / name / "data"
            if not opt.is_dir():
                raise SystemExit(f"нет опции {name}: {opt}")
            copied += copy_tree(opt, data)
        patch_config(game, width, height)
        patch_global_properties(game)
        patch_schema_fonts(game)
        print(f"ComRem применён: файлов {copied}, опции {', '.join(options) or 'нет'}, разрешение {width}x{height}")
    finally:
        if tmp is not None:
            tmp.cleanup()


def main() -> None:
    ap = argparse.ArgumentParser(description="Установить Community Remaster (данные) в папку игры для Ferrum Machina")
    ap.add_argument("--game", required=True, type=Path, help="папка игры с data (копия оригинала 1.02)")
    src = ap.add_mutually_exclusive_group(required=True)
    src.add_argument("--archive", type=Path, help="архив CommunityRemaster-*.zip с GitHub DeusExMachinaTeam/EM-CommunityPatch")
    src.add_argument("--extracted", type=Path, help="уже распакованный архив (папка с manifest.yaml)")
    ap.add_argument("--options", default=",".join(DEFAULT_OPTIONS), help=f"опции через запятую (по умолчанию {','.join(DEFAULT_OPTIONS)}; '' — без опций)")
    ap.add_argument("--resolution", default="1920x1080", help="r_width x r_height в config.cfg (по умолчанию 1920x1080)")
    a = ap.parse_args()
    game = a.game.resolve()
    if not game.is_dir():
        sys.exit(f"нет папки игры: {game}")
    options = [o.strip() for o in a.options.split(",") if o.strip()]
    try:
        w, h = (int(v) for v in a.resolution.lower().replace("×", "x").split("x"))
    except ValueError:
        sys.exit(f"разрешение должно быть ШxВ: {a.resolution}")
    apply(game, a.archive.resolve() if a.archive else None, a.extracted.resolve() if a.extracted else None, options, w, h)


if __name__ == "__main__":
    main()
