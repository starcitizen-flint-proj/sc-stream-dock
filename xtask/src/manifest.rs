//! Builds `manifest.json` for StreamDock: keypad action types and bundled profiles. `Version` must be four-part.

use anyhow::{Context as _, Result};
use serde::Serialize;

use crate::catalog::Catalog;

pub const PLUGIN_UUID: &str = "io.github.zaphireliu.pilotdeck";

pub const PLUGIN_NAME: &str = "PilotDeck";

pub const GAME_EXES: &[&str] = &["StarCitizen.exe", "StarCitizenDev.exe"];

const SDK_VERSION: u8 = 3;

const MINIMUM_SOFTWARE_VERSION: &str = "3.10.188.226";

const CATEGORY: &str = PLUGIN_NAME;

const CODE_PATH_WIN: &str = "pilotdeck.exe";

const PROPERTY_INSPECTOR: &str = "propertyinspector/pi.html";

pub const PLUGIN_DESCRIPTION: &str = "Unofficial StreamDock port of StarDeck: ship telemetry and action triggers \
    for Star Citizen. Requires the in-game telemetry service to be enabled.";

#[derive(Clone, Copy)]
enum Controller {
    Keypad,
    Encoder,
}

impl Controller {
    fn as_str(self) -> &'static str {
        match self {
            Controller::Keypad => "Keypad",
            // StreamDock names its dial controller `Knob` (Elgato calls it `Encoder`).
            Controller::Encoder => "Knob",
        }
    }
}

#[allow(dead_code)] // retained manifest metadata; StreamDock has no Encoder block
struct EncoderDecl {
    // Unlike image paths, a layout path keeps its extension.
    layout: &'static str,
    stack_color: &'static str,
    push: &'static str,
    rotate: &'static str,
    touch: &'static str,
    long_touch: &'static str,
}

struct KeyType {
    id: &'static str,
    name: &'static str,
    tooltip: &'static str,
    controller: Controller,
    states: &'static [&'static str],
    multi_action: bool,
    show_title: bool,
    encoder: Option<EncoderDecl>,
}

const STATE_TOGGLE_SLOTS: &[&str] = &["Unknown", "Off", "On", "Deploying", "Retracting"];

const ANNUNCIATOR_SLOTS: &[&str] = &[
    "Off",
    "Nominal",
    "Caution",
    "Caution (Flashing)",
    "Warning",
    "Warning (Flashing)",
];

const SINGLE_SLOT: &[&str] = &["Default"];

