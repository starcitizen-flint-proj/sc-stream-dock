//! The editable localization tables in `i18n/`: one TOML file per locale, one key and one
//! single-line string per line.
//!
//! `en.toml` is the English baseline mirrored from the plugin's source tables; `zh_CN.toml` is
//! the hand-edited translation. `cargo xtask generate` validates both files and emits the
//! StreamDock manifest locale files (`en.json`, `zh_CN.json`) plus the Property Inspector's
//! `propertyinspector/i18n.js`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context as _, Result};
use serde_json::{Map, Value};

use crate::catalog::Catalog;
use crate::manifest;
use crate::presets::Preset;

pub const I18N_DIR: &str = "i18n";
pub const DEFAULT_LOCALE: &str = "en";
pub const LOCALES: &[&str] = &["en", "zh_CN"];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocaleFile {
    /// Flat top-level keys: `manifest.*`, `field.*`, `asset.*`, `preset.*`, `common.*`.
    pub semantic: BTreeMap<String, String>,
    /// The `[pi]` table, keyed by normalized English source text.
    pub pi: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct Loaded {
    pub en: LocaleFile,
    pub zh_cn: LocaleFile,
}

impl Loaded {
    pub fn locale(&self, locale: &str) -> &LocaleFile {
        match locale {
            "zh_CN" => &self.zh_cn,
            _ => &self.en,
        }
    }
}

pub fn locale_path(root: &Path, locale: &str) -> PathBuf {
    root.join(I18N_DIR).join(format!("{locale}.toml"))
}

pub fn read_locale(path: &Path) -> Result<LocaleFile> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let raw: toml::Table =
        toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    let mut locale = LocaleFile::default();
    for (key, value) in raw {
        if key == "pi" {
            let table = value
                .as_table()
                .with_context(|| format!("{}: [pi] must be a table", path.display()))?;
            for (source, value) in table {
                let text = value.as_str().with_context(|| {
                    format!("{}: pi.{source:?} must be a string", path.display())
                })?;
                check_single_line(text, &format!("{} pi.{source:?}", path.display()))?;
                check_single_line(source, &format!("{} pi key {source:?}", path.display()))?;
                locale.pi.insert(source.clone(), text.to_owned());
            }
        } else {
            let text = value.as_str().with_context(|| {
                format!(
                    "{}: {key:?} must be a string; only [pi] may be a nested table",
                    path.display()
                )
            })?;
            check_single_line(text, &format!("{} {key:?}", path.display()))?;
            locale.semantic.insert(key, text.to_owned());
        }
    }
    Ok(locale)
}

fn check_single_line(text: &str, where_: &str) -> Result<()> {
    if text.contains('\n') || text.contains('\r') {
        bail!("{where_} contains a newline; every entry must be one single-line string");
    }
    Ok(())
}

pub fn load(root: &Path) -> Result<Loaded> {
    Ok(Loaded {
        en: read_locale(&locale_path(root, "en"))?,
        zh_cn: read_locale(&locale_path(root, "zh_CN"))?,
    })
}

/// The strings in `ui.toml`: in-renderer screen text and Profile page display names.
fn ui_entries(root: &Path) -> Result<BTreeMap<String, String>> {
    let path = root.join("ui.toml");
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let table: toml::Table =
        toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    let mut out = BTreeMap::new();
    if let Some(pages) = table.get("page") {
        let pages = pages
            .as_table()
            .with_context(|| format!("{}: [page] must be a table", path.display()))?;
        for (slug, entry) in pages {
            let entry = entry
                .as_table()
                .with_context(|| format!("{}: page.{slug} must be a table", path.display()))?;
            for field in ["name", "label"] {
                let value = entry
                    .get(field)
                    .and_then(toml::Value::as_str)
                    .with_context(|| {
                        format!("{}: page.{slug}.{field} must be a string", path.display())
                    })?;
                out.insert(format!("page.{slug}.{field}"), value.to_owned());
            }
        }
    }
    if let Some(screen) = table.get("screen") {
        let screen = screen
            .as_table()
            .with_context(|| format!("{}: [screen] must be a table", path.display()))?;
        for (key, value) in screen {
            let value = value.as_str().with_context(|| {
                format!("{}: screen.{key} must be a string", path.display())
            })?;
            out.insert(format!("screen.{key}"), value.to_owned());
        }
    }
    Ok(out)
}

