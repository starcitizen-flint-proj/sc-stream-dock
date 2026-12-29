//! Runtime localization for the Rust renders.
//!
//! `build.rs` compiles `i18n/en.toml` and `i18n/zh_CN.toml` into [`localization`]. A render runs
//! under a [`Lang`] guarded by [`use_lang`]; [`tr`] translates English text drawn on a key or
//! dial through the reverse English-table map, and [`trf`] fills `{name}` templates. Renderers
//! keep drawing the English source, so the tests stay in one language and adding a translation
//! does not touch the drawing code.

mod localization {
    include!(concat!(env!("OUT_DIR"), "/localization.rs"));
}

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::LazyLock;

pub use localization::{PageText, PAGES};

/// The concrete language a render uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Lang {
    #[default]
    En,
    ZhCn,
}

impl Lang {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::ZhCn => "zh_CN",
        }
    }

    /// Parses a locale name such as `en`, `zh_CN` or `zh-CN`; any `zh*` is Simplified Chinese.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase().replace('-', "_");
        if text.starts_with("zh") {
            Some(Lang::ZhCn)
        } else if text == "en" || text.starts_with("en_") {
            Some(Lang::En)
        } else {
            None
        }
    }

    pub(crate) fn index(self) -> usize {
        match self {
            Lang::En => 0,
            Lang::ZhCn => 1,
        }
    }
}

/// The `language` global setting: follow StreamDock, or force a language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LanguagePreference {
    #[default]
    Auto,
    En,
    ZhCn,
}

impl LanguagePreference {
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "" | "auto" => Some(LanguagePreference::Auto),
            "en" => Some(LanguagePreference::En),
            "zh_cn" | "zh" => Some(LanguagePreference::ZhCn),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            LanguagePreference::Auto => "auto",
            LanguagePreference::En => "en",
            LanguagePreference::ZhCn => "zh_CN",
        }
    }
}

/// Resolves the setting against the host application's language (`application.language`).
#[must_use]
pub fn resolve(preference: LanguagePreference, host_language: Option<&str>) -> Lang {
    match preference {
        LanguagePreference::Auto => host_language.and_then(Lang::parse).unwrap_or(Lang::En),
        LanguagePreference::En => Lang::En,
        LanguagePreference::ZhCn => Lang::ZhCn,
    }
}

thread_local! {
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::En) };
}

#[must_use]
pub fn current() -> Lang {
    CURRENT.with(Cell::get)
}

fn set_current(lang: Lang) {
    CURRENT.with(|cell| cell.set(lang));
}

/// Restores the previous language when dropped.
pub struct LangGuard(Lang);

impl Drop for LangGuard {
    fn drop(&mut self) {
        set_current(self.0);
    }
}

/// Sets the thread's render language until the guard drops.
#[must_use]
pub fn use_lang(lang: Lang) -> LangGuard {
    let previous = current();
    set_current(lang);
    LangGuard(previous)
}

/// Runs `f` with `lang` as the render language.
pub fn with_lang<R>(lang: Lang, f: impl FnOnce() -> R) -> R {
    let _guard = use_lang(lang);
    f()
}

static BY_KEY: LazyLock<HashMap<&'static str, &'static localization::Localized>> = LazyLock::new(
    || {
        localization::LOCALIZED
            .iter()
            .map(|entry| (entry.key, entry))
            .collect()
    },
);

/// English text to Chinese, for the keys whose Chinese differs from English. Profile page key
/// labels are looked up by page ([`page_label`]) instead, because `PILOT` is both a page label
/// and the Pilot key's title.
static BY_EN: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut map = HashMap::new();
    for entry in localization::LOCALIZED {
        if entry.key.starts_with("page.") && entry.key.ends_with(".label") {
            continue;
        }
        if entry.chinese != entry.english {
            map.entry(entry.english).or_insert(entry.chinese);
        }
    }
    map
});

/// The localized text under a semantic key (`field.alt.label`, `screen.stale`, …).
#[must_use]
pub fn t(key: &str) -> Option<&'static str> {
    let entry = BY_KEY.get(key)?;
    Some(match current() {
        Lang::En => entry.english,
        Lang::ZhCn => entry.chinese,
    })
}

/// Translates rendered English text. In English or when no entry matches, borrows `text`.
#[must_use]
pub fn tr(text: &str) -> Cow<'_, str> {
    if current() == Lang::En {
        return Cow::Borrowed(text);
    }
    match BY_EN.get(text) {
        Some(translated) => Cow::Borrowed(translated),
        None => Cow::Borrowed(text),
    }
}