const KEY_TYPES: &[KeyType] = &[
    KeyType {
        id: "trigger",
        name: "Trigger Action",
        tooltip: "Fire a Star Citizen action, such as toggling the landing gear.",
        controller: Controller::Keypad,
        states: SINGLE_SLOT,
        multi_action: true,
        show_title: true,
        encoder: None,
    },
    KeyType {
        id: "state-toggle",
        name: "State Toggle",
        tooltip: "Fire an action and mirror the resulting ship state back onto the key.",
        controller: Controller::Keypad,
        states: STATE_TOGGLE_SLOTS,
        multi_action: true,
        show_title: true,
        encoder: None,
    },
    KeyType {
        id: "gauge",
        name: "Gauge",
        tooltip: "Display a live telemetry value, such as altitude or fuel.",
        controller: Controller::Keypad,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: None,
    },
    KeyType {
        id: "boost",
        name: "Boost",
        tooltip:
            "Boost in one key: output while it spools, reserves while it runs, red when critical.",
        controller: Controller::Keypad,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: None,
    },
    KeyType {
        id: "master-mode",
        name: "Master Mode",
        tooltip: "The ship's master mode — Navigation, SCM or SMP — and a press to switch.",
        controller: Controller::Keypad,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: None,
    },
    KeyType {
        id: "operator-mode",
        name: "Operator Mode",
        tooltip: "The seat's operator mode — flight, guns, missiles, scanning, mining… — and a press to change it.",
        controller: Controller::Keypad,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: None,
    },
    KeyType {
        id: "quantum-drive",
        name: "Quantum Drive",
        tooltip: "The quantum drive: ready, aligning, travelling or cooling down, with spool, calibration and destination.",
        controller: Controller::Keypad,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: None,
    },
    KeyType {
        id: "navigation",
        name: "Navigation",
        tooltip: "Where you are: the place, its parent and how deep it sits. Press to zoom out a level, hold to come back.",
        controller: Controller::Keypad,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: None,
    },
    KeyType {
        id: "mission",
        name: "Mission",
        tooltip: "The contract you track: objectives done, time left, and a flash when an objective completes.",
        controller: Controller::Keypad,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: None,
    },
    KeyType {
        id: "flight-instrument",
        name: "Flight Instrument",
        tooltip: "One flight instrument (heading, speed, altitude, radar altitude, vertical speed or atmosphere) as digits, a graphic or a lens.",
        controller: Controller::Keypad,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: None,
    },
    KeyType {
        id: "pilot",
        name: "Pilot",
        tooltip: "Your CrimeStat as the game's emblem, or your name with it; an armistice badge where weapons are locked.",
        controller: Controller::Keypad,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: None,
    },
    KeyType {
        id: "ship-status",
        name: "Ship Status",
        tooltip: "One vital of the ship you are seated in: shields, hull, fuel, or all of them, with low and critical warnings.",
        controller: Controller::Keypad,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: None,
    },
    KeyType {
        id: "page-nav",
        name: "Profile Navigation",
        tooltip: "Move between the pages of a PilotDeck profile: a tab, home, next, previous or a page key.",
        controller: Controller::Keypad,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: None,
    },
    KeyType {
        id: "annunciator",
        name: "Annunciator",
        tooltip: "Display one of the ten ship annunciator lamps.",
        controller: Controller::Keypad,
        states: ANNUNCIATOR_SLOTS,
        multi_action: false,
        show_title: false,
        encoder: None,
    },
    KeyType {
        id: "status",
        name: "Game",
        tooltip: "Show the telemetry connection state; press to force a reconnect.",
        controller: Controller::Keypad,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: None,
    },
    KeyType {
        id: "encoder-master-mode",
        name: "Master Mode",
        tooltip: "Turn right for NAV, left for SCM; push to cycle.",
        controller: Controller::Encoder,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: Some(EncoderDecl {
            layout: SEGMENT_LAYOUT,
            stack_color: SWITCH_STACK_COLOR,
            push: "Cycle master mode",
            rotate: "Right for NAV, left for SCM",
            touch: "Cycle master mode",
            long_touch: "Nothing",
        }),
    },
    KeyType {
        id: "encoder-instruments",
        name: "Flight Instruments",
        tooltip: "Instruments and readouts on the dial display; turn to switch, or set the turn to act.",
        controller: Controller::Encoder,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: Some(EncoderDecl {
            layout: SEGMENT_LAYOUT,
            stack_color: INSTRUMENTS_STACK_COLOR,
            push: "Next instrument, or what On press sets",
            rotate: "Next instrument, or what Turn sets",
            touch: "Next instrument",
            long_touch: "Back to the starting instrument",
        }),
    },
    KeyType {
        id: "encoder-navigation",
        name: "Navigation",
        tooltip: "Location and quantum travel on the dial display; turn for the other page, push for QT mode.",
        controller: Controller::Encoder,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: Some(EncoderDecl {
            layout: SEGMENT_LAYOUT,
            stack_color: INSTRUMENTS_STACK_COLOR,
            push: "Select quantum mode",
            rotate: "Location or quantum page",
            touch: "Select quantum mode",
            long_touch: "Back to the first page",
        }),
    },
    KeyType {
        id: "encoder-game",
        name: "Game",
        tooltip: "The game session's state and its frame rate over time on the dial display; push for the other tab.",
        controller: Controller::Encoder,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: Some(EncoderDecl {
            layout: SEGMENT_LAYOUT,
            stack_color: INSTRUMENTS_STACK_COLOR,
            push: "State or performance",
            rotate: "Graph window",
            touch: "Reset min and max",
            long_touch: "Back to the first tab",
        }),
    },
    KeyType {
        id: "encoder-mission",
        name: "Mission",
        tooltip: "The contract you track and its current objective on the dial display; push for the other tab.",
        controller: Controller::Encoder,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: Some(EncoderDecl {
            layout: SEGMENT_LAYOUT,
            stack_color: INSTRUMENTS_STACK_COLOR,
            push: "Contract or objective",
            rotate: "Scroll the objective",
            touch: "Show the tab touched",
            long_touch: "Back to the first tab",
        }),
    },
    KeyType {
        id: "encoder-pilot",
        name: "Pilot",
        tooltip: "Your name and CrimeStat, and the law where you are, on the dial display; push for the other tab.",
        controller: Controller::Encoder,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: Some(EncoderDecl {
            layout: SEGMENT_LAYOUT,
            stack_color: INSTRUMENTS_STACK_COLOR,
            push: "Pilot or law",
            rotate: "Name or ladder",
            touch: "Show the tab touched",
            long_touch: "Back to the first tab",
        }),
    },
    KeyType {
        id: "encoder-ship",
        name: "Ship",
        tooltip: "Shields, hull, fuel, weapon preset and countermeasures of the ship you are seated in, on tabs.",
        controller: Controller::Encoder,
        states: SINGLE_SLOT,
        multi_action: false,
        show_title: false,
        encoder: Some(EncoderDecl {
            layout: SEGMENT_LAYOUT,
            stack_color: INSTRUMENTS_STACK_COLOR,
            push: "Next style",
            rotate: "Next tab",
            touch: "Show the tab touched",
            long_touch: "Back to ALL",
        }),
    },
];