/// The semantic keys the plugin's source tables define and the English text each holds.
pub fn expected_semantic(
    root: &Path,
    catalog: &Catalog,
    presets: &[Preset],
) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    let mut put = |key: String, value: String| {
        out.insert(key, value);
    };

    for (key, value) in manifest::localized_entries() {
        put(key, value);
    }

    for field in &catalog.fields {
        put(format!("field.{}.label", field.id), field.label.clone());
        if let Some(long) = &field.long_label {
            put(format!("field.{}.long_label", field.id), long.clone());
        }
        for (word_key, word) in &field.words {
            put(format!("field.{}.word.{word_key}", field.id), word.clone());
        }
        for (index, level) in field.levels.iter().enumerate() {
            put(format!("field.{}.level.{index}", field.id), level.clone());
        }
        for (short_key, short) in &field.short {
            put(format!("field.{}.short.{short_key}", field.id), short.clone());
        }
    }

    for asset in &catalog.assets {
        put(
            format!("asset.{}.label", asset.action),
            asset.label.clone(),
        );
    }
    let categories: BTreeSet<&str> = catalog
        .assets
        .iter()
        .map(|asset| asset.category.as_str())
        .collect();
    for category in categories {
        put(format!("asset.category.{category}"), category.to_owned());
    }

    for preset in presets {
        put(format!("preset.{}.label", preset.id), preset.label.clone());
        put(
            format!("preset.{}.long_label", preset.id),
            preset.long_label.clone(),
        );
    }

    put("common.state.on".into(), "ON".into());
    put("common.state.off".into(), "OFF".into());
    put("common.state.not_installed".into(), "N/I".into());
    put("common.state.unknown".into(), "UNKNOWN".into());
    put("common.no_data".into(), "—".into());
    for (key, value) in ui_entries(root)? {
        put(key, value);
    }
    Ok(out)
}

/// The Property Inspector's source strings: static HTML text/placeholders plus `tr()` / `trf()`
/// literals in `pi.js`.
pub fn expected_pi(root: &Path) -> Result<BTreeSet<String>> {
    let dir = root
        .join(format!("{}.sdPlugin", manifest::PLUGIN_UUID))
        .join("propertyinspector");
    let html = std::fs::read_to_string(dir.join("pi.html"))
        .with_context(|| format!("reading {}", dir.join("pi.html").display()))?;
    let js = std::fs::read_to_string(dir.join("pi.js"))
        .with_context(|| format!("reading {}", dir.join("pi.js").display()))?;
    let mut out = html_strings(&html);
    out.extend(js_tr_strings(&js));
    Ok(out)
}

fn has_letter(text: &str) -> bool {
    text.chars().any(char::is_alphabetic)
}

fn normalize_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decode_entities(text: &str) -> String {
    let mut out = text.to_owned();
    for (from, to) in [
        ("&nbsp;", " "),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&apos;", "'"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&amp;", "&"),
    ] {
        out = out.replace(from, to);
    }
    out
}

pub fn html_strings(html: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(body_at) = html.find("<body") else {
        return out;
    };
    let Some(tag_end) = html[body_at..].find('>') else {
        return out;
    };
    let body = &html[body_at + tag_end + 1..];
    let lower = body.to_ascii_lowercase();
    let bytes = body.as_bytes();
    let mut i = 0;
    let mut skip_until: Option<Vec<u8>> = None;
    while i < bytes.len() {
        if let Some(closing) = &skip_until {
            if let Some(pos) = lower[i..].find(std::str::from_utf8(closing).expect("ASCII")) {
                i += pos + closing.len();
                skip_until = None;
                continue;
            }
            break;
        }
        if body[i..].starts_with("<!--") {
            if let Some(end) = body[i..].find("-->") {
                i += end + 3;
                continue;
            }
            break;
        }
        if bytes[i] == b'<' {
            let start = i;
            i += 1;
            let mut quote: Option<u8> = None;
            while i < bytes.len() {
                let b = bytes[i];
                if let Some(q) = quote {
                    if b == q {
                        quote = None;
                    }
                } else if b == b'"' || b == b'\'' {
                    quote = Some(b);
                } else if b == b'>' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            let tag = &body[start..i];
            let inner = tag.trim_start_matches('<').trim_end_matches('>').trim();
            let name: String = inner
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '/')
                .collect();
            let name = name.trim_start_matches('/').to_ascii_lowercase();
            if name == "script" || name == "style" || name == "textarea" {
                skip_until = Some(format!("</{name}").into_bytes());
            }
            for attr in ["placeholder", "data-pages"] {
                if let Some(value) = attribute(inner, attr) {
                    let text = normalize_ws(&decode_entities(&value));
                    if !text.is_empty() && has_letter(&text) {
                        out.insert(text);
                    }
                }
            }
            continue;
        }
        let next = body[i..].find('<').map_or(bytes.len(), |offset| i + offset);
        let text = decode_entities(&body[i..next]);
        let normalized = normalize_ws(&text);
        if !normalized.is_empty() && has_letter(&normalized) {
            out.insert(normalized);
        }
        i = next;
    }
    out
}

