//! StreamDock compatibility at the outbound socket boundary.
//!
//! Elgato Stream Deck accepts file paths and `null` images in `setImage`; StreamDock expects
//! base64 image data. The plugin resolves bundle images against its own executable directory
//! (the `.sdPlugin` folder the StreamDock app launches it from) and turns `Clear` into a
//! transparent 1x1 PNG so keys are wiped instead of keeping a stale picture.

use std::path::PathBuf;
use std::sync::OnceLock;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use sd_protocol::{ImageSource, Outbound};

/// A transparent 1x1 PNG, sent when the plugin clears a key image.
const TRANSPARENT_PNG_BASE64: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=";

/// The directory that holds the plugin bundle (`manifest.json`, `imgs/`, ...).
pub fn bundle_dir() -> Option<&'static PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        let from_exe = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(PathBuf::from));
        if let Some(dir) = &from_exe {
            if dir.join("imgs").is_dir() {
                return Some(dir.clone());
            }
        }
        // Test/dev fallback: the crate's bundle directory in the source tree. Debug-only so
        // release binaries don't embed the build machine's checkout path.
        #[cfg(debug_assertions)]
        {
            let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(crate::BUNDLE_DIR);
            if source.join("imgs").is_dir() {
                return Some(source);
            }
        }
        from_exe
    })
    .as_ref()
}

/// Rewrites Elgato-only image forms in a `setImage` command to StreamDock data URIs.
#[must_use]
pub fn adapt_outbound(command: Outbound) -> Outbound {
    match command {
        Outbound::SetImage { context, mut payload } => {
            match &payload.image {
                ImageSource::Path(path) => {
                    payload.image = load_path(path);
                }
                ImageSource::Clear => {
                    payload.image = ImageSource::Base64(format!(
                        "data:image/png;base64,{TRANSPARENT_PNG_BASE64}"
                    ));
                }
                ImageSource::Base64(_) => {}
            }
            Outbound::SetImage { context, payload }
        }
        other => other,
    }
}

fn load_path(path: &str) -> ImageSource {
    if let Some(dir) = bundle_dir() {
        if let Ok(bytes) = std::fs::read(dir.join(path)) {
            return ImageSource::png_base64(&STANDARD.encode(bytes));
        }
    }
    ImageSource::Base64(format!(
        "data:image/png;base64,{TRANSPARENT_PNG_BASE64}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_png_images_pass_through() {
        let command = Outbound::set_image("ctx", ImageSource::png_base64("AAAA"));
        let adapted = adapt_outbound(command.clone());
        assert_eq!(adapted, command);
    }

    #[test]
    fn clear_becomes_a_transparent_png_data_uri() {
        let adapted = adapt_outbound(Outbound::set_image("ctx", ImageSource::Clear));
        let Outbound::SetImage { payload, .. } = adapted else {
            panic!("setImage stays setImage");
        };
        let ImageSource::Base64(uri) = payload.image else {
            panic!("expected base64 image");
        };
        assert!(uri.starts_with("data:image/png;base64,"), "{uri}");
    }

    #[test]
    fn a_missing_path_falls_back_to_a_transparent_image() {
        let adapted = adapt_outbound(Outbound::set_image(
            "ctx",
            ImageSource::Path("does/not/exist.png".to_owned()),
        ));
        let Outbound::SetImage { payload, .. } = adapted else {
            panic!("setImage stays setImage");
        };
        assert!(matches!(payload.image, ImageSource::Base64(ref uri) if uri.starts_with("data:image/png;base64,")));
    }
}
