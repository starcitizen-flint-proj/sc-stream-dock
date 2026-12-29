//! The bundled fonts and their glyph metrics; no system font can reach a key.

use std::sync::{Arc, LazyLock};

use resvg::usvg::fontdb;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Face {
    #[default]
    Condensed,
    Mono,
    MonoLight,
    /// CIGGEOCON: CIG's HUD digits. Digits, `.`, `-` and `:` only; the rest is Orbitron's.
    Geocon,
    Orbitron,
    Electrolize,
    Aldrich,
    /// VT323: a narrow terminal face for the phosphor look.
    Phosphor,
    /// Source Han Sans Bold (renamed `PilotDeck Han` after subsetting): the CJK fallback every
    /// other face shares. Not selectable in settings.
    Han,
}

const COUNT: usize = 9;

// Compiled in, in [`Face`] order, so rendering does not depend on the plugin directory layout.
static FONTS: [&[u8]; COUNT] = [
    include_bytes!("../../assets/fonts/SairaCondensed-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/AudimatMono-Bold.ttf"),
    include_bytes!("../../assets/fonts/AudimatMono-Regular.ttf"),
    include_bytes!("../../assets/fonts/CIGGEOCON.otf"),
    include_bytes!("../../assets/fonts/Orbitron-Medium.ttf"),
    include_bytes!("../../assets/fonts/Electrolize-Regular.ttf"),
    include_bytes!("../../assets/fonts/Aldrich-Regular.ttf"),
    include_bytes!("../../assets/fonts/VT323-Regular.ttf"),
    include_bytes!("../../assets/fonts/PilotDeckHan-Bold.otf"),
];

/// One placed character: its drawing face, start and advance, in ems of the font size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub ch: char,
    pub face: Face,
    pub x: f32,
    pub advance: f32,
    pub inset: f32,
}

impl Face {
    /// The user-selectable faces.
    pub const ALL: [Face; 8] = [
        Face::Condensed,
        Face::Mono,
        Face::MonoLight,
        Face::Geocon,
        Face::Orbitron,
        Face::Electrolize,
        Face::Aldrich,
        Face::Phosphor,
    ];

    /// Every bundled face including the CJK fallback, in [`Self::index`] order.
    const WITH_HAN: [Face; COUNT] = [
        Face::Condensed,
        Face::Mono,
        Face::MonoLight,
        Face::Geocon,
        Face::Orbitron,
        Face::Electrolize,
        Face::Aldrich,
        Face::Phosphor,
        Face::Han,
    ];