fn attribute(inner: &str, wanted: &str) -> Option<String> {
    let lower = inner.to_ascii_lowercase();
    let bytes = inner.as_bytes();
    let mut from = 0;
    while let Some(offset) = lower[from..].find(wanted) {
        let at = from + offset;
        let before_ok = at == 0
            || bytes[at - 1].is_ascii_whitespace()
            || bytes[at - 1] == b'<'
            || bytes[at - 1] == b'/';
        let after = at + wanted.len();
        if !before_ok {
            from = after;
            continue;
        }
        let mut cursor = after;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() || bytes[cursor] != b'=' {
            from = after;
            continue;
        }
        cursor += 1;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() {
            return None;
        }
        let quote = bytes[cursor];
        if quote != b'"' && quote != b'\'' {
            return None;
        }
        cursor += 1;
        let start = cursor;
        while cursor < bytes.len() && bytes[cursor] != quote {
            cursor += 1;
        }
        return Some(inner[start..cursor].to_owned());
    }
    None
}

pub fn js_tr_strings(js: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let bytes = js.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let ok_before = i == 0
            || !(bytes[i - 1].is_ascii_alphanumeric()
                || bytes[i - 1] == b'_'
                || bytes[i - 1] == b'$');
        if !ok_before {
            i += 1;
            continue;
        }
        let rest = &bytes[i..];
        let call_len = if rest.starts_with(b"trSource(") {
            9
        } else if rest.starts_with(b"trf(") {
            4
        } else if rest.starts_with(b"tr(") {
            3
        } else {
            i += 1;
            continue;
        };
        let mut cursor = i + call_len;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() || (bytes[cursor] != b'\'' && bytes[cursor] != b'"') {
            i += call_len;
            continue;
        }
        let quote = bytes[cursor];
        cursor += 1;
        let mut raw = String::new();
        while cursor < bytes.len() {
            let b = bytes[cursor];
            if b == b'\\' && cursor + 1 < bytes.len() {
                let next = bytes[cursor + 1];
                raw.push(match next {
                    b'n' => '\n',
                    b't' => '\t',
                    b'r' => '\r',
                    other => char::from(other),
                });
                cursor += 2;
                continue;
            }
            if b == quote {
                cursor += 1;
                break;
            }
            let ch = js[cursor..].chars().next().expect("in-bounds char");
            raw.push(ch);
            cursor += ch.len_utf8();
        }
        let normalized = normalize_ws(&raw);
        if !normalized.is_empty() {
            out.insert(normalized);
        }
        i = cursor;
    }
    out
}

#[derive(Debug)]
pub struct Report {
    pub semantic_keys: usize,
    pub pi_strings: usize,
    pub zh_semantic_filled: usize,
    pub zh_pi_filled: usize,
    pub problems: Vec<String>,
}

