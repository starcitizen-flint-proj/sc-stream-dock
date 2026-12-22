//! StreamDock profile seam: manifest declarations, `.streamDockProfile` archives on disk, the
//! archive layout, and the runtime `DECK_PROFILES` names the supervisor puts in `switchToProfile`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};

use serde_json::Value;

fn bundle() -> PathBuf {
    xtask::plugin_dir()
}

fn manifest() -> Value {
    let path = bundle().join("manifest.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("reading {}: {error}", path.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("{} is not valid JSON: {error}", path.display()))
}

fn declared() -> BTreeMap<String, Value> {
    let manifest = manifest();
    let profiles = manifest["Profiles"].as_array().unwrap_or_else(|| {
        panic!(
            "manifest.json declares no `Profiles` array; StreamDock imports only the profiles \
             a plugin declares, so no bundled profile would be installed"
        )
    });
    let mut declared = BTreeMap::new();
    for profile in profiles {
        let name = profile["Name"]
            .as_str()
            .unwrap_or_else(|| panic!("a Profiles entry has no string `Name`: {profile}"))
            .to_owned();
        assert!(
            declared.insert(name.clone(), profile.clone()).is_none(),
            "manifest.json declares `{name}` twice"
        );
    }
    declared
}

fn archive_files(path: &Path) -> BTreeMap<String, Vec<u8>> {
    let file = std::fs::File::open(path)
        .unwrap_or_else(|error| panic!("opening {}: {error}", path.display()));
    let mut zip = zip::ZipArchive::new(file)
        .unwrap_or_else(|error| panic!("{} is not a zip archive: {error}", path.display()));
    let mut entries = BTreeMap::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).expect("an archive entry");
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().to_owned();
        let mut contents = Vec::new();
        entry
            .read_to_end(&mut contents)
            .unwrap_or_else(|error| panic!("reading {name} from {}: {error}", path.display()));
        entries.insert(name, contents);
    }
    entries
}

fn json(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).expect("profile JSON")
}

fn on_disk() -> BTreeSet<String> {
    let dir = bundle();
    let entries = std::fs::read_dir(&dir)
        .unwrap_or_else(|error| panic!("reading {}: {error}", dir.display()));
    let mut found = BTreeSet::new();
    for entry in entries {
        let entry = entry.expect("a directory entry");
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(xtask::streamdock::BUNDLE_SUFFIX) {
            continue;
        }
        assert!(entry.path().is_file(), "{name} is a directory, expected a zip archive");
        let files = archive_files(&entry.path());
        assert!(files.contains_key("manifest.json"), "{name} has no root manifest.json");
        found.insert(name);
    }
    found
}

#[test]
fn every_declared_streamdock_profile_exists_on_disk() {
    let declared: BTreeSet<String> = declared().into_keys().collect();
    let on_disk = on_disk();
    assert_eq!(declared, on_disk, "manifest Profiles[].Name must name archives in the plugin root");
}

#[test]
fn the_manifest_declares_the_m18_profile_for_device_type_7() {
    let declared = declared();
    let (name, entry) = declared.iter().next().expect("one declared profile");
    assert_eq!(declared.len(), 1);
    assert_eq!(name, "PilotDeck M18.streamDockProfile");
    assert_eq!(entry["DeviceType"], 7);
    assert_eq!(entry["ReadOnly"], false);
    assert_eq!(entry["DontAutoSwitchWhenInstalled"], true);
    assert_eq!(entry["AutoInstall"], true);
}

#[test]
fn the_manifest_and_the_supervisor_agree() {
    let declared: BTreeSet<String> = declared().into_keys().collect();
    let switched: BTreeSet<String> = sc_streamdeck::profiles::DECK_PROFILES
        .iter()
        .map(|profile| sc_streamdeck::profiles::manifest_name(profile.name))
        .collect();
    assert_eq!(declared, switched);
}

#[test]
fn the_manifest_installs_each_profile_on_the_supervisor_device_type() {
    let declared = declared();
    for profile in sc_streamdeck::profiles::DECK_PROFILES {
        let name = sc_streamdeck::profiles::manifest_name(profile.name);
        let entry = declared.get(&name).unwrap_or_else(|| panic!("no profile {name} declared"));
        assert_eq!(
            entry["DeviceType"].as_u64(),
            Some(u64::from(profile.device_type))
        );
    }
}

#[test]
fn the_profile_archive_has_streamdock_shape_and_all_seven_pages() {
    let declared = declared();
    let name = declared.keys().next().expect("declared");
    let files = archive_files(&bundle().join(name));
    let root = json(&files["manifest.json"]);
    assert_eq!(root["Actions"], serde_json::json!({}), "root Actions stays empty for bundled profiles");
    assert_eq!(root["DeviceModel"], "20GBA9901");
    assert_eq!(root["DeviceUUID"], "M18V25E");
    assert_eq!(root["Version"], "1.0");
    assert_eq!(root["InstalledByPluginUUID"], "io.github.zaphireliu.pilotdeck");
    assert_eq!(root["PreconfiguredName"], "PilotDeck M18.streamDockProfile");
    let pages: Vec<String> = root["Pages"]["Pages"]
        .as_array()
        .expect("Pages.Pages")
        .iter()
        .map(|page| page.as_str().expect("a page folder").to_owned())
        .collect();
    assert_eq!(pages.len(), 7);
    let current = root["Pages"]["Current"].as_str().expect("Pages.Current");
    assert!(pages.contains(&current.to_owned()));
    for folder in &pages {
        assert!(folder.ends_with(".sdProfile"), "{folder}");
        let path = format!("profiles/{folder}/manifest.json");
        let page = json(
            files
                .get(&path)
                .unwrap_or_else(|| panic!("archive lacks {path}")),
        );
        assert_eq!(page["DeviceModel"], "20GBA9901");
        assert_eq!(page["DeviceUUID"], "M18V25E");
        assert_eq!(page["Version"], "1.0");
        assert_eq!(page["Name"], "");
        let actions = page["Actions"].as_object().expect("page Actions");
        assert!(
            (12..=15).contains(&actions.len()),
            "{folder}: unexpected action count {}",
            actions.len()
        );
        for (slot, action) in actions {
            assert_eq!(action["Controller"], "Keypad");
            assert!(action["UUID"].as_str().is_some_and(|uuid| uuid.starts_with("io.github.zaphireliu.pilotdeck.")));
            assert!(action["Settings"].get("sd_profile").is_some(), "slot {slot} lacks sd_profile");
            assert!(action["Settings"].get("sd_page").is_some(), "slot {slot} lacks sd_page");
            let states = action["States"].as_array().expect("States");
            assert!(!states.is_empty());
            for state in states {
                let image = state["Image"].as_str().expect("state image");
                assert!(
                    files.contains_key(&format!("Images/{image}")),
                    "missing Images/{image} for slot {slot}"
                );
            }
        }
    }
}

#[test]
fn every_state_image_reference_is_packed() {
    let files = archive_files(&bundle().join("PilotDeck M18.streamDockProfile"));
    assert!(files.keys().any(|name| name.starts_with("Images/")), "no Images/ entries packed");
}

#[test]
fn the_old_elgato_profile_suffix_is_gone() {
    let dir = bundle().join(xtask::profiles::PROFILES_DIR);
    let leftovers: Vec<String> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".streamDeckProfile"))
        .collect();
    assert!(leftovers.is_empty(), "old Elgato profiles remain: {leftovers:?}");
}
