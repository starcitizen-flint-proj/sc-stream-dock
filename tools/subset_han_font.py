#!/usr/bin/env python3
"""Build the bundled CJK subset font from Source Han Sans CN Bold.

Source Han Sans is OFL-1.1 with the Reserved Font Name "Source". The subset is renamed to
"PilotDeck Han" so the modified file does not carry that reserved name. The character set is
ASCII/Latin punctuation, GB2312 (the common 6,763 Chinese characters) and every character that
appears in `i18n/zh_CN.toml`.

Usage (from the plugin root; needs fontTools, not a project dependency):
    uv run --with fonttools python tools/subset_han_font.py SourceHanSansCN-Bold.otf
"""

from __future__ import annotations

import sys
import tomllib
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

OUTPUT = (
    Path(__file__).resolve().parent.parent
    / "crates/sc-streamdeck/assets/fonts/PilotDeckHan-Bold.otf"
)
ZH_TOML = Path(__file__).resolve().parent.parent / "i18n/zh_CN.toml"


def charset() -> set[str]:
    chars = set()
    for start, end in [(0x20, 0x7F), (0xA0, 0x100), (0x2000, 0x2070), (0x3000, 0x3040), (0xFF00, 0xFFF0)]:
        chars.update(chr(cp) for cp in range(start, end))
    for high in range(0xA1, 0xF8):
        for low in range(0xA1, 0xFF):
            try:
                chars.add(bytes([high, low]).decode("gb2312"))
            except UnicodeDecodeError:
                pass
    chars.update("“”‘’（）《》、，。！？：；…—·【】「」『』〔〕")

    def walk(value: object) -> None:
        if isinstance(value, dict):
            for key, item in value.items():
                walk(key)
                walk(item)
        elif isinstance(value, str):
            chars.update(value)

    walk(tomllib.loads(ZH_TOML.read_text(encoding="utf-8")))
    return chars


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    source = Path(sys.argv[1])
    font = TTFont(source)
    options = subset.Options()
    options.layout_features = ["*"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    options.recalc_bounds = True
    options.recalc_timestamp = False
    options.drop_tables += ["DSIG"]
    subsetter = subset.Subsetter(options=options)
    subsetter.populate(unicodes=[ord(ch) for ch in charset()])
    subsetter.subset(font)

    renames = {
        1: "PilotDeck Han",
        2: "Bold",
        3: "PilotDeckHan-Bold-2.004",
        4: "PilotDeck Han Bold",
        6: "PilotDeckHan-Bold",
        16: "PilotDeck Han",
        17: "Bold",
    }
    names = [record for record in font["name"].names if record.nameID not in renames]
    font["name"].names = names
    for name_id, text in renames.items():
        font["name"].setName(text, name_id, 3, 1, 0x409)
        font["name"].setName(text, name_id, 1, 0, 0)
    font.save(OUTPUT)
    print(f"wrote {OUTPUT} ({OUTPUT.stat().st_size} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