pub fn check(root: &Path, catalog: &Catalog, presets: &[Preset]) -> Result<Report> {
    let loaded = load(root)?;
    let expected_semantic = expected_semantic(root, catalog, presets)?;
    let expected_pi = expected_pi(root)?;
    let mut problems = Vec::new();

    compare_keys(
        "en",
        "source tables",
        &loaded.en.semantic.keys().cloned().collect(),
        &expected_semantic.keys().cloned().collect(),
        &mut problems,
    );
    for (key, expected) in &expected_semantic {
        if let Some(actual) = loaded.en.semantic.get(key) {
            if actual != expected {
                problems.push(format!(
                    "en.toml {key:?} is {actual:?}, but the source table says {expected:?}"
                ));
            }
        }
    }
    compare_keys(
        "zh_CN",
        "en",
        &loaded.zh_cn.semantic.keys().cloned().collect(),
        &loaded.en.semantic.keys().cloned().collect(),
        &mut problems,
    );

    let en_pi: BTreeSet<String> = loaded.en.pi.keys().cloned().collect();
    compare_keys("en [pi]", "Property Inspector sources", &en_pi, &expected_pi, &mut problems);
    for (key, value) in &loaded.en.pi {
        if key != value {
            problems.push(format!(
                "en.toml [pi] {key:?} maps to {value:?}; the English baseline must map the source text to itself"
            ));
        }
    }
    let zh_pi: BTreeSet<String> = loaded.zh_cn.pi.keys().cloned().collect();
    compare_keys("zh_CN [pi]", "en [pi]", &zh_pi, &en_pi, &mut problems);

    // The Rust side translates rendered English text by exact lookup, so one English string
    // must not map to two different translations. Profile page labels are looked up by key,
    // not by text, and are excluded.
    let mut by_english: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
    for (key, english) in &loaded.en.semantic {
        if key.starts_with("page.") && key.ends_with(".label") {
            continue;
        }
        let Some(translated) = loaded.zh_cn.semantic.get(key) else {
            continue;
        };
        if translated.is_empty() || translated == english {
            continue;
        }
        if let Some((other_key, other_translation)) = by_english.get(english.as_str()) {
            if other_translation != translated {
                problems.push(format!(
                    "English {english:?} has two zh_CN translations: {other_key} -> {other_translation:?}, \
                     {key} -> {translated:?}"
                ));
            }
        } else {
            by_english.insert(english.as_str(), (key.as_str(), translated.as_str()));
        }
    }

    let report = Report {
        semantic_keys: loaded.en.semantic.len(),
        pi_strings: loaded.en.pi.len(),
        zh_semantic_filled: loaded
            .zh_cn
            .semantic
            .values()
            .filter(|value| !value.is_empty())
            .count(),
        zh_pi_filled: loaded
            .zh_cn
            .pi
            .values()
            .filter(|value| !value.is_empty())
            .count(),
        problems,
    };
    Ok(report)
}

fn compare_keys(
    left_name: &str,
    right_name: &str,
    left: &BTreeSet<String>,
    right: &BTreeSet<String>,
    problems: &mut Vec<String>,
) {
    let missing: Vec<&String> = right.difference(left).collect();
    let extra: Vec<&String> = left.difference(right).collect();
    if !missing.is_empty() {
        problems.push(format!(
            "{left_name} is missing {} key(s) present in {right_name}: {}",
            missing.len(),
            preview(&missing)
        ));
    }
    if !extra.is_empty() {
        problems.push(format!(
            "{left_name} has {} key(s) not present in {right_name}: {}",
            extra.len(),
            preview(&extra)
        ));
    }
}

fn preview(keys: &[&String]) -> String {
    let shown: Vec<&str> = keys.iter().take(8).map(|key| key.as_str()).collect();
    let mut out = shown.join(", ");
    if keys.len() > shown.len() {
        out.push_str(&format!(" (+{} more)", keys.len() - shown.len()));
    }
    out
}

/// Fail loudly when the checked-in locale files are stale or incomplete.
pub fn validate(root: &Path, catalog: &Catalog, presets: &[Preset]) -> Result<Loaded> {
    let report = check(root, catalog, presets)?;
    if !report.problems.is_empty() {
        let mut message = format!(
            "localization files are out of sync ({} problem(s)):\n",
            report.problems.len()
        );
        for problem in &report.problems {
            message.push_str("  - ");
            message.push_str(problem);
            message.push('\n');
        }
        message.push_str(
            "\nRun `python3 tools/extract_i18n.py` to refresh the key skeleton in i18n/en.toml; \
             edit translations in i18n/zh_CN.toml.",
        );
        bail!(message);
    }
    load(root)
}

/// Render the files `cargo xtask generate` writes: the StreamDock manifest locale files and the
/// Property Inspector's `i18n.js`.
pub fn outputs(root: &Path, catalog: &Catalog, presets: &[Preset]) -> Result<Vec<(String, String)>> {
    let loaded = validate(root, catalog, presets)?;
    let en_json = manifest_json(&loaded, DEFAULT_LOCALE)?;
    let zh_json = manifest_json(&loaded, "zh_CN")?;
    let js = runtime_js(&loaded)?;
    Ok(vec![
        ("en.json".to_owned(), en_json),
        ("zh_CN.json".to_owned(), zh_json),
        ("propertyinspector/i18n.js".to_owned(), js),
    ])
}