const SEGMENT_LAYOUT: &str = "layouts/instruments.json";

// StreamDock dial/knob actions use `Controllers: ["Knob"]`. StreamDock has no
// `Encoder` manifest block or `setFeedback`; the runtime paints knob screens with `setImage`.
const SWITCH_STACK_COLOR: &str = "#1c9ad6";
const INSTRUMENTS_STACK_COLOR: &str = "#4a5f6d";

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Manifest {
    name: String,
    version: String,
    author: String,
    #[serde(rename = "UUID")]
    uuid: String,
    description: String,
    icon: String,
    category: String,
    category_icon: String,
    #[serde(rename = "SDKVersion")]
    sdk_version: u8,
    software: Software,
    #[serde(rename = "OS")]
    os: Vec<Os>,
    code_path: String,
    code_path_win: String,
    property_inspector_path: String,
    actions: Vec<Action>,
    profiles: Vec<Profile>,
    applications_to_monitor: ApplicationsToMonitor,
}

#[derive(Serialize)]
struct ApplicationsToMonitor {
    windows: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Profile {
    name: String,
    device_type: u32,
    #[serde(rename = "ReadOnly")]
    readonly: bool,
    dont_auto_switch_when_installed: bool,
    auto_install: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Software {
    minimum_version: String,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Os {
    platform: String,
    minimum_version: String,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Action {
    #[serde(rename = "UUID")]
    uuid: String,
    name: String,
    tooltip: String,
    icon: String,
    controllers: Vec<String>,
    supported_in_multi_actions: bool,
    states: Vec<State>,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct State {
    image: String,
    name: String,
    show_title: bool,
}

pub fn version() -> String {
    format!("{}.0", env!("CARGO_PKG_VERSION"))
}

#[must_use]
pub fn action_uuid(id: &str) -> String {
    format!("{PLUGIN_UUID}.{id}")
}

pub fn action_name(id: &str) -> Result<&'static str> {
    key_type(id).map(|key| key.name)
}

/// Whether the action is a Stream Deck + dial (not shipped in the StreamDock M18 manifest).
pub fn is_dial(id: &str) -> Result<bool> {
    key_type(id).map(|key| key.encoder.is_some())
}

pub fn state_count(id: &str) -> Result<usize> {
    key_type(id).map(|key| key.states.len())
}

pub fn state_show_title(id: &str) -> Result<bool> {
    key_type(id).map(|key| key.show_title)
}

/// The manifest image filename for a keypad action's state: `imgs/key/<id>-<index>.png`.
pub fn state_image(id: &str, index: usize) -> String {
    format!("imgs/key/{id}-{index}.png")
}

fn key_type(id: &str) -> Result<&'static KeyType> {
    KEY_TYPES
        .iter()
        .find(|key| key.id == id)
        .with_context(|| format!("`{PLUGIN_UUID}.{id}` is not an action manifest.json declares"))
}

fn shipped_key_types() -> impl Iterator<Item = &'static KeyType> {
    KEY_TYPES.iter()
}

pub fn build(_catalog: &Catalog, declarations: &[crate::profiles::Declaration]) -> String {
    let manifest = Manifest {
        name: PLUGIN_NAME.to_string(),
        version: version(),
        author: "PilotDeck contributors (unofficial port; based on StarDeck by Cloud Imperium Games)"
            .to_string(),
        uuid: PLUGIN_UUID.to_string(),
        description: PLUGIN_DESCRIPTION.to_string(),
        icon: "imgs/plugin.png".to_string(),
        category: CATEGORY.to_string(),
        category_icon: "imgs/category.png".to_string(),
        sdk_version: SDK_VERSION,
        software: Software {
            minimum_version: MINIMUM_SOFTWARE_VERSION.to_string(),
        },
        os: vec![Os {
            platform: "windows".to_string(),
            minimum_version: "10".to_string(),
        }],
        code_path: CODE_PATH_WIN.to_string(),
        code_path_win: CODE_PATH_WIN.to_string(),
        property_inspector_path: PROPERTY_INSPECTOR.to_string(),
        actions: shipped_key_types().map(action).collect(),
        profiles: declarations
            .iter()
            .map(|declaration| Profile {
                name: declaration.manifest_name.clone(),
                device_type: declaration.device_type,
                readonly: false,
                dont_auto_switch_when_installed: true,
                auto_install: true,
            })
            .collect(),
        applications_to_monitor: ApplicationsToMonitor {
            windows: GAME_EXES.iter().map(|exe| (*exe).to_string()).collect(),
        },
    };

    let mut json =
        serde_json::to_string_pretty(&manifest).expect("the manifest cannot fail to serialise");
    json.push('\n');
    json
}

fn action(key: &KeyType) -> Action {
    Action {
        uuid: action_uuid(key.id),
        name: key.name.to_string(),
        tooltip: key.tooltip.to_string(),
        icon: format!("{}.png", crate::action_icons::icon_path(key.id)),
        controllers: vec![key.controller.as_str().to_string()],
        supported_in_multi_actions: key.multi_action,
        states: key
            .states
            .iter()
            .enumerate()
            .map(|(index, name)| State {
                image: state_image(key.id, index),
                name: (*name).to_string(),
                show_title: key.show_title,
            })
            .collect(),
    }
}

pub fn layout_paths() -> Vec<String> {
    Vec::new()
}

pub fn action_ids() -> Vec<&'static str> {
    shipped_key_types().map(|key| key.id).collect()
}

/// Every manifest string the localization files carry, keyed by its stable i18n id.
pub fn localized_entries() -> Vec<(String, String)> {
    let mut entries = vec![
        ("manifest.plugin.name".to_owned(), PLUGIN_NAME.to_owned()),
        ("manifest.plugin.category".to_owned(), CATEGORY.to_owned()),
        (
            "manifest.plugin.description".to_owned(),
            PLUGIN_DESCRIPTION.to_owned(),
        ),
    ];
    for key in shipped_key_types() {
        entries.push((format!("manifest.action.{}.name", key.id), key.name.to_owned()));
        entries.push((
            format!("manifest.action.{}.tooltip", key.id),
            key.tooltip.to_owned(),
        ));
    }
    entries
}

pub fn action_uuids() -> Vec<String> {
    shipped_key_types().map(|key| action_uuid(key.id)).collect()
}

/// Bundle-relative files the manifest's images refer to (with `.png`, as StreamDock expects).
pub fn image_paths() -> Vec<String> {
    let mut paths = vec!["imgs/plugin.png".to_string(), "imgs/category.png".to_string()];
    for key in shipped_key_types() {
        paths.push(format!("{}.png", crate::action_icons::icon_path(key.id)));
        for index in 0..key.states.len() {
            paths.push(state_image(key.id, index));
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_declares_keypad_and_knob_actions() {
        let catalog = Catalog::load(&crate::root()).expect("the checked-in input files parse");
        let declarations = [crate::profiles::Declaration {
            name: "PilotDeck M18".to_owned(),
            manifest_name: "PilotDeck M18.streamDockProfile".to_owned(),
            bundle_path: "PilotDeck M18.streamDockProfile".to_owned(),
            device_type: 7,
        }];
        let manifest: serde_json::Value =
            serde_json::from_str(&build(&catalog, &declarations)).expect("the manifest is JSON");
        let actions = manifest["Actions"].as_array().expect("an Actions list");
        assert_eq!(actions.len(), KEY_TYPES.len());
        for key in KEY_TYPES {
            let uuid = action_uuid(key.id);
            let action = actions
                .iter()
                .find(|action| action["UUID"] == uuid.as_str())
                .unwrap_or_else(|| panic!("manifest lacks {}", key.id));
            let expected = if key.encoder.is_some() {
                serde_json::json!(["Knob"])
            } else {
                serde_json::json!(["Keypad"])
            };
            assert_eq!(action["Controllers"], expected, "{}", key.id);
            assert!(action["Description"].is_null());
            assert!(action["SettingsSchema"].is_null());
            let states = action["States"].as_array().expect("states");
            for (index, state) in states.iter().enumerate() {
                assert_eq!(state["Image"], state_image(key.id, index));
            }
        }
        assert!(manifest["CodePath"].is_string());
        assert_eq!(manifest["CodePath"], manifest["CodePathWin"]);
        let profiles = manifest["Profiles"].as_array().expect("Profiles");
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0]["DeviceType"], 7);
        assert_eq!(profiles[0]["AutoInstall"], true);
        assert_eq!(profiles[0]["ReadOnly"], false);
        assert!(profiles[0]["Name"].as_str().unwrap().ends_with(".streamDockProfile"));
    }

    #[test]
    fn the_manifest_monitors_the_game_exe() {
        let catalog = Catalog::load(&crate::root()).expect("the checked-in input files parse");
        let manifest: serde_json::Value =
            serde_json::from_str(&build(&catalog, &[])).expect("the manifest is JSON");
        let monitored = &manifest["ApplicationsToMonitor"];
        let windows: Vec<&str> = monitored["windows"]
            .as_array()
            .expect("windows is a list")
            .iter()
            .map(|exe| exe.as_str().expect("an exe name"))
            .collect();
        assert_eq!(windows, GAME_EXES);
        assert!(monitored.get("mac").is_none());
    }
}
