#!/usr/bin/env python3
"""Build or refresh the editable localization tables under `i18n/`.

Every locale lives in one TOML file, one key and one single-line string per line:

    i18n/en.toml       English baseline, generated from the plugin's source tables
    i18n/zh_CN.toml    Simplified Chinese translation, hand-edited

The script extracts every user-visible English string from the plugin sources (manifest,
fields/assets/presets tables, `ui.toml` renderer strings and Profile page display names, and
Property Inspector HTML/JS), writes the English baseline, and merges translations into the
locale files without clobbering edits that already exist there. New entries whose English text
has an unambiguous match in the sibling project's localization database
(`sc-data-aggregator/data/current/loc.db`) are seeded from it.

Usage:
    python3 tools/extract_i18n.py                 # write/refresh i18n/*.toml
    python3 tools/extract_i18n.py --dry-run       # report only, write nothing
    python3 tools/extract_i18n.py --loc-db PATH   # use a specific loc.db
"""

from __future__ import annotations

import argparse
import json
import re
import sqlite3
import sys
import tomllib
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUNDLE = ROOT / "io.github.zaphireliu.pilotdeck.sdPlugin"
I18N = ROOT / "i18n"
DEFAULT_LOC_DB = ROOT.parent / "sc-data-aggregator/data/current/loc.db"

PLUGIN_PREFIX = "io.github.zaphireliu.pilotdeck."

# English words whose exact loc.db hit is known to belong to another context.
EXACT_MATCH_BLOCKLIST = {
    "heading",  # UI panel title, not aviation heading
    "ping",     # a person's surname in loc.db
    "power",    # MFD power management, not annunciator power
    "weapons",  # MFD weapon management
    "scanning", # scanning-in-progress state, not the mode category
    "cooling",  # interaction condition "cooling down"
    "proximity",# payload fuze type, not proximity warning
    "shields",  # pin down the annunciator form first
}

# Explicit, reviewed loc.db sources for entries where the exact-English lookup is unsafe.
CURATED_LOC_KEYS = {
    "field.h2_fuel.long_label": "RN_resource_HydrogenFuel",
    "field.qt_fuel.long_label": "hud_Label_QuantumFuel",
    "field.heart_rate.long_label": "hud_Label_HeartRate",
    "field.crime_stat.long_label": "Hints_Criminality_Title",
    "field.hull.long_label": "RN_HullHealth",
    "field.qt_state.long_label": "Hints_Quantum_Travel_Title",
}

# Brand names keep the same text in every locale.
KEEP_ENGLISH_PREFIXES = (
    "manifest.plugin.name",
    "manifest.plugin.category",
)


class TextExtractor(HTMLParser):
    """Visible body text and placeholder attributes of pi.html."""

    VOID = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta",
            "param", "source", "track", "wbr"}

    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.in_body = False
        self.skip_depth = 0
        self.texts: list[str] = []
        self.seen: set[str] = set()

    def _add(self, text: str) -> None:
        normalized = normalize(text)
        if not normalized or not any(ch.isalpha() for ch in normalized):
            return
        if normalized not in self.seen:
            self.seen.add(normalized)
            self.texts.append(normalized)

    def handle_starttag(self, tag: str, attrs) -> None:
        if tag == "body":
            self.in_body = True
        if tag in ("script", "style"):
            self.skip_depth += 1
        if not self.in_body or self.skip_depth:
            return
        for name, value in attrs:
            if name in ("placeholder", "data-pages") and value:
                self._add(value)

    def handle_endtag(self, tag: str) -> None:
        if tag in ("script", "style") and self.skip_depth:
            self.skip_depth -= 1
        if tag == "body":
            self.in_body = False

    def handle_data(self, data: str) -> None:
        if self.in_body and not self.skip_depth:
            self._add(data)


def normalize(text: str) -> str:
    return " ".join(text.split())


def js_unescape(text: str) -> str:
    return (
        text.replace("\\'", "'")
        .replace('\\"', '"')
        .replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace("\\\\", "\\")
    )