    fn index(self) -> usize {
        match self {
            Face::Condensed => 0,
            Face::Mono => 1,
            Face::MonoLight => 2,
            Face::Geocon => 3,
            Face::Orbitron => 4,
            Face::Electrolize => 5,
            Face::Aldrich => 6,
            Face::Phosphor => 7,
            Face::Han => 8,
        }
    }

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "condensed" => Some(Face::Condensed),
            "mono" => Some(Face::Mono),
            "mono_light" => Some(Face::MonoLight),
            "geocon" => Some(Face::Geocon),
            "orbitron" => Some(Face::Orbitron),
            "electrolize" => Some(Face::Electrolize),
            "aldrich" => Some(Face::Aldrich),
            "vt323" => Some(Face::Phosphor),
            _ => None,
        }
    }

    #[must_use]
    pub fn fallback(self) -> Face {
        match self {
            Face::Geocon => Face::Orbitron,
            _ => Face::Condensed,
        }
    }

    #[must_use]
    pub fn family(self) -> &'static str {
        &METADATA[self.index()].0
    }

    #[must_use]
    pub fn weight(self) -> u16 {
        METADATA[self.index()].1
    }

    fn parsed(self) -> &'static ttf_parser::Face<'static> {
        &FACES[self.index()]
    }

    fn own_advance(self, ch: char) -> Option<f32> {
        let face = self.parsed();
        face.glyph_index(ch)
            .and_then(|glyph| face.glyph_hor_advance(glyph))
            .map(|advance| f32::from(advance) / f32::from(face.units_per_em()))
    }

    // A character no face has is charged half an em, so an unknown glyph never measures as free.
    fn resolve(self, ch: char) -> (Face, f32) {
        [self, self.fallback(), Face::Condensed, Face::Han]
            .into_iter()
            .find_map(|face| face.own_advance(ch).map(|advance| (face, advance)))
            .unwrap_or((self, 0.5))
    }

    fn digit_cell(self) -> f32 {
        DIGIT_CELLS[self.index()]
    }

    #[must_use]
    pub fn layout(self, text: &str, tabular: bool) -> Vec<Glyph> {
        // Measure and lay out the translated string so fitting sees the glyphs that will draw.
        let text = crate::i18n::tr(text);
        let mut x = 0.0;
        text.chars()
            .map(|ch| {
                let (face, own) = self.resolve(ch);
                let (advance, inset) = if tabular && ch.is_ascii_digit() {
                    let cell = face.digit_cell().max(own);
                    (cell, (cell - own) / 2.0)
                } else {
                    (own, 0.0)
                };
                let glyph = Glyph {
                    ch,
                    face,
                    x,
                    advance,
                    inset,
                };
                x += advance;
                glyph
            })
            .collect()
    }

    /// How wide `text` renders at `size`; ignores kerning, so it never measures narrower.
    #[must_use]
    pub fn width(self, text: &str, size: f32) -> f32 {
        self.measure(text, size, false)
    }

    #[must_use]
    pub fn tabular_width(self, text: &str, size: f32) -> f32 {
        self.measure(text, size, true)
    }

    fn measure(self, text: &str, size: f32, tabular: bool) -> f32 {
        self.layout(text, tabular)
            .last()
            .map_or(0.0, |glyph| glyph.x + glyph.advance)
            * size
    }

    /// The height of a capital or digit as a fraction of the font size.
    #[must_use]
    pub fn cap_height(self) -> f32 {
        let face = self.parsed();
        face.capital_height().map_or(0.72, |height| {
            f32::from(height) / f32::from(face.units_per_em())
        })
    }

    #[must_use]
    pub fn has_glyph(self, ch: char) -> bool {
        [self, self.fallback(), Face::Condensed, Face::Han]
            .into_iter()
            .any(|face| face.own_advance(ch).is_some())
    }
}

static DATABASE: LazyLock<Arc<fontdb::Database>> = LazyLock::new(|| {
    let mut db = fontdb::Database::new();
    for font in FONTS {
        db.load_font_data(font.to_vec());
    }
    let condensed = metadata_of(&db, Face::Condensed).0;
    db.set_sans_serif_family(condensed);
    Arc::new(db)
});

static METADATA: LazyLock<[(String, u16); COUNT]> =
    LazyLock::new(|| Face::WITH_HAN.map(|face| metadata_of(&DATABASE, face)));

static FACES: LazyLock<[ttf_parser::Face<'static>; COUNT]> = LazyLock::new(|| {
    FONTS.map(|font| ttf_parser::Face::parse(font, 0).expect("a bundled face is a valid font"))
});

static DIGIT_CELLS: LazyLock<[f32; COUNT]> = LazyLock::new(|| {
    Face::WITH_HAN.map(|face| {
        ('0'..='9')
            .map(|digit| face.resolve(digit).1)
            .fold(0.0, f32::max)
    })
});

fn metadata_of(db: &fontdb::Database, face: Face) -> (String, u16) {
    db.faces()
        .nth(face.index())
        .and_then(|info| {
            let family = info.families.first()?.0.clone();
            Some((family, info.weight.0))
        })
        .expect("every bundled face was loaded")
}

pub fn family() -> &'static str {
    Face::Condensed.family()
}

/// The family for raw SVG text: the condensed face while it has every glyph, else the CJK face.
#[must_use]
pub fn family_for(text: &str) -> &'static str {
    if text
        .chars()
        .all(|ch| ch.is_whitespace() || Face::Condensed.own_advance(ch).is_some())
    {
        Face::Condensed.family()
    } else {
        Face::Han.family()
    }
}

pub fn database() -> Arc<fontdb::Database> {
    Arc::clone(&DATABASE)
}

pub fn width(text: &str, size: f32) -> f32 {
    Face::Condensed.width(text, size)
}

#[must_use]
pub fn has_glyph(ch: char) -> bool {
    Face::Condensed.has_glyph(ch)
}

