//! The pre-rename settings file is renamed once, not read forever.
//!
//! This file holds ONE test on purpose: the adoption runs behind a
//! process-wide latch, so the binary that exercises it must not load the
//! settings anywhere else first.

use autoshade::config::{SettingsOrigin, load_local_settings_from};

mod support;

#[test]
fn a_pre_rename_settings_file_is_renamed_once_and_its_keys_arrive() {
    let tree = support::TempTree::new("settings-adoption");
    let mut env = support::ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());

    let current = tree.path().join("autoshade.local.json");
    let legacy = tree.path().join("autoshop.local.json");
    let kept = br#"{"image_model":"kept"}"#;
    std::fs::write(&legacy, kept).expect("the pre-rename file is writable");

    let (settings, origin) = load_local_settings_from();
    assert_eq!(origin, SettingsOrigin::Central);
    assert_eq!(settings.image_model.as_deref(), Some("kept"), "the keys arrive");
    assert!(!legacy.exists(), "the old name must not survive its own migration");
    assert_eq!(std::fs::read(&current).unwrap(), kept, "the keys arrive byte-identical");

    std::fs::write(&current, br#"{"image_model":"newer"}"#).unwrap();
    let (again, _) = load_local_settings_from();
    assert_eq!(
        again.image_model.as_deref(),
        Some("newer"),
        "later reads come from the current name, not a second door to the old one"
    );
}