fn localized(active: &LocaleFile, english: &LocaleFile, key: &str) -> String {
    active
        .semantic
        .get(key)
        .filter(|value| !value.is_empty())
        .or_else(|| english.semantic.get(key))
        .cloned()
        .unwrap_or_else(|| key.to_owned())
}

fn manifest_json(loaded: &Loaded, locale: &str) -> Result<String> {
    let active = loaded.locale(locale);
    let en = &loaded.en;
    let text = |key: &str| localized(active, en, key);
    let mut root = Map::new();
    root.insert("Name".into(), Value::String(text("manifest.plugin.name")));
    root.insert(
        "Description".into(),
        Value::String(text("manifest.plugin.description")),
    );
    root.insert(
        "Category".into(),
        Value::String(text("manifest.plugin.category")),
    );

    let mut action_ids: Vec<String> = en
        .semantic
        .keys()
        .filter_map(|key| {
            key.strip_prefix("manifest.action.")
                .and_then(|rest| rest.strip_suffix(".name"))
                .map(str::to_owned)
        })
        .collect();
    action_ids.sort();
    for id in action_ids {
        let mut action = Map::new();
        action.insert(
            "Name".into(),
            Value::String(text(&format!("manifest.action.{id}.name"))),
        );
        action.insert(
            "Tooltip".into(),
            Value::String(text(&format!("manifest.action.{id}.tooltip"))),
        );
        root.insert(manifest::action_uuid(&id), Value::Object(action));
    }

    let mut localization = Map::new();
    for source in en.pi.keys() {
        let translated = active
            .pi
            .get(source)
            .filter(|value| !value.is_empty())
            .cloned()
            .unwrap_or_else(|| source.clone());
        localization.insert(source.clone(), Value::String(translated));
    }
    root.insert("Localization".into(), Value::Object(localization));

    let mut json = serde_json::to_string_pretty(&Value::Object(root))
        .context("serialising the localized manifest")?;
    json.push('\n');
    Ok(json)
}

fn locale_data(loaded: &Loaded, locale: &str) -> Value {
    let active = loaded.locale(locale);
    let en = &loaded.en;
    let mut strings = Map::new();
    for (key, english) in &en.semantic {
        let value = active
            .semantic
            .get(key)
            .filter(|value| !value.is_empty())
            .unwrap_or(english);
        strings.insert(key.clone(), Value::String(value.clone()));
    }
    let mut pi = Map::new();
    for source in en.pi.keys() {
        let value = active
            .pi
            .get(source)
            .filter(|value| !value.is_empty())
            .unwrap_or(source);
        pi.insert(source.clone(), Value::String(value.clone()));
    }
    serde_json::json!({ "strings": strings, "pi": pi })
}

fn runtime_js(loaded: &Loaded) -> Result<String> {
    let mut locales = Map::new();
    for locale in LOCALES {
        locales.insert((*locale).to_owned(), locale_data(loaded, locale));
    }
    let data = Value::Object(Map::from_iter([
        (
            "defaultLocale".to_owned(),
            Value::String(DEFAULT_LOCALE.to_owned()),
        ),
        ("locales".to_owned(), Value::Object(locales)),
    ]));
    let json = serde_json::to_string(&data).context("serialising i18n.js data")?;
    Ok(include_str!("i18n_runtime.js").replace("__DATA__", &json))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_scan_takes_text_and_placeholders_but_not_scripts() {
        let html = r#"<html><head><title>Skip</title></head><body>
            <p>Hello &amp; welcome</p>
            <input placeholder="Type here">
            <script>const ignored = 'not a UI string';</script>
            <option value="">Auto</option>
            <span>✕</span>
        </body></html>"#;
        let strings = html_strings(html);
        assert!(strings.contains("Hello & welcome"));
        assert!(strings.contains("Type here"));
        assert!(strings.contains("Auto"));
        assert!(!strings.contains("not a UI string"));
        assert!(!strings.contains("Skip"));
        assert!(!strings.contains("✕"));
    }

    #[test]
    fn js_scan_reads_tr_and_trf_literals() {
        let js = r#"
            tr('Waiting for the game…');
            trf("Default ({name})", { name: 'x' });
            // tr('not a call? it is still a call shape')
            something.tr('ignored');
            const keep = 'plain string';
        "#;
        let strings = js_tr_strings(js);
        assert!(strings.contains("Waiting for the game…"));
        assert!(strings.contains("Default ({name})"));
        assert!(strings.contains("ignored"));
        assert!(!strings.contains("plain string"));
    }
}
