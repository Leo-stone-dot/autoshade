use std::path::{Path, PathBuf};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use autoshade::config::{
    LocalSettings, load_local_settings, local_settings_path, save_local_settings,
    update_local_settings,
};
use autoshade::render::{LensBlur, PixelLayer};
use autoshade::recipe::{EditRecipe, LocalAdjustment, MaskGeometry};
use autoshade::store::{
    ActiveWrite, CommitMember, DevelopCommit, EditStateKind, VariantEntry, VariantsRead,
    VariantsRecord, VersionMetaEntry, DevelopLockMode, LrSidecar, MAX_STORE_JSON,
    MAX_STORE_NAME, OwnedRaster, VERSION_ORIGIN_USER,
    backup_saved_develop, claim_version, clear_develop, clear_pixel_source, clear_variants,
    commit_develop, delete_version, detach_rasters, develop_dir, develop_revision,
    export_xmp_beside, has_develop, has_develop_or_sidecar, has_pixel_source,
    lightroom_sidecar, list_edits, list_versions, mask_family, migrate_legacy,
    migrate_legacy_from_many, photo_key, pixel_source_path,
    read_develop_snapshot, read_pixel_source, read_variants_checked, recipe_revision,
    recorded_pixel_source,
    pixel_source_record_bytes, recipe_target, record_version_meta, recover_orphan_baks,
    relativize_mask_paths,
    render_source_checked,
    resolve_mask_paths, saved_quarter_turns, set_version_name, snapshot_rasters,
    variants_member, variants_path, variants_record_bytes, version_target, volume_folds_case,
    with_develop_lock, with_settings_lock, write_pixel_source, write_variants, xmp_target,
};
use autoshade::pipeline::{ProjectionOutcome, commit_analyzed_develop};

mod support;

/// Store integration tests must isolate the process-wide `AUTOSHADE_DATA_DIR`.
/// `ScopedEnv` serializes the override inside this test binary and restores the
/// previous values on drop.
struct TempStore {
    tree: support::TempTree,
    env: support::ScopedEnv,
}

impl TempStore {
    fn new(tag: &str) -> Self {
        let tree = support::TempTree::new(tag);
        let mut env = support::ScopedEnv::new();
        env.set("AUTOSHADE_DATA_DIR", tree.path());
        Self { tree, env }
    }

    fn with_legacy(tag: &str) -> (Self, PathBuf) {
        let mut store = Self::new(tag);
        let legacy = store.tree.path().join("legacy-out");
        std::fs::create_dir_all(&legacy).expect("legacy out is creatable");
        store.env.set("AUTOSHADE_LEGACY_OUT", &legacy);
        (store, legacy)
    }

    fn root(&self) -> &Path {
        self.tree.path()
    }
}

fn photo(root: &Path, name: &str) -> PathBuf {
    let path = root.join(name);
    std::fs::write(&path, b"synthetic photo").expect("synthetic photo is writable");
    path
}

fn fnv1a64_reference(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn directory_alias(link: &Path, target: &Path) {
    #[cfg(unix)]
    let created = std::os::unix::fs::symlink(target, link).is_ok();
    #[cfg(windows)]
    let created = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .is_ok_and(|output| output.status.success());

    assert!(
        created,
        "directory alias fixture could not be built: {} -> {}",
        link.display(),
        target.display()
    );
}

fn valid_recipe() -> EditRecipe {
    EditRecipe {
        exposure_ev: 0.5,
        ..EditRecipe::default()
    }
}

#[test]
fn photo_keys_follow_the_volume_when_two_case_spellings_name_one_object() {
    let store = TempStore::new("photo-key-case");
    let upper = photo(store.root(), "CasePhoto.ARW");
    let lower = store.root().join("cASEpHOTO.arw");
    let same_object = std::fs::metadata(&lower).is_ok();

    assert_eq!(photo_key(&upper) == photo_key(&lower), same_object);
}

#[test]
fn photo_key_suffixes_keep_the_published_fnv1a_identity() {
    let store = TempStore::new("photo-key-fnv");
    for name in ["a.arw", "foobar.dng", "相片.nef"] {
        let path = photo(store.root(), name);
        let identity = std::fs::canonicalize(&path).unwrap();
        let mut spelling = identity.to_string_lossy().into_owned();
        if cfg!(windows) {
            spelling = spelling.to_lowercase();
        }
        let expected = format!("{:016x}", fnv1a64_reference(spelling.as_bytes()));
        let key = photo_key(&path);

        assert_eq!(key.rsplit_once('-').unwrap().1, expected);
    }
}

#[cfg(windows)]
#[test]
fn a_windows_photo_key_folds_only_ascii_letters_in_a_non_ascii_stem() {
    let store = TempStore::new("photo-key-unicode");
    let photo = photo(store.root(), "\u{130}MG_001.ARW");
    let key = photo_key(&photo);
    let stem = key.rsplit_once('-').unwrap().0;

    assert_eq!(stem, "\u{130}mg_001");
    assert_eq!(stem.chars().count(), "\u{130}MG_001".chars().count());
}

#[cfg(windows)]
#[test]
fn a_windows_photo_key_unifies_trailing_dot_case_and_dotdot_aliases() {
    let store = TempStore::new("photo-key-aliases");
    let photo = photo(store.root(), "DSC001.NEF");
    let plain = photo_key(&photo);

    assert_eq!(photo_key(&store.root().join("dsc001.nef")), plain);
    assert_eq!(photo_key(&store.root().join("DSC001.NEF.")), plain);
    assert_eq!(
        photo_key(&store.root().join("sub").join("..").join("DSC001.NEF")),
        plain
    );
    assert_ne!(photo_key(&store.root().join("DSC002.NEF")), plain);
}

#[test]
fn volume_case_detection_matches_the_filesystem_and_a_missing_leaf() {
    let store = TempStore::new("volume-case");
    let path = photo(store.root(), "Ab.txt");
    let flipped = store.root().join("aB.txt");
    let truth = std::fs::metadata(&flipped).is_ok();

    assert_eq!(volume_folds_case(&path), truth);
    assert_eq!(
        volume_folds_case(&store.root().join("not-written-yet.json")),
        truth
    );
}

#[test]
fn an_unprobeable_empty_directory_uses_the_platform_case_default() {
    let store = TempStore::new("volume-case-empty");
    let empty = store.root().join("empty");
    std::fs::create_dir(&empty).unwrap();

    assert_eq!(
        volume_folds_case(&empty.join("photo.arw")),
        cfg!(windows) || cfg!(target_os = "macos")
    );
}

#[test]
fn two_case_spellings_fold_only_when_they_cannot_be_separate_files() {
    let store = TempStore::new("volume-case-object");
    let first = photo(store.root(), "Cd.txt");
    let second = store.root().join("cD.txt");
    let created_second = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&second)
        .is_ok();

    assert_eq!(volume_folds_case(&first), !created_second);
}

#[test]
fn a_directory_alias_and_its_target_share_one_photo_key_and_develop() {
    let store = TempStore::new("directory-alias-key");
    let target = store.root().join("real");
    std::fs::create_dir(&target).unwrap();
    let alias = store.root().join("alias");
    directory_alias(&alias, &target);
    let canonical = photo(&target, "aliased.arw");
    let through_alias = alias.join("aliased.arw");

    assert_eq!(photo_key(&through_alias), photo_key(&canonical));
    assert_eq!(develop_dir(&through_alias), develop_dir(&canonical));
}

#[test]
fn very_long_source_names_keep_bounded_distinct_store_keys() {
    let store = TempStore::new("long-photo-key");
    let shared = "相片".repeat(180);
    let first = store.root().join(format!("{shared}a.ARW"));
    let second = store.root().join(format!("{shared}b.ARW"));

    let first_key = photo_key(&first);
    let second_key = photo_key(&second);

    assert!(first_key.len() <= 240);
    assert!(first_key.encode_utf16().count() <= 240);
    assert_ne!(first_key, second_key);
    assert_eq!(first_key.rsplit_once('-').unwrap().1.len(), 16);
}

#[test]
fn mask_raster_paths_round_trip_relative_to_the_develop_directory() {
    let store = TempStore::new("mask-path-roundtrip");
    let raw = photo(store.root(), "mask-paths.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let raster = develop.join("mask-sky.png");
    std::fs::write(&raster, b"mask").unwrap();
    let mut recipe = EditRecipe {
        masks: vec![
            LocalAdjustment {
                mask: MaskGeometry::Bitmap {
                    path: "mask-sky.png".to_string(),
                },
                ..LocalAdjustment::default()
            },
            LocalAdjustment {
                mask: MaskGeometry::Bitmap {
                    path: "legacy/missing.png".to_string(),
                },
                ..LocalAdjustment::default()
            },
        ],
        ..EditRecipe::default()
    };

    resolve_mask_paths(&mut recipe, &develop);
    let MaskGeometry::Bitmap { path: resolved } = &recipe.masks[0].mask else {
        panic!("the first raster remains a bitmap")
    };
    let MaskGeometry::Bitmap { path: missing } = &recipe.masks[1].mask else {
        panic!("the second raster remains a bitmap")
    };
    assert_eq!(Path::new(resolved), raster);
    assert_eq!(missing, "legacy/missing.png");

    relativize_mask_paths(&mut recipe, &develop);
    let MaskGeometry::Bitmap { path } = &recipe.masks[0].mask else {
        panic!("the round-tripped raster remains a bitmap")
    };
    assert_eq!(path, "mask-sky.png");
}

#[test]
fn unsafe_raster_references_are_disabled_across_every_recipe_raster_kind() {
    let store = TempStore::new("unsafe-raster-paths");
    let raw = photo(store.root(), "unsafe-paths.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let mut recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap {
                path: r"\\nas\share\mask.png".to_string(),
            },
            ..LocalAdjustment::default()
        }],
        lens_blur: Some(LensBlur {
            depth_map: "//nas/share/depth.png".to_string(),
            protect: Some(r"\\.\COM1".to_string()),
            ..LensBlur::default()
        }),
        pixel_layers: vec![PixelLayer {
            path: "../../outside.png".to_string(),
            ..PixelLayer::default()
        }],
        ..EditRecipe::default()
    };

    resolve_mask_paths(&mut recipe, &develop);
    let sentinel = develop.join(".invalid-mask-reference");
    let MaskGeometry::Bitmap { path: mask } = &recipe.masks[0].mask else {
        panic!("the mask remains a bitmap")
    };
    let blur = recipe.lens_blur.as_ref().unwrap();

    assert_eq!(Path::new(mask), sentinel);
    assert_eq!(Path::new(&blur.depth_map), sentinel);
    assert_eq!(Path::new(blur.protect.as_deref().unwrap()), sentinel);
    assert_eq!(Path::new(&recipe.pixel_layers[0].path), sentinel);
}