def pi_texts() -> list[str]:
    """All PI source strings: static HTML text/placeholders plus pi.js tr()/trf() literals."""
    html = (BUNDLE / "propertyinspector/pi.html").read_text(encoding="utf-8")
    extractor = TextExtractor()
    extractor.feed(html)
    texts = list(extractor.texts)
    seen = set(texts)

    js = (BUNDLE / "propertyinspector/pi.js").read_text(encoding="utf-8")
    pattern = re.compile(r"\b(?:tr|trf|trSource)\(\s*(?:'((?:[^'\\]|\\.)*)'|\"((?:[^\"\\]|\\.)*)\")")
    for match in pattern.finditer(js):
        literal = js_unescape(match.group(1) if match.group(1) is not None else match.group(2))
        normalized = normalize(literal)
        if normalized and normalized not in seen:
            seen.add(normalized)
            texts.append(normalized)
    return texts


def expected_semantic() -> dict[str, str]:
    """Semantic keys derived from the checked-in source tables."""
    manifest_path = BUNDLE / "manifest.json"
    if not manifest_path.is_file():
        raise SystemExit(
            "manifest.json is missing; run `cargo xtask generate` once before extracting."
        )
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))

    entries: dict[str, str] = {}

    def put(key: str, value: str) -> None:
        if key in entries:
            raise SystemExit(f"duplicate expected key {key!r}")
        entries[key] = single_line(value, key)

    put("manifest.plugin.name", manifest["Name"])
    put("manifest.plugin.category", manifest["Category"])
    put("manifest.plugin.description", manifest["Description"])
    for action in manifest["Actions"]:
        suffix = action["UUID"]
        if suffix.startswith(PLUGIN_PREFIX):
            suffix = suffix[len(PLUGIN_PREFIX):]
        put(f"manifest.action.{suffix}.name", action["Name"])
        put(f"manifest.action.{suffix}.tooltip", action["Tooltip"])

    fields = tomllib.loads(
        (ROOT / "crates/sc-field-catalog/fields.toml").read_text(encoding="utf-8")
    )["field"]
    for field in fields:
        fid = field["id"]
        put(f"field.{fid}.label", field["label"])
        if "long_label" in field:
            put(f"field.{fid}.long_label", field["long_label"])
        for word_key, word in sorted(field.get("words", {}).items()):
            put(f"field.{fid}.word.{word_key}", word)
        for index, word in enumerate(field.get("levels", [])):
            put(f"field.{fid}.level.{index}", word)
        for short_key, short in sorted(field.get("short", {}).items()):
            put(f"field.{fid}.short.{short_key}", short)

    assets = tomllib.loads((ROOT / "assets.toml").read_text(encoding="utf-8"))["asset"]
    categories: set[str] = set()
    for asset in assets:
        put(f"asset.{asset['action']}.label", asset["label"])
        categories.add(asset["category"])
    for category in sorted(categories):
        put(f"asset.category.{category}", category)

    presets = tomllib.loads((ROOT / "presets.toml").read_text(encoding="utf-8")).get("preset", [])
    for preset in presets:
        pid = preset["id"]
        put(f"preset.{pid}.label", preset["label"])
        put(f"preset.{pid}.long_label", preset["long_label"])

    put("common.state.on", "ON")
    put("common.state.off", "OFF")
    put("common.state.not_installed", "N/I")
    put("common.state.unknown", "UNKNOWN")
    put("common.no_data", "—")

    ui = tomllib.loads((ROOT / "ui.toml").read_text(encoding="utf-8"))
    for slug, entry in sorted(ui.get("page", {}).items()):
        put(f"page.{slug}.name", entry["name"])
        put(f"page.{slug}.label", entry["label"])
    for key, value in sorted(ui.get("screen", {}).items()):
        put(f"screen.{key}", value)

    return entries


def single_line(value: str, key: str) -> str:
    if "\n" in value or "\r" in value:
        raise SystemExit(f"{key}: English source text contains a newline")
    return value


