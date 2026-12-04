use std::path::Path;

use autoshade::recipe::EditRecipe;

mod support;

fn scratch_photo(tree: &support::TempTree, tag: &str) -> std::path::PathBuf {
    let raw = tree.path().join(format!("{tag}.arw"));
    std::fs::write(&raw, b"raw").unwrap();
    let _ = std::fs::remove_dir_all(autoshade::store::develop_dir(&raw));
    raw
}

fn scratch_baked_photo(tree: &support::TempTree, tag: &str, w: u32, h: u32) -> std::path::PathBuf {
    let p = tree.path().join(format!("{tag}.png"));
    image::GrayImage::new(w, h).save(&p).unwrap();
    let _ = std::fs::remove_dir_all(autoshade::store::develop_dir(&p));
    p
}

fn brush_mask(radius: f32, dabs: &str) -> autoshade::recipe::MaskGeometry {
    autoshade::recipe::MaskGeometry::Brush {
        name: "Brush 1".into(),
        blend_mode: 0,
        value: 1.0,
        inverted: false,
        strokes: vec![autoshade::recipe::BrushStroke {
            radius,
            dabs: dabs.into(),
            ..Default::default()
        }],
    }
}

fn develop_listing(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn store_env(tree: &support::TempTree) -> support::ScopedEnv {
    let mut env = support::ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    env
}

fn washed_curve() -> Vec<[f32; 2]> {
    vec![
        [0.0, 0.0],
        [0.55, 0.10],
        [0.80, 0.55],
        [1.0, 1.0],
    ]
}

#[test]
fn a_curve_saved_under_an_earlier_era_is_re_estimated_and_an_empty_one_is_not() {
    use autoshade::recipe::CALIB_ERA;

    // Era 1's washed fingerprint and a curve the old shape rule left alone:
    // the ERA decides now, not the shape.
    let washed = washed_curve();
    let tuned = vec![
        [0.0, 0.0],
        [0.126, 0.29],
        [0.31, 0.55],
        [0.493, 0.78],
        [1.0, 1.0],
    ];
    assert!(autoshade::pipeline::base_curve_is_pre_era(1, &washed));
    assert!(
        autoshade::pipeline::base_curve_is_pre_era(1, &tuned),
        "the shape no longer decides; the era does"
    );
    assert!(
        autoshade::pipeline::base_curve_is_pre_era(2, &tuned),
        "an era-2 pixel-histogram estimate too"
    );
    // Era-stamped recipes are never second-guessed, whatever they hold.
    assert!(
        !autoshade::pipeline::base_curve_is_pre_era(CALIB_ERA, &washed),
        "an era stamp is trusted"
    );
    assert!(!autoshade::pipeline::base_curve_is_pre_era(CALIB_ERA + 1, &washed));
    // Nothing to judge: no curve, or endpoints only.
    assert!(!autoshade::pipeline::base_curve_is_pre_era(1, &[]));
    assert!(!autoshade::pipeline::base_curve_is_pre_era(
        2,
        &[[0.0, 0.0], [1.0, 1.0]]
    ));
}

#[test]
fn repair_leaves_curve_and_stamp_alone_when_no_estimate_can_be_produced() {
    // An unreadable RAW yields NO answer: the washed curve AND the era-1
    // stamp both survive, so the next reader retries instead of trusting a
    // laundered stamp.
    let raw = Path::new("no-such-file-ever.arw");
    let washed = washed_curve();
    let mut recipe = EditRecipe {
        version: 1,
        base_curve: washed.clone(),
        ..EditRecipe::default()
    };

    let note = autoshade::pipeline::repair_pre_era_base_curve(raw, &mut recipe);

    assert!(note.is_none(), "an inability is not a repair");
    assert_eq!(recipe.base_curve, washed, "an inability must not touch the curve");
    assert_eq!(recipe.version, 1, "nor launder the stamp");
}

#[test]
fn coord_frame_migration_gates() {
    use autoshade::recipe::{Crop, COORD_ERA};

    // (1) An era-current recipe is never looked at again, not even to stat the
    // photo: this is what keeps a browser- or AI-authored crop from being
    // turned twice.
    let mut current = EditRecipe {
        coord_era: COORD_ERA,
        crop: Some(Crop {
            left: 0.1,
            top: 0.2,
            right: 0.8,
            bottom: 0.9,
        }),
        ..EditRecipe::default()
    };
    let before = current.clone();
    assert!(
        autoshade::pipeline::migrate_recipe_coord_frame(
            Path::new("no-such-file-ever.arw"),
            &mut current
        )
        .unwrap()
        .is_none()
    );
    assert_eq!(current, before, "an era-current recipe must be untouched");

    // (2) A baked image was oriented at decode long before this era, so its
    // saved coordinates are already display-frame: stamped silently.
    let mut baked = EditRecipe {
        coord_era: 0,
        ..EditRecipe::default()
    };
    assert!(
        autoshade::pipeline::migrate_recipe_coord_frame(Path::new("photo.jpg"), &mut baked)
            .unwrap()
            .is_none()
    );
    assert_eq!(baked.coord_era, COORD_ERA, "a non-RAW is stamped, not left to retry");

    // (3) An unreadable RAW is an inability, not an answer: nothing moves and
    // nothing is stamped, so the next reader retries.
    let mut legacy = EditRecipe {
        coord_era: 0,
        crop: Some(Crop {
            left: 0.1,
            top: 0.2,
            right: 0.8,
            bottom: 0.9,
        }),
        ..EditRecipe::default()
    };
    let untouched = legacy.clone();
    assert!(
        autoshade::pipeline::migrate_recipe_coord_frame(
            Path::new("no-such-file-ever.arw"),
            &mut legacy
        )
        .unwrap()
        .is_none()
    );
    assert_eq!(legacy, untouched, "an inability must not move or stamp anything");
}

#[test]
fn rotating_turns_the_geometry_by_the_delta_not_by_the_running_total() {
    use autoshade::recipe::{Crop, LocalAdjustment, MaskGeometry};

    let tree = support::TempTree::new("rotate-delta");
    let raw = scratch_photo(&tree, "delta");
    let seed = EditRecipe {
        crop: Some(Crop {
            left: 0.10,
            top: 0.20,
            right: 0.80,
            bottom: 0.90,
        }),
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Linear {
                zero_x: 0.25,
                zero_y: 0.10,
                full_x: 0.75,
                full_y: 0.60,
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };

    let mut once = seed.clone();
    autoshade::pipeline::rotate_recipe(&mut once, &raw, 2).unwrap();
    let mut twice = seed.clone();
    autoshade::pipeline::rotate_recipe(&mut twice, &raw, 1).unwrap();
    autoshade::pipeline::rotate_recipe(&mut twice, &raw, 1).unwrap();
    assert_eq!(twice, once, "two quarter turns must equal one half turn");
    assert_eq!(once.quarter_turns, 2);

    let mut full = seed.clone();
    for _ in 0..4 {
        autoshade::pipeline::rotate_recipe(&mut full, &raw, 1).unwrap();
    }
    assert_eq!(full.quarter_turns, 0, "four quarter turns is the identity");
    let fc = full.crop.unwrap();
    let sc = seed.crop.unwrap();
    for (got, want) in [
        (fc.left, sc.left),
        (fc.top, sc.top),
        (fc.right, sc.right),
        (fc.bottom, sc.bottom),
    ] {
        assert!((got - want).abs() < 1e-6, "a full circle moved the crop: {got} != {want}");
    }
    let MaskGeometry::Linear {
        zero_x,
        zero_y,
        full_x,
        full_y,
    } = &full.masks[0].mask
    else {
        panic!("still linear")
    };
    for (got, want) in [(*zero_x, 0.25), (*zero_y, 0.10), (*full_x, 0.75), (*full_y, 0.60)] {
        assert!((got - want).abs() < 1e-6, "a full circle moved the mask: {got} != {want}");
    }
}

#[test]
fn rotating_a_brush_develop_turns_its_dabs_with_the_frame() {
    use autoshade::recipe::{LocalAdjustment, MaskGeometry};

    let tree = support::TempTree::new("rotate-brush");
    let src = scratch_baked_photo(&tree, "brushturn", 480, 320);
    let mut r = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: brush_mask(0.1, "r 0.100000\nd 0.100000 0.800000"),
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    autoshade::pipeline::rotate_recipe(&mut r, &src, 1).unwrap();
    let stream = |r: &EditRecipe| {
        let MaskGeometry::Brush { strokes, .. } = &r.masks[0].mask else {
            panic!("a brush")
        };
        (strokes[0].dabs.clone(), strokes[0].radius)
    };
    let (s, rad) = stream(&r);
    assert_eq!(s, "r 0.150000\nd 0.200000 0.100000", "the dab turned and the radius rescaled");
    assert!((rad - 0.15).abs() < 1e-6, "crs:Radius is {rad}, not 0.15");

    autoshade::pipeline::rotate_recipe(&mut r, &src, 1).unwrap();
    let (s, rad) = stream(&r);
    assert_eq!(
        s, "r 0.100000\nd 0.900000 0.200000",
        "the second turn must use the 320 x 480 frame, not the 480 x 320 one"
    );
    assert!((rad - 0.1).abs() < 1e-6, "crs:Radius is {rad}, not 0.1");
}

#[test]
fn a_brush_develop_whose_frame_cannot_be_read_is_refused_not_half_turned() {
    use autoshade::recipe::{Crop, LocalAdjustment};

    let tree = support::TempTree::new("rotate-noframe");
    let raw = scratch_photo(&tree, "brushnoframe");
    let mut r = EditRecipe {
        crop: Some(Crop {
            left: 0.1,
            top: 0.2,
            right: 0.8,
            bottom: 0.9,
        }),
        masks: vec![LocalAdjustment {
            mask: brush_mask(0.1, "d 0.100000 0.800000"),
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let before = r.clone();
    assert!(
        autoshade::pipeline::rotate_recipe(&mut r, &raw, 1).is_err(),
        "no frame, no turn"
    );
    assert_eq!(r, before, "and nothing moved at all");

    let mut plain = EditRecipe {
        crop: before.crop,
        ..EditRecipe::default()
    };
    autoshade::pipeline::rotate_recipe(&mut plain, &raw, 1)
        .expect("a develop with no brush needs no frame");
    assert_eq!(plain.quarter_turns, 1);
}

#[test]
fn rotating_really_turns_a_raster_mask_into_a_fresh_file() {
    use autoshade::recipe::{LocalAdjustment, MaskGeometry};

    let tree = support::TempTree::new("rotate-raster");
    let _env = store_env(&tree);
    let raw = scratch_photo(&tree, "raster");
    let original = autoshade::store::claim_raster(&raw, "mask-sky").unwrap();
    let mut g = image::GrayImage::new(4, 2);
    g.put_pixel(3, 0, image::Luma([255]));
    g.save(&original).unwrap();
    let mut r = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap {
                path: original.to_string_lossy().into_owned(),
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };

    let out = autoshade::pipeline::rotate_recipe(&mut r, &raw, 1).unwrap();

    assert_eq!(out.rasters_turned, 1);
    let MaskGeometry::Bitmap { path } = &r.masks[0].mask else {
        panic!("still a bitmap")
    };
    assert_ne!(
        Path::new(path),
        original.as_path(),
        "the turned raster must claim a NEW name"
    );
    assert!(original.exists(), "the old raster stays — a version snapshot may share it");
    let turned = image::open(path).unwrap().to_luma8();
    assert_eq!(turned.dimensions(), (2, 4), "a quarter turn transposes the raster");
    assert_eq!(turned.get_pixel(1, 3)[0], 255, "the white pixel moved with the frame");
    assert_eq!(turned.get_pixel(0, 0)[0], 0);
}

#[test]
fn a_raster_that_cannot_be_turned_leaves_the_whole_recipe_untouched() {
    use autoshade::recipe::{Crop, LocalAdjustment, MaskGeometry};

    let tree = support::TempTree::new("rotate-refuse");
    let raw = scratch_photo(&tree, "refuse");
    let mut r = EditRecipe {
        crop: Some(Crop {
            left: 0.1,
            top: 0.2,
            right: 0.8,
            bottom: 0.9,
        }),
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap {
                path: "no-such-raster-ever.png".to_string(),
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let before = r.clone();

    assert!(autoshade::pipeline::rotate_recipe(&mut r, &raw, 1).is_err());

    assert_eq!(r, before, "a refused turn must move nothing at all");
}

#[test]
fn a_failed_turn_leaves_nothing_behind_on_disk() {
    use autoshade::recipe::{Crop, LocalAdjustment, MaskGeometry};

    let tree = support::TempTree::new("rotate-rollback");
    let _env = store_env(&tree);
    let raw = scratch_photo(&tree, "rollback");
    let dev = autoshade::store::develop_dir(&raw);
    let good = autoshade::store::claim_raster(&raw, "mask-a").unwrap();
    let mut g = image::GrayImage::new(4, 2);
    g.put_pixel(3, 0, image::Luma([255]));
    g.save(&good).unwrap();
    let bad = autoshade::store::claim_raster(&raw, "mask-b").unwrap();
    std::fs::write(&bad, b"this is not a png").unwrap();
    let before = develop_listing(&dev);
    assert_eq!(before.len(), 2, "the fixture is two rasters: {before:?}");

    let mut r = EditRecipe {
        crop: Some(Crop {
            left: 0.1,
            top: 0.2,
            right: 0.8,
            bottom: 0.9,
        }),
        masks: vec![
            LocalAdjustment {
                mask: MaskGeometry::Bitmap {
                    path: good.to_string_lossy().into_owned(),
                },
                ..LocalAdjustment::default()
            },
            LocalAdjustment {
                mask: MaskGeometry::Bitmap {
                    path: bad.to_string_lossy().into_owned(),
                },
                ..LocalAdjustment::default()
            },
        ],
        ..EditRecipe::default()
    };
    let untouched = r.clone();

    assert!(
        autoshade::pipeline::rotate_recipe(&mut r, &raw, 1).is_err(),
        "an unreadable raster refuses the turn"
    );

    assert_eq!(r, untouched, "the in-memory half");
    assert_eq!(
        develop_listing(&dev),
        before,
        "a refused turn must leave the develop dir exactly as it found it"
    );
}

#[test]
fn rotating_invalidates_an_ai_mask_alpha_instead_of_turning_it() {
    use autoshade::recipe::{LocalAdjustment, MaskGeometry};

    let tree = support::TempTree::new("rotate-aicache");
    let _env = store_env(&tree);
    let raw = scratch_photo(&tree, "aicache");
    let dev = autoshade::store::develop_dir(&raw);
    let alpha = autoshade::store::claim_raster(&raw, "ai-mask-0123456789abcdef").unwrap();
    let mut g = image::GrayImage::new(4, 2);
    g.put_pixel(3, 0, image::Luma([255]));
    g.save(&alpha).unwrap();
    let before = develop_listing(&dev);
    let alpha_bytes = std::fs::read(&alpha).unwrap();
    let mut r = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::AiMask {
                name: "Sky 1".into(),
                subtype: 2,
                ref_x: 0.25,
                ref_y: 0.10,
                blend_mode: 0,
                value: 1.0,
                inverted: false,
                mask_version: 1,
                provenance: Vec::new(),
                gesture: Vec::new(),
                raster: Some(alpha.to_string_lossy().into_owned()),
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };

    let out = autoshade::pipeline::rotate_recipe(&mut r, &raw, 1).unwrap();

    assert_eq!(out.quarter_turns, 1);
    assert_eq!(out.rasters_turned, 0, "a cache is not a raster mask this turn owns");
    let MaskGeometry::AiMask {
        raster,
        ref_x,
        ref_y,
        ..
    } = &r.masks[0].mask
    else {
        panic!("still an AI mask")
    };
    assert!(raster.is_none(), "the stale alpha is dropped, not carried into the new frame");
    assert!(
        (*ref_x - 0.90).abs() < 1e-6 && (*ref_y - 0.25).abs() < 1e-6,
        "{ref_x} {ref_y}"
    );
    assert_eq!(
        develop_listing(&dev),
        before,
        "no turned copy and no fresh claim — the alpha is re-derived, not migrated"
    );
    assert_eq!(std::fs::read(&alpha).unwrap(), alpha_bytes, "and the old file is untouched");
}

#[test]
fn a_quarter_turn_moves_the_crop_box_once_and_leaves_the_tilt_alone() {
    use autoshade::recipe::Crop;

    let tree = support::TempTree::new("rotate-crop");
    let raw = scratch_photo(&tree, "crop");
    let mut r = EditRecipe {
        crop: Some(Crop {
            left: 0.10,
            top: 0.20,
            right: 0.80,
            bottom: 0.90,
        }),
        straighten_deg: -3.5,
        ..EditRecipe::default()
    };

    autoshade::pipeline::rotate_recipe(&mut r, &raw, 1).unwrap();

    // Clockwise: (u, v) -> (1-v, u); the corners land re-ordered into a box.
    let c = r.crop.unwrap();
    for (got, want) in [(c.left, 0.10), (c.top, 0.10), (c.right, 0.80), (c.bottom, 0.80)] {
        assert!((got - want).abs() < 1e-6, "crop {got} != {want} ({c:?})");
    }
    assert_eq!(r.straighten_deg, -3.5, "a pure rotation must not touch the tilt");
    assert_eq!(r.quarter_turns, 1);

    // The whole document restores the app's own state: the turn AND the crop
    // in the turned frame, still ONE application.
    let whole = autoshade::xmp::xmp_to_recipe(&autoshade::xmp::recipe_to_xmp(&r));
    assert_eq!(whole.quarter_turns, 1);
    assert_eq!(whole.crop, r.crop);
    assert_eq!(whole.straighten_deg, -3.5);
}

#[test]
fn load_migration_reports_its_two_halves_separately() {
    use autoshade::pipeline::{coord_migration_note, CoordMigration, LoadMigration};

    let none = LoadMigration::default();
    assert!(!none.any() && none.note().is_none());

    let curve_only = LoadMigration {
        relook: Some("relooked".into()),
        ..LoadMigration::default()
    };
    assert!(curve_only.any());
    assert_eq!(curve_only.note().as_deref(), Some("relooked"));

    let frame = CoordMigration {
        orientation: rawler::decoders::Orientation::Rotate270,
        shift: (0, 0),
        rasters: 0,
    };
    let both = LoadMigration {
        relook: Some("relooked".into()),
        reframe: Some(frame),
        ..LoadMigration::default()
    };
    let note = both.note().expect("a note");
    assert!(note.starts_with("relooked · "), "{note}");
    assert!(note.contains("EXIF orientation"), "{note}");

    // A translation and a raster rewrite are each their OWN sentence, and a
    // photo that only translated says nothing about orientation.
    let moved = CoordMigration {
        orientation: rawler::decoders::Orientation::Normal,
        shift: (32, 20),
        rasters: 2,
    };
    let said = coord_migration_note(moved);
    assert!(
        said.contains("(32, 20) px") && said.contains("2 raster mask file(s)"),
        "{said}"
    );
    assert!(!said.contains("EXIF orientation"), "{said}");
    assert!(
        !coord_migration_note(frame).contains("raster"),
        "{}",
        coord_migration_note(frame)
    );

    // A reframe that could not run is a fourth fact: nothing changed, and the
    // reason is said.
    let failed = LoadMigration {
        reframe_error: Some("gone.png".into()),
        ..LoadMigration::default()
    };
    assert!(!failed.any(), "an inability changes nothing");
    assert!(failed.note().expect("said").contains("gone.png"));
}

#[test]
fn an_era_stamp_is_provenance_not_an_edit() {
    // A recipe saved by an older build carries version 1. It must still read
    // as "no edits", or every legacy photo opens with a permanent edited badge
    // and Ctrl+S writes neutral files instead of clearing.
    let legacy = EditRecipe {
        version: 1,
        ..EditRecipe::default()
    };
    assert!(legacy.is_noop(), "an era-1 neutral recipe is still neutral");
    assert!(EditRecipe::default().is_noop());
    // …while a real edit stays a real edit in either era.
    let edited = EditRecipe {
        version: 1,
        exposure_ev: 0.4,
        ..EditRecipe::default()
    };
    assert!(!edited.is_noop());
}

#[test]
fn a_refused_render_source_leaves_the_recipe_untouched() {
    let tree = support::TempTree::new("render-source-refusal");
    let _env = store_env(&tree);
    let raw = scratch_photo(&tree, "funnel");
    // A recorded-but-unloadable master: the funnel refuses, and the refusal
    // must leave the recipe exactly as it was — every deliverable caller
    // aborts on this arm.
    let gone = tree.path().join("gone-master.png");
    std::fs::write(&gone, b"png").unwrap();
    autoshade::store::write_pixel_source(&raw, &gone, false).unwrap();
    std::fs::remove_file(&gone).unwrap();
    let washed = washed_curve();
    let mut recipe = EditRecipe {
        version: 1,
        base_curve: washed.clone(),
        ..EditRecipe::default()
    };

    let result = autoshade::store::render_source_checked(&raw, &mut recipe);

    assert!(result.is_err(), "a missing master refuses the render source");
    assert_eq!(recipe.version, 1, "a refusal must not launder the stamp");
    assert_eq!(recipe.base_curve, washed, "nor touch the curve");
}
