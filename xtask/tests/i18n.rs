//! The editable localization tables in `i18n/` and the files generated from them.

use std::path::PathBuf;

fn root() -> PathBuf {
    xtask::root()
}

#[test]
fn checked_in_locale_files_match_the_sources() {
    let catalog = xtask::catalog::Catalog::load(&root()).expect("loading the catalog");
    let presets = xtask::presets::parse(&root()).expect("parsing presets.toml");
    let report = xtask::i18n::check(&root(), &catalog, &presets).expect("checking i18n");
    assert!(
        report.problems.is_empty(),
        "locale files are out of sync:\n{}",
        report.problems.join("\n")
    );
    assert!(report.semantic_keys > 0);
    assert!(report.pi_strings > 0);
    assert!(report.zh_semantic_filled > 0, "zh_CN has no draft translations yet");
}

#[test]
fn generated_locale_files_carry_the_manifest_and_pi_dictionary() {
    let temp = tempfile::tempdir().expect("creating a temp dir");
    xtask::generate::run(temp.path()).expect("generation failed");

    let en: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(temp.path().join("en.json")).expect("en.json generated"),
    )
    .expect("en.json is JSON");
    let zh: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(temp.path().join("zh_CN.json")).expect("zh_CN.json generated"),
    )
    .expect("zh_CN.json is JSON");

    let trigger = "io.github.zaphireliu.pilotdeck.trigger";
    assert_eq!(en[trigger]["Name"], "Trigger Action");
    assert_eq!(zh[trigger]["Name"], "触发动作");
    assert_eq!(zh["Name"], "PilotDeck");
    assert!(en["Description"].as_str().expect("description").starts_with("Unofficial"));
    assert!(zh["Description"].as_str().expect("description").starts_with("StarDeck"));
    assert!(en["Localization"]["Waiting for the game…"].is_string());
    assert!(zh["Localization"]["Waiting for the game…"].is_string());

    let js = std::fs::read_to_string(temp.path().join("propertyinspector/i18n.js"))
        .expect("i18n.js generated");
    assert!(js.contains("window.SC_I18N = api;"));
    assert!(js.contains("\"zh_CN\""));
    assert!(js.contains("translateDocument"));
    assert!(js.contains("resolveLanguage"));

    // Page display names and in-renderer strings travel in the semantic table too.
    let zh: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(temp.path().join("zh_CN.json")).expect("zh_CN.json generated"),
    )
    .expect("zh_CN.json is JSON");
    assert_eq!(zh["Localization"]["Same as pilot seat"], "同驾驶座");
    assert!(js.contains("\"page.on_foot.name\""));
    assert!(js.contains("\"screen.stale\""));
}

#[test]
fn the_property_inspector_loads_the_generated_dictionary_before_pi_js() {
    let html = std::fs::read_to_string(
        xtask::plugin_dir().join("propertyinspector/pi.html"),
    )
    .expect("reading pi.html");
    let i18n = html.find(r#"src="i18n.js""#).expect("pi.html loads i18n.js");
    let fields = html.find(r#"src="fields.js""#).expect("pi.html loads fields.js");
    let pi = html.find(r#"src="pi.js""#).expect("pi.html loads pi.js");
    assert!(i18n < fields, "i18n.js must load before fields.js");
    assert!(fields < pi, "fields.js must load before pi.js");
}

#[test]
fn the_generated_runtime_resolves_languages_and_translates_reversibly() {
    let temp = tempfile::tempdir().expect("creating a temp dir");
    xtask::generate::run(temp.path()).expect("generation failed");
    let script_path = temp.path().join("propertyinspector/i18n.js");
    let Ok(probe) = std::process::Command::new("node").arg("--version").output() else {
        eprintln!("SKIPPED: `node` is not on PATH");
        return;
    };
    assert!(probe.status.success());
    let script = r#"
const fs = require('fs');
const vm = require('vm');
const code = fs.readFileSync(process.env.I18N_JS, 'utf8');
const textNode = { nodeValue: 'Waiting for the game…', parentNode: { nodeName: 'DIV' } };
const attrEl = {
  attrs: { placeholder: 'Search icons', title: 'Action' },
  getAttribute(k) { return Object.prototype.hasOwnProperty.call(this.attrs, k) ? this.attrs[k] : null; },
  setAttribute(k, v) { this.attrs[k] = v; },
};
const root = { querySelectorAll() { return [attrEl]; } };
const document = {
  createTreeWalker() {
    let i = -1;
    const nodes = [textNode];
    return { get currentNode() { return nodes[i]; }, nextNode() { i++; return i < nodes.length; } };
  },
};
const ctx = { window: {}, NodeFilter: { SHOW_TEXT: 4, FILTER_REJECT: 2, FILTER_ACCEPT: 1 }, document };
vm.runInNewContext(code, ctx);
const api = ctx.window.SC_I18N;
const assert = require('assert');
assert.strictEqual(api.resolveLanguage('auto', { application: { language: 'zh-CN' } }), 'zh_CN');
assert.strictEqual(api.resolveLanguage('zh_CN', { application: { language: 'en-US' } }), 'zh_CN');
assert.strictEqual(api.resolveLanguage('en', { application: { language: 'zh-CN' } }), 'en');
api.init({ application: { language: 'zh-CN' } }, 'auto');
api.translateDocument(root);
assert.strictEqual(textNode.nodeValue, '等待游戏…');
assert.strictEqual(attrEl.attrs.placeholder, '搜索图标');
api.init({ application: { language: 'zh-CN' } }, 'en');
api.translateDocument(root);
assert.strictEqual(textNode.nodeValue, 'Waiting for the game…');
assert.strictEqual(attrEl.attrs.placeholder, 'Search icons');
api.init({ application: { language: 'en-US' } }, 'zh_CN');
api.translateDocument(root);
assert.strictEqual(textNode.nodeValue, '等待游戏…');
assert.strictEqual(api.t('page.on_foot.name', 'On Foot'), '徒步');
assert.strictEqual(api.trf('{n} actions from the running game.', { n: 3 }), '来自运行中游戏的 3 个动作。');
"#;
    let output = std::process::Command::new("node")
        .arg("-e")
        .arg(script)
        .env("I18N_JS", script_path)
        .output()
        .expect("running the i18n runtime check");
    assert!(
        output.status.success(),
        "the generated i18n.js check failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn the_checked_in_english_baseline_is_flat_and_one_text_per_line() {
    let text = std::fs::read_to_string(root().join("i18n/en.toml")).expect("reading en.toml");
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed == "[pi]" {
            continue;
        }
        assert!(
            trimmed.contains(" = \""),
            "expected one `\"key\" = \"text\"` entry per line, got {trimmed:?}"
        );
        assert!(
            !trimmed.ends_with(" = ["),
            "arrays are not allowed in the locale table: {trimmed:?}"
        );
    }
}