/// Whether `face` itself (not its fallbacks) can draw `ch`, so the SVG text path can keep the
/// plain `<text font-family>` form when it can.
#[must_use]
pub fn face_has_glyph(face: Face, ch: char) -> bool {
    face.own_advance(ch).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMITTED: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz \
                           .,-+/%:()[]'\u{2014}\u{2026}\u{b0}\u{b3}";

    #[test]
    fn the_database_holds_the_bundled_faces_and_no_system_fonts() {
        assert_eq!(database().len(), FONTS.len());
        for face in Face::ALL {
            assert!(!face.family().is_empty(), "{face:?}");
        }
        assert_eq!(Face::Mono.family(), Face::MonoLight.family());
        assert!(Face::Mono.weight() > Face::MonoLight.weight());
    }

    #[test]
    fn width_scales_linearly_with_size_and_grows_with_length() {
        for face in Face::ALL {
            let one = face.width("8", 40.0);
            assert!(one > 0.0, "{face:?}");
            assert!((face.width("8", 80.0) - one * 2.0).abs() < 0.01);
            assert!(face.width("88", 40.0) > one);
        }
    }

    #[test]
    fn tabular_digits_all_measure_the_same_in_every_face() {
        for face in Face::ALL {
            let widths: Vec<f32> = ('0'..='9')
                .map(|digit| face.tabular_width(&format!("{digit}{digit}.{digit}"), 40.0))
                .collect();
            assert!(
                widths
                    .windows(2)
                    .all(|pair| (pair[0] - pair[1]).abs() < 0.01),
                "{face:?}: {widths:?}"
            );
        }
    }

    #[test]
    fn a_tabular_digit_is_centred_in_its_cell() {
        let layout = Face::Orbitron.layout("1", true);
        let glyph = layout[0];
        let own = Face::Orbitron
            .own_advance('1')
            .expect("Orbitron has digits");
        assert!((glyph.inset * 2.0 + own - glyph.advance).abs() < 1e-4);
    }

    #[test]
    fn geocon_draws_its_digits_and_hands_letters_to_orbitron() {
        let layout = Face::Geocon.layout("1.2M", true);
        let faces: Vec<Face> = layout.iter().map(|glyph| glyph.face).collect();
        assert_eq!(
            faces,
            [Face::Geocon, Face::Geocon, Face::Geocon, Face::Orbitron]
        );
    }

    #[test]
    fn every_glyph_the_formatter_can_emit_can_be_drawn_in_every_face() {
        for ch in EMITTED.chars() {
            assert!(has_glyph(ch), "the default face cannot draw {ch:?}");
            for face in Face::ALL {
                assert!(face.has_glyph(ch), "{face:?} cannot draw {ch:?}");
            }
        }
    }

    #[test]
    fn an_unmappable_character_is_still_charged_for() {
        let unmappable = '\u{10FFFD}';
        assert!(!has_glyph(unmappable));
        for face in Face::ALL {
            assert!(face.width(&unmappable.to_string(), 40.0) > 0.0);
        }
    }

    #[test]
    fn names_parse_and_unknown_ones_do_not() {
        for face in Face::ALL {
            let name = match face {
                Face::Condensed => "condensed",
                Face::Mono => "mono",
                Face::MonoLight => "mono_light",
                Face::Geocon => "geocon",
                Face::Orbitron => "orbitron",
                Face::Electrolize => "electrolize",
                Face::Aldrich => "aldrich",
                Face::Phosphor => "vt323",
                Face::Han => unreachable!("not in Face::ALL"),
            };
            assert_eq!(Face::parse(name), Some(face));
        }
        assert_eq!(Face::parse("comic"), None);
        assert_eq!(Face::parse("han"), None, "the CJK fallback is not a selectable face");
    }

    #[test]
    fn the_chinese_font_covers_every_shipped_translation() {
        for text in crate::i18n::all_chinese_text() {
            for ch in text.chars() {
                if ch.is_whitespace() {
                    continue;
                }
                assert!(
                    Face::Han.own_advance(ch).is_some(),
                    "the bundled Chinese font cannot draw {ch:?} in {text:?}"
                );
            }
        }
    }

    #[test]
    fn chinese_text_falls_back_to_the_han_face_for_measuring_and_layout() {
        let wide = Face::Condensed.width("过期", 20.0);
        assert!(wide > 0.0);
        let glyphs = Face::Condensed.layout("过期", false);
        assert_eq!(glyphs.len(), 2);
        assert!(glyphs.iter().all(|glyph| glyph.face == Face::Han));
        assert_eq!(Face::Han.family(), "PilotDeck Han");
    }
}
