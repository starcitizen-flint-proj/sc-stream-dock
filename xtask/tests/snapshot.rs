//! Generation determinism and the StreamDock profile archive produced by `generate`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn bundle() -> PathBuf {
    xtask::plugin_dir()
}

#[test]
fn render_and_run_agree_on_every_generated_text_file() {
    let temp = tempfile::tempdir().expect("creating a temp dir");
    xtask::generate::run(temp.path()).expect("generation failed");

    for output in xtask::generate::render().expect("rendering failed") {
        if let Some((archive, inside)) = xtask::streamdock::split(&output.relative_path) {
            let packed = packed(&temp.path().join(archive));
            let written = packed.get(inside).unwrap_or_else(|| {
                panic!("{archive} does not contain {inside}, which generation rendered")
            });
            assert_eq!(
                std::str::from_utf8(written).expect("a rendered profile file is UTF-8"),
                output.contents,
                "{} differs between render() and run()",
                output.relative_path
            );
            continue;
        }
        let written = std::fs::read_to_string(temp.path().join(&output.relative_path))
            .expect("generation did not write the file it rendered");
        assert_eq!(
            written, output.contents,
            "{} differs between render() and run()",
            output.relative_path
        );
    }
}

fn packed(path: &Path) -> BTreeMap<String, Vec<u8>> {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("opening {}: {e}", path.display()));
    let mut zip = zip::ZipArchive::new(file).expect("a zip archive");
    let mut entries = BTreeMap::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).expect("entry");
        if entry.is_dir() {
            continue;
        }
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut bytes).expect("read");
        entries.insert(entry.name().to_owned(), bytes);
    }
    entries
}

#[test]
fn generation_is_deterministic() {
    let a = tempfile::tempdir().expect("a");
    let b = tempfile::tempdir().expect("b");
    xtask::generate::run(a.path()).expect("first generation");
    xtask::generate::run(b.path()).expect("second generation");
    for output in xtask::generate::render().expect("render") {
        if xtask::streamdock::split(&output.relative_path).is_some() {
            continue;
        }
        let left = std::fs::read(a.path().join(&output.relative_path)).expect("first");
        let right = std::fs::read(b.path().join(&output.relative_path)).expect("second");
        assert_eq!(left, right, "{} is not deterministic", output.relative_path);
    }
    let left = packed(&a.path().join("PilotDeck M18.streamDockProfile"));
    let right = packed(&b.path().join("PilotDeck M18.streamDockProfile"));
    assert_eq!(left, right, "the profile archive is not deterministic");
}

#[test]
fn bundle_art_is_complete() {
    let bundle = bundle();
    for reference in xtask::manifest::image_paths() {
        let file = bundle.join(&reference);
        assert!(file.is_file(), "manifest names {reference:?} but {} does not exist", file.display());
    }
}

#[test]
fn generation_writes_a_tintable_copy_of_every_listed_icon() {
    let temp = tempfile::tempdir().expect("creating a temp dir");
    xtask::generate::run(temp.path()).expect("generation failed");
    let icons = xtask::icons::catalogue(&xtask::root()).expect("the catalogue loads");
    let js = std::fs::read_to_string(temp.path().join("propertyinspector/icons.js"))
        .expect("generation wrote icons.js");
    let mut written = 0;
    for icon in &icons {
        assert_eq!(
            js.matches(&format!("\"id\":\"{}\"", icon.id)).count(),
            1,
            "icons.js lists {} once",
            icon.id
        );
        let svg = std::fs::read_to_string(temp.path().join(xtask::icons::icon_path(&icon.id)))
            .unwrap_or_else(|error| panic!("no copy of {}: {error}", icon.id));
        assert_eq!(svg, icon.svg);
        written += 1;
    }
    let on_disk = walk(&temp.path().join(xtask::icons::ICON_DIR));
    assert_eq!(on_disk, written, "imgs/icons holds only listed icons");
}

fn walk(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .expect("listing a generated folder")
        .map(|entry| entry.expect("a directory entry").path())
        .map(|path| if path.is_dir() { walk(&path) } else { 1 })
        .sum()
}