#[test]
fn a_verbatim_local_path_is_kept_only_on_windows() {
    let store = TempStore::new("verbatim-local-path");
    let raw = photo(store.root(), "verbatim-path.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let verbatim = r"\\?\C:\photos\mask.png";
    let mut recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap {
                path: verbatim.to_string(),
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };

    resolve_mask_paths(&mut recipe, &develop);
    let MaskGeometry::Bitmap { path } = &recipe.masks[0].mask else {
        panic!("the mask remains a bitmap")
    };

    if cfg!(windows) {
        assert_eq!(path, verbatim);
    } else {
        assert_eq!(Path::new(path), develop.join(".invalid-mask-reference"));
    }
}

#[test]
fn depth_protect_and_layer_paths_round_trip_with_the_store() {
    let store = TempStore::new("additional-raster-roundtrip");
    let raw = photo(store.root(), "additional-rasters.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let depth = develop.join("depth.png");
    let protect = develop.join("protect.png");
    let layer = develop.join("layer.png");
    for path in [&depth, &protect, &layer] {
        std::fs::write(path, b"raster").unwrap();
    }
    let mut recipe = EditRecipe {
        lens_blur: Some(LensBlur {
            depth_map: depth.to_string_lossy().into_owned(),
            protect: Some(protect.to_string_lossy().into_owned()),
            ..LensBlur::default()
        }),
        pixel_layers: vec![PixelLayer {
            path: layer.to_string_lossy().into_owned(),
            ..PixelLayer::default()
        }],
        ..EditRecipe::default()
    };

    relativize_mask_paths(&mut recipe, &develop);
    let blur = recipe.lens_blur.as_ref().unwrap();
    assert_eq!(blur.depth_map, "depth.png");
    assert_eq!(blur.protect.as_deref(), Some("protect.png"));
    assert_eq!(recipe.pixel_layers[0].path, "layer.png");

    resolve_mask_paths(&mut recipe, &develop);
    let blur = recipe.lens_blur.as_ref().unwrap();
    assert_eq!(Path::new(&blur.depth_map), depth);
    assert_eq!(Path::new(blur.protect.as_deref().unwrap()), protect);
    assert_eq!(Path::new(&recipe.pixel_layers[0].path), layer);
}

#[test]
fn a_version_snapshot_freezes_depth_protect_and_layer_rasters() {
    let store = TempStore::new("additional-raster-snapshot");
    let raw = photo(store.root(), "snapshot-rasters.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    for (name, bytes) in [
        ("depth.png", b"depth".as_slice()),
        ("protect.png", b"protect".as_slice()),
        ("layer.png", b"layer".as_slice()),
    ] {
        std::fs::write(develop.join(name), bytes).unwrap();
    }
    let mut recipe = EditRecipe {
        lens_blur: Some(LensBlur {
            depth_map: "depth.png".to_string(),
            protect: Some("protect.png".to_string()),
            ..LensBlur::default()
        }),
        pixel_layers: vec![PixelLayer {
            path: "layer.png".to_string(),
            ..PixelLayer::default()
        }],
        ..EditRecipe::default()
    };

    snapshot_rasters(&mut recipe, &develop, 7).unwrap();
    for name in ["depth.png", "protect.png", "layer.png"] {
        std::fs::write(develop.join(name), b"new").unwrap();
    }
    resolve_mask_paths(&mut recipe, &develop);
    let blur = recipe.lens_blur.as_ref().unwrap();

    assert_eq!(std::fs::read(&blur.depth_map).unwrap(), b"depth");
    assert_eq!(
        std::fs::read(blur.protect.as_deref().unwrap()).unwrap(),
        b"protect"
    );
    assert_eq!(
        std::fs::read(&recipe.pixel_layers[0].path).unwrap(),
        b"layer"
    );
}

#[test]
fn raster_families_ignore_claim_and_version_counters_only() {
    assert_eq!(mask_family("mask-sky.png"), "mask-sky");
    assert_eq!(mask_family("mask-sky-3.png"), "mask-sky");
    assert_eq!(mask_family("v3.mask-sky-2.png"), "mask-sky");
    assert_eq!(mask_family("mask-sky"), "mask-sky");
    assert_eq!(mask_family("mask-sky-3x.png"), "mask-sky-3x");
}

#[test]
fn claiming_a_raster_for_a_corpus_photo_owns_only_a_store_path() {
    let mut store = TempStore::new("owned-raster-corpus");
    let corpus = store.root().join("calibration-corpus");
    std::fs::create_dir(&corpus).unwrap();
    let photo = photo(&corpus, "source.png");
    store.env.set("AUTOSHADE_FIT_CALIBRATION_DIR", &corpus);

    let raster = OwnedRaster::claim(&photo, "mask-zone-sky").unwrap();

    assert!(raster.path().exists());
    assert!(!raster.path().starts_with(&corpus));
}

#[test]
fn an_orphan_recipe_backup_is_restored_when_the_live_file_is_missing() {
    let store = TempStore::new("orphan-recipe");
    let raw = photo(store.root(), "orphan.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    let recipe = serde_json::to_vec_pretty(&valid_recipe()).unwrap();
    std::fs::write(dev.join("recipe.json.bak"), &recipe).unwrap();

    recover_orphan_baks(&raw).unwrap();

    assert_eq!(std::fs::read(recipe_target(&raw)).unwrap(), recipe);
    assert!(!dev.join("recipe.json.bak").exists());
}

#[test]
fn a_zero_byte_live_claim_yields_to_the_surviving_recipe() {
    let store = TempStore::new("zero-byte-live-claim");
    let raw = photo(store.root(), "zero-byte-claim.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let survivor = br#"{"exposure_ev":0.75}"#;
    std::fs::write(develop.join("recipe.json.bak"), survivor).unwrap();
    std::fs::write(recipe_target(&raw), b"").unwrap();

    recover_orphan_baks(&raw).unwrap();

    assert_eq!(std::fs::read(recipe_target(&raw)).unwrap(), survivor);
    assert_eq!(
        read_develop_snapshot(&raw)
            .unwrap()
            .recipe
            .unwrap()
            .0
            .as_bytes(),
        survivor
    );
}

#[test]
#[allow(clippy::disallowed_methods)] // this test exercises the kernel lock across threads
fn a_nowait_develop_lock_refuses_while_another_thread_holds_it() {
    let store = TempStore::new("develop-lock-contention");
    let raw = photo(store.root(), "lock.dng");
    let held_raw = raw.clone();
    let (held_tx, held_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let holder = thread::spawn(move || {
        with_develop_lock(&held_raw, DevelopLockMode::Wait, || {
            held_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok::<_, std::io::Error>(())
        })
        .unwrap();
    });
    held_rx.recv_timeout(Duration::from_secs(5)).unwrap();

    let attempt = thread::spawn(move || {
        with_develop_lock(&raw, DevelopLockMode::NoWait, || Ok::<_, std::io::Error>(()))
    });
    let result = attempt
        .join()
        .expect("the NoWait lock attempt returns without panicking");
    assert!(matches!(result, Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));

    release_tx.send(()).unwrap();
    holder.join().unwrap();
}

#[ignore = "worker spawned by a_develop_lock_serializes_across_processes"]
#[test]
fn lock_worker_holds_the_develop_lock_until_released() {
    let Ok(raw) = std::env::var("AUTOSHADE_LOCK_RAW") else {
        return;
    };
    let raw = PathBuf::from(raw);
    with_develop_lock(&raw, DevelopLockMode::Wait, || {
        println!("LOCKED");
        std::io::stdout().flush().unwrap();
        let stdin = std::io::stdin();
        let mut stdin = stdin.lock();
        let mut release = String::new();
        stdin.read_line(&mut release).unwrap();
        Ok::<_, std::io::Error>(())
    })
    .unwrap();
}

#[test]
#[allow(clippy::disallowed_methods)] // the subprocess reader must keep draining stdout
fn a_develop_lock_serializes_across_processes() {
    let store = TempStore::new("develop-lock-process");
    let raw = photo(store.root(), "process-lock.dng");
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "lock_worker_holds_the_develop_lock_until_released",
            "--nocapture",
        ])
        .env("AUTOSHADE_DATA_DIR", store.root())
        .env("AUTOSHADE_LOCK_RAW", &raw)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let (locked_tx, locked_rx) = mpsc::channel();
    let reader = thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            if line.is_ok_and(|line| line == "LOCKED") {
                let _ = locked_tx.send(());
            }
        }
    });
    let locked = locked_rx.recv_timeout(Duration::from_secs(5)).is_ok();
    let result = with_develop_lock(&raw, DevelopLockMode::NoWait, || Ok::<_, std::io::Error>(()));
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(b"release\n");
    }
    let status = child.wait().unwrap();
    reader.join().unwrap();

    assert!(locked);
    assert!(matches!(result, Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
    assert!(status.success());
    assert!(with_develop_lock(&raw, DevelopLockMode::Wait, || Ok::<_, std::io::Error>(())).is_ok());
}

#[test]
fn the_settings_lock_reenters_on_its_own_thread() {
    let _store = TempStore::new("settings-lock-reentrant");

    let value = with_settings_lock(DevelopLockMode::Wait, || {
        with_settings_lock(DevelopLockMode::NoWait, || Ok::<_, std::io::Error>(7))
    })
    .unwrap();

    assert_eq!(value, 7);
}

#[test]
#[allow(clippy::disallowed_methods)] // this test exercises the kernel lock across threads
fn the_settings_lock_refuses_other_threads_until_the_owner_releases_it() {
    let _store = TempStore::new("settings-lock-contention");
    let (held_tx, held_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let holder = thread::spawn(move || {
        with_settings_lock(DevelopLockMode::Wait, || {
            held_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok::<_, std::io::Error>(())
        })
        .unwrap();
    });
    held_rx.recv_timeout(Duration::from_secs(5)).unwrap();

    let busy =
        thread::spawn(move || with_settings_lock(DevelopLockMode::NoWait, || Ok::<_, std::io::Error>(())))
            .join()
            .unwrap();
    assert!(matches!(busy, Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));

    release_tx.send(()).unwrap();
    holder.join().unwrap();
    assert!(
        with_settings_lock(DevelopLockMode::NoWait, || Ok::<_, std::io::Error>(())).is_ok(),
        "dropping the owner must release the settings lock"
    );
}

#[test]
fn a_live_recipe_is_not_replaced_by_an_orphan_backup() {
    let store = TempStore::new("orphan-recipe-live-wins");
    let raw = photo(store.root(), "live-wins.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    std::fs::write(recipe_target(&raw), b"live recipe").unwrap();
    std::fs::write(dev.join("recipe.json.bak"), b"older backup").unwrap();

    recover_orphan_baks(&raw).unwrap();

    assert_eq!(std::fs::read(recipe_target(&raw)).unwrap(), b"live recipe");
    assert_eq!(std::fs::read(dev.join("recipe.json.bak")).unwrap(), b"older backup");
}

#[test]
fn the_newest_lightroom_sidecar_intent_wins_over_the_store() {
    use std::time::{Duration as StdDuration, SystemTime};

    let store = TempStore::new("lightroom-newest-intent");
    let raw = photo(store.root(), "intent.arw");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    std::fs::write(
        recipe_target(&raw),
        serde_json::to_vec(&EditRecipe::default()).unwrap(),
    )
    .unwrap();
    let sidecar = raw.with_extension("xmp");
    let lightroom = autoshade::xmp::recipe_to_xmp(&EditRecipe {
        contrast: 30.0,
        ..EditRecipe::default()
    });
    std::fs::write(&sidecar, &lightroom).unwrap();
    let now = SystemTime::now();
    std::fs::OpenOptions::new()
        .write(true)
        .open(recipe_target(&raw))
        .unwrap()
        .set_modified(now)
        .unwrap();

    std::fs::OpenOptions::new()
        .write(true)
        .open(&sidecar)
        .unwrap()
        .set_modified(now - StdDuration::from_secs(7200))
        .unwrap();
    assert!(matches!(
        lightroom_sidecar(&raw),
        LrSidecar::OlderThanStore
    ));

    std::fs::OpenOptions::new()
        .write(true)
        .open(&sidecar)
        .unwrap()
        .set_modified(now + StdDuration::from_secs(7200))
        .unwrap();
    assert!(
        matches!(lightroom_sidecar(&raw), LrSidecar::NewerThanStore(text) if text == lightroom)
    );
}

#[test]
fn orphan_pixel_and_variant_backups_are_restored_together() {
    let store = TempStore::new("orphan-sidecars");
    let raw = photo(store.root(), "orphan-sidecars.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    let pixels = br#"{"origin":"master.png","kind":"inplace"}"#;
    let variants = br#"{"v":1,"active_kind":"original","active_pos":0,"others":[]}"#;
    std::fs::write(dev.join("pixels.json.bak"), pixels).unwrap();
    std::fs::write(dev.join("variants.json.bak"), variants).unwrap();

    recover_orphan_baks(&raw).unwrap();

    assert_eq!(std::fs::read(pixel_source_path(&raw)).unwrap(), pixels);
    assert_eq!(std::fs::read(variants_path(&raw)).unwrap(), variants);
    assert!(!dev.join("pixels.json.bak").exists());
    assert!(!dev.join("variants.json.bak").exists());
}

#[test]
fn a_programmatic_backup_preserves_the_previous_recipe_as_a_version() {
    let store = TempStore::new("backup-recipe");
    let raw = photo(store.root(), "backup.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    let previous = serde_json::to_vec_pretty(&EditRecipe::default()).unwrap();
    std::fs::write(recipe_target(&raw), &previous).unwrap();

    let version = backup_saved_develop(
        &raw,
        Some(&EditRecipe {
            exposure_ev: 1.0,
            ..EditRecipe::default()
        }),
    )
    .unwrap();

    assert_eq!(version, Some(1));
    assert_eq!(std::fs::read(version_target(&raw, 1)).unwrap(), previous);
}

#[test]
fn a_backup_that_cannot_freeze_a_raster_leaves_the_live_recipe_untouched() {
    let store = TempStore::new("backup-raster-failure");
    let raw = photo(store.root(), "backup-failure.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    // A directory at the raster name is an existing but uncopyable source;
    // the backup must refuse rather than claim a faithful version exists.
    std::fs::create_dir(dev.join("mask.png")).unwrap();
    let previous = serde_json::to_vec_pretty(&EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap {
                path: "mask.png".to_string(),
            },
            ..Default::default()
        }],
        ..Default::default()
    })
    .unwrap();
    std::fs::write(recipe_target(&raw), &previous).unwrap();

    let result = backup_saved_develop(
        &raw,
        Some(&EditRecipe {
            exposure_ev: 1.0,
            ..EditRecipe::default()
        }),
    );

    assert!(result.is_err());
    assert_eq!(std::fs::read(recipe_target(&raw)).unwrap(), previous);
    assert!(!version_target(&raw, 1).exists());
}

#[test]
fn a_newer_lightroom_sidecar_is_backed_up_after_the_store_recipe() {
    use std::time::{Duration as StdDuration, SystemTime};

    let store = TempStore::new("backup-newer-lightroom");
    let raw = photo(store.root(), "backup-lightroom.arw");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let stored = EditRecipe {
        exposure_ev: 0.5,
        ..EditRecipe::default()
    };
    std::fs::write(
        recipe_target(&raw),
        serde_json::to_vec_pretty(&stored).unwrap(),
    )
    .unwrap();
    let sidecar = raw.with_extension("xmp");
    let sidecar_bytes = autoshade::xmp::recipe_to_xmp(&EditRecipe {
        contrast: 33.0,
        ..EditRecipe::default()
    });
    std::fs::write(&sidecar, &sidecar_bytes).unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&sidecar)
        .unwrap()
        .set_modified(SystemTime::now() + StdDuration::from_secs(3600))
        .unwrap();

    let version = backup_saved_develop(
        &raw,
        Some(&EditRecipe {
            exposure_ev: 1.5,
            ..EditRecipe::default()
        }),
    )
    .unwrap();
    let first: EditRecipe =
        serde_json::from_slice(&std::fs::read(version_target(&raw, 1)).unwrap()).unwrap();

    assert_eq!(version, Some(2));
    assert_eq!(list_versions(&raw), vec![1, 2]);
    assert_eq!(first.exposure_ev, 0.5);
    assert_eq!(std::fs::read(sidecar).unwrap(), sidecar_bytes.as_bytes());
}

#[test]
fn repeating_a_backup_of_the_same_store_and_lightroom_intents_adds_no_version() {
    use std::time::{Duration as StdDuration, SystemTime};

    let store = TempStore::new("backup-lightroom-dedup");
    let raw = photo(store.root(), "backup-dedup.arw");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let incoming = EditRecipe {
        exposure_ev: 1.5,
        ..EditRecipe::default()
    };
    std::fs::write(
        recipe_target(&raw),
        serde_json::to_vec_pretty(&valid_recipe()).unwrap(),
    )
    .unwrap();
    let sidecar = raw.with_extension("xmp");
    std::fs::write(
        &sidecar,
        autoshade::xmp::recipe_to_xmp(&EditRecipe {
            contrast: 33.0,
            ..EditRecipe::default()
        }),
    )
    .unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&sidecar)
        .unwrap()
        .set_modified(SystemTime::now() + StdDuration::from_secs(3600))
        .unwrap();
    assert_eq!(
        backup_saved_develop(&raw, Some(&incoming)).unwrap(),
        Some(2)
    );
    std::fs::write(
        recipe_target(&raw),
        serde_json::to_vec_pretty(&incoming).unwrap(),
    )
    .unwrap();
    let before = list_versions(&raw);

    assert_eq!(backup_saved_develop(&raw, Some(&incoming)).unwrap(), None);
    assert_eq!(list_versions(&raw), before);
}

#[test]
fn a_sidecar_only_non_neutral_develop_is_backed_up() {
    let store = TempStore::new("backup-sidecar-only");
    let raw = photo(store.root(), "sidecar-only.arw");
    let sidecar = raw.with_extension("xmp");
    let bytes = autoshade::xmp::recipe_to_xmp(&EditRecipe {
        contrast: 12.0,
        ..EditRecipe::default()
    });
    std::fs::write(&sidecar, &bytes).unwrap();

    let version = backup_saved_develop(&raw, None).unwrap();

    assert_eq!(version, Some(1));
    assert_eq!(list_versions(&raw), vec![1]);
    assert_eq!(std::fs::read(sidecar).unwrap(), bytes.as_bytes());
}

#[test]
fn a_neutral_sidecar_only_photo_creates_no_backup() {
    let store = TempStore::new("backup-neutral-sidecar");
    let raw = photo(store.root(), "neutral-sidecar.arw");
    std::fs::write(raw.with_extension("xmp"), b"<x:xmpmeta/>").unwrap();

    assert_eq!(backup_saved_develop(&raw, None).unwrap(), None);
    assert!(list_versions(&raw).is_empty());
}

#[test]
fn a_snapshot_freezes_rasters_without_moving_the_working_develop() {
    let store = TempStore::new("backup-freezes-raster");
    let raw = photo(store.root(), "freeze-raster.arw");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let live_raster = develop.join("mask-zone-sky.png");
    std::fs::write(&live_raster, b"old raster").unwrap();
    let recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap {
                path: "mask-zone-sky.png".to_string(),
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let live_recipe = serde_json::to_vec_pretty(&recipe).unwrap();
    std::fs::write(recipe_target(&raw), &live_recipe).unwrap();

    assert_eq!(backup_saved_develop(&raw, None).unwrap(), Some(1));
    assert_eq!(std::fs::read(recipe_target(&raw)).unwrap(), live_recipe);
    let mut snapshot: EditRecipe =
        serde_json::from_slice(&std::fs::read(version_target(&raw, 1)).unwrap()).unwrap();
    resolve_mask_paths(&mut snapshot, &develop);
    let MaskGeometry::Bitmap { path } = &snapshot.masks[0].mask else {
        panic!("the frozen mask remains a bitmap")
    };
    let frozen_raster = PathBuf::from(path);

    std::fs::write(&live_raster, b"new raster").unwrap();

    assert_eq!(std::fs::read(&frozen_raster).unwrap(), b"old raster");
    assert_eq!(list_versions(&raw), vec![1]);
    delete_version(&raw, 1).unwrap();
    assert!(!version_target(&raw, 1).exists());
    assert!(!frozen_raster.exists());
    assert_eq!(std::fs::read(live_raster).unwrap(), b"new raster");
}

#[test]
fn backing_up_an_identical_raster_recipe_creates_no_snapshot() {
    let store = TempStore::new("backup-identical-raster");
    let raw = photo(store.root(), "identical-raster.arw");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    std::fs::write(develop.join("mask-zone-sky.png"), b"mask").unwrap();
    let recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap {
                path: "mask-zone-sky.png".to_string(),
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    std::fs::write(
        recipe_target(&raw),
        serde_json::to_vec_pretty(&recipe).unwrap(),
    )
    .unwrap();
    let mut incoming = recipe;
    resolve_mask_paths(&mut incoming, &develop);

    assert_eq!(
        backup_saved_develop(&raw, Some(&incoming)).unwrap(),
        None
    );
    assert!(list_versions(&raw).is_empty());
}

#[test]
fn deleted_snapshot_fingerprints_distinguish_changed_rasters_and_burn_numbers() {
    let store = TempStore::new("backup-deleted-fingerprint");
    let raw = photo(store.root(), "deleted-fingerprint.arw");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let live_raster = develop.join("mask-zone-sky.png");
    std::fs::write(&live_raster, b"old raster").unwrap();
    let recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap {
                path: "mask-zone-sky.png".to_string(),
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    std::fs::write(
        recipe_target(&raw),
        serde_json::to_vec_pretty(&recipe).unwrap(),
    )
    .unwrap();
    assert_eq!(backup_saved_develop(&raw, None).unwrap(), Some(1));
    std::fs::write(&live_raster, b"new raster").unwrap();
    delete_version(&raw, 1).unwrap();

    assert_eq!(backup_saved_develop(&raw, None).unwrap(), Some(2));
    assert_eq!(list_versions(&raw), vec![2]);
    delete_version(&raw, 2).unwrap();
    assert_eq!(backup_saved_develop(&raw, None).unwrap(), None);
    assert!(list_versions(&raw).is_empty());

    let (next, _) = claim_version(&raw).unwrap();
    assert_eq!(next, 3);
}

#[test]
fn deleting_a_missing_version_returns_not_found_without_burning_its_number() {
    let store = TempStore::new("delete-missing-version");
    let raw = photo(store.root(), "missing-version.dng");

    let error = delete_version(&raw, 7).unwrap_err();

    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(list_versions(&raw).is_empty());
    let (next, _) = claim_version(&raw).unwrap();
    assert_eq!(next, 1);
}

#[test]
fn an_interrupted_version_delete_finishes_on_recovery_and_burns_the_number() {
    let store = TempStore::new("recover-version-delete");
    let raw = photo(store.root(), "recover-version.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    std::fs::write(version_target(&raw, 1), b"{}").unwrap();
    let blocked_raster = develop.join("v1.mask-sky.png");
    std::fs::create_dir(&blocked_raster).unwrap();

    assert!(delete_version(&raw, 1).is_err());
    assert!(list_versions(&raw).is_empty());
    std::fs::remove_dir(&blocked_raster).unwrap();

    recover_orphan_baks(&raw).unwrap();

    assert!(!version_target(&raw, 1).exists());
    assert!(list_versions(&raw).is_empty());
    let (next, claim) = claim_version(&raw).unwrap();
    assert_eq!(next, 2);
    assert!(claim.exists());
}

#[test]
fn a_develop_commit_publishes_recipe_pixels_and_variants_together() {
    let store = TempStore::new("commit-generation");
    let raw = photo(store.root(), "commit.dng");
    let recipe = br#"{"exposure_ev":0.25}"#.to_vec();
    let pixels = br#"{"origin":"master.png","kind":"inplace"}"#.to_vec();
    let variants = br#"{"v":1,"active_kind":"edited","active_pos":0,"others":[]}"#.to_vec();
    let xmp = b"<x:xmpmeta>generation</x:xmpmeta>".to_vec();

    commit_develop(
        &raw,
        DevelopCommit {
            recipe: Some(recipe.clone()),
            pixels: CommitMember::Write(pixels.clone()),
            variants: CommitMember::Write(variants.clone()),
            xmp: CommitMember::Write(xmp.clone()),
        },
    )
    .unwrap();

    assert_eq!(std::fs::read(recipe_target(&raw)).unwrap(), recipe);
    assert_eq!(std::fs::read(pixel_source_path(&raw)).unwrap(), pixels);
    assert_eq!(std::fs::read(variants_path(&raw)).unwrap(), variants);
    assert_eq!(std::fs::read(xmp_target(&raw)).unwrap(), xmp);
    assert!(!develop_dir(&raw).join(".commit").exists());
}

#[test]
fn a_second_commit_can_write_clear_and_keep_members_together() {
    let store = TempStore::new("commit-member-actions");
    let raw = photo(store.root(), "member-actions.dng");
    let variants = br#"{"v":1,"active_kind":"edited","active_pos":0,"others":[]}"#.to_vec();
    commit_develop(
        &raw,
        DevelopCommit {
            recipe: Some(b"gen1-recipe".to_vec()),
            pixels: CommitMember::Write(
                br#"{"origin":"master.png","kind":"inplace"}"#.to_vec(),
            ),
            variants: CommitMember::Write(variants.clone()),
            xmp: CommitMember::Write(b"gen1-xmp".to_vec()),
        },
    )
    .unwrap();

    commit_develop(
        &raw,
        DevelopCommit {
            recipe: Some(b"gen2-recipe".to_vec()),
            pixels: CommitMember::Clear,
            variants: CommitMember::Keep,
            xmp: CommitMember::Clear,
        },
    )
    .unwrap();

    assert_eq!(std::fs::read(recipe_target(&raw)).unwrap(), b"gen2-recipe");
    assert!(!pixel_source_path(&raw).exists());
    assert_eq!(std::fs::read(variants_path(&raw)).unwrap(), variants);
    assert!(!xmp_target(&raw).exists());
    assert!(!develop_dir(&raw).join(".commit").exists());
}

#[test]
fn an_unresolved_variant_refuses_the_whole_commit_before_staging() {
    let store = TempStore::new("commit-unresolved-variant");
    let raw = photo(store.root(), "unresolved-commit.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    std::fs::write(variants_path(&raw), b"not json at all").unwrap();

    let error = commit_develop(
        &raw,
        DevelopCommit {
            recipe: Some(b"new recipe".to_vec()),
            pixels: CommitMember::Keep,
            variants: CommitMember::Clear,
            xmp: CommitMember::Write(b"new xmp".to_vec()),
        },
    )
    .unwrap_err();

    assert!(error.to_string().contains("cannot be honoured"));
    assert!(!recipe_target(&raw).exists());
    assert!(!xmp_target(&raw).exists());
    assert!(!develop.join(".commit").exists());
    assert_eq!(std::fs::read(variants_path(&raw)).unwrap(), b"not json at all");
}

#[test]
fn a_commit_with_an_oversized_member_leaves_no_partial_generation() {
    let store = TempStore::new("commit-oversized-member");
    let raw = photo(store.root(), "oversized.dng");
    let oversized = vec![b'x'; MAX_STORE_JSON as usize + 1];

    let error = commit_develop(
        &raw,
        DevelopCommit {
            recipe: Some(br#"{"exposure_ev":0.25}"#.to_vec()),
            pixels: CommitMember::Write(br#"{"origin":"master.png","kind":"inplace"}"#.to_vec()),
            variants: CommitMember::Write(oversized),
            xmp: CommitMember::Keep,
        },
    )
    .unwrap_err();

    assert!(error.to_string().contains("store limit"), "error={error}");
    assert!(!recipe_target(&raw).exists());
    assert!(!pixel_source_path(&raw).exists());
    assert!(!variants_path(&raw).exists());
    assert!(!develop_dir(&raw).join(".commit").exists());
}

#[test]
fn an_oversized_saved_recipe_is_refused_before_the_open_path_parses_it() {
    let store = TempStore::new("snapshot-oversized-recipe");
    let raw = photo(store.root(), "oversized-recipe.dng");
    std::fs::create_dir_all(develop_dir(&raw)).expect("develop directory is creatable");
    std::fs::write(
        recipe_target(&raw),
        vec![b'x'; MAX_STORE_JSON as usize + 1],
    )
    .expect("oversized recipe is writable");

    let snapshot = read_develop_snapshot(&raw).expect("the open path returns a disclosed snapshot");
    assert!(
        snapshot.recipe.is_none(),
        "an oversized recipe must not reach the parser"
    );
    let error = snapshot
        .recipe_err
        .expect("the open path must disclose the refused recipe");
    assert!(error.contains("limit"), "error={error}");
}

#[test]
fn a_saved_recipe_file_stays_within_the_mask_cap() {
    let store = TempStore::new("recipe-mask-cap");
    let raw = photo(store.root(), "mask-cap.dng");
    let hostile = EditRecipe {
        masks: (0..1000)
            .map(|_| LocalAdjustment {
                exposure_ev: 1.0,
                ..LocalAdjustment::default()
            })
            .collect(),
        ..EditRecipe::default()
    };

    let out = autoshade::pipeline::write_recipe(&raw, &hostile, None, autoshade::diag::silent())
        .expect("an over-cap recipe is saved by clamping, not refused");

    let on_disk: EditRecipe = serde_json::from_str(
        &std::fs::read_to_string(&out).expect("the saved recipe is readable"),
    )
    .expect("the saved recipe parses");
    assert_eq!(on_disk.masks.len(), 64, "the file on disk stays within the cap");
    assert_eq!(
        hostile.masks.len(),
        1000,
        "the caller's in-memory recipe is not clamped underneath it"
    );
}

#[test]
fn an_oversized_variant_strip_is_unresolved_and_left_untouched() {
    let store = TempStore::new("variants-oversized-read");
    let raw = photo(store.root(), "oversized-variants.dng");
    std::fs::create_dir_all(develop_dir(&raw)).expect("develop directory is creatable");
    let record = VariantsRecord {
        v: 1,
        active_kind: "edited".to_string(),
        active_pos: 0,
        others: Vec::new(),
        active_id: None,
        active_name: None,
        extra: Default::default(),
    };
    let mut bytes = serde_json::to_vec(&record).expect("the synthetic variant strip serializes");
    bytes.resize(MAX_STORE_JSON as usize + 1, b' ');
    std::fs::write(variants_path(&raw), &bytes).expect("oversized variant strip is writable");

    assert!(
        matches!(read_variants_checked(&raw), VariantsRead::Unresolved),
        "an oversized variant strip must not be restored"
    );
    assert_eq!(
        std::fs::read(variants_path(&raw)).expect("the oversized strip remains readable"),
        bytes,
        "the refused strip must be left byte-for-byte untouched"
    );
}

#[test]
fn an_oversized_store_projection_is_disclosed_before_the_open_path_parses_it() {
    let store = TempStore::new("snapshot-oversized-xmp");
    let raw = photo(store.root(), "oversized-xmp.dng");
    std::fs::create_dir_all(develop_dir(&raw)).expect("develop directory is creatable");
    std::fs::write(xmp_target(&raw), vec![b'x'; MAX_STORE_JSON as usize + 1])
        .expect("oversized store projection is writable");

    let snapshot = read_develop_snapshot(&raw).expect("the open path returns a disclosed snapshot");
    assert!(
        snapshot.store_xmp.is_none(),
        "an oversized store projection must not reach the parser"
    );
    let error = snapshot
        .recipe_err
        .expect("the open path must disclose the refused projection");
    assert!(error.contains("limit"), "error={error}");
}

#[test]
fn an_oversized_pixel_source_is_not_adopted() {
    let store = TempStore::new("pixels-oversized-read");
    let raw = photo(store.root(), "oversized-pixels.dng");
    std::fs::create_dir_all(develop_dir(&raw)).expect("develop directory is creatable");
    let master = develop_dir(&raw).join("master.png");
    std::fs::write(&master, b"synthetic master").expect("synthetic master is writable");
    write_pixel_source(&raw, &master, false).expect("pixel source record is writable");

    let mut bytes = std::fs::read(pixel_source_path(&raw)).expect("pixel source record is readable");
    bytes.resize(MAX_STORE_JSON as usize + 1, b' ');
    std::fs::write(pixel_source_path(&raw), &bytes).expect("oversized pixel source is writable");

    assert!(
        read_pixel_source(&raw).is_none(),
        "an oversized pixel source must not be adopted"
    );
    assert_eq!(
        std::fs::read(pixel_source_path(&raw)).expect("the oversized record remains readable"),
        bytes,
        "the refused pixel source must be left byte-for-byte untouched"
    );
}

#[test]
fn an_oversized_lightroom_sidecar_is_disclosed_by_the_snapshot() {
    let store = TempStore::new("sidecar-oversized-read");
    let raw = photo(store.root(), "oversized-sidecar.dng");
    let sidecar = raw.with_extension("xmp");
    let mut bytes = autoshade::xmp::recipe_to_xmp(&EditRecipe {
        contrast: 12.0,
        ..EditRecipe::default()
    })
    .into_bytes();
    bytes.resize(16 * 1024 * 1024 + 1, b' ');
    std::fs::write(&sidecar, &bytes).expect("oversized Lightroom sidecar is writable");

    let snapshot = read_develop_snapshot(&raw).expect("the open path returns a disclosed snapshot");
    let why = snapshot
        .lr_unreadable
        .expect("the oversized Lightroom sidecar must be disclosed");
    assert!(why.contains("16 MiB"), "why={why}");
}

#[test]
fn an_oversized_version_metadata_file_is_ignored_without_failing_the_save() {
    let store = TempStore::new("version-meta-oversized");
    let raw = photo(store.root(), "oversized-version-meta.dng");
    std::fs::create_dir_all(develop_dir(&raw)).expect("develop directory is creatable");
    record_version_meta(
        &raw,
        &VersionMetaEntry {
            n: 1,
            name: Some("keep".to_string()),
            from_kind: None,
            from_id: None,
            origin: Some(VERSION_ORIGIN_USER.to_string()),
        },
    )
    .expect("version metadata is writable");
    let path = develop_dir(&raw).join(".version-meta.json");
    let mut bytes = std::fs::read(&path).expect("version metadata is readable");
    bytes.resize(MAX_STORE_JSON as usize + 1, b' ');
    std::fs::write(&path, &bytes).expect("oversized version metadata is writable");

    assert!(
        autoshade::store::read_version_meta(&raw).is_empty(),
        "oversized version metadata must degrade to no names, not be parsed"
    );
    assert_eq!(
        std::fs::read(&path).expect("the oversized metadata remains readable"),
        bytes,
        "the refused metadata must be left byte-for-byte untouched"
    );
}

#[test]
fn a_commit_that_fails_after_its_commit_point_recovers_on_the_next_touch() {
    let store = TempStore::new("commit-recovery-after-point");
    let raw = photo(store.root(), "recover-commit.dng");
    let recipe = br#"{"exposure_ev":0.25}"#.to_vec();
    let pixels = br#"{"origin":"master.png","kind":"inplace"}"#.to_vec();
    let xmp = b"projection".to_vec();
    // A directory at the live member path makes publication fail after the
    // staged generation has crossed its commit point.
    std::fs::create_dir_all(xmp_target(&raw).parent().unwrap()).unwrap();
    std::fs::create_dir(xmp_target(&raw)).unwrap();

    let result = commit_develop(
        &raw,
        DevelopCommit {
            recipe: Some(recipe.clone()),
            pixels: CommitMember::Write(pixels.clone()),
            variants: CommitMember::Keep,
            xmp: CommitMember::Write(xmp.clone()),
        },
    );

    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("save IS committed"),
        "the caller must be told that recovery, not rollback, is required"
    );

    std::fs::remove_dir(xmp_target(&raw)).unwrap();
    recover_orphan_baks(&raw).unwrap();

    assert_eq!(std::fs::read(recipe_target(&raw)).unwrap(), recipe);
    assert_eq!(std::fs::read(pixel_source_path(&raw)).unwrap(), pixels);
    assert_eq!(std::fs::read(xmp_target(&raw)).unwrap(), xmp);
    commit_develop(
        &raw,
        DevelopCommit {
            recipe: Some(br#"{"exposure_ev":0.5}"#.to_vec()),
            pixels: CommitMember::Keep,
            variants: CommitMember::Keep,
            xmp: CommitMember::Keep,
        },
    )
    .unwrap();
}

#[test]
fn an_unresolved_variant_record_is_not_overwritten_by_a_save() {
    let store = TempStore::new("unresolved-variants");
    let raw = photo(store.root(), "unresolved.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    let original = br#"{"v":99,"active_kind":"original","active_pos":0,"others":[]}"#;
    std::fs::write(variants_path(&raw), original).unwrap();

    let result = write_variants(
        &raw,
        &VariantsRecord {
            v: 1,
            active_kind: "original".to_string(),
            active_pos: 0,
            others: Vec::new(),
            active_id: None,
            active_name: None,
            extra: serde_json::Map::new(),
        },
    );

    assert!(result.is_err());
    assert_eq!(std::fs::read(variants_path(&raw)).unwrap(), original);
    assert!(matches!(read_variants_checked(&raw), VariantsRead::Unresolved));
}

#[test]
fn an_unresolved_variant_record_refuses_clear_until_the_record_is_removed() {
    let store = TempStore::new("unresolved-variant-clear");
    let raw = photo(store.root(), "unresolved-clear.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let original = b"not a variants record";
    std::fs::write(variants_path(&raw), original).unwrap();

    assert!(matches!(
        read_variants_checked(&raw),
        VariantsRead::Unresolved
    ));
    assert!(clear_variants(&raw).is_err());
    assert_eq!(std::fs::read(variants_path(&raw)).unwrap(), original);

    std::fs::remove_file(variants_path(&raw)).unwrap();
    clear_variants(&raw).unwrap();
    assert!(matches!(
        read_variants_checked(&raw),
        VariantsRead::Absent
    ));
}

#[test]
fn a_variant_origin_outside_the_develop_directory_is_unresolved() {
    let store = TempStore::new("variant-origin-escape");
    let raw = photo(store.root(), "escape.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    let mut document = serde_json::json!({
        "v": 1,
        "active_kind": "original",
        "active_pos": 0,
        "others": [{
            "kind": "original",
            "recipe": serde_json::to_value(EditRecipe::default()).unwrap(),
            "origin": "../outside.png"
        }]
    });
    document["future_record"] = serde_json::json!("still here");
    let bytes = serde_json::to_vec_pretty(&document).unwrap();
    std::fs::write(variants_path(&raw), &bytes).unwrap();

    assert!(matches!(read_variants_checked(&raw), VariantsRead::Unresolved));
    assert_eq!(std::fs::read(variants_path(&raw)).unwrap(), bytes);
}

#[test]
fn a_malformed_variant_record_is_not_treated_as_absent() {
    let store = TempStore::new("variant-malformed");
    let raw = photo(store.root(), "malformed.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    let bytes = b"not a variants record";
    std::fs::write(variants_path(&raw), bytes).unwrap();

    assert!(matches!(read_variants_checked(&raw), VariantsRead::Unresolved));
    assert_eq!(std::fs::read(variants_path(&raw)).unwrap(), bytes);
}

#[test]
fn an_unknown_variant_kind_is_not_treated_as_absent() {
    let store = TempStore::new("variant-unknown-kind");
    let raw = photo(store.root(), "unknown-kind.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    let bytes = br#"{"v":1,"active_kind":"future","active_pos":0,"others":[]}"#;
    std::fs::write(variants_path(&raw), bytes).unwrap();

    assert!(matches!(read_variants_checked(&raw), VariantsRead::Unresolved));
    assert_eq!(std::fs::read(variants_path(&raw)).unwrap(), bytes);
}

#[test]
fn an_unknown_pixel_source_kind_is_refused_without_rewriting_the_record() {
    let store = TempStore::new("pixel-source-unknown-kind");
    let raw = photo(store.root(), "future-pixels.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    std::fs::write(develop.join("future-master.png"), b"future master").unwrap();
    let bytes = br#"{"origin":"future-master.png","kind":"layered"}"#;
    std::fs::write(pixel_source_path(&raw), bytes).unwrap();

    assert!(read_pixel_source(&raw).is_none());
    assert!(has_pixel_source(&raw));
    assert_eq!(std::fs::read(pixel_source_path(&raw)).unwrap(), bytes);
}

#[test]
fn changing_the_active_variant_kind_preserves_unknown_fields_and_its_name() {
    let store = TempStore::new("variant-read-modify-write");
    let raw = photo(store.root(), "variants.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    let record = VariantsRecord {
        v: 1,
        active_kind: "generated".to_string(),
        active_pos: 0,
        others: vec![VariantEntry {
            kind: "original".to_string(),
            recipe: EditRecipe::default(),
            origin: None,
            id: Some("background".to_string()),
            name: Some("Background".to_string()),
            extra: serde_json::Map::new(),
        }],
        active_id: Some("hero".to_string()),
        active_name: Some("Hero".to_string()),
        extra: serde_json::Map::new(),
    };
    let mut document = serde_json::to_value(&record).unwrap();
    document["future_record"] = serde_json::json!("keep me");
    document["others"][0]["future_entry"] = serde_json::json!("keep me too");
    std::fs::write(
        variants_path(&raw),
        serde_json::to_vec_pretty(&document).unwrap(),
    )
    .unwrap();

    let member = variants_member(&raw, ActiveWrite::Kind("fitted")).unwrap();
    let CommitMember::Write(bytes) = member else {
        panic!("changing a variant kind must write the record");
    };
    let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();

    assert_eq!(saved["active_kind"], "fitted");
    assert_eq!(saved["active_name"], "Hero");
    assert_eq!(saved["active_id"], "hero");
    assert_eq!(saved["future_record"], "keep me");
    assert_eq!(saved["others"][0]["future_entry"], "keep me too");
    assert_eq!(saved["others"][0]["name"], "Background");
}

#[test]
fn a_foreign_develop_commit_restates_only_the_active_variant_kind() {
    let store = TempStore::new("foreign-develop-variant");
    let raw = photo(store.root(), "foreign-develop.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let master = develop.join("background.png");
    std::fs::write(&master, b"background").unwrap();
    write_variants(
        &raw,
        &VariantsRecord {
            v: 1,
            active_kind: "original".to_string(),
            active_pos: 1,
            others: vec![VariantEntry {
                kind: "generated".to_string(),
                recipe: EditRecipe {
                    contrast: 12.0,
                    ..EditRecipe::default()
                },
                origin: Some(master.clone()),
                id: Some("card-b".to_string()),
                name: Some("warm".to_string()),
                extra: serde_json::Map::new(),
            }],
            active_id: Some("card-a".to_string()),
            active_name: Some("negative".to_string()),
            extra: serde_json::Map::new(),
        },
    )
    .unwrap();

    commit_develop(
        &raw,
        DevelopCommit {
            recipe: Some(b"{}".to_vec()),
            pixels: CommitMember::Clear,
            variants: variants_member(&raw, ActiveWrite::Kind("fitted")).unwrap(),
            xmp: CommitMember::Keep,
        },
    )
    .unwrap();
    let VariantsRead::Strip(restored) = read_variants_checked(&raw) else {
        panic!("the restated strip remains readable")
    };

    assert_eq!(restored.active_kind, "fitted");
    assert_eq!(restored.active_id.as_deref(), Some("card-a"));
    assert_eq!(restored.active_name.as_deref(), Some("negative"));
    assert_eq!(restored.active_pos, 1);
    assert_eq!(restored.others.len(), 1);
    assert_eq!(restored.others[0].id.as_deref(), Some("card-b"));
    assert_eq!(restored.others[0].name.as_deref(), Some("warm"));
    assert_eq!(restored.others[0].origin.as_deref(), Some(master.as_path()));
    assert_eq!(restored.others[0].recipe.contrast, 12.0);
    assert!(matches!(
        variants_member(&raw, ActiveWrite::Kind("fitted")).unwrap(),
        CommitMember::Keep
    ));
}

#[test]
fn a_kind_only_writer_leaves_an_absent_variant_strip_absent() {
    let store = TempStore::new("variant-member-absent");
    let raw = photo(store.root(), "absent-strip.dng");

    assert!(matches!(
        variants_member(&raw, ActiveWrite::Kind("fitted")).unwrap(),
        CommitMember::Keep
    ));
    assert!(matches!(
        read_variants_checked(&raw),
        VariantsRead::Absent
    ));
}

#[test]
fn a_kind_only_writer_leaves_an_unresolved_variant_strip_untouched() {
    let store = TempStore::new("variant-member-unresolved");
    let raw = photo(store.root(), "unresolved-strip.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let original = b"not a strip";
    std::fs::write(variants_path(&raw), original).unwrap();

    assert!(matches!(
        variants_member(&raw, ActiveWrite::Kind("fitted")).unwrap(),
        CommitMember::Keep
    ));
    assert_eq!(std::fs::read(variants_path(&raw)).unwrap(), original);
}

#[test]
fn a_strip_owner_hands_over_exact_bytes_or_an_explicit_clear() {
    let store = TempStore::new("variant-member-owner");
    let raw = photo(store.root(), "owned-strip.dng");
    let record = VariantsRecord {
        v: 1,
        active_kind: "generated".to_string(),
        active_pos: 0,
        others: Vec::new(),
        active_id: Some("generated".to_string()),
        active_name: Some("Sky".to_string()),
        extra: serde_json::Map::new(),
    };
    let expected = autoshade::store::variants_record_bytes(&raw, &record).unwrap();

    let CommitMember::Write(bytes) =
        variants_member(&raw, ActiveWrite::Strip(Some(&record))).unwrap()
    else {
        panic!("an owned strip is written")
    };
    assert_eq!(bytes, expected);
    assert!(matches!(
        variants_member(&raw, ActiveWrite::Strip(None)).unwrap(),
        CommitMember::Clear
    ));
}

#[test]
fn a_writer_that_knows_nothing_about_the_active_card_keeps_the_strip() {
    let store = TempStore::new("variant-member-unknown");
    let raw = photo(store.root(), "unknown-card.dng");

    assert!(matches!(
        variants_member(&raw, ActiveWrite::Unknown).unwrap(),
        CommitMember::Keep
    ));
}

#[test]
fn a_pristine_card_without_a_pixel_record_hands_identity_to_its_master_card() {
    let store = TempStore::new("pristine-card-no-pixel-record");
    let raw = photo(store.root(), "pristine-card.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let master = develop.join("reimagine.png");
    std::fs::write(&master, b"generated").unwrap();
    write_variants(
        &raw,
        &VariantsRecord {
            v: 1,
            active_kind: "generated".to_string(),
            active_pos: 0,
            others: Vec::new(),
            active_id: Some("g1".to_string()),
            active_name: Some("sky".to_string()),
            extra: serde_json::Map::new(),
        },
    )
    .unwrap();
    let edits = EditRecipe {
        contrast: 7.0,
        ..EditRecipe::default()
    };

    let CommitMember::Write(bytes) = variants_member(
        &raw,
        ActiveWrite::DevelopOnAiPixels {
            recipe: &edits,
            master: &master,
        },
    )
    .unwrap()
    else {
        panic!("the edited develop writes a new strip")
    };
    let restored: VariantsRecord = serde_json::from_slice(&bytes).unwrap();

    assert_eq!(restored.active_kind, "edited");
    assert!(restored.active_id.is_none());
    assert!(restored.active_name.is_none());
    assert_eq!(restored.others.len(), 1);
    assert_eq!(restored.others[0].kind, "generated");
    assert_eq!(restored.others[0].id.as_deref(), Some("g1"));
    assert_eq!(restored.others[0].name.as_deref(), Some("sky"));
    assert_eq!(
        restored.others[0].origin.as_deref(),
        Some(Path::new("reimagine.png"))
    );
}

#[test]
fn a_relocated_store_reanchors_variant_rasters_to_its_new_directory() {
    let mut store = TempStore::new("variant-store-relocation");
    let raw = photo(store.root(), "relocated-variants.dng");
    let original_develop = develop_dir(&raw);
    std::fs::create_dir_all(&original_develop).unwrap();
    let master = original_develop.join("generated.png");
    let mask = original_develop.join("mask-sky.png");
    std::fs::write(&master, b"generated").unwrap();
    std::fs::write(&mask, b"mask").unwrap();
    let record = VariantsRecord {
        v: 1,
        active_kind: "fitted".to_string(),
        active_pos: 1,
        others: vec![VariantEntry {
            kind: "generated".to_string(),
            recipe: EditRecipe {
                masks: vec![LocalAdjustment {
                    mask: MaskGeometry::Bitmap {
                        path: mask.to_string_lossy().into_owned(),
                    },
                    ..LocalAdjustment::default()
                }],
                ..EditRecipe::default()
            },
            origin: Some(master),
            id: Some("generated-card".to_string()),
            name: Some("Generated".to_string()),
            extra: serde_json::Map::new(),
        }],
        active_id: Some("fitted-card".to_string()),
        active_name: Some("Fitted".to_string()),
        extra: serde_json::Map::new(),
    };
    write_variants(&raw, &record).unwrap();

    let relocated_root = store.root().join("relocated-data");
    store.env.set("AUTOSHADE_DATA_DIR", &relocated_root);
    let relocated_develop = develop_dir(&raw);
    std::fs::create_dir_all(relocated_develop.parent().unwrap()).unwrap();
    std::fs::rename(&original_develop, &relocated_develop).unwrap();

    let VariantsRead::Strip(restored) = read_variants_checked(&raw) else {
        panic!("the relocated strip remains readable")
    };
    assert_eq!(restored.active_kind, "fitted");
    assert_eq!(restored.active_pos, 1);
    assert_eq!(
        restored.others[0].origin.as_deref(),
        Some(relocated_develop.join("generated.png").as_path())
    );
    let MaskGeometry::Bitmap { path } = &restored.others[0].recipe.masks[0].mask else {
        panic!("the relocated mask remains a bitmap")
    };
    assert_eq!(
        Path::new(path),
        relocated_develop.join("mask-sky.png").as_path()
    );
}

#[test]
fn clearing_a_variant_strip_cannot_restore_its_previous_generation() {
    let store = TempStore::new("variant-clear-recovery");
    let raw = photo(store.root(), "clear-variants.dng");
    let record = |kind: &str| VariantsRecord {
        v: 1,
        active_kind: kind.to_string(),
        active_pos: 0,
        others: Vec::new(),
        active_id: None,
        active_name: None,
        extra: serde_json::Map::new(),
    };
    write_variants(&raw, &record("original")).unwrap();
    write_variants(&raw, &record("edited")).unwrap();

    clear_variants(&raw).unwrap();
    recover_orphan_baks(&raw).unwrap();

    assert!(matches!(
        read_variants_checked(&raw),
        VariantsRead::Absent
    ));
    clear_variants(&raw).unwrap();
}

#[test]
fn variant_names_are_capped_on_a_unicode_character_boundary() {
    let store = TempStore::new("variant-name-cap");
    let raw = photo(store.root(), "variant-names.dng");
    let long = "名".repeat(400);
    write_variants(
        &raw,
        &VariantsRecord {
            v: 1,
            active_kind: "original".to_string(),
            active_pos: 0,
            others: vec![VariantEntry {
                kind: "generated".to_string(),
                recipe: EditRecipe::default(),
                origin: None,
                id: Some("background".to_string()),
                name: Some(long.clone()),
                extra: serde_json::Map::new(),
            }],
            active_id: Some("active".to_string()),
            active_name: Some(long),
            extra: serde_json::Map::new(),
        },
    )
    .unwrap();

    let VariantsRead::Strip(restored) = read_variants_checked(&raw) else {
        panic!("the capped strip remains readable")
    };
    let active = restored.active_name.unwrap();
    let background = restored.others[0].name.as_deref().unwrap();
    assert!(active.len() <= MAX_STORE_NAME);
    assert!(background.len() <= MAX_STORE_NAME);
    assert!(active.ends_with('名'));
    assert!(background.ends_with('名'));
}

#[test]
fn an_idless_nameless_variant_strip_round_trips_without_inventing_metadata() {
    let store = TempStore::new("variant-legacy-metadata");
    let raw = photo(store.root(), "legacy-variants.dng");
    write_variants(
        &raw,
        &VariantsRecord {
            v: 1,
            active_kind: "original".to_string(),
            active_pos: 0,
            others: vec![VariantEntry {
                kind: "fitted".to_string(),
                recipe: EditRecipe::default(),
                origin: None,
                id: None,
                name: None,
                extra: serde_json::Map::new(),
            }],
            active_id: None,
            active_name: None,
            extra: serde_json::Map::new(),
        },
    )
    .unwrap();

    let VariantsRead::Strip(restored) = read_variants_checked(&raw) else {
        panic!("the legacy strip remains readable")
    };
    assert!(restored.active_id.is_none());
    assert!(restored.active_name.is_none());
    assert!(restored.others[0].id.is_none());
    assert!(restored.others[0].name.is_none());
}

#[test]
fn a_saved_recipe_quarter_turn_is_normalized_for_cache_readers() {
    let store = TempStore::new("saved-quarter-turns");
    let raw = photo(store.root(), "turns.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    std::fs::write(
        recipe_target(&raw),
        br#"{"quarter_turns":5,"exposure_ev":0.0}"#,
    )
    .unwrap();

    assert_eq!(saved_quarter_turns(&raw), 1);
    std::fs::remove_file(recipe_target(&raw)).unwrap();
    assert_eq!(saved_quarter_turns(&raw), 0);
    std::fs::write(recipe_target(&raw), b"not json").unwrap();
    assert_eq!(saved_quarter_turns(&raw), 0);
}

#[test]
fn a_recipe_revision_changes_when_the_saved_bytes_change() {
    let store = TempStore::new("recipe-revision");
    let raw = photo(store.root(), "revision.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();

    assert_eq!(recipe_revision(&raw).as_deref(), Some("none"));
    std::fs::write(recipe_target(&raw), br#"{"exposure_ev":0.0}"#).unwrap();
    let first = recipe_revision(&raw);
    std::fs::write(recipe_target(&raw), br#"{"exposure_ev":0.0}"#).unwrap();
    assert_eq!(recipe_revision(&raw), first);
    std::fs::write(recipe_target(&raw), br#"{"exposure_ev":1.0}"#).unwrap();
    let second = recipe_revision(&raw);

    assert!(first.is_some());
    assert!(second.is_some());
    assert_ne!(first, second);
}

#[test]
fn a_sidecar_only_develop_revision_changes_with_lightroom_content() {
    let store = TempStore::new("develop-revision-sidecar");
    let raw = photo(store.root(), "revision-sidecar.arw");
    assert_eq!(develop_revision(&raw).as_deref(), Some("none"));
    let sidecar = raw.with_extension("xmp");
    std::fs::write(
        &sidecar,
        autoshade::xmp::recipe_to_xmp(&EditRecipe {
            contrast: 30.0,
            ..EditRecipe::default()
        }),
    )
    .unwrap();
    let first = develop_revision(&raw).unwrap();
    assert!(first.starts_with("none+lr"));

    std::fs::write(
        &sidecar,
        autoshade::xmp::recipe_to_xmp(&EditRecipe {
            contrast: -30.0,
            ..EditRecipe::default()
        }),
    )
    .unwrap();

    assert_ne!(develop_revision(&raw).unwrap(), first);
}

#[test]
fn an_older_lightroom_sidecar_does_not_change_the_store_revision() {
    use std::time::{Duration as StdDuration, SystemTime};

    let store = TempStore::new("develop-revision-store");
    let raw = photo(store.root(), "revision-store.arw");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    std::fs::write(recipe_target(&raw), br#"{"contrast":10.0}"#).unwrap();
    let sidecar = raw.with_extension("xmp");
    std::fs::write(
        &sidecar,
        autoshade::xmp::recipe_to_xmp(&EditRecipe {
            contrast: 30.0,
            ..EditRecipe::default()
        }),
    )
    .unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&sidecar)
        .unwrap()
        .set_modified(SystemTime::now() - StdDuration::from_secs(7200))
        .unwrap();

    assert_eq!(develop_revision(&raw), recipe_revision(&raw));
    assert!(!develop_revision(&raw).unwrap().contains("+lr"));
}

#[test]
fn an_unreadable_lightroom_sidecar_makes_the_develop_revision_untaggable() {
    let store = TempStore::new("develop-revision-unreadable");
    let raw = photo(store.root(), "revision-unreadable.arw");
    std::fs::write(raw.with_extension("xmp"), [0xff, 0xfe]).unwrap();

    assert!(develop_revision(&raw).is_none());
}

#[test]
fn a_develop_snapshot_recovers_an_orphan_recipe_before_reading_it() {
    let store = TempStore::new("snapshot-recovers-recipe");
    let raw = photo(store.root(), "snapshot-recovery.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let saved = br#"{"contrast":17.0}"#;
    std::fs::write(develop.join("recipe.json.bak"), saved).unwrap();

    let snapshot = read_develop_snapshot(&raw).unwrap();
    let (recipe, path) = snapshot.recipe.unwrap();

    assert_eq!(recipe.as_bytes(), saved);
    assert_eq!(path, recipe_target(&raw));
    assert!(snapshot.recipe_err.is_none());
    assert!(!snapshot.pixel_recorded);
    assert!(snapshot.pixel_source.is_none());
}

#[test]
fn a_develop_snapshot_reads_recipe_projection_and_pixel_source_together() {
    let store = TempStore::new("develop-snapshot");
    let raw = photo(store.root(), "snapshot.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    let recipe = br#"{"exposure_ev":0.75}"#;
    let xmp = b"<x:xmpmeta><rdf:RDF/></x:xmpmeta>";
    let master = store.root().join("master.png");
    std::fs::write(&master, b"master").unwrap();
    std::fs::write(recipe_target(&raw), recipe).unwrap();
    std::fs::write(xmp_target(&raw), xmp).unwrap();
    std::fs::write(
        pixel_source_path(&raw),
        serde_json::to_vec(&serde_json::json!({
            "origin": master,
            "kind": "inplace",
        }))
        .unwrap(),
    )
    .unwrap();

    let snapshot = read_develop_snapshot(&raw).unwrap();

    assert_eq!(snapshot.recipe.unwrap().0.as_bytes(), recipe);
    assert_eq!(snapshot.store_xmp.unwrap().0.as_bytes(), xmp);
    assert_eq!(snapshot.pixel_source.unwrap().0, master);
    assert!(snapshot.pixel_recorded);
}

#[test]
fn an_empty_develop_snapshot_reports_absence_without_an_error() {
    let store = TempStore::new("develop-snapshot-empty");
    let raw = photo(store.root(), "empty-snapshot.dng");

    let snapshot = read_develop_snapshot(&raw).unwrap();

    assert!(snapshot.recipe.is_none());
    assert!(snapshot.recipe_err.is_none());
    assert!(snapshot.store_xmp.is_none());
    assert!(snapshot.pixel_source.is_none());
    assert!(!snapshot.pixel_recorded);
}

#[test]
fn an_xmp_only_develop_snapshot_carries_the_store_projection() {
    let store = TempStore::new("snapshot-store-xmp");
    let raw = photo(store.root(), "store-xmp.arw");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let xmp = autoshade::xmp::recipe_to_xmp(&EditRecipe {
        contrast: 21.0,
        ..EditRecipe::default()
    });
    std::fs::write(xmp_target(&raw), &xmp).unwrap();

    let snapshot = read_develop_snapshot(&raw).unwrap();
    let (text, kind) = snapshot.store_xmp.unwrap();

    assert!(snapshot.recipe.is_none());
    assert!(snapshot.lr_xmp.is_none());
    assert_eq!(text, xmp);
    assert_eq!(kind, "XMP");
}

#[test]
fn a_newer_lightroom_sidecar_rides_the_snapshot_beside_the_store_recipe() {
    use std::time::{Duration as StdDuration, SystemTime};

    let store = TempStore::new("snapshot-lightroom-newer");
    let raw = photo(store.root(), "lightroom-newer.arw");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    std::fs::write(recipe_target(&raw), br#"{"exposure_ev":0.5}"#).unwrap();
    let sidecar = raw.with_extension("xmp");
    let xmp = autoshade::xmp::recipe_to_xmp(&EditRecipe {
        contrast: 33.0,
        ..EditRecipe::default()
    });
    std::fs::write(&sidecar, &xmp).unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&sidecar)
        .unwrap()
        .set_modified(SystemTime::now() + StdDuration::from_secs(3600))
        .unwrap();

    let snapshot = read_develop_snapshot(&raw).unwrap();
    let (text, kind) = snapshot.lr_xmp.unwrap();

    assert!(snapshot.recipe.is_some());
    assert_eq!(text, xmp);
    assert!(kind.contains("Lightroom"));
}

#[test]
fn an_unreadable_lightroom_sidecar_is_disclosed_by_the_snapshot() {
    let store = TempStore::new("snapshot-lightroom-unreadable");
    let raw = photo(store.root(), "lightroom-unreadable.arw");
    std::fs::write(raw.with_extension("xmp"), [0xff, 0xfe]).unwrap();

    let snapshot = read_develop_snapshot(&raw).unwrap();

    assert!(snapshot.lr_xmp.is_none());
    assert!(snapshot.lr_unreadable.is_some());
    assert!(matches!(
        lightroom_sidecar(&raw),
        LrSidecar::Unreadable(why) if why.contains("UTF-8")
    ));
}

#[test]
fn an_empty_recorded_master_is_refused_without_falling_back_to_the_source() {
    let store = TempStore::new("empty-recorded-master");
    let raw = photo(store.root(), "empty-master.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let master = develop.join("retouch-master.png");
    std::fs::write(&master, b"").unwrap();
    write_pixel_source(&raw, &master, false).unwrap();

    assert!(read_pixel_source(&raw).is_none());
    assert!(has_pixel_source(&raw));
    let error = render_source_checked(&raw, &mut EditRecipe::default()).unwrap_err();
    assert!(error.contains("saved retouch master could not be loaded"));
}

#[test]
fn a_detached_snapshot_raster_survives_deleting_its_source() {
    let store = TempStore::new("detach-snapshot-raster");
    let raw = photo(store.root(), "detach.dng");
    let snapshot = store.root().join("snapshot-mask.png");
    std::fs::write(&snapshot, b"snapshot raster").unwrap();
    let mut recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap {
                path: snapshot.to_string_lossy().into_owned(),
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };

    detach_rasters(&raw, &mut recipe, "restored-mask");
    let MaskGeometry::Bitmap { path } = &recipe.masks[0].mask else {
        panic!("the detached mask remains a bitmap")
    };
    let detached = PathBuf::from(path);
    assert_ne!(detached, snapshot);
    assert_eq!(std::fs::read(&detached).unwrap(), b"snapshot raster");

    std::fs::remove_file(&snapshot).unwrap();
    assert_eq!(std::fs::read(detached).unwrap(), b"snapshot raster");
}

#[test]
fn exporting_a_sidecar_does_not_replace_lightrooms_existing_file_without_permission() {
    let store = TempStore::new("export-xmp");
    let raw = photo(store.root(), "sidecar.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    let projection = b"<x:xmpmeta><rdf:RDF/></x:xmpmeta>";
    std::fs::write(xmp_target(&raw), projection).unwrap();
    let beside = raw.with_extension("xmp");
    std::fs::write(&beside, b"Lightroom's sidecar").unwrap();

    let refused = export_xmp_beside(&raw, false);
    assert!(refused.is_err());
    assert_eq!(std::fs::read(&beside).unwrap(), b"Lightroom's sidecar");

    export_xmp_beside(&raw, true).unwrap();
    assert_eq!(std::fs::read(&beside).unwrap(), projection);
}

#[test]
fn exporting_without_a_stored_projection_writes_nothing_and_names_the_remedy() {
    let store = TempStore::new("export-xmp-missing");
    let raw = photo(store.root(), "missing-projection.arw");
    let sidecar = raw.with_extension("xmp");

    let error = export_xmp_beside(&raw, false).unwrap_err();

    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(error.to_string().contains("save the develop first"));
    assert!(!sidecar.exists());
}

#[test]
fn a_first_lightroom_handoff_writes_exact_projection_bytes_beside_the_photo() {
    let store = TempStore::new("export-xmp-first");
    let raw = photo(store.root(), "first-handoff.arw");
    let raw_before = std::fs::read(&raw).unwrap();
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let projection = b"<x:xmpmeta>stored projection</x:xmpmeta>";
    std::fs::write(xmp_target(&raw), projection).unwrap();

    let delivered = export_xmp_beside(&raw, false).unwrap();

    assert_eq!(delivered, raw.with_extension("xmp"));
    assert_eq!(std::fs::read(delivered).unwrap(), projection);
    assert_eq!(std::fs::read(raw).unwrap(), raw_before);
}

#[test]
fn a_legacy_recipe_and_xmp_are_migrated_into_the_develop_store() {
    let (store, legacy) = TempStore::with_legacy("migrate-legacy");
    let raw = photo(store.root(), "legacy.dng");
    let stem = autoshade::pipeline::stem(&raw);
    let legacy_raster = legacy.join(format!("{stem}.mask-sky.png"));
    std::fs::write(&legacy_raster, b"legacy raster").unwrap();
    let recipe = serde_json::to_vec_pretty(&EditRecipe {
        exposure_ev: 0.5,
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap {
                path: legacy_raster.file_name().unwrap().to_string_lossy().into_owned(),
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    })
    .unwrap();
    let xmp = b"<x:xmpmeta><rdf:RDF/></x:xmpmeta>";
    let legacy_recipe = legacy.join(format!("{stem}.recipe.json"));
    let legacy_xmp = legacy.join(format!("{stem}.xmp"));
    let legacy_version = legacy.join(format!("{stem}.v2.recipe.json"));
    std::fs::write(&legacy_recipe, &recipe).unwrap();
    std::fs::write(&legacy_xmp, xmp).unwrap();
    std::fs::write(&legacy_version, serde_json::to_vec(&EditRecipe::default()).unwrap()).unwrap();

    assert!(migrate_legacy(&raw));

    assert_eq!(std::fs::read(xmp_target(&raw)).unwrap(), xmp);
    assert_eq!(list_versions(&raw), vec![2]);
    let mut migrated: EditRecipe =
        serde_json::from_slice(&std::fs::read(recipe_target(&raw)).unwrap()).unwrap();
    resolve_mask_paths(&mut migrated, &develop_dir(&raw));
    let MaskGeometry::Bitmap { path } = &migrated.masks[0].mask else {
        panic!("the migrated mask remains a bitmap")
    };
    assert!(Path::new(path).starts_with(develop_dir(&raw)));
    assert_eq!(std::fs::read(path).unwrap(), b"legacy raster");
    assert!(legacy_recipe.exists());
    assert!(legacy_xmp.exists());
    assert!(legacy_version.exists());
    assert!(legacy_raster.exists());
    assert!(!migrate_legacy(&raw));
}

#[test]
fn gallery_migration_does_not_restore_a_deleted_legacy_version() {
    let store = TempStore::new("migrate-deleted-version");
    let legacy = store.root().join("legacy-gallery");
    std::fs::create_dir(&legacy).unwrap();
    let raw = photo(store.root(), "deleted-version.dng");
    let stem = autoshade::pipeline::stem(&raw);
    let legacy_version = legacy.join(format!("{stem}.v2.recipe.json"));
    std::fs::write(
        &legacy_version,
        serde_json::to_vec(&EditRecipe {
            exposure_ev: 0.5,
            ..EditRecipe::default()
        })
        .unwrap(),
    )
    .unwrap();

    assert_eq!(
        migrate_legacy_from_many(&legacy, std::slice::from_ref(&raw)),
        1
    );
    assert_eq!(list_versions(&raw), vec![2]);
    delete_version(&raw, 2).unwrap();

    assert_eq!(
        migrate_legacy_from_many(&legacy, std::slice::from_ref(&raw)),
        0
    );
    assert!(list_versions(&raw).is_empty());
    assert!(legacy_version.exists());
}

#[test]
fn legacy_migration_never_replaces_an_existing_central_owner() {
    let (store, legacy) = TempStore::with_legacy("migrate-owner-wins");
    let raw = photo(store.root(), "owner-wins.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let central = serde_json::to_vec_pretty(&EditRecipe {
        exposure_ev: 1.0,
        ..EditRecipe::default()
    })
    .unwrap();
    let older = serde_json::to_vec_pretty(&EditRecipe {
        exposure_ev: 0.25,
        ..EditRecipe::default()
    })
    .unwrap();
    std::fs::write(recipe_target(&raw), &central).unwrap();
    let legacy_recipe = legacy.join(format!(
        "{}.recipe.json",
        autoshade::pipeline::stem(&raw)
    ));
    std::fs::write(&legacy_recipe, &older).unwrap();

    assert!(!migrate_legacy(&raw));
    assert_eq!(std::fs::read(recipe_target(&raw)).unwrap(), central);
    assert_eq!(std::fs::read(legacy_recipe).unwrap(), older);
}

#[test]
fn a_gallery_import_leaves_an_explicitly_cleared_develop_absent() {
    let store = TempStore::new("cleared-gallery-import");
    let legacy = store.root().join("gallery-legacy");
    std::fs::create_dir(&legacy).unwrap();
    let raw = photo(store.root(), "cleared-import.dng");
    let legacy_recipe = legacy.join(format!(
        "{}.recipe.json",
        autoshade::pipeline::stem(&raw)
    ));
    std::fs::write(
        &legacy_recipe,
        serde_json::to_vec_pretty(&valid_recipe()).unwrap(),
    )
    .unwrap();
    clear_develop(&raw).unwrap();

    let imported = migrate_legacy_from_many(&legacy, std::slice::from_ref(&raw));

    assert_eq!(imported, 0);
    assert!(!recipe_target(&raw).exists());
    assert!(legacy_recipe.exists());
}

#[test]
fn a_nondirectory_legacy_gallery_input_migrates_nothing() {
    let store = TempStore::new("legacy-gallery-file");
    let raw = photo(store.root(), "legacy-file.dng");
    let not_a_directory = store.root().join("legacy-input");
    std::fs::write(&not_a_directory, b"not a directory").unwrap();

    let migrated =
        migrate_legacy_from_many(&not_a_directory, std::slice::from_ref(&raw));

    assert_eq!(migrated, 0);
    assert_eq!(
        std::fs::read(not_a_directory).unwrap(),
        b"not a directory"
    );
}

#[test]
fn an_analyzed_raw_commit_publishes_recipe_and_xmp_together() {
    let store = TempStore::new("analyzed-raw-commit");
    let raw = photo(store.root(), "analyzed.dng");
    let recipe = EditRecipe {
        exposure_ev: 0.75,
        ..EditRecipe::default()
    };

    let outcome = commit_analyzed_develop(&raw, &recipe, autoshade::diag::silent()).unwrap();

    assert!(matches!(outcome, ProjectionOutcome::Written { .. }));
    assert!(recipe_target(&raw).is_file());
    let xmp = std::fs::read_to_string(xmp_target(&raw)).unwrap();
    assert!((autoshade::xmp::xmp_to_recipe(&xmp).exposure_ev - 0.75).abs() < 0.011);
}

#[test]
fn an_analyzed_commit_after_its_commit_point_recovers_when_xmp_conflict_is_removed() {
    let store = TempStore::new("analyzed-xmp-conflict");
    let raw = photo(store.root(), "conflict.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let xmp = xmp_target(&raw);
    std::fs::create_dir(&xmp).unwrap();

    let error = match commit_analyzed_develop(&raw, &valid_recipe(), autoshade::diag::silent()) {
        Ok(_) => panic!("the XMP directory conflict must fail the first publication"),
        Err(error) => error,
    };

    assert!(error.to_string().contains("save IS committed"));
    assert!(recipe_target(&raw).is_file());
    assert!(xmp.is_dir());
    std::fs::remove_dir(&xmp).unwrap();

    let outcome = commit_analyzed_develop(&raw, &valid_recipe(), autoshade::diag::silent())
        .expect("the promised generation completes after the conflict is removed");

    assert!(matches!(outcome, ProjectionOutcome::Written { .. }));
    assert!(xmp_target(&raw).is_file());
}

#[test]
fn an_analyzed_baked_commit_clears_the_lightroom_projection() {
    let store = TempStore::new("analyzed-baked-commit");
    let baked = photo(store.root(), "analyzed.png");
    let dev = develop_dir(&baked);
    std::fs::create_dir_all(&dev).unwrap();
    std::fs::write(xmp_target(&baked), b"old projection").unwrap();
    let recipe = EditRecipe {
        exposure_ev: 0.75,
        ..EditRecipe::default()
    };

    let outcome = commit_analyzed_develop(&baked, &recipe, autoshade::diag::silent()).unwrap();

    assert!(matches!(outcome, ProjectionOutcome::Cleared));
    assert!(recipe_target(&baked).is_file());
    assert!(!xmp_target(&baked).exists());
}

#[test]
fn clearing_a_develop_removes_live_files_but_keeps_saved_versions() {
    let store = TempStore::new("clear-live");
    let raw = photo(store.root(), "clear.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    std::fs::write(recipe_target(&raw), serde_json::to_vec(&valid_recipe()).unwrap()).unwrap();
    std::fs::write(xmp_target(&raw), b"projection").unwrap();
    std::fs::write(variants_path(&raw), br#"{"v":1,"active_kind":"original","active_pos":0,"others":[]}"#).unwrap();
    std::fs::write(pixel_source_path(&raw), br#"{"origin":"master.png","kind":"inplace"}"#).unwrap();
    std::fs::write(version_target(&raw, 1), serde_json::to_vec(&valid_recipe()).unwrap()).unwrap();

    let outcome = clear_develop(&raw).unwrap();

    assert!(outcome.removed);
    assert!(!recipe_target(&raw).exists());
    assert!(!xmp_target(&raw).exists());
    assert!(!variants_path(&raw).exists());
    assert!(!pixel_source_path(&raw).exists());
    assert!(version_target(&raw, 1).exists());
}

#[test]
fn clearing_a_develop_removes_backups_that_could_resurrect_it() {
    let store = TempStore::new("clear-backups");
    let raw = photo(store.root(), "clear-backup.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    std::fs::write(recipe_target(&raw), b"live recipe").unwrap();
    std::fs::write(dev.join("recipe.json.bak"), b"old recipe").unwrap();
    std::fs::write(dev.join("pixels.json.bak"), b"old pixels").unwrap();

    clear_develop(&raw).unwrap();

    assert!(!recipe_target(&raw).exists());
    assert!(!dev.join("recipe.json.bak").exists());
    assert!(!dev.join("pixels.json.bak").exists());
}

#[test]
fn a_cleared_develop_stays_absent_after_a_recovery_touch() {
    let store = TempStore::new("clear-no-resurrection");
    let raw = photo(store.root(), "clear-recovery.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    std::fs::write(develop.join("master-one.png"), b"one").unwrap();
    std::fs::write(develop.join("master-two.png"), b"two").unwrap();

    for (recipe, master, kind) in [
        (
            br#"{"exposure_ev":0.25}"#.to_vec(),
            "master-one.png",
            "original",
        ),
        (
            br#"{"exposure_ev":0.75}"#.to_vec(),
            "master-two.png",
            "edited",
        ),
    ] {
        commit_develop(
            &raw,
            DevelopCommit {
                recipe: Some(recipe),
                pixels: CommitMember::Write(
                    serde_json::to_vec(&serde_json::json!({
                        "origin": master,
                        "kind": "inplace",
                    }))
                    .unwrap(),
                ),
                variants: CommitMember::Write(
                    serde_json::to_vec(&serde_json::json!({
                        "v": 1,
                        "active_kind": kind,
                        "active_pos": 0,
                        "others": [],
                    }))
                    .unwrap(),
                ),
                xmp: CommitMember::Write(format!("<x:xmpmeta>{kind}</x:xmpmeta>").into_bytes()),
            },
        )
        .unwrap();
    }

    clear_develop(&raw).unwrap();
    recover_orphan_baks(&raw).unwrap();
    let snapshot = read_develop_snapshot(&raw).unwrap();

    assert!(!has_develop(&raw));
    assert!(snapshot.recipe.is_none());
    assert!(snapshot.store_xmp.is_none());
    assert!(!snapshot.pixel_recorded);
    assert!(snapshot.pixel_source.is_none());
    assert!(matches!(read_variants_checked(&raw), VariantsRead::Absent));
}

#[test]
fn clearing_a_pixel_source_cannot_resurrect_the_previous_master() {
    let store = TempStore::new("clear-pixel-source");
    let raw = photo(store.root(), "clear-pixels.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let first = develop.join("first-master.png");
    let second = develop.join("second-master.png");
    std::fs::write(&first, b"first").unwrap();
    std::fs::write(&second, b"second").unwrap();
    write_pixel_source(&raw, &first, false).unwrap();
    write_pixel_source(&raw, &second, false).unwrap();

    clear_pixel_source(&raw).unwrap();
    recover_orphan_baks(&raw).unwrap();

    assert!(!has_pixel_source(&raw));
    assert!(read_pixel_source(&raw).is_none());
    assert_eq!(std::fs::read(first).unwrap(), b"first");
    assert_eq!(std::fs::read(second).unwrap(), b"second");
}

#[test]
fn clearing_a_develop_suppresses_legacy_files_without_deleting_them() {
    let (store, legacy) = TempStore::with_legacy("clear-legacy");
    let raw = photo(store.root(), "clear-legacy.dng");
    let stem = autoshade::pipeline::stem(&raw);
    let legacy_recipe = legacy.join(format!("{stem}.recipe.json"));
    let legacy_xmp = legacy.join(format!("{stem}.xmp"));
    let recipe = serde_json::to_vec(&valid_recipe()).unwrap();
    let xmp = b"<x:xmpmeta/>";
    std::fs::write(&legacy_recipe, &recipe).unwrap();
    std::fs::write(&legacy_xmp, xmp).unwrap();

    let outcome = clear_develop(&raw).unwrap();

    assert!(outcome.removed);
    assert!(!has_develop(&raw));
    assert_eq!(std::fs::read(legacy_recipe).unwrap(), recipe);
    assert_eq!(std::fs::read(legacy_xmp).unwrap(), xmp);
}

#[test]
fn clearing_one_same_stem_photo_keeps_legacy_work_available_to_the_other() {
    let (store, legacy) = TempStore::with_legacy("clear-same-stem-legacy");
    let trip_a = store.root().join("trip-a");
    let trip_b = store.root().join("trip-b");
    std::fs::create_dir_all(&trip_a).unwrap();
    std::fs::create_dir_all(&trip_b).unwrap();
    let first = photo(&trip_a, "DSC001.ARW");
    let second = photo(&trip_b, "DSC001.ARW");
    let legacy_recipe = legacy.join("DSC001.recipe.json");
    let recipe = serde_json::to_vec_pretty(&EditRecipe {
        contrast: 22.0,
        ..EditRecipe::default()
    })
    .unwrap();
    std::fs::write(&legacy_recipe, &recipe).unwrap();

    assert!(has_develop(&first));
    assert!(has_develop(&second));
    let outcome = clear_develop(&first).unwrap();

    assert!(outcome.removed);
    assert_eq!(std::fs::read(&legacy_recipe).unwrap(), recipe);
    assert!(!has_develop(&first));
    assert!(has_develop(&second));
    assert!(!migrate_legacy(&first));
    assert!(migrate_legacy(&second));
    assert!(!recipe_target(&first).exists());
    assert_eq!(std::fs::read(recipe_target(&second)).unwrap(), recipe);
}

#[test]
fn clearing_an_empty_develop_is_an_idempotent_noop() {
    let store = TempStore::new("clear-idempotent");
    let raw = photo(store.root(), "clear-empty.dng");

    assert!(!clear_develop(&raw).unwrap().removed);
    assert!(!clear_develop(&raw).unwrap().removed);
}

#[test]
fn a_clear_outranks_an_older_lightroom_sidecar_but_not_a_later_edit() {
    use std::time::{Duration as StdDuration, SystemTime};

    let store = TempStore::new("clear-lightroom-order");
    let raw = photo(store.root(), "clear-order.arw");
    let sidecar = raw.with_extension("xmp");
    let lightroom = autoshade::xmp::recipe_to_xmp(&EditRecipe {
        contrast: 30.0,
        ..EditRecipe::default()
    });
    std::fs::write(&sidecar, &lightroom).unwrap();
    let now = SystemTime::now();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&sidecar)
        .unwrap()
        .set_modified(now - StdDuration::from_secs(7200))
        .unwrap();

    let outcome = clear_develop(&raw).unwrap();
    assert!(outcome.marker_warning.is_none());
    assert!(matches!(lightroom_sidecar(&raw), LrSidecar::None));

    std::fs::OpenOptions::new()
        .write(true)
        .open(&sidecar)
        .unwrap()
        .set_modified(now + StdDuration::from_secs(7200))
        .unwrap();
    assert!(matches!(
        lightroom_sidecar(&raw),
        LrSidecar::Only(text) if text == lightroom
    ));
}

#[test]
fn a_lightroom_sidecar_counts_as_a_develop_only_for_a_raw_photo() {
    let store = TempStore::new("lightroom-sidecar-badge");
    let raw = photo(store.root(), "badge.arw");
    std::fs::write(raw.with_extension("xmp"), b"<x:xmpmeta/>").unwrap();
    let baked = photo(store.root(), "badge.png");
    std::fs::write(baked.with_extension("xmp"), b"<x:xmpmeta/>").unwrap();

    assert!(!has_develop(&raw));
    assert!(has_develop_or_sidecar(&raw));
    assert!(!has_develop_or_sidecar(&baked));
    assert!(matches!(lightroom_sidecar(&raw), LrSidecar::Only(_)));
}

#[test]
fn a_failed_clear_hides_the_lightroom_badge_until_recovery_finishes() {
    let store = TempStore::new("pending-clear-badge");
    let raw = photo(store.root(), "pending-clear.arw");
    std::fs::write(raw.with_extension("xmp"), b"<x:xmpmeta/>").unwrap();
    let recipe = recipe_target(&raw);
    std::fs::create_dir_all(&recipe).unwrap();

    assert!(clear_develop(&raw).is_err());
    assert!(!has_develop_or_sidecar(&raw));
    assert!(matches!(lightroom_sidecar(&raw), LrSidecar::None));
}

#[test]
fn a_failed_clear_finishes_on_recovery_and_allows_later_lightroom_work() {
    use std::time::{Duration as StdDuration, SystemTime};

    let store = TempStore::new("recover-pending-clear");
    let raw = photo(store.root(), "recover-clear.arw");
    commit_develop(
        &raw,
        DevelopCommit {
            recipe: Some(br#"{"exposure_ev":0.5}"#.to_vec()),
            pixels: CommitMember::Keep,
            variants: CommitMember::Write(
                br#"{"v":1,"active_kind":"original","active_pos":0,"others":[]}"#.to_vec(),
            ),
            xmp: CommitMember::Keep,
        },
    )
    .unwrap();
    std::fs::create_dir(xmp_target(&raw)).unwrap();

    assert!(clear_develop(&raw).is_err());
    std::fs::remove_dir(xmp_target(&raw)).unwrap();
    recover_orphan_baks(&raw).unwrap();

    let snapshot = read_develop_snapshot(&raw).unwrap();
    assert!(snapshot.recipe.is_none());
    assert!(snapshot.store_xmp.is_none());
    assert!(matches!(
        read_variants_checked(&raw),
        VariantsRead::Absent
    ));

    let sidecar = raw.with_extension("xmp");
    std::fs::write(
        &sidecar,
        autoshade::xmp::recipe_to_xmp(&EditRecipe {
            contrast: 22.0,
            ..EditRecipe::default()
        }),
    )
    .unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&sidecar)
        .unwrap()
        .set_modified(SystemTime::now() + StdDuration::from_secs(3600))
        .unwrap();

    assert!(has_develop_or_sidecar(&raw));
    assert!(matches!(lightroom_sidecar(&raw), LrSidecar::Only(_)));
}

#[test]
fn a_named_snapshot_appears_in_the_edit_state_list_without_changing_its_recipe() {
    let store = TempStore::new("named-snapshot");
    let raw = photo(store.root(), "snapshot.dng");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    let recipe = serde_json::to_vec(&valid_recipe()).unwrap();
    std::fs::write(version_target(&raw, 1), &recipe).unwrap();
    set_version_name(&raw, 1, Some("warm afternoon")).unwrap();

    let edits = list_edits(&raw);

    let version = edits
        .iter()
        .find(|edit| matches!(edit.state, EditStateKind::Version { n: 1, .. }))
        .expect("the snapshot is listed");
    assert_eq!(version.name.as_deref(), Some("warm afternoon"));
    assert_eq!(std::fs::read(version_target(&raw, 1)).unwrap(), recipe);
}

#[test]
fn edit_states_join_variant_order_with_real_version_metadata() {
    let store = TempStore::new("list-edit-states");
    let raw = photo(store.root(), "edit-states.dng");
    write_variants(
        &raw,
        &VariantsRecord {
            v: 1,
            active_kind: "fitted".to_string(),
            active_pos: 0,
            others: vec![VariantEntry {
                kind: "original".to_string(),
                recipe: EditRecipe::default(),
                origin: None,
                id: Some("original".to_string()),
                name: None,
                extra: serde_json::Map::new(),
            }],
            active_id: Some("card-fit".to_string()),
            active_name: Some("dusk".to_string()),
            extra: serde_json::Map::new(),
        },
    )
    .unwrap();
    std::fs::write(version_target(&raw, 1), b"{}").unwrap();
    record_version_meta(
        &raw,
        &VersionMetaEntry {
            n: 1,
            name: Some("before".to_string()),
            from_kind: Some("original".to_string()),
            from_id: Some("original".to_string()),
            origin: Some(VERSION_ORIGIN_USER.to_string()),
        },
    )
    .unwrap();
    record_version_meta(
        &raw,
        &VersionMetaEntry {
            n: 9,
            name: Some("phantom".to_string()),
            ..VersionMetaEntry::default()
        },
    )
    .unwrap();

    let edits = list_edits(&raw);

    assert_eq!(edits.len(), 3);
    assert_eq!(edits[0].id, "card-fit");
    assert_eq!(edits[0].name.as_deref(), Some("dusk"));
    assert!(matches!(
        &edits[0].state,
        EditStateKind::Variant { kind, active } if kind == "fitted" && *active
    ));
    assert_eq!(edits[1].id, "original");
    assert!(matches!(
        &edits[1].state,
        EditStateKind::Variant { kind, active } if kind == "original" && !*active
    ));
    assert_eq!(edits[2].id, "v1");
    assert_eq!(edits[2].name.as_deref(), Some("before"));
    assert!(matches!(
        &edits[2].state,
        EditStateKind::Version {
            n: 1,
            from_kind,
            from_id,
            source,
        } if from_kind.as_deref() == Some("original")
            && from_id.as_deref() == Some("original")
            && source.as_deref() == Some(VERSION_ORIGIN_USER)
    ));
}

#[test]
fn writing_a_standalone_xmp_projection_creates_a_readable_sidecar() {
    let store = TempStore::new("write-xmp");
    let raw = photo(store.root(), "projection.dng");
    let recipe = EditRecipe {
        exposure_ev: 0.75,
        ..EditRecipe::default()
    };

    let (path, _, losses) =
        autoshade::pipeline::write_xmp(&raw, &recipe, autoshade::diag::silent()).unwrap();

    assert!(path.is_file());
    assert!(losses.is_empty());
    let xmp = std::fs::read_to_string(path).unwrap();
    assert!((autoshade::xmp::xmp_to_recipe(&xmp).exposure_ev - 0.75).abs() < 0.011);
}

#[test]
fn writing_xmp_merges_over_the_lightroom_sidecar_beside_the_raw() {
    let store = TempStore::new("write-xmp-merge");
    let raw = photo(store.root(), "merge.dng");
    let sibling = raw.with_extension("xmp");
    let foreign = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" xmlns:xmp="http://ns.adobe.com/xap/1.0/" crs:Exposure2012="-1.25" xmp:Label="autoshade-foreign"/></rdf:RDF></x:xmpmeta>"#;
    std::fs::write(&sibling, foreign).unwrap();
    let recipe = EditRecipe {
        exposure_ev: 0.75,
        ..EditRecipe::default()
    };

    let (path, _, losses) =
        autoshade::pipeline::write_xmp(&raw, &recipe, autoshade::diag::silent()).unwrap();

    assert_eq!(path, xmp_target(&raw));
    let xmp = std::fs::read_to_string(&path).unwrap();
    assert!((autoshade::xmp::xmp_to_recipe(&xmp).exposure_ev - 0.75).abs() < 0.011);
    assert!(
        xmp.contains("autoshade-foreign"),
        "the Lightroom-only property must survive the merge"
    );
    assert_eq!(
        std::fs::read_to_string(&sibling).unwrap(),
        foreign,
        "the Lightroom sidecar itself must stay untouched"
    );
    assert!(losses.is_empty());
}

#[test]
fn a_save_with_own_masks_reports_the_foreign_mask_block_it_replaced() {
    let store = TempStore::new("write-xmp-mask-intent");
    let raw = photo(store.root(), "mask-intent.dng");
    let sibling = raw.with_extension("xmp");
    let foreign = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
    crs:PointColor="0" crs:HasSettings="True">
   <crs:MaskGroupBasedCorrections><rdf:Seq>
    <rdf:li><rdf:Description crs:What="Correction"
     crs:CorrectionActive="true">
     <crs:CorrectionMasks><rdf:Seq>
      <rdf:li crs:What="Mask/Brush"/>
     </rdf:Seq></crs:CorrectionMasks>
    </rdf:Description></rdf:li>
   </rdf:Seq></crs:MaskGroupBasedCorrections>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#;
    std::fs::write(&sibling, foreign).unwrap();
    let mut recipe = EditRecipe {
        exposure_ev: 0.75,
        ..EditRecipe::default()
    };
    recipe.masks.push(LocalAdjustment {
        mask: MaskGeometry::Radial {
            top: 0.2,
            left: 0.2,
            bottom: 0.8,
            right: 0.8,
            feather: 0.5,
            roundness: 0.0,
            flipped: false,
            angle: 0.0,
            midpoint: 50.0,
            mask_version: 2,
        },
        exposure_ev: 0.4,
        ..LocalAdjustment::default()
    });

    let (out, note, _) =
        autoshade::pipeline::write_xmp(&raw, &recipe, autoshade::diag::silent()).unwrap();

    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.contains("Mask/CircularGradient"));
    assert!(!text.contains("Mask/Brush"));
    assert!(text.contains("crs:PointColor=\"0\""));
    let note = note.expect("the replaced block must be disclosed");
    assert!(note.contains("mask block carries"), "note={note}");
    assert_eq!(std::fs::read_to_string(&sibling).unwrap(), foreign);
}

#[test]
fn the_write_path_hands_back_what_the_projection_could_not_carry() {
    let store = TempStore::new("write-xmp-mask-losses");
    let raw = photo(store.root(), "mask-losses.dng");
    let recipe = EditRecipe {
        masks: vec![
            LocalAdjustment {
                mask: MaskGeometry::Bitmap {
                    path: "out/sky.png".into(),
                },
                name: "sky".into(),
                exposure_ev: -0.5,
                ..LocalAdjustment::default()
            },
            LocalAdjustment {
                name: "grad".into(),
                exposure_ev: 0.4,
                ..LocalAdjustment::default()
            },
        ],
        ..EditRecipe::default()
    };

    let (out, _, losses) =
        autoshade::pipeline::write_xmp(&raw, &recipe, autoshade::diag::silent()).unwrap();

    assert_eq!(
        losses,
        vec![
            autoshade::xmp::MaskLoss {
                name: "sky".into(),
                reason: autoshade::xmp::MaskLossReason::Bitmap,
            },
            autoshade::xmp::MaskLoss {
                name: "sky".into(),
                reason: autoshade::xmp::MaskLossReason::RasterNotEmbedded,
            },
        ]
    );
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(text.matches("crs:What=\"Correction\"").count(), 1);
    let clean = EditRecipe {
        masks: vec![recipe.masks[1].clone()],
        ..EditRecipe::default()
    };
    let (_, _, none) =
        autoshade::pipeline::write_xmp(&raw, &clean, autoshade::diag::silent()).unwrap();
    assert!(none.is_empty(), "an exportable develop loses nothing: {none:?}");
}

#[cfg(unix)]
#[test]
fn a_failed_xmp_publish_leaves_the_previous_projection_intact() {
    let store = TempStore::new("xmp-publish-failure");
    let raw = photo(store.root(), "publish-failure.dng");
    let develop = develop_dir(&raw);
    std::fs::create_dir_all(&develop).unwrap();
    let old_recipe = EditRecipe {
        exposure_ev: 0.25,
        ..EditRecipe::default()
    };
    let (target, _, _) =
        autoshade::pipeline::write_xmp(&raw, &old_recipe, autoshade::diag::silent()).unwrap();
    let old_bytes = std::fs::read(&target).unwrap();
    std::fs::set_permissions(&develop, std::fs::Permissions::from_mode(0o555)).unwrap();

    let result = autoshade::pipeline::write_xmp(
        &raw,
        &EditRecipe { exposure_ev: 0.75, ..EditRecipe::default() },
        autoshade::diag::silent(),
    );

    std::fs::set_permissions(&develop, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(result.is_err());
    assert_eq!(std::fs::read(&target).unwrap(), old_bytes);
}

#[test]
fn a_mergeable_sidecar_merges_silently_and_keeps_the_foreign_property() {
    let store = TempStore::new("xmp-merge-silent");
    let raw = photo(store.root(), "merge-silent.dng");
    let sibling = raw.with_extension("xmp");
    std::fs::write(
        &sibling,
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\" xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\" crs:PointColor=\"0\"></rdf:Description></rdf:RDF></x:xmpmeta>",
    )
    .unwrap();

    let (path, note, _) = autoshade::pipeline::write_xmp(
        &raw,
        &EditRecipe {
            exposure_ev: 0.75,
            ..EditRecipe::default()
        },
        autoshade::diag::silent(),
    )
    .unwrap();

    assert!(
        note.is_none(),
        "a merge that worked has nothing to disclose: {note:?}"
    );
    let xmp = std::fs::read_to_string(&path).unwrap();
    assert!(
        xmp.contains("crs:PointColor=\"0\""),
        "the Lightroom-only property must survive the merge"
    );
}

#[test]
fn an_unmergeable_sidecar_drops_the_foreign_property_and_names_what_went() {
    let store = TempStore::new("xmp-unmergeable-loss");
    let raw = photo(store.root(), "unmergeable.dng");
    let sibling = raw.with_extension("xmp");
    // An UNTERMINATED description is markup the splicer cannot account for.
    std::fs::write(
        &sibling,
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\" xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\" crs:PointColor=\"0\">\n",
    )
    .unwrap();

    let (path, note, _) = autoshade::pipeline::write_xmp(
        &raw,
        &EditRecipe {
            exposure_ev: 0.75,
            ..EditRecipe::default()
        },
        autoshade::diag::silent(),
    )
    .unwrap();

    let xmp = std::fs::read_to_string(&path).unwrap();
    assert!(
        (autoshade::xmp::xmp_to_recipe(&xmp).exposure_ev - 0.75).abs() < 0.011,
        "the save still happens instead of failing"
    );
    assert!(
        !xmp.contains("crs:PointColor"),
        "a regenerated file carries none of the base's properties"
    );
    let note = note.expect("the loss must be disclosed, not silent");
    assert!(note.contains("regenerated"), "the note names what happened: {note}");
    assert!(
        note.contains("creative Look"),
        "the note names what the regeneration really costs: {note}"
    );
    assert!(
        !note.contains("camera profile"),
        "the profile is carried now, so naming it would be a false disclosure: {note}"
    );
}

#[test]
fn an_empty_sidecar_beside_the_raw_is_not_a_loss() {
    let store = TempStore::new("xmp-empty-base");
    let raw = photo(store.root(), "empty-base.dng");
    let sibling = raw.with_extension("xmp");
    let recipe = EditRecipe {
        exposure_ev: 0.75,
        ..EditRecipe::default()
    };

    std::fs::write(&sibling, b"").unwrap();
    let (_, note, _) =
        autoshade::pipeline::write_xmp(&raw, &recipe, autoshade::diag::silent()).unwrap();
    assert!(
        note.is_none(),
        "a zero-byte sidecar carries nothing to disclose: {note:?}"
    );

    std::fs::write(&sibling, b"  \n\t\n").unwrap();
    let (_, note, _) =
        autoshade::pipeline::write_xmp(&raw, &recipe, autoshade::diag::silent()).unwrap();
    assert!(note.is_none(), "whitespace is not a merge base: {note:?}");
}

#[test]
fn a_baked_photos_neighbour_xmp_is_not_interpreted() {
    let store = TempStore::new("xmp-baked-neighbour");
    let baked = photo(store.root(), "baked.png");
    std::fs::write(
        baked.with_extension("xmp"),
        "<rdf:Description rdf:about=\"\" xmlns:crs=\"c\" crs:PointColor=\"0\">\n",
    )
    .unwrap();

    let (_, note, _) = autoshade::pipeline::write_xmp(
        &baked,
        &EditRecipe {
            exposure_ev: 0.75,
            ..EditRecipe::default()
        },
        autoshade::diag::silent(),
    )
    .unwrap();

    assert!(
        note.is_none(),
        "a baked photo's neighbour .xmp is someone else's file: {note:?}"
    );
}

#[test]
fn a_ratings_sidecar_merges_silently_and_survives_a_resave() {
    let store = TempStore::new("xmp-ratings");
    let raw = photo(store.root(), "ratings.dng");
    let sibling = raw.with_extension("xmp");
    let ratings = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n \
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  \
         <rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
         xmp:Rating=\"5\" xmp:Label=\"Green\"></rdf:Description>\n \
         </rdf:RDF>\n</x:xmpmeta>\n";
    std::fs::write(&sibling, ratings).unwrap();
    let recipe = EditRecipe {
        exposure_ev: 0.75,
        ..EditRecipe::default()
    };

    let (out, note, _) =
        autoshade::pipeline::write_xmp(&raw, &recipe, autoshade::diag::silent()).unwrap();
    assert!(
        note.is_none(),
        "a foreign sidecar we can merge has no loss to report: {note:?}"
    );
    let merged = std::fs::read_to_string(&out).unwrap();
    assert!(merged.contains("xmp:Rating=\"5\""), "the rating survives: {merged}");
    assert!(merged.contains("xmp:Label=\"Green\""), "the label survives: {merged}");
    assert!(
        (autoshade::xmp::xmp_to_recipe(&merged).exposure_ev - 0.75).abs() < 0.011,
        "our settings landed: {merged}"
    );
    assert_eq!(
        std::fs::read_to_string(&sibling).unwrap(),
        ratings,
        "the sidecar beside the RAW is never written"
    );

    let (out2, note, _) =
        autoshade::pipeline::write_xmp(&raw, &recipe, autoshade::diag::silent()).unwrap();
    let again = std::fs::read_to_string(&out2).unwrap();
    assert!(
        note.is_none(),
        "the second save has nothing to disclose either: {note:?}"
    );
    assert_eq!(
        again.matches("crs:Exposure2012=").count(),
        1,
        "one settings block, not two: {again}"
    );
    assert!(again.contains("xmp:Rating=\"5\""), "the rating survives the re-save: {again}");
}

#[test]
fn the_settings_block_lands_after_the_real_root_not_a_quoted_one() {
    let store = TempStore::new("xmp-quoted-root");
    let raw = photo(store.root(), "quoted.dng");
    let sibling = raw.with_extension("xmp");
    let recipe = EditRecipe {
        exposure_ev: 0.75,
        ..EditRecipe::default()
    };

    for quoted in [
        "<!-- template root: <rdf:RDF xmlns:rdf=\"x\"> -->\n",
        "<![CDATA[ sample: <rdf:RDF xmlns:rdf=\"x\"> ]]>\n",
        "<?doc <rdf:RDF xmlns:rdf=\"x\"> ?>\n",
    ] {
        std::fs::write(
            &sibling,
            format!(
                "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n{quoted}\
                 <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  \
                 <rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
                 xmp:Rating=\"4\"></rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n"
            ),
        )
        .unwrap();
        let (out, _, _) =
            autoshade::pipeline::write_xmp(&raw, &recipe, autoshade::diag::silent()).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        let settings = text
            .find("crs:Exposure2012")
            .expect("our settings landed somewhere");
        let real_root = text.rfind("<rdf:RDF").expect("the real root survives");
        assert!(
            settings > real_root,
            "the settings block was spliced into quoted text ({quoted:?}): {text}"
        );
        assert!(
            text.contains("xmp:Rating=\"4\""),
            "the user's rating survives ({quoted:?}): {text}"
        );
    }
}

#[test]
fn an_oversized_sidecar_is_disclosed_and_the_save_falls_back_to_our_projection() {
    let store = TempStore::new("xmp-oversized-sidecar");
    let raw = photo(store.root(), "oversized.dng");
    let sibling = raw.with_extension("xmp");
    std::fs::write(
        &sibling,
        "<rdf:Description rdf:about=\"\" \
         xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\" \
         crs:PointColor=\"0\"></rdf:Description>\n",
    )
    .unwrap();
    let r1 = EditRecipe {
        exposure_ev: 0.5,
        ..EditRecipe::default()
    };
    let (_, note, _) =
        autoshade::pipeline::write_xmp(&raw, &r1, autoshade::diag::silent()).unwrap();
    assert!(
        note.is_none(),
        "the mergeable base has nothing to disclose: {note:?}"
    );

    let mut big = String::with_capacity(16 * 1024 * 1024 + 64);
    big.push_str("<x:xmpmeta>");
    while big.len() <= 16 * 1024 * 1024 {
        big.push_str("<!-- pad -->");
    }
    std::fs::write(&sibling, &big).unwrap();

    let r2 = EditRecipe {
        exposure_ev: 0.75,
        ..EditRecipe::default()
    };
    let (out, note, _) =
        autoshade::pipeline::write_xmp(&raw, &r2, autoshade::diag::silent()).unwrap();

    let text = std::fs::read_to_string(&out).unwrap();
    assert!(
        (autoshade::xmp::xmp_to_recipe(&text).exposure_ev - 0.75).abs() < 0.011,
        "the save still happens instead of failing"
    );
    assert!(
        text.contains("crs:PointColor=\"0\""),
        "the previous projection carries forward what the first merge preserved: {text}"
    );
    let note = note.expect("an unreadable Lightroom sidecar must be disclosed");
    assert!(
        note.contains("oversized.xmp") && note.contains("16 MiB"),
        "the note names the file and the reason: {note}"
    );
}

#[test]
fn an_unaccountable_base_is_named_in_the_note_as_untouched() {
    let store = TempStore::new("xmp-base-named");
    let raw = photo(store.root(), "base-named.dng");
    let sibling = raw.with_extension("xmp");
    std::fs::write(
        &sibling,
        "<rdf:Description rdf:about=\"\" \
         xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\" \
         crs:PointColor=\"0\">\n",
    )
    .unwrap();

    let (_, note, _) = autoshade::pipeline::write_xmp(
        &raw,
        &EditRecipe {
            exposure_ev: 0.75,
            ..EditRecipe::default()
        },
        autoshade::diag::silent(),
    )
    .unwrap();

    let note = note.expect("an unaccountable base is a real loss");
    assert!(
        note.contains("base-named.xmp"),
        "the note names the base sidecar, not only the output: {note}"
    );
    assert!(
        note.contains("untouched"),
        "the note is honest that the base was not modified: {note}"
    );
}

#[test]
fn an_unmergeable_sidecar_is_regenerated_with_a_loss_note() {
    let store = TempStore::new("xmp-regenerate");
    let raw = photo(store.root(), "regenerate.dng");
    let out = raw.with_extension("xmp");
    std::fs::write(
        &out,
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:crs="urn:not-camera-raw" crs:Exposure2012="0"/></rdf:RDF></x:xmpmeta>"#,
    )
    .unwrap();
    let recipe = EditRecipe {
        exposure_ev: 0.5,
        ..EditRecipe::default()
    };
    let diag = autoshade::diag::Diag::about(autoshade::diag::silent(), &raw);

    let (path, note, _) = autoshade::pipeline::write_xmp_at(out, &recipe, &diag).unwrap();

    assert_eq!(path, raw.with_extension("xmp"));
    assert!(note.as_deref().is_some_and(|text| text.contains("regenerated")));
    let written = std::fs::read_to_string(path).unwrap();
    assert!((autoshade::xmp::xmp_to_recipe(&written).exposure_ev - 0.5).abs() < 0.011);
}

#[test]
fn saved_local_settings_round_trip_through_the_per_user_store() {
    let store = TempStore::new("settings-roundtrip");
    let settings = LocalSettings {
        analysis_model: Some("synthetic-analysis".to_string()),
        image_model: Some("synthetic-vision".to_string()),
        ..LocalSettings::default()
    };

    let path = save_local_settings(&settings).unwrap();

    assert_eq!(path, local_settings_path());
    assert!(path.starts_with(store.root()));
    let loaded = load_local_settings();
    assert_eq!(loaded.analysis_model, settings.analysis_model);
    assert_eq!(loaded.image_model, settings.image_model);
}

#[test]
fn updating_one_local_setting_preserves_the_others() {
    let _store = TempStore::new("settings-merge");
    save_local_settings(&LocalSettings {
        image_model: Some("keep-this-model".to_string()),
        ..LocalSettings::default()
    })
    .unwrap();

    update_local_settings(|settings| {
        settings.analysis_model = Some("new-analysis-model".to_string());
    })
    .unwrap();

    let loaded = load_local_settings();
    assert_eq!(loaded.analysis_model.as_deref(), Some("new-analysis-model"));
    assert_eq!(loaded.image_model.as_deref(), Some("keep-this-model"));
}

#[cfg(unix)]
#[test]
fn saved_local_settings_are_private_to_the_user() {
    use std::os::unix::fs::PermissionsExt;

    let _store = TempStore::new("settings-private");

    let path = save_local_settings(&LocalSettings::default()).unwrap();

    let mode = std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

fn strip_record(kind: &str) -> VariantsRecord {
    VariantsRecord {
        extra: Default::default(),
        active_id: None,
        active_name: None,
        v: 1,
        active_kind: kind.to_string(),
        active_pos: 0,
        others: Vec::new(),
    }
}

#[test]
fn a_develop_over_ai_pixels_forks_the_record_and_keeps_the_pristine_card() {
    let store = TempStore::new("ai-fork");
    let raw = photo(store.root(), "_ai_fork.arw");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).expect("develop dir is creatable");
    let master = dev.join("reimagine.png");
    std::fs::write(&master, b"png").expect("master is writable");
    std::fs::write(pixel_source_path(&raw), pixel_source_record_bytes(&raw, &master, true).unwrap())
        .expect("pixel source record is writable");
    let edits = EditRecipe { contrast: 7.0, ..EditRecipe::default() };
    let neutral = EditRecipe::default();
    let member = |recipe: &EditRecipe, master: &Path| {
        variants_member(&raw, ActiveWrite::DevelopOnAiPixels { recipe, master }).unwrap()
    };
    let record = |m: CommitMember| -> VariantsRecord {
        let CommitMember::Write(b) = m else { panic!("expected a written record") };
        serde_json::from_slice(&b).unwrap()
    };

    assert!(matches!(member(&edits, &master), CommitMember::Keep), "no record: nothing to keep truthful");

    write_variants(
        &raw,
        &VariantsRecord {
            extra: Default::default(),
            v: 1,
            active_kind: "generated".into(),
            active_pos: 1,
            active_id: Some("g1".into()),
            active_name: Some("sky".into()),
            others: vec![VariantEntry {
                extra: Default::default(),
                kind: "original".into(),
                recipe: EditRecipe { exposure_ev: 0.4, ..EditRecipe::default() },
                origin: None,
                id: Some("original".into()),
                name: None,
            }],
        },
    )
    .unwrap();
    assert!(
        matches!(member(&neutral, &master), CommitMember::Keep),
        "a neutral develop over its own master is the pristine card"
    );
    let forked = record(member(&edits, &master));
    assert_eq!(forked.active_kind, "edited");
    assert_eq!(forked.active_pos, 2);
    assert_eq!(forked.active_id, None, "an edited card is born without an identity to inherit");
    assert_eq!(forked.active_name, None);
    assert_eq!(forked.others.len(), 2);
    assert_eq!(forked.others[0].kind, "original", "the negative keeps its place");
    assert_eq!(forked.others[1].kind, "generated");
    assert_eq!(forked.others[1].id.as_deref(), Some("g1"), "the pristine card keeps its identity");
    assert_eq!(forked.others[1].name.as_deref(), Some("sky"), "and its name");
    assert!(forked.others[1].recipe.is_noop(), "and stays neutral");
    assert_eq!(
        forked.others[1].origin.as_deref(),
        Some(Path::new("reimagine.png")),
        "on its raster, relativized by the record writer"
    );

    write_variants(&raw, &forked).unwrap();
    assert!(
        matches!(member(&edits, &master), CommitMember::Keep),
        "the develop inside the edited card is replaced, the card stands"
    );
    assert!(
        matches!(member(&neutral, &master), CommitMember::Keep),
        "an edited card back at neutral keeps its word"
    );

    let master2 = dev.join("reimagine-2.png");
    std::fs::write(&master2, b"png").expect("second master is writable");
    let regenerated = record(member(&edits, &master2));
    assert_eq!(regenerated.active_kind, "edited");
    assert_eq!(regenerated.active_pos, 3);
    assert_eq!(regenerated.others.len(), 3);
    assert_eq!(regenerated.others[2].kind, "generated");
    assert_eq!(regenerated.others[2].origin.as_deref(), Some(Path::new("reimagine-2.png")));

    write_variants(&raw, &strip_record("original")).unwrap();
    let taken = record(member(&edits, &master));
    assert_eq!(taken.active_kind, "edited");
    assert_eq!(taken.active_pos, 1);
    assert_eq!(taken.active_id, None);
    assert_eq!(taken.others.len(), 1);
    assert_eq!(taken.others[0].kind, "generated");
    assert_eq!(taken.others[0].origin.as_deref(), Some(Path::new("reimagine.png")));
    assert_eq!(record(member(&neutral, &master)).active_kind, "generated");
}

fn commit_sum(bytes: &[u8]) -> String {
    format!("{:016x}", fnv1a64_reference(bytes))
}

#[test]
fn a_half_applied_commit_finishes_instead_of_tearing() {
    let store = TempStore::new("commit-half");
    let raw = photo(store.root(), "_commit_half.arw");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).expect("develop dir is creatable");
    let m1 = dev.join("m1.png");
    std::fs::write(&m1, b"px-one").expect("master is writable");
    let r2 = b"gen2-recipe".to_vec();
    std::fs::write(recipe_target(&raw), &r2).expect("recipe is writable");
    std::fs::write(dev.join("recipe.json.bak"), b"gen1-recipe").expect("bak is writable");
    std::fs::write(pixel_source_path(&raw), pixel_source_record_bytes(&raw, &m1, false).unwrap())
        .expect("pixel source record is writable");

    let cdir = dev.join(".commit");
    std::fs::create_dir_all(&cdir).expect("stage is creatable");
    std::fs::write(cdir.join("recipe.json"), &r2).expect("staged recipe is writable");
    let manifest = serde_json::json!({
        "v": 1, "recipe": "write", "pixels": "clear", "variants": "keep",
        "sums": { "recipe.json": commit_sum(&r2) },
    });
    std::fs::write(cdir.join("COMMIT"), serde_json::to_vec(&manifest).unwrap())
        .expect("marker is writable");

    recover_orphan_baks(&raw).expect("the replay converges");

    assert_eq!(std::fs::read(recipe_target(&raw)).unwrap(), r2);
    assert_eq!(
        std::fs::read(dev.join("recipe.json.bak")).unwrap(),
        b"gen1-recipe",
        "the idempotent replay must not re-retire the new bytes over gen1's .bak"
    );
    assert!(!pixel_source_path(&raw).exists(), "the pixels clear finished");
    assert!(!cdir.exists(), "the stage is consumed");
}

#[test]
fn the_projection_replays_with_its_generation() {
    let store = TempStore::new("commit-projection");
    let raw = photo(store.root(), "_commit_projection.arw");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).expect("develop dir is creatable");
    std::fs::write(recipe_target(&raw), b"gen1-recipe").unwrap();
    std::fs::write(xmp_target(&raw), b"<x:xmpmeta>gen1</x:xmpmeta>").unwrap();
    let cdir = dev.join(".commit");
    let stage = |recipe: &[u8], xmp: Option<&[u8]>, word: &str| {
        std::fs::create_dir_all(&cdir).unwrap();
        std::fs::write(cdir.join("recipe.json"), recipe).unwrap();
        let mut sums = serde_json::Map::new();
        sums.insert("recipe.json".into(), commit_sum(recipe).into());
        if let Some(x) = xmp {
            std::fs::write(cdir.join("projection.xmp"), x).unwrap();
            sums.insert("projection.xmp".into(), commit_sum(x).into());
        }
        let mut manifest = serde_json::json!({
            "v": 1, "recipe": "write", "pixels": "keep", "variants": "keep", "sums": sums,
        });
        if !word.is_empty() {
            manifest["xmp"] = word.into();
        }
        std::fs::write(cdir.join("COMMIT"), serde_json::to_vec(&manifest).unwrap()).unwrap();
    };

    stage(b"gen2-recipe", Some(b"<x:xmpmeta>gen2</x:xmpmeta>"), "write");
    recover_orphan_baks(&raw).unwrap();
    assert_eq!(std::fs::read(recipe_target(&raw)).unwrap(), b"gen2-recipe");
    assert_eq!(
        std::fs::read(xmp_target(&raw)).unwrap(),
        b"<x:xmpmeta>gen2</x:xmpmeta>",
        "the projection rolled forward with its recipe"
    );
    assert!(!cdir.exists(), "the stage is consumed");

    stage(b"gen3-recipe", None, "clear");
    recover_orphan_baks(&raw).unwrap();
    assert_eq!(std::fs::read(recipe_target(&raw)).unwrap(), b"gen3-recipe");
    assert!(!xmp_target(&raw).exists(), "a stale projection dies with the generation that has none");

    std::fs::write(xmp_target(&raw), b"<x:xmpmeta>standing</x:xmpmeta>").unwrap();
    stage(b"gen4-recipe", None, "");
    recover_orphan_baks(&raw).unwrap();
    assert_eq!(std::fs::read(recipe_target(&raw)).unwrap(), b"gen4-recipe");
    assert_eq!(
        std::fs::read(xmp_target(&raw)).unwrap(),
        b"<x:xmpmeta>standing</x:xmpmeta>",
        "a marker from before the member existed keeps the projection"
    );

    assert!(recorded_pixel_source(&raw).is_none(), "no record at all");
    let gone = dev.join("nowhere.png");
    std::fs::write(pixel_source_path(&raw), pixel_source_record_bytes(&raw, &gone, true).unwrap())
        .unwrap();
    assert!(read_pixel_source(&raw).is_none(), "premise: the recorded master does not resolve");
    let (recorded, generated) =
        recorded_pixel_source(&raw).expect("the RECORD says generated, resolvable or not");
    assert!(generated);
    assert_eq!(recorded.file_name().and_then(|n| n.to_str()), Some("nowhere.png"));
    std::fs::write(pixel_source_path(&raw), pixel_source_record_bytes(&raw, &gone, false).unwrap())
        .unwrap();
    assert_eq!(
        recorded_pixel_source(&raw).map(|(_, g)| g),
        Some(false),
        "an in-place master is a source develop"
    );
}

#[test]
fn a_committed_generation_replays_over_a_stale_triple() {
    let store = TempStore::new("commit-replay");
    let raw = photo(store.root(), "_commit_replay.arw");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).expect("develop dir is creatable");
    let m1 = dev.join("m1.png");
    let m2 = dev.join("m2.png");
    std::fs::write(&m1, b"px-one").unwrap();
    std::fs::write(&m2, b"px-two").unwrap();
    std::fs::write(recipe_target(&raw), b"gen1-recipe").unwrap();
    std::fs::write(pixel_source_path(&raw), pixel_source_record_bytes(&raw, &m1, false).unwrap())
        .unwrap();
    std::fs::write(variants_path(&raw), variants_record_bytes(&raw, &strip_record("fitted")).unwrap())
        .unwrap();

    let cdir = dev.join(".commit");
    std::fs::create_dir_all(&cdir).unwrap();
    let r2 = b"gen2-recipe".to_vec();
    let p2 = pixel_source_record_bytes(&raw, &m2, false).unwrap();
    let v2 = variants_record_bytes(&raw, &strip_record("generated")).unwrap();
    std::fs::write(cdir.join("recipe.json"), &r2).unwrap();
    std::fs::write(cdir.join("pixels.json"), &p2).unwrap();
    std::fs::write(cdir.join("variants.json"), &v2).unwrap();
    let manifest = serde_json::json!({
        "v": 1, "recipe": "write", "pixels": "write", "variants": "write",
        "sums": {
            "recipe.json": commit_sum(&r2),
            "pixels.json": commit_sum(&p2),
            "variants.json": commit_sum(&v2),
        },
    });
    std::fs::write(cdir.join("COMMIT"), serde_json::to_vec(&manifest).unwrap()).unwrap();

    recover_orphan_baks(&raw).unwrap();

    assert_eq!(std::fs::read(recipe_target(&raw)).unwrap(), r2, "recipe rolled forward");
    assert_eq!(
        std::fs::read(dev.join("recipe.json.bak")).unwrap(),
        b"gen1-recipe",
        "the previous generation retired to its .bak"
    );
    let (master, generated) = read_pixel_source(&raw).expect("gen2 master restored");
    assert_eq!(master.file_name().unwrap().to_str().unwrap(), "m2.png");
    assert!(!generated);
    match read_variants_checked(&raw) {
        VariantsRead::Strip(rec) => assert_eq!(rec.active_kind, "generated"),
        _ => panic!("gen2 strip must be readable"),
    }
    assert!(!cdir.exists(), "the stage is consumed");
}

fn stage_manifest(dev: &Path, members: &[(&str, &[u8])], manifest: serde_json::Value) {
    let cdir = dev.join(".commit");
    std::fs::create_dir_all(&cdir).expect("stage is creatable");
    for (name, bytes) in members {
        std::fs::write(cdir.join(name), bytes).expect("staged member is writable");
    }
    std::fs::write(cdir.join("COMMIT"), serde_json::to_vec(&manifest).unwrap())
        .expect("marker is writable");
}

#[test]
fn an_unmarked_stage_rolls_back() {
    let store = TempStore::new("commit-unmarked");
    let raw = photo(store.root(), "_commit_unmarked.arw");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).expect("develop dir is creatable");
    std::fs::write(recipe_target(&raw), b"gen1-recipe").unwrap();
    let cdir = dev.join(".commit");
    std::fs::create_dir_all(&cdir).expect("stage is creatable");
    std::fs::write(cdir.join("recipe.json"), b"gen2-recipe").unwrap();

    recover_orphan_baks(&raw).unwrap();

    assert_eq!(
        std::fs::read(recipe_target(&raw)).unwrap(),
        b"gen1-recipe",
        "a stage the crash caught before the marker is no commitment at all"
    );
    assert!(!cdir.exists(), "the unmarked stage is discarded");
}

#[test]
fn a_corrupt_commit_refuses_loudly_and_keeps_the_evidence() {
    let store = TempStore::new("commit-corrupt");
    let raw = photo(store.root(), "_commit_corrupt.arw");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).expect("develop dir is creatable");
    std::fs::write(recipe_target(&raw), b"gen1-recipe").unwrap();
    stage_manifest(
        &dev,
        &[("recipe.json", b"gen2-recipe")],
        serde_json::json!({
            "v": 1, "recipe": "write", "pixels": "keep", "variants": "keep",
            "sums": { "recipe.json": commit_sum(b"different bytes entirely") },
        }),
    );

    let err = recover_orphan_baks(&raw).expect_err("a sum mismatch must refuse");
    assert!(
        err.to_string().contains("delete that directory"),
        "the refusal names the remedy: {err}"
    );
    assert_eq!(
        std::fs::read(recipe_target(&raw)).unwrap(),
        b"gen1-recipe",
        "nothing was published from the suspect stage"
    );
    assert!(dev.join(".commit").exists(), "the evidence stays for the user to inspect");
}

#[test]
fn a_committed_clear_takes_the_retired_bak_with_it() {
    let store = TempStore::new("commit-clear-bak");
    let raw = photo(store.root(), "_commit_clear_bak.arw");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).expect("develop dir is creatable");
    let m1 = dev.join("m1.png");
    std::fs::write(&m1, b"px-one").unwrap();
    std::fs::write(recipe_target(&raw), b"gen1-recipe").unwrap();
    std::fs::write(dev.join("pixels.json.bak"), pixel_source_record_bytes(&raw, &m1, false).unwrap())
        .unwrap();
    stage_manifest(
        &dev,
        &[],
        serde_json::json!({
            "v": 1, "recipe": "keep", "pixels": "clear", "variants": "keep", "sums": {},
        }),
    );

    recover_orphan_baks(&raw).unwrap();

    assert!(!pixel_source_path(&raw).exists(), "the cleared member stays cleared");
    assert!(!dev.join("pixels.json.bak").exists(), "no resurrection bait survives");
    assert!(!has_pixel_source(&raw));
    assert!(!dev.join(".commit").exists());
}

#[test]
fn a_cleared_develop_takes_its_pending_commit_with_it() {
    let store = TempStore::new("commit-vs-clear");
    let raw = photo(store.root(), "_commit_vs_clear.arw");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).expect("develop dir is creatable");
    std::fs::write(recipe_target(&raw), b"gen1-recipe").unwrap();
    let r2 = b"gen2-recipe".to_vec();
    stage_manifest(
        &dev,
        &[("recipe.json", &r2)],
        serde_json::json!({
            "v": 1, "recipe": "write", "pixels": "keep", "variants": "keep",
            "sums": { "recipe.json": commit_sum(&r2) },
        }),
    );
    std::fs::write(dev.join("clear.pending"), b"develop clear in progress\n").unwrap();

    recover_orphan_baks(&raw).unwrap();

    assert!(!recipe_target(&raw).exists(), "the clear won: no replay");
    assert!(!dev.join(".commit").exists(), "the crashed commit died with the clear");
    assert!(dev.join("cleared.txt").exists());
    assert!(!dev.join("clear.pending").exists());
}

#[test]
fn a_network_or_device_origin_is_never_restored_and_a_share_mask_ref_is_disabled() {
    use autoshade::recipe::MaskGeometry;
    let store = TempStore::new("unc-origin");
    let photo = photo(store.root(), "DSC_UNC.ARW");
    let dev = develop_dir(&photo);
    std::fs::create_dir_all(&dev).expect("develop dir is creatable");
    std::fs::write(
        pixel_source_path(&photo),
        br#"{"origin": "\\\\attacker\\share\\master.png", "kind": "inplace"}"#,
    )
    .unwrap();
    assert!(
        read_pixel_source(&photo).is_none(),
        "a UNC origin must not be restored (nor probed)"
    );

    let mut r = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap { path: r"\\attacker\share\mask.png".into() },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    resolve_mask_paths(&mut r, &dev);
    let MaskGeometry::Bitmap { path } = &r.masks[0].mask else {
        panic!("geometry kind must survive");
    };
    assert!(
        path.ends_with(".invalid-mask-reference"),
        "the share ref must be repointed at the never-existing sentinel: {path}"
    );
}

#[test]
fn a_newer_lightroom_sidecar_is_snapshotted_before_a_programmatic_write() {
    let store = TempStore::new("lr-backup");
    let raw = photo(store.root(), "_store_lr_backup.arw");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).expect("develop dir is creatable");
    let stored = EditRecipe { exposure_ev: 0.5, ..EditRecipe::default() };
    std::fs::write(recipe_target(&raw), serde_json::to_string(&stored).unwrap()).unwrap();
    let lr = raw.with_extension("xmp");
    let lr_text = autoshade::xmp::recipe_to_xmp(&EditRecipe {
        contrast: 33.0,
        ..EditRecipe::default()
    });
    std::fs::write(&lr, &lr_text).unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&lr)
        .unwrap()
        .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(3600))
        .unwrap();

    let incoming = EditRecipe { exposure_ev: 1.5, ..EditRecipe::default() };
    let n = backup_saved_develop(&raw, Some(&incoming)).unwrap();
    assert_eq!(n, Some(2), "two snapshots: the store develop, then the newer sidecar");
    assert_eq!(list_versions(&raw), vec![1, 2]);
    let v1: EditRecipe =
        serde_json::from_str(&std::fs::read_to_string(version_target(&raw, 1)).unwrap()).unwrap();
    assert_eq!(v1.exposure_ev, 0.5, "v1 is the store develop (older intent)");
    let stem = autoshade::pipeline::stem(&raw);
    assert_eq!(
        std::fs::read_to_string(dev.join(format!("v2.{stem}.xmp"))).unwrap(),
        lr_text,
        "v2 carries the sidecar's lossless bytes (newer intent)"
    );

    std::fs::write(recipe_target(&raw), serde_json::to_string(&incoming).unwrap()).unwrap();
    let versions_before = list_versions(&raw);
    let again = backup_saved_develop(&raw, Some(&incoming)).unwrap();
    assert_eq!(again, None, "nothing new to snapshot");
    assert_eq!(list_versions(&raw), versions_before);
    assert_eq!(std::fs::read_to_string(&lr).unwrap(), lr_text, "the sidecar is never touched");
}

#[test]
fn a_sidecar_only_develop_is_snapshotted_and_a_neutral_one_is_not() {
    let store = TempStore::new("lr-only-backup");
    let raw = photo(store.root(), "_store_lr_only.arw");
    let dev = develop_dir(&raw);
    let lr = raw.with_extension("xmp");
    let lr_text = autoshade::xmp::recipe_to_xmp(&EditRecipe {
        contrast: 12.0,
        ..EditRecipe::default()
    });
    std::fs::write(&lr, &lr_text).unwrap();

    let n = backup_saved_develop(&raw, None).unwrap();
    assert_eq!(n, Some(1), "the sidecar IS the develop and is preserved");
    let stem = autoshade::pipeline::stem(&raw);
    assert_eq!(std::fs::read_to_string(dev.join(format!("v1.{stem}.xmp"))).unwrap(), lr_text);

    let raw2 = photo(store.root(), "_store_lr_neutral.arw");
    std::fs::write(raw2.with_extension("xmp"), b"<x:xmpmeta/>").unwrap();
    assert_eq!(backup_saved_develop(&raw2, None).unwrap(), None, "a neutral sidecar is not a save");
    assert!(list_versions(&raw2).is_empty());
}

#[test]
fn a_gallery_import_restores_the_bak_survivor_before_publishing_legacy_bytes() {
    let store = TempStore::with_legacy("import-bak");
    let (store, legacy_out) = (store.0, store.1);
    let raw = photo(store.root(), "_import_bak.arw");
    let dev = develop_dir(&raw);
    std::fs::create_dir_all(&dev).expect("develop dir is creatable");

    let survivor = EditRecipe { exposure_ev: 0.9, ..EditRecipe::default() };
    std::fs::write(
        dev.join("recipe.json.bak"),
        serde_json::to_string_pretty(&survivor).unwrap(),
    )
    .unwrap();
    let older = EditRecipe { exposure_ev: 0.1, ..EditRecipe::default() };
    std::fs::write(
        legacy_out.join(format!("{}.recipe.json", autoshade::pipeline::stem(&raw))),
        serde_json::to_string_pretty(&older).unwrap(),
    )
    .unwrap();

    migrate_legacy_from_many(&legacy_out, std::slice::from_ref(&raw));

    let live: EditRecipe =
        serde_json::from_str(&std::fs::read_to_string(recipe_target(&raw)).unwrap()).unwrap();
    assert!(
        (live.exposure_ev - 0.9).abs() < 1e-6,
        "the .bak survivor is the develop, not the older legacy bytes: {}",
        live.exposure_ev
    );
    assert!(!dev.join("recipe.json.bak").exists(), "the restored survivor consumed its .bak");
}
