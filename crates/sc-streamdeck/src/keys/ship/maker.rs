//! Ship makers' logos from the game, embedded and drawn tinted or in the maker's own colours.

use std::sync::LazyLock;

use crate::render::svg::{n, Svg};
use crate::style::Rgb;

macro_rules! logos {
    ($($code:literal => $file:literal),* $(,)?) => {
        &[$(($code, include_str!(concat!("../../../../../tools/sc-icons/11-makers/", $file)))),*]
    };
}

const SOURCES: &[(&str, &str)] = logos![
    "AEGS" => "aegs__icon_brand_aegis.svg",
    "ANVL" => "anvl__icon_brand_anvil.svg",
    "XNAA" => "xnaa__icon_brand_aopoa.svg",
    "ARGO" => "argo__icon_brand_argo.svg",
    "BANU" => "banu__icon_brand_banu.svg",
    "CNOU" => "cnou__icon_brand_consolidated_outland.svg",
    "CRUS" => "crus__icon_brand_crusader.svg",
    "DRAK" => "drak__icon_brand_drake.svg",
    "ESPR" => "espr__logo_esperia_a.svg",
    "GAMA" => "gama__icon_brand_gatac.svg",
    "GRIN" => "grin__icon_brand_grey_cat.svg",
    "KRIG" => "krig__icon_brand_kruger.svg",
    "MRAI" => "mrai__icon_brand_mirai.svg",
    "MISC" => "misc__icon_brand_misc.svg",
    "ORIG" => "orig__icon_brand_origin.svg",
    "RSI" => "rsi__icon_brand_rsi.svg",
    "TMBL" => "tmbl__icon_brand_tumbril.svg",
];

const FILL: &str = r##"fill="#"##;

/// One maker's logo: its cropped view box and its shapes.
pub struct Logo {
    view: (f32, f32, f32, f32),
    body: String,
    tinted: String,
}

impl Logo {
    /// Width over height of the logo's view box.
    #[must_use]
    pub fn aspect(&self) -> f32 {
        self.view.2 / self.view.3
    }

    fn parse(source: &str) -> Option<Self> {
        let start = source.find("<svg")?;
        let tag_end = start + source[start..].find('>')?;
        let end = source.rfind("</svg>")?;
        let tag = &source[start..tag_end];
        let view = tag.split("viewBox=\"").nth(1)?.split('"').next()?;
        let mut numbers = view.split_whitespace().map(|v| v.parse::<f32>().ok());
        let view = (
            numbers.next()??,
            numbers.next()??,
            numbers.next()??,
            numbers.next()??,
        );
        if view.2 <= 0.0 || view.3 <= 0.0 {
            return None;
        }
        let body = strip_ids(&source[tag_end + 1..end].replace("\r\n", "\n"));
        let tinted = tint(&body);
        Some(Self { view, body, tinted })
    }
}

fn strip_ids(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(at) = rest.find(" id=\"") {
        out.push_str(&rest[..at]);
        let value = &rest[at + 5..];
        rest = value.find('"').map_or("", |close| &value[close + 1..]);
    }
    out.push_str(rest);
    let mut from = 0;
    while let Some(found) = out[from..].find("<g>") {
        let open = from + found;
        let after = open + 3;
        match out[after..].find("</g>") {
            Some(close) if out[after..after + close].trim().is_empty() => {
                out.replace_range(open..after + close + 4, "");
            }
            _ => from = after,
        }
    }
    out
}

fn tint(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(at) = rest.find(FILL) {
        out.push_str(&rest[..at]);
        out.push_str(r#"fill="currentColor""#);
        let value = &rest[at + FILL.len()..];
        rest = value.find('"').map_or("", |close| &value[close + 1..]);
    }
    out.push_str(rest);
    out
}

static LOGOS: LazyLock<Vec<(&'static str, Logo)>> = LazyLock::new(|| {
    SOURCES
        .iter()
        .filter_map(|(code, source)| Logo::parse(source).map(|logo| (*code, logo)))
        .collect()
});

/// The logo of the maker with this code, if the game ships one.
#[must_use]
pub fn logo(code: &str) -> Option<&'static Logo> {
    LOGOS
        .iter()
        .find(|(known, _)| *known == code)
        .map(|(_, logo)| logo)
}

/// How a logo is coloured.
#[derive(Clone, Copy)]
pub enum Paint {
    Tint(Rgb),
    /// The source's colours; paths without one take `unfilled`.
    Brand {
        unfilled: Rgb,
    },
}

