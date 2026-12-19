//! The shipped StreamDock M18 deck: 7 pages, 15 keys per page, 5x3 grid.

use std::collections::BTreeSet;

use xtask::decks::{self, Deck, Key, KeyKind, Page};

const PAGES: [&str; 7] = [
    "Flight",
    "Ship",
    "On Foot",
    "Social",
    "Mining",
    "Salvage",
    "Scanning",
];

fn decks() -> Vec<Deck> {
    decks::load(&xtask::root()).expect("the shipped deck files load")
}

fn m18() -> Deck {
    decks()
        .into_iter()
        .find(|deck| deck.device.id == "m18")
        .expect("the M18 deck exists")
}

fn at(key: &Key) -> (u32, u32) {
    decks::parse_position(&key.at).expect("a checked position")
}

fn page<'a>(deck: &'a Deck, name: &str) -> &'a Page {
    deck.pages
        .iter()
        .find(|page| page.name == name)
        .unwrap_or_else(|| panic!("{} has no {name} page", deck.name))
}

#[test]
fn the_only_shipped_deck_is_the_streamdock_m18() {
    let decks = decks();
    let ids: Vec<&str> = decks.iter().map(|deck| deck.device.id.as_str()).collect();
    assert_eq!(ids, vec!["m18"]);
    let deck = m18();
    assert_eq!(deck.name, "PilotDeck M18");
    assert_eq!(deck.device.label, "StreamDock M18");
    assert_eq!(deck.device.keys, 15);
    assert_eq!((deck.device.columns, deck.device.rows), (5, 3));
    assert_eq!(deck.device.encoders, 0);
    assert_eq!(deck.device.model.as_deref(), Some("20GBA9901"));
    assert_eq!(deck.device.profile_device_type, Some(7));
    assert_eq!(deck.device.device_type, Some(7));
}

#[test]
fn m18_has_the_seven_keypad_pages_in_order() {
    let deck = m18();
    let names: Vec<&str> = deck.page_names();
    assert_eq!(names, PAGES);
    assert!(deck.folders.is_empty(), "the M18 profile has no folders");
    for page in &deck.pages {
        assert!(page.dial.is_empty(), "M18 has no dials");
    }
}

#[test]
fn every_m18_page_fills_the_5x3_grid_once() {
    let deck = m18();
    for page in &deck.pages {
        let mut seen = BTreeSet::new();
        for key in &page.key {
            let slot = at(key);
            assert!(slot.0 < 5 && slot.1 < 3, "{} / {}: {slot:?}", deck.name, page.name);
            assert!(seen.insert(slot), "{} / {}: two keys at {slot:?}", deck.name, page.name);
        }
        assert!(
            (12..=15).contains(&seen.len()),
            "{} / {}: unexpected key count {}",
            deck.name,
            page.name,
            seen.len()
        );
    }
}

#[test]
fn every_m18_page_has_a_status_key_and_a_page_key() {
    let deck = m18();
    for page in &deck.pages {
        let status = page
            .key
            .iter()
            .find(|key| key.kind == Some(KeyKind::Status))
            .unwrap_or_else(|| panic!("{} has no status key", page.name));
        assert_eq!(at(status), (4, 2));
        let page_key = page
            .key
            .iter()
            .find(|key| key.kind == Some(KeyKind::Page))
            .unwrap_or_else(|| panic!("{} has no profile navigation key", page.name));
        assert_eq!(at(page_key), (3, 2));
    }
}

#[test]
fn flight_opens_with_the_main_instruments() {
    let deck = m18();
    let flight = page(&deck, "Flight");
    let fields: BTreeSet<&str> = flight
        .key
        .iter()
        .filter_map(|key| key.field.as_deref())
        .collect();
    for expected in ["speed", "shields", "hull", "gear", "ifcs_coupled"] {
        assert!(fields.contains(expected), "Flight lacks {expected}");
    }
}