def read_locale(path: Path) -> tuple[dict[str, str], dict[str, str]]:
    if not path.is_file():
        return {}, {}
    raw = tomllib.loads(path.read_text(encoding="utf-8"))
    semantic: dict[str, str] = {}
    pi: dict[str, str] = {}
    for key, value in raw.items():
        if key == "pi":
            if not isinstance(value, dict):
                raise SystemExit(f"{path}: [pi] must be a table")
            for sub, sub_value in value.items():
                if not isinstance(sub_value, str):
                    raise SystemExit(f"{path}: pi.{sub!r} must be a string")
                pi[sub] = sub_value
        else:
            if not isinstance(value, str):
                raise SystemExit(f"{path}: {key!r} must be a string (only [pi] is nested)")
            semantic[key] = value
    return semantic, pi


def loc_db_lookup(path: Path) -> dict[str, list[tuple[str, str]]]:
    if not path.is_file():
        return {}
    uri = f"file:{path}?mode=ro"
    with sqlite3.connect(uri, uri=True) as conn:
        rows = conn.execute(
            "SELECT key, zh, en, zh_status FROM localization"
        ).fetchall()
    table: dict[str, list[tuple[str, str]]] = {}
    for key, zh, en, status in rows:
        if not en or not zh or status != "translated":
            continue
        table.setdefault(normalize(en).lower(), []).append((key, zh))
    return table


def candidate_for(key: str, en: str, loc_db: dict[str, list[tuple[str, str]]]) -> tuple[str, str]:
    """Return (translation, source) for a new key, or ('', '')."""
    if key in KEEP_ENGLISH_PREFIXES:
        return en, "keep_en"
    # Action label tiles are pre-rendered with the English abbreviation; keep them identical
    # until a second art set exists.
    if key.startswith("asset.") and key.endswith(".label"):
        return en, "keep_en"
    if not loc_db:
        return "", ""
    text = en.strip()
    if not text or text.lower() in EXACT_MATCH_BLOCKLIST:
        return "", ""
    # Auto-seeding is limited to full field names: short labels and enum words are too
    # ambiguous to match by English text alone.
    if key.startswith("field.") and key.endswith(".long_label"):
        hits = loc_db.get(text.lower(), [])
        distinct = sorted({zh for _, zh in hits})
        if len(distinct) == 1:
            return distinct[0], f"locdb:{hits[0][0]}"
    return "", ""


def curated_candidates(loc_db_path: Path) -> dict[str, tuple[str, str]]:
    if not CURATED_LOC_KEYS or not loc_db_path.is_file():
        return {}
    with sqlite3.connect(f"file:{loc_db_path}?mode=ro", uri=True) as conn:
        out: dict[str, tuple[str, str]] = {}
        for i18n_key, loc_key in CURATED_LOC_KEYS.items():
            row = conn.execute(
                "SELECT zh FROM localization WHERE key = ? AND zh_status = 'translated'",
                (loc_key,),
            ).fetchone()
            if row and row[0]:
                out[i18n_key] = (row[0], f"locdb:{loc_key}")
        return out


def toml_string(value: str) -> str:
    if "\n" in value or "\r" in value:
        raise SystemExit(f"value contains a newline: {value!r}")
    return json.dumps(value, ensure_ascii=False)


def render_semantic(entries: dict[str, str]) -> list[str]:
    lines: list[str] = []
    groups: list[tuple[str, callable]] = [
        ("manifest", lambda k: k.startswith("manifest.")),
        ("fields", lambda k: k.startswith("field.")),
        ("assets", lambda k: k.startswith("asset.")),
        ("presets", lambda k: k.startswith("preset.")),
        ("pages", lambda k: k.startswith("page.")),
        ("screen", lambda k: k.startswith("screen.")),
        ("common", lambda k: k.startswith("common.")),
    ]
    for name, predicate in groups:
        selected = sorted(key for key in entries if predicate(key))
        if not selected:
            continue
        lines.append(f"# ── {name} " + "─" * max(2, 70 - len(name)))
        for key in selected:
            # Quote the key so TOML keeps the dotted id as one flat key instead of building
            # nested tables.
            lines.append(f"{toml_string(key)} = {toml_string(entries[key])}")
        lines.append("")
    return lines


