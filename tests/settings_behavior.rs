//! Public behavior of the delivery root and the settings file.

use std::path::PathBuf;

use autoshade::config::{
    DEFAULT_DELIVERY_ROOT, LocalSettings, delivery_root, invalidate_delivery_root,
    save_local_settings,
};

mod support;

#[test]
fn the_delivery_root_defaults_to_out_and_a_settings_file_outranks_the_environment() {
    let tree = support::TempTree::new("delivery-root");
    let mut env = support::ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    env.remove("AUTOSHADE_OUT_DIR");

    invalidate_delivery_root();
    assert_eq!(DEFAULT_DELIVERY_ROOT, "out");
    assert_eq!(delivery_root(), PathBuf::from("out"), "nothing set anywhere means out");

    env.set("AUTOSHADE_OUT_DIR", "deliver");
    invalidate_delivery_root();
    assert_eq!(delivery_root(), PathBuf::from("deliver"), "the environment decides when the file is silent");

    save_local_settings(&LocalSettings { out_dir: Some("from-file".into()), ..Default::default() })
        .expect("the trusted settings file is writable");
    invalidate_delivery_root();
    assert_eq!(
        delivery_root(),
        PathBuf::from("from-file"),
        "the settings file wins over the environment"
    );

    save_local_settings(&LocalSettings { out_dir: Some(String::new()), ..Default::default() })
        .expect("the trusted settings file is writable");
    invalidate_delivery_root();
    assert_eq!(
        delivery_root(),
        PathBuf::from("out"),
        "an explicitly blank field is the default and silences the environment"
    );

    save_local_settings(&LocalSettings { out_dir: Some("  deliver ".into()), ..Default::default() })
        .expect("the trusted settings file is writable");
    invalidate_delivery_root();
    assert_eq!(
        delivery_root(),
        PathBuf::from("deliver"),
        "surrounding whitespace from a paste is not part of a folder name"
    );

    let (settings, origin) = autoshade::config::load_local_settings_from();
    assert_eq!(settings.out_dir.as_deref(), Some("  deliver "));
    assert_eq!(origin, autoshade::config::SettingsOrigin::Central);
}

#[test]
fn a_key_that_cannot_ride_a_header_never_reaches_the_config() {
    let tree = support::TempTree::new("header-key");
    let mut env = support::ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());

    env.set("OPENAI_API_KEY", "  sk-good-key\n");
    assert_eq!(
        autoshade::config::Config::load().openai_api_key.as_deref(),
        Some("sk-good-key"),
        "surrounding whitespace is the common paste artefact: trim it, do not refuse it"
    );

    for bad in ["sk-with space", "sk-with\nnewline", "sk-with\ttab", "sk-caf\u{e9}"] {
        env.set("OPENAI_API_KEY", bad);
        assert_eq!(
            autoshade::config::Config::load().openai_api_key,
            None,
            "{bad:?} would have been quoted back inside a transport error"
        );
    }

    env.set("OPENAI_API_KEY", "   ");
    assert_eq!(autoshade::config::Config::load().openai_api_key, None, "blank is unset");
}

#[test]
fn a_pre_rename_variable_spelling_no_longer_answers() {
    let tree = support::TempTree::new("retired-prefix");
    let mut env = support::ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    env.remove("AUTOSHADE_OPENAI_MODEL");

    let baseline = autoshade::config::Config::load().openai_model;
    env.set("AUTOSHOP_OPENAI_MODEL", "retired-model");
    assert_eq!(
        autoshade::config::Config::load().openai_model,
        baseline,
        "the pre-rename spelling must not answer"
    );

    env.set("AUTOSHADE_OPENAI_MODEL", "current-model");
    assert_eq!(
        autoshade::config::Config::load().openai_model,
        "current-model",
        "the current spelling keeps answering"
    );
}

#[test]
fn the_weight_cache_is_named_on_the_argv_only_when_it_is_not_the_sidecars_own_default() {
    let tree = support::TempTree::new("weights-argv");
    let mut env = support::ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    env.remove("AUTOSHADE_WEIGHTS_DIR");

    let mut cfg = autoshade::config::Config::load();
    let own_default = std::path::Path::new(&cfg.denoise_script)
        .parent()
        .map(|d| d.join("weights").to_string_lossy().into_owned())
        .unwrap_or_default();
    cfg.weights_dir = own_default;
    assert!(
        cfg.weights_args().is_empty(),
        "restating the sidecar's own default would change every existing install's argv"
    );

    cfg.weights_dir = "/elsewhere/weights".into();
    let args = cfg.weights_args();
    assert_eq!(args.len(), 2);
    assert_eq!(args[0], std::ffi::OsString::from("--cache"));
    assert_eq!(args[1], std::ffi::OsString::from("/elsewhere/weights"));
}