/// Translates a `{name}` template and fills its placeholders.
#[must_use]
pub fn trf(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = tr(template).into_owned();
    for (name, value) in values {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

fn page_of(canonical: &str) -> Option<&'static PageText> {
    let wanted = canonical.trim();
    PAGES
        .iter()
        .find(|page| page.name.eq_ignore_ascii_case(wanted))
}

/// The localized full page name for a canonical profile page (`Flight`, `On Foot`, …).
#[must_use]
pub fn page_name(canonical: &str) -> Cow<'_, str> {
    if current() == Lang::En {
        return Cow::Borrowed(canonical);
    }
    match page_of(canonical) {
        Some(page) => Cow::Borrowed(page.zh_name),
        None => Cow::Borrowed(canonical),
    }
}

/// The localized short tab label for a canonical profile page.
#[must_use]
pub fn page_label(canonical: &str) -> Cow<'_, str> {
    if current() == Lang::En {
        return Cow::Borrowed(canonical);
    }
    match page_of(canonical) {
        Some(page) => Cow::Borrowed(page.zh_label),
        None => Cow::Borrowed(canonical),
    }
}

/// Translates a baked page label (`SHIP`, `PILOT`, …) from a profile's `nav_label` setting.
/// Unknown labels are user text and stay as they are; otherwise fall back to the generic table.
#[must_use]
pub fn nav_label(label: &str) -> Cow<'_, str> {
    if current() == Lang::En {
        return Cow::Borrowed(label);
    }
    if let Some(page) = PAGES.iter().find(|page| page.label == label) {
        return Cow::Borrowed(page.zh_label);
    }
    tr(label)
}

/// Every Chinese string shipped in the build, for the font-coverage test.
#[must_use]
pub fn all_chinese_text() -> impl Iterator<Item = &'static str> {
    localization::LOCALIZED.iter().map(|entry| entry.chinese)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_setting_resolves_against_the_host_language() {
        assert_eq!(
            resolve(LanguagePreference::Auto, Some("zh_CN")),
            Lang::ZhCn
        );
        assert_eq!(
            resolve(LanguagePreference::Auto, Some("zh-TW")),
            Lang::ZhCn
        );
        assert_eq!(resolve(LanguagePreference::Auto, Some("en-US")), Lang::En);
        assert_eq!(resolve(LanguagePreference::Auto, None), Lang::En);
        assert_eq!(
            resolve(LanguagePreference::En, Some("zh_CN")),
            Lang::En
        );
        assert_eq!(
            resolve(LanguagePreference::ZhCn, Some("en-US")),
            Lang::ZhCn
        );
        assert_eq!(LanguagePreference::parse("zh_CN"), Some(LanguagePreference::ZhCn));
        assert_eq!(LanguagePreference::parse("auto"), Some(LanguagePreference::Auto));
        assert_eq!(LanguagePreference::parse("klingon"), None);
    }

    #[test]
    fn translations_follow_the_current_language_and_restore_it() {
        assert_eq!(tr("STALE"), "STALE");
        with_lang(Lang::ZhCn, || {
            assert_eq!(tr("STALE"), "过期");
            assert_eq!(tr("ALT"), "高度");
            assert_eq!(tr("not a UI string"), "not a UI string");
            assert_eq!(t("field.alt.label"), Some("高度"));
            assert_eq!(page_name("On Foot"), "徒步");
            assert_eq!(page_label("Flight"), "驾驶");
            assert_eq!(nav_label("PILOT"), "驾驶");
            assert_eq!(nav_label("MY TAB"), "MY TAB");
            assert_eq!(
                trf("R-ALT {value}", &[("value", "120")]),
                "雷达高 120"
            );
        });
        assert_eq!(tr("STALE"), "STALE");
        assert_eq!(current(), Lang::En);
    }

    #[test]
    fn chinese_text_renders_with_the_bundled_han_face() {
        use crate::render::svg::{Anchor, Svg};
        use crate::style::Rgb;
        let document = with_lang(Lang::ZhCn, || {
            let mut svg = Svg::new();
            svg.text(
                72.0,
                80.0,
                30.0,
                Rgb(255, 255, 255),
                Anchor::Middle,
                "NO SHIP",
                None,
            );
            svg.finish()
        });
        for glyph in ['无', '飞', '船'] {
            assert!(
                document.as_str().contains(glyph),
                "missing {glyph:?} in {}",
                document.as_str()
            );
        }
        assert!(document.as_str().contains("PilotDeck Han"));
        let pixmap = document
            .rasterise(None)
            .expect("the translated SVG must rasterise");
        let painted = pixmap.pixels().iter().filter(|p| p.alpha() > 0).count();
        assert!(painted > 100, "the Chinese glyphs drew only {painted} pixels");
    }

    #[test]
    fn every_english_translation_is_unambiguous() {
        let mut seen = HashMap::new();
        for entry in localization::LOCALIZED {
            if entry.key.starts_with("page.") && entry.key.ends_with(".label") {
                continue;
            }
            if entry.chinese == entry.english {
                continue;
            }
            if let Some(previous) = seen.insert(entry.english, entry.chinese) {
                assert_eq!(
                    previous, entry.chinese,
                    "English {:?} maps to two zh_CN strings",
                    entry.english
                );
            }
        }
    }
}