def render_pi(entries: dict[str, str]) -> list[str]:
    lines = ["[pi]", "# Property Inspector strings: the key is the English source text, normalized to one line."]
    for key in sorted(entries):
        if "\n" in key or "\r" in key:
            raise SystemExit(f"PI key contains a newline: {key!r}")
        lines.append(f"{toml_string(key)} = {toml_string(entries[key])}")
    return lines


def write_locale(
    path: Path,
    header: list[str],
    semantic: dict[str, str],
    pi: dict[str, str],
) -> None:
    lines = list(header)
    lines.append("")
    lines.extend(render_semantic(semantic))
    lines.extend(render_pi(pi))
    lines.append("")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(lines), encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--loc-db", type=Path, default=DEFAULT_LOC_DB)
    parser.add_argument("--no-loc-db", action="store_true")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()

    en_semantic = expected_semantic()
    pi_sources = pi_texts()
    en_pi = {text: text for text in pi_sources}

    existing_zh_semantic, existing_zh_pi = read_locale(I18N / "zh_CN.toml")
    loc_db_path = args.loc_db if not args.no_loc_db else Path("/nonexistent")
    loc_db = loc_db_lookup(loc_db_path) if loc_db_path.is_file() else {}
    curated = curated_candidates(loc_db_path)

    zh_semantic: dict[str, str] = {}
    sources: dict[str, str] = {}
    for key, en in en_semantic.items():
        if key in curated:
            candidate, candidate_source = curated[key]
        else:
            candidate, candidate_source = candidate_for(key, en, loc_db)
        old = existing_zh_semantic.get(key, "")
        if old:
            zh_semantic[key] = old
            sources[key] = candidate_source if old == candidate else "manual"
        else:
            zh_semantic[key] = candidate
            sources[key] = candidate_source

    zh_pi: dict[str, str] = {}
    for text in pi_sources:
        old = existing_zh_pi.get(text, "")
        zh_pi[text] = old
        sources["pi:" + text] = "manual" if old else ""

    dropped = sorted(set(existing_zh_semantic) - set(en_semantic))
    dropped_pi = sorted(set(existing_zh_pi) - set(pi_sources))

    if not args.dry_run:
        en_header = [
            "# PilotDeck localization — English baseline.",
            "# Generated by tools/extract_i18n.py from the plugin sources; edit translations in the sibling locale files.",
        ]
        zh_header = [
            "# PilotDeck localization — 简体中文。",
            "# 每行一条：键 = \"单行译文\"。留空表示尚未翻译（运行时回退英文）。",
            "# 键集合必须与 i18n/en.toml 完全一致；可用 `cargo xtask i18n-check` 校验。",
        ]
        write_locale(I18N / "en.toml", en_header, en_semantic, en_pi)
        write_locale(I18N / "zh_CN.toml", zh_header, zh_semantic, zh_pi)

    def filled(values: dict[str, str], wanted: dict[str, str]) -> int:
        return sum(1 for key in wanted if values.get(key, ""))

    semantic_filled = filled(zh_semantic, en_semantic)
    pi_filled = filled(zh_pi, en_pi)
    print(f"semantic keys: {len(en_semantic)} (zh filled {semantic_filled})")
    print(f"pi strings:    {len(en_pi)} (zh filled {pi_filled})")
    if dropped:
        print(f"removed stale semantic keys: {len(dropped)}")
    if dropped_pi:
        print(f"removed stale pi keys: {len(dropped_pi)}")
    if args.report:
        rows = ["key,en,zh,source"]
        for key in sorted(en_semantic):
            rows.append(",".join([
                key,
                json.dumps(en_semantic[key], ensure_ascii=False),
                json.dumps(zh_semantic.get(key, ""), ensure_ascii=False),
                sources.get(key, ""),
            ]))
        for text in sorted(en_pi):
            rows.append(",".join([
                "pi:" + text,
                json.dumps(text, ensure_ascii=False),
                json.dumps(zh_pi.get(text, ""), ensure_ascii=False),
                sources.get("pi:" + text, ""),
            ]))
        args.report.write_text("\n".join(rows) + "\n", encoding="utf-8")
        print(f"wrote report {args.report}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
