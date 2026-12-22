//! Converts the generated Elgato bundle descriptions into the StreamDock profile format.
//!
//! StreamDock profile archives (`.streamDockProfile`) are ZIP files with a root `manifest.json`
//! (device binding + page list + empty top-level `Actions`), one sub-profile per page under
//! `profiles/<page-uuid>.sdProfile/manifest.json`, and a flat `Images/` directory. The runtime
//! `switchToProfile` call names a profile by the `Profiles[].Name` value in `manifest.json`
//! (`<name>.streamDockProfile`) and uses 1-based pages.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{bail, Context as _, Result};
use serde_json::{json, Map, Value};

use crate::generate::Output;
use crate::manifest;
use crate::profiles::{self, Declaration};

pub const BUNDLE_SUFFIX: &str = ".streamDockProfile";

/// Observed on Mirabox StreamDock M18 (M18V3 E): DeviceModel `20GBA9901`, DeviceUUID `M18V25E`.
pub const DEVICE_MODEL: &str = "20GBA9901";
pub const DEVICE_UUID: &str = "M18V25E";

pub const PROFILE_VERSION: &str = "1.0";

pub struct Bundles {
    pub files: Vec<Output>,
    pub images: Vec<(String, Vec<u8>)>,
    pub declarations: Vec<Declaration>,
    pub summary: Vec<String>,
}

/// Splits `<name>.streamDockProfile/<inside>` into archive path and entry name.
pub fn split(relative_path: &str) -> Option<(&str, &str)> {
    let marker = format!("{BUNDLE_SUFFIX}/");
    let at = relative_path.find(&marker)?;
    let end = at + BUNDLE_SUFFIX.len();
    Some((&relative_path[..end], &relative_path[end + 1..]))
}