/// Draws the logo contained and centred in the box `(x, y, w, h)`.
pub fn draw(svg: &mut Svg, logo: &Logo, (x, y, w, h): (f32, f32, f32, f32), paint: Paint) {
    let (vx, vy, vw, vh) = logo.view;
    let nested = format!(
        r#"<svg x="{}" y="{}" width="{}" height="{}" viewBox="{} {} {} {}" preserveAspectRatio="xMidYMid meet""#,
        n(x),
        n(y),
        n(w),
        n(h),
        n(vx),
        n(vy),
        n(vw),
        n(vh)
    );
    match paint {
        Paint::Tint(color) => {
            svg.raw(&format!(
                r#"<g color="{color}">{nested} fill="currentColor">"#
            ));
            svg.raw(&logo.tinted);
            svg.raw("</svg></g>");
        }
        Paint::Brand { unfilled } => {
            svg.raw(&format!(r#"{nested} fill="{unfilled}">"#));
            svg.raw(&logo.body);
            svg.raw("</svg>");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARK: Rgb = Rgb(1, 2, 3);

    fn drawn(code: &str, paint: Paint) -> String {
        let logo = logo(code).expect("logo");
        let mut svg = Svg::new();
        draw(&mut svg, logo, (0.0, 0.0, 100.0, 100.0), paint);
        svg.finish().as_str().to_owned()
    }

    #[test]
    fn every_maker_code_but_vanduul_has_a_logo() {
        for (_, code) in crate::keys::ship::MAKER_CODES {
            assert_eq!(logo(code).is_some(), *code != "VNCL", "{code}");
        }
        assert_eq!(LOGOS.len(), SOURCES.len());
    }

    #[test]
    fn an_unknown_code_has_none() {
        assert!(logo("ZZZZ").is_none());
        assert!(logo("").is_none());
    }

    #[test]
    fn a_tinted_logo_has_no_fill_but_current_color() {
        for (code, _) in LOGOS.iter() {
            let svg = drawn(code, Paint::Tint(MARK));
            assert!(!svg.contains(FILL), "{code}");
            assert!(svg.contains(r#"fill="currentColor""#), "{code}");
            assert!(svg.contains(r##"color="#010203""##), "{code}");
        }
    }

    #[test]
    fn a_brand_logo_keeps_its_source_fills() {
        let svg = drawn("RSI", Paint::Brand { unfilled: MARK });
        assert!(svg.contains(FILL));
        assert!(!svg.contains("currentColor"));
    }

    #[test]
    fn an_unfilled_logo_takes_the_unfilled_colour_in_brand() {
        let svg = drawn("ANVL", Paint::Brand { unfilled: MARK });
        assert!(svg.contains(r##"fill="#010203""##));
    }

    #[test]
    fn a_partly_unfilled_logo_takes_the_unfilled_colour_on_its_bare_paths() {
        let svg = drawn("MISC", Paint::Brand { unfilled: MARK });
        assert!(svg.contains(r##"preserveAspectRatio="xMidYMid meet" fill="#010203">"##));
        assert!(svg.contains(FILL));
    }

    #[test]
    fn no_logo_file_uses_style_stroke_gradient_class_or_opacity() {
        for (code, logo) in LOGOS.iter() {
            for bad in ["style=", "stroke", "Gradient", "class=", "opacity"] {
                assert!(!logo.body.contains(bad), "{code} has {bad}");
            }
        }
    }

    #[test]
    fn a_wide_logo_is_contained_and_centred_in_a_square() {
        let rsi = logo("RSI").expect("logo");
        assert!(rsi.aspect() > 2.0);
        let mut svg = Svg::new();
        draw(
            &mut svg,
            rsi,
            (0.0, 0.0, 144.0, 144.0),
            Paint::Tint(Rgb(255, 0, 0)),
        );
        let document = svg.finish();
        assert!(document.as_str().contains(r#"viewBox="0 35.9 128 56.1""#));
        let pixmap = document.rasterise(None).expect("rasterises");
        let red = |x: u32, y: u32| {
            pixmap
                .pixel(x, y)
                .is_some_and(|p| p.red() > 200 && p.alpha() > 200)
        };
        let mid = 72;
        assert!(
            (0..8).any(|x| (mid - 20..mid + 20).any(|y| red(x, y))),
            "left edge"
        );
        assert!(
            (136..144).any(|x| (mid - 20..mid + 20).any(|y| red(x, y))),
            "right edge"
        );
        for y in (0..20).chain(124..144) {
            assert!((0..144).all(|x| !red(x, y)), "row {y}");
        }
    }

    #[test]
    fn a_tinted_body_has_only_current_color_fills() {
        for (code, logo) in LOGOS.iter() {
            let all = logo.tinted.matches("fill=\"").count();
            let current = logo.tinted.matches(r#"fill="currentColor""#).count();
            assert_eq!(all, current, "{code}");
        }
    }

    #[test]
    fn no_logo_body_carries_ids() {
        for (code, logo) in LOGOS.iter() {
            assert!(!logo.body.contains(" id=\""), "{code}");
            assert!(
                !logo
                    .body
                    .split_whitespace()
                    .collect::<String>()
                    .contains("<g></g>"),
                "{code}"
            );
        }
    }
}