pub fn convert(elgato: &profiles::Bundles, bundle_dir: Option<&Path>) -> Result<Bundles> {
    let mut files = Vec::new();
    let mut images = Vec::new();
    let mut declarations = Vec::new();
    let mut summary = Vec::new();

    for declaration in &elgato.declarations {
        let name = declaration.name.as_str();
        let old_prefix = format!("{}/", declaration.bundle_path);
        let mut inside: BTreeMap<String, String> = BTreeMap::new();
        for output in &elgato.files {
            if let Some(rest) = output.relative_path.strip_prefix(&old_prefix) {
                inside.insert(rest.to_owned(), output.contents.clone());
            }
        }
        let (root_path, root_text) = inside
            .iter()
            .find(|(path, _)| {
                path.ends_with("/manifest.json") && !path.contains("/Profiles/")
            })
            .with_context(|| format!("`{name}` has no root profile manifest"))?;
        let root: Value = serde_json::from_str(root_text)
            .with_context(|| format!("parsing {root_path} for `{name}`"))?;
        let inner = root_path
            .split('/')
            .next()
            .with_context(|| format!("{root_path} has no profile directory"))?;
        let page_ids: Vec<String> = root["Pages"]["Pages"]
            .as_array()
            .with_context(|| format!("`{name}` root manifest has no Pages.Pages"))?
            .iter()
            .map(|v| v.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .with_context(|| format!("`{name}` has a non-string page id"))?;
        if page_ids.is_empty() {
            bail!("`{name}` has no pages");
        }

        // StreamDock resolves `Profiles[].Name` relative to the plugin folder itself (not its
        // `profiles/` subdirectory): the app looks for `<plugin>/<Name>` at install time.
        let archive = format!("{name}{BUNDLE_SUFFIX}");
        let mut page_folders = Vec::new();
        let mut page_manifests: Vec<(String, Value)> = Vec::new();
        let mut seen_images: BTreeSet<String> = BTreeSet::new();

        for id in &page_ids {
            let dir = profiles::page_directory(id);
            let path = format!("{inner}/Profiles/{dir}/manifest.json");
            let text = inside
                .get(&path)
                .with_context(|| format!("`{name}` is missing page manifest {path}"))?;
            let page: Value = serde_json::from_str(text)
                .with_context(|| format!("parsing {path} for `{name}`"))?;
            let old_actions = page["Controllers"]
                .as_array()
                .and_then(|controllers| {
                    controllers
                        .iter()
                        .find(|controller| controller["Type"] == "Keypad")
                        .and_then(|controller| controller["Actions"].as_object())
                })
                .cloned()
                .unwrap_or_default();
            let mut actions = Map::new();
            for (slot, entry) in old_actions {
                let uuid = entry["UUID"]
                    .as_str()
                    .with_context(|| format!("`{name}` slot {slot} has no UUID"))?;
                let short = uuid
                    .strip_prefix(&format!("{}.", manifest::PLUGIN_UUID))
                    .unwrap_or(uuid);
                let count = manifest::state_count(short).unwrap_or(1);
                let show_title = manifest::state_show_title(short).unwrap_or(false);
                let mut states = Vec::with_capacity(count);
                for index in 0..count {
                    let file = format!("{short}-{index}.png");
                    states.push(json!({
                        "Image": file,
                        "ShowTitle": show_title,
                        "TitleAlignment": "bottom"
                    }));
                    if let Some(bundle_dir) = bundle_dir {
                        if seen_images.insert(file.clone()) {
                            let source = bundle_dir.join(manifest::state_image(short, index));
                            if let Ok(bytes) = std::fs::read(&source) {
                                images.push((
                                    format!("{archive}/Images/{file}"),
                                    bytes,
                                ));
                            }
                        }
                    }
                }
                let mut action = Map::new();
                action.insert(
                    "ActionID".to_owned(),
                    entry["ActionID"].clone(),
                );
                action.insert("Controller".to_owned(), Value::String("Keypad".to_owned()));
                action.insert("Name".to_owned(), entry["Name"].clone());
                action.insert("Settings".to_owned(), entry["Settings"].clone());
                action.insert("State".to_owned(), entry["State"].clone());
                action.insert("States".to_owned(), Value::Array(states));
                action.insert("UUID".to_owned(), Value::String(uuid.to_owned()));
                // StreamDock page Settings need the two plugin placement keys.
                let mut settings = action["Settings"]
                    .as_object()
                    .cloned()
                    .unwrap_or_default();
                let page_index = page_folders.len();
                settings
                    .entry("sd_page".to_owned())
                    .or_insert_with(|| Value::from(page_index));
                settings
                    .entry("sd_profile".to_owned())
                    .or_insert_with(|| Value::String(name.to_owned()));
                action.insert("Settings".to_owned(), Value::Object(settings));
                actions.insert(slot, Value::Object(action));
            }
            let folder = format!("{}.sdProfile", id);
            page_folders.push(folder.clone());
            page_manifests.push((
                folder,
                json!({
                    "Actions": Value::Object(actions),
                    "DeviceModel": DEVICE_MODEL,
                    "DeviceUUID": DEVICE_UUID,
                    "Name": "",
                    "Version": PROFILE_VERSION
                }),
            ));
        }

        let current = page_folders[0].clone();
        let root_manifest = json!({
            "Actions": Value::Object(Map::new()),
            "DeviceModel": DEVICE_MODEL,
            "DeviceSerialNumber": "",
            "DeviceUUID": DEVICE_UUID,
            // StreamDock only lets a plugin switch to a profile whose imported manifest
            // names that plugin and the bundled archive it came from.
            "InstalledByPluginUUID": manifest::PLUGIN_UUID,
            "Name": name,
            "Pages": { "Current": current, "Pages": page_folders },
            "PreconfiguredName": archive,
            "Version": PROFILE_VERSION
        });
        files.push(Output {
            relative_path: format!("{archive}/manifest.json"),
            contents: pretty(&root_manifest),
        });
        for (folder, page) in page_manifests {
            files.push(Output {
                relative_path: format!("{archive}/profiles/{folder}/manifest.json"),
                contents: pretty(&page),
            });
        }

        summary.push(format!(
            "{name}: {} pages, StreamDock profile {archive}",
            page_ids.len()
        ));
        declarations.push(Declaration {
            name: name.to_owned(),
            manifest_name: format!("{name}{BUNDLE_SUFFIX}"),
            bundle_path: archive,
            device_type: declaration.device_type,
        });
    }

    Ok(Bundles {
        files,
        images,
        declarations,
        summary,
    })
}

fn pretty(value: &Value) -> String {
    let mut text = serde_json::to_string_pretty(value).expect("profile JSON serialises");
    text.push('\n');
    text
}
