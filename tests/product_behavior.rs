mod support;

use std::path::Path;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use autoshade::config::Config;
use autoshade::pipeline::{BatchNames, GradeRequest};
use autoshade::recipe::{
    Crop, CurvePoint, EditRecipe, LensProfile, LocalAdjustment, MaskGeometry, PointColor,
    RangeMask,
};
use image::{GenericImageView, RgbImage};
use rawler::decoders::Orientation;
use support::{ScopedEnv, TempTree};

fn test_radial(feather: f32) -> MaskGeometry {
    MaskGeometry::Radial {
        top: 0.25,
        left: 0.25,
        bottom: 0.75,
        right: 0.75,
        feather,
        roundness: 0.0,
        flipped: false,
        angle: 0.0,
        midpoint: 50.0,
        mask_version: 2,
    }
}

#[test]
fn out_of_range_develop_values_are_clamped_to_the_documented_ranges() {
    let mut recipe = EditRecipe {
        exposure_ev: 99.0,
        contrast: -500.0,
        ..EditRecipe::default()
    };

    recipe.clamp();

    assert_eq!(recipe.exposure_ev, 5.0);
    assert_eq!(recipe.contrast, -100.0);
}

#[test]
fn a_non_finite_white_balance_returns_to_as_shot() {
    let mut recipe = EditRecipe {
        temperature_k: Some(f32::INFINITY),
        ..EditRecipe::default()
    };

    recipe.clamp();

    assert_eq!(recipe.temperature_k, None);
}

#[test]
fn an_oversized_rationale_is_cut_and_the_loss_is_reported() {
    let mut recipe = EditRecipe {
        rationale: "x".repeat(600_000),
        ..EditRecipe::default()
    };

    let summary = recipe.clamp();

    assert!(recipe.rationale.len() <= 512 * 1024);
    assert!(summary.truncated_string_bytes > 0);
}

#[test]
fn an_unknown_recipe_field_is_refused_instead_of_silently_ignored() {
    let parsed = serde_json::from_str::<EditRecipe>(r#"{"not_a_develop_control":1}"#);

    assert!(parsed.is_err());
}

#[test]
fn lens_blur_json_is_sparse_round_trippable_and_refuses_future_fields() {
    assert!(!serde_json::to_string(&EditRecipe::default())
        .unwrap()
        .contains("lens_blur"));
    let recipe = EditRecipe {
        lens_blur: Some(autoshade::render::LensBlur {
            depth_map: "depth.png".to_string(),
            focus: [0.2, 0.7],
            amount: 35.0,
            range: 60.0,
            enabled: false,
            protect: None,
        }),
        ..EditRecipe::default()
    };
    assert_eq!(
        serde_json::from_str::<EditRecipe>(&serde_json::to_string(&recipe).unwrap()).unwrap(),
        recipe
    );
    assert!(
        serde_json::from_str::<EditRecipe>(
            r#"{"lens_blur":{"depth_map":"depth.png","bokeh":"cats-eye"}}"#,
        )
        .is_err()
    );
}

#[test]
fn lens_blur_values_clamp_to_their_public_ranges() {
    let mut recipe = EditRecipe {
        lens_blur: Some(autoshade::render::LensBlur {
            depth_map: "depth.png".to_string(),
            focus: [f32::NAN, 2.0],
            amount: 400.0,
            range: -5.0,
            ..autoshade::render::LensBlur::default()
        }),
        ..EditRecipe::default()
    };

    recipe.clamp();

    let blur = recipe.lens_blur.unwrap();
    assert_eq!((blur.focus, blur.amount, blur.range), ([0.5, 1.0], 100.0, 0.0));
}

#[test]
fn lens_blur_protect_is_absent_until_used_and_empty_paths_are_dropped() {
    let blur = autoshade::render::LensBlur {
        depth_map: "depth.png".to_string(),
        ..autoshade::render::LensBlur::default()
    };
    let json = serde_json::to_string(&EditRecipe {
        lens_blur: Some(blur.clone()),
        ..EditRecipe::default()
    })
    .unwrap();
    assert!(!json.contains("protect"));
    assert_eq!(
        serde_json::from_str::<EditRecipe>(
            r#"{"lens_blur":{"depth_map":"depth.png","focus":[0.5,0.5],"amount":50.0,"range":10.0,"enabled":true}}"#,
        )
        .unwrap()
        .lens_blur
        .unwrap()
        .protect,
        None
    );
    let with_protect = EditRecipe {
        lens_blur: Some(autoshade::render::LensBlur {
            protect: Some("subject.png".to_string()),
            ..blur.clone()
        }),
        ..EditRecipe::default()
    };
    assert_eq!(
        serde_json::from_str::<EditRecipe>(&serde_json::to_string(&with_protect).unwrap()).unwrap(),
        with_protect
    );
    let mut empty = EditRecipe {
        lens_blur: Some(autoshade::render::LensBlur {
            protect: Some(String::new()),
            ..blur
        }),
        ..EditRecipe::default()
    };
    empty.clamp();
    assert_eq!(empty.lens_blur.unwrap().protect, None);

    let mut unresolved = EditRecipe {
        lens_blur: Some(autoshade::render::LensBlur::default()),
        ..EditRecipe::default()
    };
    unresolved.clamp();
    assert!(unresolved.lens_blur.is_none());
}

#[test]
fn a_round_trip_through_our_xmp_preserves_visible_develop_controls() {
    let recipe = EditRecipe {
        exposure_ev: 0.75,
        contrast: 23.0,
        temperature_k: Some(6500.0),
        tint: 12.0,
        saturation: -15.0,
        ..EditRecipe::default()
    };

    let xmp = autoshade::xmp::recipe_to_xmp(&recipe);
    let restored = autoshade::xmp::xmp_to_recipe(&xmp);

    assert!((restored.exposure_ev - recipe.exposure_ev).abs() < 0.011);
    assert_eq!(restored.contrast, recipe.contrast);
    assert_eq!(restored.temperature_k, recipe.temperature_k);
    assert_eq!(restored.tint, recipe.tint);
    assert_eq!(restored.saturation, recipe.saturation);
}

#[test]
fn positive_exposure_renders_a_mid_grey_preview_brighter() {
    let source = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        8,
        8,
        image::Rgb([128, 128, 128]),
    ));
    let bright = EditRecipe {
        exposure_ev: 1.0,
        ..EditRecipe::default()
    };

    let neutral = autoshade::render::develop_preview(&source, &EditRecipe::default()).to_rgb8();
    let developed = autoshade::render::develop_preview(&source, &bright).to_rgb8();
    let mean = |image: &image::RgbImage| {
        image
            .pixels()
            .map(|p| p.0.iter().map(|&v| v as u64).sum::<u64>())
            .sum::<u64>() as f64
            / (image.width() as f64 * image.height() as f64 * 3.0)
    };

    assert!(mean(&developed) > mean(&neutral));
}

#[test]
fn two_same_stem_photos_in_one_batch_get_distinct_deliverables() {
    let tree = TempTree::new("batch-names");
    let root = tree.path().to_path_buf();
    let mut names = BatchNames::rooted(root.clone());

    let a = names.claim(Path::new("camera-a/DSC00001.ARW"), "developed", "tif");
    let b = names.claim(Path::new("camera-b/DSC00001.ARW"), "developed", "tif");
    // Case folds: the filesystem collides DSC with dsc even though the
    // strings differ.
    let c = names.claim(Path::new("camera-c/dsc00001.arw"), "developed", "tif");

    assert_eq!(a, root.join("DSC00001.developed.tif"));
    assert_eq!(b, root.join("DSC00001 (2).developed.tif"));
    assert_eq!(c, root.join("dsc00001 (3).developed.tif"));
    assert_eq!(names.renamed.len(), 2, "only the deviations are disclosed");
    assert!(names.renamed[0].contains("DSC00001 (2).developed.tif"));
    assert!(
        names.renamed[0].contains("camera-b"),
        "the SOURCE photo is named: {}",
        names.renamed[0]
    );

    let d = names.claim(Path::new("camera-a/DSC00002.ARW"), "developed", "tif");
    assert_eq!(d, root.join("DSC00002.developed.tif"), "a distinct stem is untouched");
    assert_eq!(names.renamed.len(), 2, "the first claimant of a stem is silent");
}

#[test]
fn a_rooted_batch_names_and_discloses_inside_its_root() {
    let tree = TempTree::new("rooted-batch");
    let root = tree.path().join("tripA");
    let mut names = BatchNames::rooted(root.clone());

    let a = names.claim(Path::new("roll1/DSC00001.ARW"), "developed", "tif");
    let b = names.claim(Path::new("roll2/DSC00001.ARW"), "developed", "tif");

    assert_eq!(a, root.join("DSC00001.developed.tif"));
    assert_eq!(
        b,
        root.join("DSC00001 (2).developed.tif"),
        "the dedup arm is rooted too"
    );
    assert_eq!(names.renamed.len(), 1);
    assert!(
        names.renamed[0].contains(&root.join("DSC00001 (2).developed.tif").display().to_string()),
        "the disclosure names the real destination: {}",
        names.renamed[0]
    );

    let raw = Path::new("roll1/DSC00001.ARW");
    let mut plain = BatchNames::default();
    assert_eq!(
        plain.claim(raw, "developed", "tif"),
        autoshade::pipeline::default_out(raw, "developed", "tif"),
        "an un-rooted batch is exactly default_out"
    );
}

#[test]
fn claiming_a_numbered_deliverable_does_not_replace_existing_bytes() {
    let tree = TempTree::new("numbered-delivery");
    let out = tree.path().join("sub").join("photo.developed.jpg");

    let first = autoshade::pipeline::claim_numbered(&out).unwrap();
    assert_eq!(first, out, "a free name is the name itself");
    assert!(out.parent().unwrap().is_dir(), "the parent folder is made");
    std::fs::write(&first, b"first delivery").unwrap();

    let second = autoshade::pipeline::claim_numbered(&out).unwrap();
    assert_eq!(second.file_name().unwrap(), "photo.developed-2.jpg");
    assert!(
        second.exists() && std::fs::read(&second).unwrap().is_empty(),
        "the claimed name is reserved on disk as an empty placeholder"
    );
    let third = autoshade::pipeline::claim_numbered(&out).unwrap();
    assert_eq!(third.file_name().unwrap(), "photo.developed-3.jpg");
    assert_eq!(std::fs::read(&first).unwrap(), b"first delivery");
}

#[test]
fn library_names_cannot_escape_their_store_file() {
    assert!(autoshade::library::valid_name("evening-walk"));
    assert!(!autoshade::library::valid_name("../evening-walk"));
    assert!(!autoshade::library::valid_name("evening/walk"));
}

#[test]
fn creating_a_recipe_library_entry_refuses_to_replace_an_existing_name() {
    let tree = TempTree::new("recipe-library-collision");
    let recipe = EditRecipe {
        exposure_ev: 1.0,
        ..EditRecipe::default()
    };
    autoshade::recipe_library::create_in(tree.path(), "warm", &recipe).unwrap();

    let result = autoshade::recipe_library::create_in(tree.path(), "warm", &EditRecipe::default());

    assert!(result.is_err());
    assert_eq!(
        autoshade::recipe_library::read_in(tree.path(), "warm")
            .unwrap()
            .exposure_ev,
        1.0
    );
}

#[test]
fn renaming_a_recipe_library_entry_moves_its_file_and_preserves_the_recipe() {
    let tree = TempTree::new("recipe-library-rename");
    let recipe = EditRecipe {
        contrast: 17.0,
        ..EditRecipe::default()
    };
    autoshade::recipe_library::create_in(tree.path(), "before", &recipe).unwrap();

    autoshade::recipe_library::rename_in(tree.path(), "before", "after").unwrap();

    assert!(!autoshade::recipe_library::entry_path_in(tree.path(), "before").exists());
    assert_eq!(
        autoshade::recipe_library::read_in(tree.path(), "after").unwrap(),
        recipe
    );
}

#[test]
fn saving_an_empty_reference_library_is_refused() {
    let tree = TempTree::new("empty-library");
    let file = tree.path().join("reference-library.json");
    let library = autoshade::library::Library {
        version: autoshade::library::VERSION,
        dir: "fixtures".to_string(),
        model: "synthetic".to_string(),
        entries: Vec::new(),
    };

    assert!(library.save(&file).is_err());
    assert!(!file.exists());
}

#[test]
fn a_reference_library_round_trips_through_its_file() {
    let tree = TempTree::new("library-round-trip");
    let file = tree.path().join("reference-library.json");
    let mut image = vec![0.0; autoshade::embed::EMBED_DIM];
    image[0] = 1.0;
    let library = autoshade::library::Library {
        version: autoshade::library::VERSION,
        dir: "fixtures".to_string(),
        model: "synthetic".to_string(),
        entries: vec![autoshade::library::Entry {
            id: "one".to_string(),
            path: "one.jpg".to_string(),
            stamp: autoshade::library::Stamp {
                len: 3,
                modified: 0,
            },
            image,
            phrases: Some("quiet evening".to_string()),
            settings: None,
            settings_checked: None,
        }],
    };

    library.save(&file).unwrap();

    assert_eq!(autoshade::library::Library::read(&file).unwrap(), library);
}

#[test]
fn a_job_plan_never_exceeds_the_memory_budget() {
    let plan = autoshade::jobs::plan_with_peak(8, 8, Some(2_000), 600);

    assert_eq!(plan.jobs, 1);
    assert!(plan.note.is_some());
}

#[test]
fn a_zero_job_request_still_runs_one_worker() {
    let plan = autoshade::jobs::plan_with_peak(0, 3, Some(10_000), 1);

    assert_eq!(plan.jobs, 1);
    assert!(plan.note.is_none());
}

#[test]
fn endpoints_ignore_trailing_slashes_and_surrounding_whitespace() {
    assert!(autoshade::config::same_endpoint(
        "  https://api.example.test/v1/  ",
        "https://api.example.test/v1",
    ));
    assert!(!autoshade::config::same_endpoint(
        "https://api.example.test/v1",
        "http://api.example.test/v1",
    ));
}

#[test]
fn same_named_photos_in_different_folders_get_distinct_store_keys() {
    let tree = TempTree::new("store-keys");
    let first = tree.path().join("one/DSC0001.ARW");
    let second = tree.path().join("two/DSC0001.ARW");
    std::fs::create_dir_all(first.parent().unwrap()).unwrap();
    std::fs::create_dir_all(second.parent().unwrap()).unwrap();
    std::fs::write(&first, b"first").unwrap();
    std::fs::write(&second, b"second").unwrap();

    let first_key = autoshade::store::photo_key(&first);
    let second_key = autoshade::store::photo_key(&second);
    let prefix = if cfg!(windows) {
        "dsc0001-"
    } else {
        "DSC0001-"
    };

    assert!(first_key.starts_with(prefix), "key={first_key}");
    assert!(second_key.starts_with(prefix), "key={second_key}");
    assert_ne!(first_key, second_key);
    assert_eq!(first_key, autoshade::store::photo_key(&first));
}

#[test]
fn a_synthetic_png_decodes_with_its_original_dimensions() {
    let tree = TempTree::new("decode-png");
    let path = tree.path().join("synthetic.png");
    image::RgbImage::from_pixel(7, 5, image::Rgb([20, 40, 60]))
        .save(&path)
        .unwrap();

    let decoded = autoshade::decode::load_image(&path).unwrap();

    assert_eq!(decoded.dimensions(), (7, 5));
}

#[test]
fn source_pixels_routes_raw_extensions_to_the_raw_decoder() {
    let tree = TempTree::new("source-pixels-raw-dispatch");
    let source = tree.path().join("not-really-raw.arw");
    std::fs::write(&source, b"not really a raw").unwrap();

    let error = autoshade::render::source_pixels(&source, None).unwrap_err();
    let text = format!("{error:#}");

    assert!(text.contains("does not read as any RAW format"), "{text}");
    assert!(
        !text.contains("this step reads finished images"),
        "RAW source reached the baked decoder: {text}"
    );
}

#[test]
fn source_pixels_downscales_a_large_baked_file_to_the_requested_edge() {
    let tree = TempTree::new("source-pixels-baked-cap");
    let source = tree.path().join("source.png");
    image::RgbImage::from_fn(400, 200, |x, y| {
        image::Rgb([(x % 251) as u8, (y % 241) as u8, 7])
    })
    .save(&source)
    .unwrap();

    assert_eq!(
        autoshade::render::source_pixels(&source, None)
            .unwrap()
            .dimensions(),
        (400, 200)
    );
    assert_eq!(
        autoshade::render::source_pixels(&source, Some(100))
            .unwrap()
            .dimensions(),
        (100, 50)
    );
}

#[test]
fn source_pixels_does_not_enlarge_a_baked_file_below_the_requested_edge() {
    let tree = TempTree::new("source-pixels-baked-no-upscale");
    let source = tree.path().join("source.png");
    image::RgbImage::from_pixel(64, 48, image::Rgb([3, 4, 5]))
        .save(&source)
        .unwrap();

    assert_eq!(
        autoshade::render::source_pixels(&source, Some(2048))
            .unwrap()
            .dimensions(),
        (64, 48)
    );
}

#[test]
fn baked_render_downscales_to_the_requested_edge() {
    let source = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(
        400,
        200,
        |x, y| image::Rgb([(x % 251) as u8, (y % 241) as u8, 7]),
    ));

    let full = autoshade::render::render_baked_to_image(
        &source,
        &EditRecipe::default(),
        None,
        None,
        None,
        &autoshade::diag::pixels(),
    )
    .unwrap();
    let capped = autoshade::render::render_baked_to_image(
        &source,
        &EditRecipe::default(),
        None,
        Some(100),
        None,
        &autoshade::diag::pixels(),
    )
    .unwrap();

    assert_eq!(full.dimensions(), (400, 200));
    assert_eq!(capped.dimensions(), (100, 50));
}

#[test]
fn baked_render_does_not_enlarge_pixels_below_the_requested_edge() {
    let source = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        64,
        48,
        image::Rgb([3, 4, 5]),
    ));

    let rendered = autoshade::render::render_baked_to_image(
        &source,
        &EditRecipe::default(),
        None,
        Some(2048),
        None,
        &autoshade::diag::pixels(),
    )
    .unwrap();

    assert_eq!(rendered.dimensions(), (64, 48));
}

#[test]
fn baked_render_applies_the_working_cap_before_crop() {
    let source = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        400,
        200,
        image::Rgb([80, 120, 160]),
    ));
    let recipe = EditRecipe {
        crop: Some(Crop {
            left: 0.0,
            top: 0.0,
            right: 0.5,
            bottom: 1.0,
        }),
        ..EditRecipe::default()
    };

    let rendered = autoshade::render::render_baked_to_image(
        &source,
        &recipe,
        None,
        Some(100),
        None,
        &autoshade::diag::pixels(),
    )
    .unwrap();

    assert_eq!(rendered.dimensions(), (50, 50));
}

#[test]
fn raw_extension_matching_is_case_insensitive_and_keeps_baked_files_out() {
    assert!(autoshade::decode::is_raw(Path::new("photo.ARW")));
    assert!(autoshade::decode::is_raw(Path::new("photo.DNG")));
    assert!(!autoshade::decode::is_raw(Path::new("photo.jpg")));
    assert!(!autoshade::decode::is_raw(Path::new("photo.png")));
}

#[test]
fn evidence_bins_clamp_luminance_and_ignore_grey_pixels_for_hue() {
    assert_eq!(autoshade::fit::evidence_luma_bin(-1.0), 0);
    assert_eq!(autoshade::fit::evidence_luma_bin(0.0), 0);
    assert!(autoshade::fit::evidence_luma_bin(1.0) > 0);
    assert!(autoshade::fit::evidence_luma_bin(f32::INFINITY) > 0);
    assert_eq!(autoshade::fit::evidence_hue_band(&[0.5, 0.5, 0.5]), None);
    assert!(autoshade::fit::evidence_hue_band(&[1.0, 0.0, 0.0]).is_some());
    assert_eq!(
        autoshade::fit::evidence_hue_band(&[1.0, 0.0, 0.0]),
        autoshade::fit::evidence_hue_band(&[0.5, 0.0, 0.0])
    );
}

#[test]
fn a_structured_pair_spans_multiple_luma_ranges_while_a_flat_pair_stays_in_one() {
    let (w, h) = (8, 8);
    let mut structured = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let v = (x as f32 + y as f32) / ((w + h - 2) as f32);
            structured.push([v, v, v]);
        }
    }
    let flat = vec![[0.5, 0.5, 0.5]; w * h];

    let structured_model =
        autoshade::fit::evidence_model_paired(&structured, &structured, None, w as u32, h as u32);
    let flat_model =
        autoshade::fit::evidence_model_paired(&flat, &flat, None, w as u32, h as u32);

    let populated = |model: &autoshade::fit::EvidenceModel| {
        model.luma.iter().filter(|range| range.weight > 0.0).count()
    };

    assert!(populated(&structured_model) > 1);
    assert_eq!(populated(&flat_model), 1);
}

#[test]
fn evidence_model_with_no_present_target_pixels_has_no_population() {
    let pixels = (0..64)
        .map(|i| {
            let v = i as f32 / 63.0;
            [v, v * 0.6, v * 0.3]
        })
        .collect::<Vec<_>>();
    let absent = vec![0.0; pixels.len()];

    let model = autoshade::fit::evidence_model_paired(&pixels, &pixels, Some(&absent), 8, 8);

    assert_eq!(model.population, 0.0);
    assert!(model.source_weights.iter().all(|weight| *weight == 0.0));
    assert!(model.target_weights.iter().all(|weight| *weight == 0.0));
}

#[test]
fn a_missing_segmentation_sidecar_is_reported_before_it_creates_a_mask() {
    let tree = TempTree::new("segment-missing-sidecar");
    let input = tree.path().join("input.png");
    let output = tree.path().join("mask.png");
    std::fs::write(&input, b"synthetic input").unwrap();
    let opts = autoshade::segment::SegmentOpts {
        python_bin: "autoshade-test-python".to_string(),
        script: tree.path().join("missing-segment.py"),
        target: "sky".to_string(),
        reference_point: None,
        prompt_points: None,
    };

    let error = autoshade::segment::segment_file(&opts, &input, &output).unwrap_err();

    assert!(error.to_string().contains("segmentation sidecar not found"));
    assert!(!output.exists());
}

#[cfg(unix)]
#[test]
fn a_segmentation_sidecar_that_exits_zero_without_output_is_a_failure() {
    let tree = TempTree::new("segment-exit-zero-no-output");
    let input = tree.path().join("input.png");
    let output = tree.path().join("mask.png");
    let sidecar = tree.path().join("fake-segment");
    std::fs::write(&input, b"synthetic input").unwrap();
    std::fs::write(&sidecar, b"#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&sidecar, std::fs::Permissions::from_mode(0o755)).unwrap();
    let opts = autoshade::segment::SegmentOpts {
        python_bin: sidecar.to_string_lossy().into_owned(),
        script: sidecar,
        target: "sky".to_string(),
        reference_point: None,
        prompt_points: None,
    };

    let error = autoshade::segment::segment_file(&opts, &input, &output).unwrap_err();

    assert!(error.to_string().contains("exited 0 but wrote no output"));
    assert!(!output.exists());
}

#[cfg(unix)]
#[test]
fn a_preclaimed_empty_mask_is_not_treated_as_sidecar_output() {
    let tree = TempTree::new("segment-preclaimed-empty");
    let input = tree.path().join("input.png");
    let output = tree.path().join("mask.png");
    let sidecar = tree.path().join("fake-segment");
    std::fs::write(&input, b"synthetic input").unwrap();
    std::fs::write(&output, b"").unwrap();
    std::fs::write(&sidecar, b"#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&sidecar, std::fs::Permissions::from_mode(0o755)).unwrap();
    let opts = autoshade::segment::SegmentOpts {
        python_bin: sidecar.to_string_lossy().into_owned(),
        script: sidecar,
        target: "sky".to_string(),
        reference_point: None,
        prompt_points: None,
    };

    let error = autoshade::segment::segment_file(&opts, &input, &output).unwrap_err();

    assert!(
        error.to_string().contains("is empty"),
        "error={error}"
    );
    assert!(!output.exists(), "the failed preclaim must not survive");
}

#[cfg(unix)]
#[test]
fn a_garbage_mask_from_the_sidecar_is_refused_and_removed() {
    let tree = TempTree::new("segment-garbage-mask");
    let input = tree.path().join("input.png");
    let output = tree.path().join("mask.png");
    let sidecar = tree.path().join("fake-segment");
    std::fs::write(&input, b"synthetic input").unwrap();
    std::fs::write(
        &sidecar,
        "#!/bin/sh\nout=\"\"\nprev=\"\"\nfor a in \"$@\"; do\n  if [ \"$prev\" = \"--output\" ]; then out=\"$a\"; fi\n  prev=\"$a\"\ndone\nprintf 'not a png' > \"$out\"\nexit 0\n",
    )
    .unwrap();
    std::fs::set_permissions(&sidecar, std::fs::Permissions::from_mode(0o755)).unwrap();
    let opts = autoshade::segment::SegmentOpts {
        python_bin: sidecar.to_string_lossy().into_owned(),
        script: sidecar,
        target: "sky".to_string(),
        reference_point: None,
        prompt_points: None,
    };

    let error = autoshade::segment::segment_file(&opts, &input, &output).unwrap_err();

    assert!(
        error.to_string().contains("undecodable mask"),
        "error={error}"
    );
    assert!(!output.exists(), "the refused garbage must not persist");
}

#[cfg(unix)]
fn fake_segment_run(
    tree: &TempTree,
    name: &str,
    stdout: &str,
) -> (
    autoshade::segment::SegmentOpts,
    std::path::PathBuf,
    std::path::PathBuf,
) {
    use std::os::unix::fs::PermissionsExt;

    let fixture = tree.path().join(format!("{name}-fixture.png"));
    image::GrayImage::from_pixel(1, 1, image::Luma([128]))
        .save(&fixture)
        .unwrap();
    let input = tree.path().join(format!("{name}-input.png"));
    std::fs::write(&input, b"synthetic input").unwrap();
    let output = tree.path().join(format!("{name}-mask.png"));
    let stdout_path = tree.path().join(format!("{name}-stdout.txt"));
    std::fs::write(&stdout_path, stdout).unwrap();
    let sidecar = tree.path().join(format!("{name}-sidecar"));
    let body = format!(
        "#!/bin/sh\nout=\"\"\nprev=\"\"\nfor a in \"$@\"; do\n  if [ \"$prev\" = \"--output\" ]; then out=\"$a\"; fi\n  prev=\"$a\"\ndone\ncp \"$(dirname \"$0\")/{fixture}\" \"$out\"\ncat \"$(dirname \"$0\")/{stdout}\"\nexit 0\n",
        fixture = fixture.file_name().unwrap().to_string_lossy(),
        stdout = stdout_path.file_name().unwrap().to_string_lossy(),
    );
    std::fs::write(&sidecar, body).unwrap();
    std::fs::set_permissions(&sidecar, std::fs::Permissions::from_mode(0o755)).unwrap();
    let opts = autoshade::segment::SegmentOpts {
        python_bin: sidecar.to_string_lossy().into_owned(),
        script: sidecar,
        target: "sky".to_string(),
        reference_point: None,
        prompt_points: None,
    };
    (opts, input, output)
}

#[cfg(unix)]
#[test]
fn the_backend_label_survives_the_sidecar_line() {
    let tree = TempTree::new("segment-backend-lines");

    let (opts, input, output) = fake_segment_run(
        &tree,
        "primary",
        "segment.py: subject mask [BiRefNet e2bf8e4460fc] -> m.png\n\
         segment.py: subject backend deps [ok]\n",
    );
    let primary = autoshade::segment::segment_file(&opts, &input, &output).unwrap();
    assert_eq!(primary.backend, "BiRefNet e2bf8e4460fc");
    assert_eq!(primary.birefnet_deps, Some(true));
    assert!(!primary.is_fallback());

    let (opts, input, output) = fake_segment_run(
        &tree,
        "fallback",
        "segment.py: subject mask [U^2-Net (FALLBACK - BiRefNet did not run)] -> m.png\n\
         segment.py: subject backend deps [missing]\n",
    );
    let fallback = autoshade::segment::segment_file(&opts, &input, &output).unwrap();
    assert!(fallback.is_fallback());
    assert_eq!(fallback.birefnet_deps, Some(false));

    let (opts, input, output) = fake_segment_run(
        &tree,
        "bracketed",
        "segment.py: sky mask [OneFormer ADE20K Swin-L 4a5bac8e64f8] -> a[1]/m.png\n",
    );
    let bracketed = autoshade::segment::segment_file(&opts, &input, &output).unwrap();
    assert_eq!(bracketed.backend, "OneFormer ADE20K Swin-L 4a5bac8e64f8");
    assert_eq!(bracketed.birefnet_deps, None);

    let (opts, input, output) = fake_segment_run(
        &tree,
        "cr",
        "loading 10%\rloading 90%\rsegment.py: object mask [SAM 2.1 Hiera-Large 665f8e2ad61c] -> m.png\r",
    );
    let after_bar = autoshade::segment::segment_file(&opts, &input, &output).unwrap();
    assert_eq!(after_bar.backend, "SAM 2.1 Hiera-Large 665f8e2ad61c");

    let (opts, input, output) =
        fake_segment_run(&tree, "silent", "some library wrote this\n");
    let silent = autoshade::segment::segment_file(&opts, &input, &output).unwrap();
    assert!(silent.backend.is_empty());
    assert_eq!(silent.birefnet_deps, None);

    let (opts, input, output) = fake_segment_run(
        &tree,
        "unknown-deps",
        "segment.py: subject backend deps [perhaps]\n",
    );
    let odd = autoshade::segment::segment_file(&opts, &input, &output).unwrap();
    assert_eq!(odd.birefnet_deps, None);
}

#[cfg(unix)]
#[test]
fn a_multi_class_segmentation_removes_only_its_own_plane_files() {
    let tree = TempTree::new("segment-plane-cleanup");
    let input = tree.path().join("input.png");
    let manifest = tree.path().join("manifest.json");
    let plane = tree.path().join("fixture-plane.png");
    std::fs::write(&input, b"synthetic input").unwrap();
    image::GrayImage::from_pixel(2, 2, image::Luma([255]))
        .save(&plane)
        .unwrap();
    let sidecar = tree.path().join("fake-multi-segment");
    std::fs::write(
        &sidecar,
        br#"#!/bin/sh
out=""
prev=""
for a in "$@"; do
  if [ "$prev" = "--output" ]; then out="$a"; fi
  prev="$a"
done
dir=$(dirname "$out")
stem=$(basename "$out" .json)
cp "$dir/fixture-plane.png" "$dir/$stem.class-2.png"
cp "$dir/fixture-plane.png" "$dir/$stem.class-2.png.4242.tmp.png"
cp "$dir/fixture-plane.png" "$dir/other-manifest.class-2.png"
printf '{"version":1,"width":2,"height":2,"planes":[{"class_id":2,"label":"sky","mean_confidence":0.9,"share":0.5,"path":"%s.class-2.png"}]}' "$stem" > "$out"
cp "$out" "$out.4242.tmp.json"
exit 0
"#,
    )
    .unwrap();
    std::fs::set_permissions(&sidecar, std::fs::Permissions::from_mode(0o755)).unwrap();
    let opts = autoshade::segment::SegmentOpts {
        python_bin: sidecar.to_string_lossy().into_owned(),
        script: sidecar,
        target: "sky".to_string(),
        reference_point: None,
        prompt_points: None,
    };

    let parsed = autoshade::segment::segment_multiclass_file(&opts, &input, &manifest, 4)
        .expect("the fake multi-class sidecar must produce a valid manifest");

    assert_eq!(parsed.planes.len(), 1);
    assert!(!tree.path().join("manifest.class-2.png").exists());
    assert!(!tree.path().join("manifest.class-2.png.4242.tmp.png").exists());
    assert!(!tree.path().join("manifest.json.4242.tmp.json").exists());
    assert!(
        tree.path().join("other-manifest.class-2.png").exists(),
        "cleanup must not remove another call's plane"
    );
}

#[test]
#[allow(clippy::disallowed_methods)]
fn a_segmentation_call_waits_for_the_model_slot() {
    let tree = TempTree::new("segment-model-slot");
    let script = tree.path().join("segment.py");
    std::fs::write(&script, "# stand-in\n").unwrap();
    let input = tree.path().join("in.png");
    std::fs::write(&input, b"synthetic input").unwrap();
    let output = tree.path().join("mask.png");
    let opts = autoshade::segment::SegmentOpts {
        python_bin: tree
            .path()
            .join("no-such-python")
            .to_string_lossy()
            .into_owned(),
        script,
        target: "sky".to_string(),
        reference_point: None,
        prompt_points: None,
    };
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let (result_tx, result_rx) = std::sync::mpsc::channel();

    let handle = autoshade::with_model_slot(|| {
        let handle = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            let result = autoshade::segment::segment_file(&opts, &input, &output);
            result_tx.send(result.is_err()).unwrap();
        });
        started_rx
            .recv_timeout(std::time::Duration::from_secs(1))
            .expect("the segmentation worker must start");
        assert!(
            result_rx
                .recv_timeout(std::time::Duration::from_millis(100))
                .is_err(),
            "segment_file ran without the model slot"
        );
        handle
    });

    assert!(
        result_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("the segmentation call must finish after the slot is released"),
        "the missing python must fail after the slot is released"
    );
    handle.join().unwrap();
}

#[test]
fn produce_recipe_without_a_harness_key_refuses_before_decoding() {
    let tree = TempTree::new("produce-recipe-no-key");
    let raw = tree.path().join("not-a-raw.dng");
    std::fs::write(&raw, b"not a real raw").unwrap();
    let mut env = ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    env.set("DEEPSEEK_API_KEY", "");
    let config = Config::load();

    let error = match autoshade::pipeline::produce_recipe(
        &raw,
        None,
        &config,
        false,
        None,
        None,
        GradeRequest::default(),
        false,
        autoshade::diag::silent(),
    ) {
        Ok(_) => panic!("a missing harness key must refuse before decoding"),
        Err(error) => error,
    };

    assert!(error.to_string().contains("no key for the pi harness"));
    assert_eq!(std::fs::read(&raw).unwrap(), b"not a real raw");
}

#[cfg(unix)]
#[test]
fn a_fresh_analysis_returns_the_deferred_harness_recipe_and_verdict() {
    let tree = TempTree::new("produce-recipe-deferred");
    let photo = tree.path().join("photo.png");
    RgbImage::from_pixel(16, 16, image::Rgb([96, 120, 144])).save(&photo).unwrap();
    let expected = EditRecipe {
        exposure_ev: 0.75,
        contrast: 18.0,
        rationale: "synthetic harness result".to_string(),
        ..EditRecipe::default()
    };
    let result_fixture = tree.path().join("result.json");
    let summary_fixture = tree.path().join("summary.json");
    std::fs::write(
        &result_fixture,
        serde_json::json!({
            "recipe": expected,
            "verdict": "accept",
            "score": 91,
            "session": "synthetic-session"
        })
        .to_string(),
    )
    .unwrap();
    std::fs::write(&summary_fixture, r#"{"verdict":"accept","score":91}"#).unwrap();

    let fake_node = tree.path().join("fake-node");
    let harness = tree.path().join("analyze.mjs");
    let cli = tree.path().join("autoshade");
    std::fs::write(
        &fake_node,
        b"#!/bin/sh\nset -eu\ncp \"$AUTOSHADE_TEST_RESULT_FIXTURE\" \"$AUTOSHADE_HARNESS_RESULT\"\ncp \"$AUTOSHADE_TEST_SUMMARY_FIXTURE\" \"$AUTOSHADE_SESSION_SUMMARY\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&fake_node, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(&harness, b"synthetic harness").unwrap();
    std::fs::write(&cli, b"synthetic cli").unwrap();

    let mut env = ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    env.set("AUTOSHADE_PIPELINE", "harness");
    env.set("AUTOSHADE_NODE", &fake_node);
    env.set("AUTOSHADE_PI_HARNESS", &harness);
    env.set("AUTOSHADE_MCP_EXE", &cli);
    env.set("AUTOSHADE_TEST_RESULT_FIXTURE", &result_fixture);
    env.set("AUTOSHADE_TEST_SUMMARY_FIXTURE", &summary_fixture);
    env.set("DEEPSEEK_API_KEY", "synthetic-key");
    let config = Config::load();

    let (recipe, verdict, notes) = autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        None,
        None,
        GradeRequest::default(),
        false,
        autoshade::diag::silent(),
    )
    .unwrap();

    assert_eq!(recipe, expected);
    assert_eq!(verdict.decision, autoshade::advisor::Decision::Accept);
    assert_eq!(verdict.reasons, ["critic score 91/100"]);
    assert!(notes.is_empty());
}

#[cfg(unix)]
#[test]
fn a_multi_round_judge_chain_stops_when_the_model_repeats_its_settings() {
    let tree = TempTree::new("produce-recipe-multi-round");
    let photo = tree.path().join("photo.png");
    RgbImage::from_pixel(16, 16, image::Rgb([96, 120, 144]))
        .save(&photo)
        .unwrap();

    // One fixture per model call, served in order: the initial propose/verify/
    // judge, one guided round, and a second guided proposal that returns the
    // SAME settings with fresh prose.
    let seq = tree.path().join("seq");
    std::fs::create_dir_all(&seq).unwrap();
    std::fs::write(seq.join("counter"), b"1").unwrap();
    let recipe = |exposure: f32, rationale: &str| {
        serde_json::json!({
            "exposure_ev": exposure,
            "contrast": 10.0,
            "rationale": rationale,
        })
        .to_string()
    };
    let accept = || r#"{"decision":"accept","reasons":[]}"#.to_string();
    let judged = |score: u32| {
        format!(
            r#"{{"score":{score},"decision":"revise","critique":"c","hint":"keep going"}}"#
        )
    };
    let calls = [
        recipe(0.9, "first revision"),
        accept(),
        judged(50),
        recipe(1.2, "second revision"),
        accept(),
        judged(60),
        recipe(1.2, "same settings, new words"),
        // Traps: a chain that failed to short-circuit would reach these and
        // adopt a different recipe, so the assertions below can see it.
        recipe(2.0, "should never be asked"),
        accept(),
        judged(99),
    ];
    for (index, text) in calls.iter().enumerate() {
        std::fs::write(
            seq.join(format!("{}.json", index + 1)),
            serde_json::json!({ "ok": true, "text": text }).to_string(),
        )
        .unwrap();
    }

    let fake_node = tree.path().join("fake-node");
    std::fs::write(
        &fake_node,
        b"#!/bin/sh\nset -eu\nn=$(cat \"$AUTOSHADE_TEST_SEQ/counter\")\ncp \"$AUTOSHADE_TEST_SEQ/$n.json\" \"$AUTOSHADE_MODEL_RESULT\"\ncp \"$AUTOSHADE_MODEL_REQUEST\" \"$AUTOSHADE_TEST_SEQ/request-$n.json\"\necho $((n + 1)) > \"$AUTOSHADE_TEST_SEQ/counter\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&fake_node, std::fs::Permissions::from_mode(0o755)).unwrap();
    let harness = tree.path().join("complete.mjs");
    std::fs::write(&harness, b"synthetic harness").unwrap();

    let mut env = ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    env.set("AUTOSHADE_PIPELINE", "harness");
    env.set("AUTOSHADE_NODE", &fake_node);
    env.set("AUTOSHADE_PI_HARNESS", &harness);
    env.set("AUTOSHADE_TEST_SEQ", &seq);
    env.set("DEEPSEEK_API_KEY", "synthetic-key");
    env.set("OPENAI_API_KEY", "synthetic-key");
    let config = Config::load();

    let base = EditRecipe {
        exposure_ev: 0.5,
        contrast: 10.0,
        ..EditRecipe::default()
    };
    let (recipe, verdict, _) = autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        Some("brighter"),
        Some(&base),
        GradeRequest {
            think: true,
            ..GradeRequest::default()
        },
        true,
        autoshade::diag::silent(),
    )
    .unwrap();

    assert!(
        (recipe.exposure_ev - 1.2).abs() < 1e-6,
        "the reviewed revision stands when the next one changes nothing: {recipe:?}"
    );
    assert_eq!(verdict.decision, autoshade::advisor::Decision::Accept);
    let consumed: u32 = std::fs::read_to_string(seq.join("counter"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert_eq!(
        consumed, 8,
        "the unchanged proposal must buy no verify and no re-judge"
    );
}

#[cfg(unix)]
fn scripted_model(tree: &TempTree, calls: &[String]) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let seq = tree.path().join("seq");
    std::fs::create_dir_all(&seq).unwrap();
    std::fs::write(seq.join("counter"), b"1").unwrap();
    for (index, text) in calls.iter().enumerate() {
        std::fs::write(
            seq.join(format!("{}.json", index + 1)),
            serde_json::json!({ "ok": true, "text": text }).to_string(),
        )
        .unwrap();
    }
    let node = tree.path().join("fake-node");
    std::fs::write(
        &node,
        b"#!/bin/sh\nset -eu\nn=$(cat \"$AUTOSHADE_TEST_SEQ/counter\")\ncp \"$AUTOSHADE_TEST_SEQ/$n.json\" \"$AUTOSHADE_MODEL_RESULT\"\ncp \"$AUTOSHADE_MODEL_REQUEST\" \"$AUTOSHADE_TEST_SEQ/request-$n.json\"\necho $((n + 1)) > \"$AUTOSHADE_TEST_SEQ/counter\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&node, std::fs::Permissions::from_mode(0o755)).unwrap();
    let harness = tree.path().join("complete.mjs");
    std::fs::write(&harness, b"synthetic harness").unwrap();
    (node, harness, seq)
}

#[cfg(unix)]
fn scripted_model_env(tree: &TempTree, node: &Path, harness: &Path, seq: &Path) -> ScopedEnv {
    let mut env = ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    env.set("AUTOSHADE_PIPELINE", "harness");
    env.set("AUTOSHADE_NODE", node);
    env.set("AUTOSHADE_PI_HARNESS", harness);
    env.set("AUTOSHADE_TEST_SEQ", seq);
    env.set("DEEPSEEK_API_KEY", "synthetic-key");
    env.set("OPENAI_API_KEY", "synthetic-key");
    env
}

#[cfg(unix)]
fn scripted_model_calls(seq: &Path) -> u32 {
    std::fs::read_to_string(seq.join("counter"))
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

#[cfg(unix)]
fn refine_photo(tree: &TempTree) -> std::path::PathBuf {
    let photo = tree.path().join("photo.png");
    RgbImage::from_pixel(16, 16, image::Rgb([96, 120, 144]))
        .save(&photo)
        .unwrap();
    photo
}

#[cfg(unix)]
fn refine_base() -> EditRecipe {
    EditRecipe {
        exposure_ev: 0.5,
        contrast: 10.0,
        ..EditRecipe::default()
    }
}

#[cfg(unix)]
#[test]
fn a_lower_scoring_revision_is_discarded_and_the_reviewed_recipe_stands() {
    let tree = TempTree::new("produce-recipe-no-harm");
    let photo = refine_photo(&tree);
    let recipe = |exposure: f32, rationale: &str| {
        serde_json::json!({
            "exposure_ev": exposure,
            "contrast": 10.0,
            "rationale": rationale,
        })
        .to_string()
    };
    let accept = || r#"{"decision":"accept","reasons":[]}"#.to_string();
    let judged = |score: u32| {
        format!(r#"{{"score":{score},"decision":"revise","critique":"c","hint":"keep going"}}"#)
    };
    let (node, harness, seq) = scripted_model(
        &tree,
        &[
            recipe(0.9, "first revision"),
            accept(),
            judged(50),
            // The guided revision re-scores LOWER than the held recipe.
            recipe(1.5, "worse revision"),
            accept(),
            judged(40),
            // Traps: a chain that adopted the worse revision would reach these.
            recipe(2.0, "should never be asked"),
            accept(),
            judged(99),
        ],
    );
    let _env = scripted_model_env(&tree, &node, &harness, &seq);
    let config = Config::load();

    let (recipe, verdict, _) = autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        Some("brighter"),
        Some(&refine_base()),
        GradeRequest {
            think: true,
            ..GradeRequest::default()
        },
        true,
        autoshade::diag::silent(),
    )
    .unwrap();

    assert!(
        (recipe.exposure_ev - 0.9).abs() < 1e-6,
        "a revision that re-scores lower is discarded: {recipe:?}"
    );
    assert_eq!(verdict.decision, autoshade::advisor::Decision::Accept);
    assert_eq!(
        scripted_model_calls(&seq),
        7,
        "a lower re-score ends the chain instead of buying another round"
    );
}

#[cfg(unix)]
#[test]
fn a_failed_revision_keeps_the_reviewed_recipe() {
    let tree = TempTree::new("produce-recipe-round-failed");
    let photo = refine_photo(&tree);
    let recipe = |exposure: f32, rationale: &str| {
        serde_json::json!({
            "exposure_ev": exposure,
            "contrast": 10.0,
            "rationale": rationale,
        })
        .to_string()
    };
    let accept = || r#"{"decision":"accept","reasons":[]}"#.to_string();
    let judged = |score: u32| {
        format!(r#"{{"score":{score},"decision":"revise","critique":"c","hint":"keep going"}}"#)
    };
    let (node, harness, seq) = scripted_model(
        &tree,
        &[
            recipe(0.9, "first revision"),
            accept(),
            judged(50),
            // The guided proposal fails outright.
            r#"{"ok":false,"error":"synthetic propose failure"}"#.to_string(),
            // Traps: a chain that kept going would reach these.
            recipe(2.0, "should never be asked"),
            accept(),
            judged(99),
        ],
    );
    let _env = scripted_model_env(&tree, &node, &harness, &seq);
    let config = Config::load();

    let (recipe, verdict, _) = autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        Some("brighter"),
        Some(&refine_base()),
        GradeRequest {
            think: true,
            ..GradeRequest::default()
        },
        true,
        autoshade::diag::silent(),
    )
    .unwrap();

    assert!(
        (recipe.exposure_ev - 0.9).abs() < 1e-6,
        "a failed round leaves the reviewed recipe untouched: {recipe:?}"
    );
    assert_eq!(verdict.decision, autoshade::advisor::Decision::Accept);
    assert_eq!(scripted_model_calls(&seq), 5, "the chain stopped at the failed proposal");
}

#[cfg(unix)]
#[test]
fn an_unattended_request_can_never_buy_a_thinking_round() {
    assert!(
        !GradeRequest::default().think,
        "the struct default is the batch default"
    );
    assert!(
        !GradeRequest::with_style(0.3).think,
        "`batch` builds its request through with_style"
    );
    let eval_request = GradeRequest {
        strength: autoshade::recipe::GradeStrength::calibrated(),
        ..GradeRequest::default()
    };
    assert!(!eval_request.think, "eval must keep measuring the bare proposal");
    assert_eq!(
        eval_request.strength.get(),
        autoshade::recipe::GradeStrength::CALIBRATED
    );

    // Even with the judge ON, a request that did not ask to think gets ONE
    // guided round: the ungated cap is 1, so no second proposal is bought.
    let tree = TempTree::new("produce-recipe-no-think");
    let photo = refine_photo(&tree);
    let recipe = |exposure: f32, rationale: &str| {
        serde_json::json!({
            "exposure_ev": exposure,
            "contrast": 10.0,
            "rationale": rationale,
        })
        .to_string()
    };
    let accept = || r#"{"decision":"accept","reasons":[]}"#.to_string();
    let judged = |score: u32| {
        format!(r#"{{"score":{score},"decision":"revise","critique":"c","hint":"keep going"}}"#)
    };
    let (node, harness, seq) = scripted_model(
        &tree,
        &[
            recipe(0.9, "first revision"),
            accept(),
            judged(50),
            recipe(1.2, "second revision"),
            accept(),
            judged(60),
            // Traps: a request that could think would buy another round here.
            recipe(2.0, "should never be asked"),
            accept(),
            judged(99),
        ],
    );
    let _env = scripted_model_env(&tree, &node, &harness, &seq);
    let config = Config::load();

    let (recipe, _, _) = autoshade::pipeline::produce_recipe(
        &photo,
        Some(photo.as_path()),
        &config,
        false,
        Some("brighter"),
        Some(&refine_base()),
        GradeRequest::default(),
        true,
        autoshade::diag::silent(),
    )
    .unwrap();

    assert!(
        (recipe.exposure_ev - 1.2).abs() < 1e-6,
        "the one guided round is adopted: {recipe:?}"
    );
    assert_eq!(
        scripted_model_calls(&seq),
        7,
        "a non-thinking request must not buy a second guided round"
    );
}

#[cfg(unix)]
#[test]
fn a_refine_keeps_what_the_model_schema_cannot_express() {
    let tree = TempTree::new("produce-recipe-carry-over");
    let photo = refine_photo(&tree);

    // The photographer's edit: an AI-selected sky with recolour gains, a
    // hand-drawn radial, manual lens corrections and an UNSAVED profile
    // toggle-off. None of it is in the model's schema.
    let base = EditRecipe {
        masks: vec![
            LocalAdjustment {
                mask: MaskGeometry::Bitmap {
                    path: "mask-sky.png".into(),
                },
                color_gains: Some([1.2, 1.0, 0.8]),
                exposure_ev: -0.5,
                ..LocalAdjustment::default()
            },
            LocalAdjustment {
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
                ..LocalAdjustment::default()
            },
        ],
        lens_distortion: -8.0,
        lens_vignette: 30.0,
        lens_vignette_mid: 40.0,
        lens_profile: LensProfile {
            distortion: vec![1.0, 1.001, 1.002],
            distortion_on: false,
            ..LensProfile::default()
        },
        ..EditRecipe::default()
    };
    // What the model can return: a parametric mask, lens fields at default.
    let proposed = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Linear {
                zero_x: 0.5,
                zero_y: 0.0,
                full_x: 0.5,
                full_y: 0.4,
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    // The model's schema makes the lens trio NULLABLE: null is "no opinion",
    // a number is the answer. The fixture states no opinion about them.
    let mut proposed_value = serde_json::to_value(&proposed).unwrap();
    for key in ["lens_distortion", "lens_vignette", "lens_vignette_mid"] {
        proposed_value[key] = serde_json::Value::Null;
    }
    let proposed_json = proposed_value.to_string();
    let accept = r#"{"decision":"accept","reasons":[]}"#.to_string();
    let (node, harness, seq) = scripted_model(&tree, &[proposed_json, accept.clone()]);
    let _env = scripted_model_env(&tree, &node, &harness, &seq);
    let config = Config::load();

    let (recipe, _, _) = autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        None,
        Some(&base),
        GradeRequest::default(),
        false,
        autoshade::diag::silent(),
    )
    .unwrap();

    assert_eq!(recipe.masks.len(), 2, "the bitmap mask must survive Refine");
    let MaskGeometry::Bitmap { path } = &recipe.masks[0].mask else {
        panic!("the carried mask must come first, got {:?}", recipe.masks[0].mask)
    };
    assert_eq!(path, "mask-sky.png");
    assert_eq!(
        recipe.masks[0].color_gains,
        Some([1.2, 1.0, 0.8]),
        "the recolour gains ride with the carried mask"
    );
    assert_eq!(recipe.lens_distortion, -8.0, "manual lens correction kept");
    assert_eq!(recipe.lens_vignette, 30.0);
    assert_eq!(recipe.lens_vignette_mid, 40.0);
    assert!(
        matches!(recipe.masks[1].mask, MaskGeometry::Linear { .. }),
        "the model's own proposal is still there, after the carried one"
    );
}

#[cfg(unix)]
#[test]
fn a_stated_lens_value_beats_the_base_and_silence_carries_it() {
    let tree = TempTree::new("produce-recipe-lens-opinion");
    let photo = refine_photo(&tree);
    let base = EditRecipe {
        lens_distortion: -8.0,
        lens_vignette: 30.0,
        ..EditRecipe::default()
    };

    // The model STATES distortion (zero it) and says nothing about vignette.
    let proposed = EditRecipe {
        exposure_ev: 0.4,
        ..EditRecipe::default()
    };
    let mut proposed_value = serde_json::to_value(&proposed).unwrap();
    proposed_value["lens_distortion"] = serde_json::json!(0.0);
    proposed_value["lens_vignette"] = serde_json::Value::Null;
    let proposed_json = proposed_value.to_string();
    let accept = r#"{"decision":"accept","reasons":[]}"#.to_string();
    let (node, harness, seq) = scripted_model(&tree, &[proposed_json, accept]);
    let _env = scripted_model_env(&tree, &node, &harness, &seq);
    let config = Config::load();

    let (recipe, _, _) = autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        None,
        Some(&base),
        GradeRequest::default(),
        false,
        autoshade::diag::silent(),
    )
    .unwrap();

    assert_eq!(
        recipe.lens_distortion, 0.0,
        "a stated zero is the model's answer and must not be overwritten by the base"
    );
    assert_eq!(
        recipe.lens_vignette, 30.0,
        "silence about the vignette carries the photographer's value"
    );
}

#[cfg(unix)]
#[test]
fn an_explicit_zero_survives_a_refine_that_cannot_state_it() {
    let tree = TempTree::new("produce-recipe-explicit-zero");
    let photo = refine_photo(&tree);
    let base = EditRecipe {
        sharpening: 60.0,
        explicit_zero: vec!["sharpen_detail".to_string()],
        ..EditRecipe::default()
    };

    let proposed = EditRecipe {
        sharpening: 40.0,
        ..EditRecipe::default()
    };
    let proposed_json = serde_json::to_string(&proposed).unwrap();
    let accept = r#"{"decision":"accept","reasons":[]}"#.to_string();
    let (node, harness, seq) = scripted_model(&tree, &[proposed_json, accept]);
    let _env = scripted_model_env(&tree, &node, &harness, &seq);
    let config = Config::load();

    let (recipe, _, _) = autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        None,
        Some(&base),
        GradeRequest::default(),
        false,
        autoshade::diag::silent(),
    )
    .unwrap();

    assert!(
        recipe.explicit_zero.iter().any(|k| k == "sharpen_detail"),
        "the photographer's explicit zero must survive the refine: {recipe:?}"
    );
    assert_eq!(
        recipe.sharpen_detail, 0.0,
        "the companion renders at zero, not at Lightroom's 25"
    );
    assert_eq!(
        recipe.sharpening, 40.0,
        "the response's own amount still stands"
    );
}

#[cfg(unix)]
#[test]
fn a_refine_is_no_more_current_than_its_base() {
    let tree = TempTree::new("produce-recipe-era");
    let photo = refine_photo(&tree);
    let doc = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
               \x20<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
               \x20 <rdf:Description rdf:about=\"\"\n\
               \x20   xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\"\n\
               \x20   crs:ProcessVersion=\"15.4\"\n\
               \x20   crs:ParametricShadows=\"0\"\n\
               \x20   crs:ParametricDarks=\"+40\"\n\
               \x20   crs:ParametricLights=\"0\"\n\
               \x20   crs:ParametricHighlights=\"0\"\n\
               \x20   crs:ParametricShadowSplit=\"25\"\n\
               \x20   crs:ParametricMidtoneSplit=\"50\"\n\
               \x20   crs:ParametricHighlightSplit=\"75\"\n\
               \x20   crs:HasSettings=\"True\"/>\n\
               \x20</rdf:RDF>\n\
               </x:xmpmeta>\n";

    // A v1.4 recipe beside that sidecar: era 1, and so holding no parametric
    // curve at all.
    let base = EditRecipe {
        schema_era: 1,
        exposure_ev: 0.2,
        ..EditRecipe::default()
    };
    let proposed = EditRecipe {
        exposure_ev: 0.5,
        ..EditRecipe::default()
    };
    let proposed_json = serde_json::to_string(&proposed).unwrap();
    let accept = r#"{"decision":"accept","reasons":[]}"#.to_string();
    let (node, harness, seq) = scripted_model(&tree, &[proposed_json.clone(), accept.clone()]);
    let _env = scripted_model_env(&tree, &node, &harness, &seq);
    let config = Config::load();

    let (recipe, _, _) = autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        None,
        Some(&base),
        GradeRequest::default(),
        false,
        autoshade::diag::silent(),
    )
    .unwrap();

    assert_eq!(
        recipe.schema_era, 1,
        "the carried defaults are a v1.4 recipe's, not the response's"
    );
    let merged = autoshade::xmp::merge_recipe_into_xmp(doc, &recipe).expect("mergeable");
    assert!(
        merged.doc.contains("crs:ParametricDarks=\"+40\""),
        "the refine's save must not delete the photographer's curve: {}",
        merged.doc
    );
    assert_eq!(recipe.exposure_ev, 0.5, "…and the refine itself stands");
}

#[cfg(unix)]
#[test]
fn a_current_refine_base_keeps_the_response_current() {
    let tree = TempTree::new("produce-recipe-era-current");
    let photo = refine_photo(&tree);
    let proposed = EditRecipe {
        exposure_ev: 0.5,
        ..EditRecipe::default()
    };
    let proposed_json = serde_json::to_string(&proposed).unwrap();
    let accept = r#"{"decision":"accept","reasons":[]}"#.to_string();
    let (node, harness, seq) = scripted_model(&tree, &[proposed_json, accept]);
    let _env = scripted_model_env(&tree, &node, &harness, &seq);
    let config = Config::load();

    let (fresh, _, _) = autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        None,
        Some(&EditRecipe::default()),
        GradeRequest::default(),
        false,
        autoshade::diag::silent(),
    )
    .unwrap();

    assert_eq!(fresh.schema_era, autoshade::recipe::SCHEMA_ERA);
}

#[cfg(unix)]
#[test]
fn every_crs_less_engine_carrier_survives_a_refine() {
    let tree = TempTree::new("produce-recipe-engine-carriers");
    let photo = refine_photo(&tree);
    let base = EditRecipe {
        retouch: vec![autoshade::retouch::RetouchArea::default()],
        pixel_layers: vec![autoshade::render::PixelLayer {
            path: "layer.png".into(),
            ..Default::default()
        }],
        lens_blur: Some(autoshade::render::LensBlur {
            depth_map: "depth.png".into(),
            ..Default::default()
        }),
        colour_field: Some(autoshade::recipe::ColourField::default()),
        ..EditRecipe::default()
    };
    let proposed = EditRecipe {
        exposure_ev: 0.4,
        ..EditRecipe::default()
    };
    let proposed_json = serde_json::to_string(&proposed).unwrap();
    let accept = r#"{"decision":"accept","reasons":[]}"#.to_string();
    let (node, harness, seq) = scripted_model(&tree, &[proposed_json, accept]);
    let _env = scripted_model_env(&tree, &node, &harness, &seq);
    let config = Config::load();

    let (recipe, _, _) = autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        None,
        Some(&base),
        GradeRequest::default(),
        false,
        autoshade::diag::silent(),
    )
    .unwrap();

    assert_eq!(
        recipe.retouch.len(),
        1,
        "the imported spot removals must survive the refine"
    );
    assert_eq!(
        recipe.pixel_layers.len(),
        1,
        "the generative-fill layers must survive the refine"
    );
    assert_eq!(
        recipe.pixel_layers[0].path, "layer.png",
        "the layer is the same one the photographer placed"
    );
    assert_eq!(
        recipe.lens_blur.as_ref().map(|b| b.depth_map.as_str()),
        Some("depth.png"),
        "the AI lens blur must survive the refine"
    );
    assert!(
        recipe.colour_field.is_some(),
        "the solved colour field must survive the refine"
    );
}

#[cfg(unix)]
#[test]
fn every_engine_only_carried_control_survives_a_refine() {
    use autoshade::advisor::catalogue::{Shape, RECIPE_CONTROLS};

    // Every engine-only control the sidecar owns is unreachable from the
    // model's schema, so the refine's carry-over is its only way home.
    let carried: Vec<&str> = RECIPE_CONTROLS
        .iter()
        .filter(|c| c.engine_only && c.crs.is_owned())
        .map(|c| c.name)
        .collect();
    assert!(
        carried.contains(&"sharpen_detail") && carried.contains(&"color_nr"),
        "premise: the rendered Detail axes must reach this sieve"
    );
    assert!(carried.len() > 9, "premise: the sieve is wider than nine rows");
    assert!(
        carried.contains(&"passthrough"),
        "premise: the pass-through row must reach this sieve"
    );
    for pair in ["ca_r", "ca_b"] {
        assert!(
            carried.contains(&pair),
            "the rendered-but-engine-only pair must be probed"
        );
    }

    // A base holding a non-neutral value for every one of them, built through
    // serde so a renamed field cannot slip past. Probed BY SHAPE.
    let neutral = EditRecipe::default();
    let mut json = serde_json::to_value(&neutral).expect("recipe serialises");
    for name in &carried {
        let shape = RECIPE_CONTROLS
            .iter()
            .find(|c| c.name == *name)
            .map(|c| c.shape)
            .expect("a registry row");
        json[*name] = match shape {
            Shape::Bool => serde_json::json!(true),
            Shape::EngineCarrier if *name == "point_colors" => serde_json::json!([
                { "src_hue": 1.0, "src_sat": 0.5, "src_lum": 0.5, "hue_shift": 0.3 }
            ]),
            Shape::EngineCarrier if *name == "look" => serde_json::json!({
                "name": "Adobe Color",
                "amount": 1.0,
                "base_profile": "Adobe Standard"
            }),
            Shape::Text => serde_json::json!("Adobe Standard"),
            Shape::EngineCarrier => {
                serde_json::json!({ "UprightFocalLength35mm": "15.491801514" })
            }
            _ => serde_json::json!(3.0),
        };
    }
    let mut base: EditRecipe =
        serde_json::from_value(json).expect("the probe values are in range");
    base.clamp();
    let base_value = serde_json::to_value(&base).unwrap();

    let tree = TempTree::new("produce-recipe-carried-effects");
    let photo = refine_photo(&tree);
    let proposed = EditRecipe {
        exposure_ev: 0.4,
        ..EditRecipe::default()
    };
    let proposed_json = serde_json::to_string(&proposed).unwrap();
    let accept = r#"{"decision":"accept","reasons":[]}"#.to_string();
    let (node, harness, seq) = scripted_model(&tree, &[proposed_json, accept]);
    let _env = scripted_model_env(&tree, &node, &harness, &seq);
    let config = Config::load();

    let (recipe, _, _) = autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        None,
        Some(&base),
        GradeRequest::default(),
        false,
        autoshade::diag::silent(),
    )
    .unwrap();
    let refined_value = serde_json::to_value(&recipe).unwrap();

    for name in &carried {
        assert_eq!(
            refined_value.get(*name),
            base_value.get(*name),
            "{name} must survive the refine"
        );
    }
}

#[cfg(unix)]
fn nullable_probe_base() -> (Vec<&'static str>, EditRecipe, serde_json::Value) {
    use autoshade::advisor::catalogue::{global_control, nullable_controls, Shape};

    let nullable = nullable_controls();
    assert!(
        nullable.len() >= 28,
        "premise: the unlocking happened: {nullable:?}"
    );
    let neutral = EditRecipe::default();
    let mut json = serde_json::to_value(&neutral).expect("recipe serialises");
    for name in &nullable {
        let shape = global_control(name).map(|c| c.shape).expect("a registry row");
        json[*name] = match shape {
            Shape::NullableBool => serde_json::json!(true),
            _ => serde_json::json!(3.0),
        };
    }
    let mut base: EditRecipe = serde_json::from_value(json).expect("the probes are in range");
    base.clamp();
    let neutral_value = serde_json::to_value(&neutral).unwrap();
    (nullable, base, neutral_value)
}

#[cfg(unix)]
fn refine_with_scripted_response(base: &EditRecipe, proposed: serde_json::Value) -> EditRecipe {
    let tree = TempTree::new("produce-recipe-nullable");
    let photo = refine_photo(&tree);
    let accept = r#"{"decision":"accept","reasons":[]}"#.to_string();
    let (node, harness, seq) = scripted_model(&tree, &[proposed.to_string(), accept]);
    let _env = scripted_model_env(&tree, &node, &harness, &seq);
    let config = Config::load();
    autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        None,
        Some(base),
        GradeRequest::default(),
        false,
        autoshade::diag::silent(),
    )
    .unwrap()
    .0
}

#[cfg(unix)]
#[test]
fn an_unstated_nullable_control_keeps_the_photographers_value() {
    let (nullable, base, _neutral) = nullable_probe_base();
    let base_value = serde_json::to_value(&base).unwrap();

    // The response answers NULL on every nullable control: no opinion.
    let mut silent = serde_json::to_value(EditRecipe {
        exposure_ev: 0.4,
        ..EditRecipe::default()
    })
    .unwrap();
    for name in &nullable {
        silent[*name] = serde_json::Value::Null;
    }
    let recipe = refine_with_scripted_response(&base, silent);
    let refined = serde_json::to_value(&recipe).unwrap();

    for name in &nullable {
        assert_eq!(
            refined.get(*name),
            base_value.get(*name),
            "{name}: a null answer lost the photographer's value"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_stated_nullable_control_beats_the_photographers_value() {
    use autoshade::advisor::catalogue::{global_control, Shape};

    let (nullable, base, _neutral) = nullable_probe_base();
    // The response states every nullable control at its neutral value: a real
    // bool for the switches (null there means "no opinion"), 0 for numbers.
    let mut spoken = serde_json::to_value(EditRecipe::default()).unwrap();
    for name in &nullable {
        let shape = global_control(name).map(|c| c.shape).expect("a registry row");
        spoken[*name] = match shape {
            Shape::NullableBool => serde_json::json!(false),
            _ => serde_json::json!(0.0),
        };
    }
    let recipe = refine_with_scripted_response(&base, spoken.clone());
    let refined = serde_json::to_value(&recipe).unwrap();
    let spoken_recipe: EditRecipe = serde_json::from_value(spoken).unwrap();
    let expected = serde_json::to_value(&spoken_recipe).unwrap();

    for name in &nullable {
        assert_eq!(
            refined.get(*name),
            expected.get(*name),
            "{name}: a stated value was overwritten by the base"
        );
    }
}

#[cfg(unix)]
fn radial(angle: f32, top: f32, midpoint: f32, mask_version: u32) -> MaskGeometry {
    MaskGeometry::Radial {
        top,
        left: 0.2,
        bottom: 0.8,
        right: 0.8,
        feather: 0.5,
        roundness: 0.0,
        flipped: false,
        angle,
        midpoint,
        mask_version,
    }
}

#[cfg(unix)]
#[test]
fn a_refine_takes_the_models_radial_rotation() {
    let base = EditRecipe {
        masks: vec![LocalAdjustment {
            name: "subject".into(),
            mask: radial(15.0, 0.2, 50.0, 2),
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let proposed = EditRecipe {
        masks: vec![LocalAdjustment {
            name: "subject".into(),
            mask: radial(-40.0, 0.35, 50.0, 2),
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let recipe = refine_with_scripted_response(&base, serde_json::to_value(&proposed).unwrap());

    assert_eq!(recipe.masks.len(), 1, "a rotated ellipse is not a carried duplicate");
    let MaskGeometry::Radial { angle, top, .. } = recipe.masks[0].mask else {
        panic!("expected a radial, got {:?}", recipe.masks[0].mask)
    };
    assert_eq!(
        (angle, top),
        (-40.0, 0.35),
        "the rotation and the re-drawn box are the model's answer"
    );
}

#[cfg(unix)]
#[test]
fn a_refine_keeps_the_photographers_radial_midpoint() {
    let base = EditRecipe {
        masks: vec![LocalAdjustment {
            name: "subject".into(),
            mask: radial(15.0, 0.2, 30.0, 3),
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let proposed = EditRecipe {
        masks: vec![LocalAdjustment {
            name: "subject".into(),
            mask: radial(-40.0, 0.2, 50.0, 2),
            exposure_ev: 0.3,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let recipe = refine_with_scripted_response(&base, serde_json::to_value(&proposed).unwrap());

    let MaskGeometry::Radial {
        midpoint,
        mask_version,
        angle,
        top,
        ..
    } = recipe.masks[0].mask
    else {
        panic!("expected a radial, got {:?}", recipe.masks[0].mask)
    };
    assert_eq!(midpoint, 30.0, "the photographer's Midpoint must survive a Refine");
    assert_eq!(mask_version, 3, "…and so must Lightroom's own geometry version");
    assert_eq!(angle, -40.0, "but the model's rotation is still its answer");
    assert_eq!(top, 0.2, "and nothing else in the geometry moved");
    assert_eq!(recipe.masks[0].exposure_ev, 0.3, "nor anything else in the adjustment");
}

#[cfg(unix)]
#[test]
fn a_renamed_radial_carries_nothing_from_the_photographers_mask() {
    let base = EditRecipe {
        masks: vec![LocalAdjustment {
            name: "subject".into(),
            mask: radial(15.0, 0.2, 30.0, 3),
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let proposed = EditRecipe {
        masks: vec![LocalAdjustment {
            name: "subject 2".into(),
            mask: radial(-40.0, 0.2, 50.0, 2),
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let recipe = refine_with_scripted_response(&base, serde_json::to_value(&proposed).unwrap());

    let MaskGeometry::Radial { midpoint, .. } = recipe.masks[0].mask else {
        panic!("expected a radial, got {:?}", recipe.masks[0].mask)
    };
    assert_eq!(midpoint, 50.0, "an unmatched name carries nothing");
}

#[test]
fn the_export_guard_refuses_a_sibling_library_photo_but_allows_new_names() {
    let tree = TempTree::new("guard-sibling");
    let (a, b) = (tree.path().join("TripA"), tree.path().join("TripB"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let raw = a.join("DSC1.arw");
    let victim = b.join("DSC2.jpg");
    std::fs::write(&raw, b"raw").unwrap();
    std::fs::write(&victim, b"an existing library photo").unwrap();

    assert!(
        autoshade::pipeline::guard_readonly(&a.join("out.tif"), &raw).is_ok(),
        "a new name in the photo's own folder is a destination"
    );
    assert!(
        autoshade::pipeline::guard_readonly(&a.join("out/nested.tif"), &raw).is_ok(),
        "a subfolder under the library is a destination too"
    );
    assert!(
        autoshade::pipeline::guard_readonly(
            &autoshade::pipeline::default_out(&raw, "developed", "tif"),
            &raw
        )
        .is_ok(),
        "the default delivery folder outside the library is always allowed"
    );
    assert!(
        autoshade::pipeline::guard_readonly(
            Path::new("out/DSC0001.matched.json"),
            Path::new("out/DSC0001.preview.jpg")
        )
        .is_ok(),
        "a source that lives in our own out folder may be written beside"
    );
    assert!(
        autoshade::pipeline::guard_readonly(&victim, &raw).is_err(),
        "a sibling folder's existing photo must be refused"
    );
    assert!(
        autoshade::pipeline::guard_readonly(&b.join("brand-new.tif"), &raw).is_ok(),
        "a new file in that sibling folder loses nothing"
    );
    let notes = b.join("notes.txt");
    std::fs::write(&notes, b"x").unwrap();
    assert!(
        autoshade::pipeline::guard_readonly(&notes, &raw).is_ok(),
        "a non-photo file is not ours to protect"
    );
    assert_eq!(
        std::fs::read(&victim).unwrap(),
        b"an existing library photo",
        "the refused photo is left byte-for-byte untouched"
    );
    let dodge = a.join("..").join("TripB").join("DSC2.jpg");
    assert!(
        autoshade::pipeline::guard_readonly(&dodge, &raw).is_err(),
        "a `..` detour must not replace a photo either"
    );

    // The path fold itself: the root's parent IS the root, so a root-level
    // `..` cannot produce a drive-relative spelling that dodges the check.
    let slash_root = std::path::PathBuf::from(std::path::MAIN_SEPARATOR.to_string());
    assert_eq!(
        autoshade::pipeline::normalize_lexical(&slash_root.join("../Photography/x")),
        slash_root.join("Photography/x"),
        "the root's parent is the root"
    );
}

#[test]
fn the_projection_member_stages_what_write_xmp_publishes() {
    let tree = TempTree::new("xmp-member");
    let mut env = ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    let raw = tree.path().join("member.dng");
    std::fs::write(&raw, b"raw").unwrap();
    let sibling = raw.with_extension("xmp");
    std::fs::write(
        &sibling,
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n \
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  \
         <rdf:Description rdf:about=\"\"\n    \
         xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\"\n    \
         crs:PointColor=\"0\"\n    crs:Exposure2012=\"+1.00\"\n    \
         crs:HasSettings=\"True\">\n  </rdf:Description>\n \
         </rdf:RDF>\n</x:xmpmeta>\n",
    )
    .unwrap();
    let recipe = EditRecipe {
        exposure_ev: 0.75,
        contrast: 9.0,
        ..EditRecipe::default()
    };

    let (member, _, _) = autoshade::pipeline::xmp_projection_member(
        &raw,
        &recipe,
        true,
        autoshade::diag::silent(),
    )
    .unwrap();
    let autoshade::store::CommitMember::Write(staged) = member else {
        panic!("a source develop of a RAW projects");
    };
    let (out, _, _) =
        autoshade::pipeline::write_xmp(&raw, &recipe, autoshade::diag::silent()).unwrap();
    assert_eq!(
        std::fs::read(&out).unwrap(),
        staged,
        "the commit member is exactly the bytes the writer publishes"
    );
    assert!(
        String::from_utf8_lossy(&staged).contains("crs:PointColor=\"0\""),
        "…merge base included"
    );

    let (member, note, losses) = autoshade::pipeline::xmp_projection_member(
        &raw,
        &recipe,
        false,
        autoshade::diag::silent(),
    )
    .unwrap();
    assert!(
        matches!(member, autoshade::store::CommitMember::Clear),
        "AI-generated pixels have no sidecar to project"
    );
    assert!(note.is_none() && losses.is_empty());

    let baked = tree.path().join("member.png");
    std::fs::write(&baked, b"png").unwrap();
    let (member, _, _) = autoshade::pipeline::xmp_projection_member(
        &baked,
        &recipe,
        true,
        autoshade::diag::silent(),
    )
    .unwrap();
    assert!(
        matches!(member, autoshade::store::CommitMember::Clear),
        "a baked source has no Lightroom-sidecar convention"
    );
}

#[cfg(unix)]
fn refine_with_grade(base: &EditRecipe, calls: &[String], strength: f32, think: bool) -> (EditRecipe, u32) {
    let tree = TempTree::new("produce-recipe-ladder");
    let photo = refine_photo(&tree);
    let (node, harness, seq) = scripted_model(&tree, calls);
    let _env = scripted_model_env(&tree, &node, &harness, &seq);
    let config = Config::load();
    let (recipe, _, _) = autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        Some("brighter"),
        Some(base),
        GradeRequest {
            strength: autoshade::recipe::GradeStrength::new(strength),
            think,
            ..GradeRequest::default()
        },
        true,
        autoshade::diag::silent(),
    )
    .unwrap();
    (recipe, scripted_model_calls(&seq))
}

#[cfg(unix)]
fn refine_calls() -> (impl Fn(f32, &str) -> String, impl Fn() -> String, impl Fn(u32) -> String) {
    (
        |exposure: f32, rationale: &str| {
            serde_json::json!({
                "exposure_ev": exposure,
                "contrast": 10.0,
                "rationale": rationale,
            })
            .to_string()
        },
        || r#"{"decision":"accept","reasons":[]}"#.to_string(),
        |score: u32| {
            format!(r#"{{"score":{score},"decision":"revise","critique":"c","hint":"keep going"}}"#)
        },
    )
}

#[cfg(unix)]
#[test]
fn a_committed_grade_buys_three_rounds_and_an_equal_rejudge_adopts() {
    let (recipe_of, accept, judged) = refine_calls();
    let calls = vec![
        recipe_of(0.9, "first"),
        accept(),
        judged(50),
        recipe_of(1.0, "second"),
        accept(),
        // EQUAL re-score: the judge asked for the round and nothing was lost.
        judged(50),
        recipe_of(1.1, "third"),
        accept(),
        judged(60),
        recipe_of(1.2, "fourth"),
        accept(),
        judged(70),
        // Trap: a fourth round must not be bought at the committed cap.
        recipe_of(2.0, "should never be asked"),
        accept(),
        judged(99),
    ];
    let (recipe, consumed) = refine_with_grade(&refine_base(), &calls, 0.9, false);

    assert!(
        (recipe.exposure_ev - 1.2).abs() < 1e-6,
        "an equal re-score adopts and the committed ladder keeps iterating: {recipe:?}"
    );
    assert_eq!(
        consumed, 13,
        "three rounds of three calls plus the initial three; the fourth round is never bought"
    );
}

#[cfg(unix)]
#[test]
fn a_first_round_is_bought_even_when_the_score_clears_the_target() {
    let (recipe_of, accept, judged) = refine_calls();
    let calls = vec![
        recipe_of(0.9, "first"),
        accept(),
        // 85 clears the restrained target (78), but R20's first round is
        // unconditional: the judge asked for a revision, so it is bought.
        judged(85),
        recipe_of(1.0, "second"),
        accept(),
        judged(90),
        // Trap: the restrained cap is one round.
        recipe_of(2.0, "should never be asked"),
        accept(),
        judged(99),
    ];
    let (recipe, consumed) = refine_with_grade(&refine_base(), &calls, 0.2, false);

    assert!(
        (recipe.exposure_ev - 1.0).abs() < 1e-6,
        "the first round is bought and adopted: {recipe:?}"
    );
    assert_eq!(consumed, 7, "one round, then the cap stops the chain");
}

#[cfg(unix)]
#[test]
fn a_restrained_thinking_grade_still_buys_only_one_round() {
    let (recipe_of, accept, judged) = refine_calls();
    let calls = vec![
        recipe_of(0.9, "first"),
        accept(),
        judged(50),
        recipe_of(1.0, "second"),
        accept(),
        judged(60),
        // Trap: the restrained band's cap is one round even when thinking.
        recipe_of(2.0, "should never be asked"),
        accept(),
        judged(99),
    ];
    let (recipe, consumed) = refine_with_grade(&refine_base(), &calls, 0.2, true);

    assert!(
        (recipe.exposure_ev - 1.0).abs() < 1e-6,
        "one guided round is adopted: {recipe:?}"
    );
    assert_eq!(consumed, 7, "the restrained band stops after one round");
}

#[test]
fn a_saved_calibration_resolves_by_newest_intent() {
    use std::time::{Duration as StdDuration, SystemTime};

    let tree = TempTree::new("fit-calibration-intent");
    let mut env = ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    let raw = tree.path().join("calibration.dng");
    std::fs::write(
        &raw,
        support::synthetic_dng(16, 8, Orientation::Normal, None, false),
    )
    .unwrap();
    let stored = EditRecipe {
        lens_profile: LensProfile {
            distortion: vec![1.0, 1.01],
            distortion_on: true,
            ..LensProfile::default()
        },
        ..EditRecipe::default()
    };
    let dev = autoshade::store::develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    std::fs::write(
        autoshade::store::recipe_target(&raw),
        serde_json::to_vec(&stored).unwrap(),
    )
    .unwrap();
    let now = SystemTime::now();
    std::fs::OpenOptions::new()
        .write(true)
        .open(autoshade::store::recipe_target(&raw))
        .unwrap()
        .set_modified(now)
        .unwrap();

    // No sidecar: the stored develop answers, the common case.
    let cal = autoshade::pipeline::fit_calibration(&raw);
    assert_eq!(
        cal.lens_profile, stored.lens_profile,
        "the stored develop carries the calibration"
    );

    let lr = raw.with_extension("xmp");
    std::fs::write(
        &lr,
        autoshade::xmp::recipe_to_xmp(&EditRecipe {
            contrast: 33.0,
            ..EditRecipe::default()
        }),
    )
    .unwrap();
    let touch = |when: SystemTime| {
        std::fs::OpenOptions::new()
            .write(true)
            .open(&lr)
            .unwrap()
            .set_modified(when)
            .unwrap();
    };

    // A NEWER Lightroom edit supersedes the stored calibration.
    touch(now + StdDuration::from_secs(3600));
    let cal = autoshade::pipeline::fit_calibration(&raw);
    assert_ne!(
        cal.lens_profile, stored.lens_profile,
        "a newer Lightroom edit vetoes the stored calibration"
    );

    // An OLDER sidecar leaves the store in charge.
    touch(now - StdDuration::from_secs(3600));
    let cal = autoshade::pipeline::fit_calibration(&raw);
    assert_eq!(
        cal.lens_profile, stored.lens_profile,
        "the older sidecar does not veto"
    );

    // A NEUTRAL newer sidecar is not a save and does not veto either.
    std::fs::write(&lr, b"<x:xmpmeta/>").unwrap();
    touch(now + StdDuration::from_secs(3600));
    let cal = autoshade::pipeline::fit_calibration(&raw);
    assert_eq!(
        cal.lens_profile, stored.lens_profile,
        "a neutral sidecar is not intent"
    );
}

#[cfg(unix)]
fn component_radial() -> autoshade::recipe::MaskComponent {
    autoshade::recipe::MaskComponent {
        inverted: false,
        geometry: MaskGeometry::Radial {
            top: 0.2,
            left: 0.2,
            bottom: 0.8,
            right: 0.8,
            feather: 0.4,
            roundness: 0.0,
            flipped: false,
            angle: 0.0,
            midpoint: 50.0,
            mask_version: 2,
        },
        mode: autoshade::recipe::MaskCombine::Subtract,
    }
}

#[cfg(unix)]
#[test]
fn refine_preserves_engine_only_mask_state_without_blocking_plain_refinement() {
    let component = component_radial();
    let base = EditRecipe {
        masks: vec![LocalAdjustment {
            name: "subject".into(),
            mask: MaskGeometry::Linear {
                zero_x: 0.0,
                zero_y: 0.5,
                full_x: 1.0,
                full_y: 0.5,
            },
            components: vec![component.clone()],
            enabled: false,
            exposure_ev: 0.25,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let proposed = EditRecipe {
        masks: vec![LocalAdjustment {
            name: "subject".into(),
            mask: MaskGeometry::Linear {
                zero_x: 0.1,
                zero_y: 0.4,
                full_x: 0.9,
                full_y: 0.6,
            },
            exposure_ev: 0.75,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };

    let recipe =
        refine_with_scripted_response(&base, serde_json::to_value(&proposed).unwrap());

    assert!(!recipe.masks[0].enabled, "the user's disabled switch survives");
    assert_eq!(
        recipe.masks[0].components,
        vec![component],
        "the subtract component is engine-only and rides along"
    );
    assert_eq!(
        recipe.masks[0].exposure_ev, 0.75,
        "the model's representable slider refinement must survive"
    );

    // A plain mask (no engine-only state) still takes the response exactly.
    let plain_base = EditRecipe {
        masks: vec![LocalAdjustment {
            name: "plain".into(),
            exposure_ev: 0.2,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let expected = EditRecipe {
        masks: vec![LocalAdjustment {
            name: "plain".into(),
            mask: MaskGeometry::Linear {
                zero_x: 0.2,
                zero_y: 0.3,
                full_x: 0.8,
                full_y: 0.7,
            },
            exposure_ev: 0.9,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let refined =
        refine_with_scripted_response(&plain_base, serde_json::to_value(&expected).unwrap());
    assert_eq!(refined, expected, "plain masks still take the model response exactly");
}

#[cfg(unix)]
#[test]
fn a_renamed_state_bearing_mask_falls_back_to_the_base_masks() {
    let base = EditRecipe {
        masks: vec![LocalAdjustment {
            name: "subject".into(),
            components: vec![component_radial()],
            exposure_ev: 0.25,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    // The model returned its refined copy under a NEW name: keeping it
    // alongside the carried base would apply the coverage twice.
    let proposed = EditRecipe {
        masks: vec![LocalAdjustment {
            name: "subject refined".into(),
            exposure_ev: 0.9,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };

    let recipe =
        refine_with_scripted_response(&base, serde_json::to_value(&proposed).unwrap());

    assert_eq!(
        recipe.masks, base.masks,
        "identity lost means the base masks stand and the response's mask edits are discarded"
    );
    assert!(
        recipe.rationale.contains("did not preserve mask identities"),
        "the silent revert must be disclosed: {:?}",
        recipe.rationale
    );
}

#[cfg(unix)]
#[test]
fn the_adjust_envelope_carries_the_edit_and_the_request() {
    let tree = TempTree::new("produce-recipe-envelope");
    let photo = refine_photo(&tree);
    let base = EditRecipe {
        exposure_ev: 0.25,
        ..EditRecipe::default()
    };
    let proposed = EditRecipe {
        exposure_ev: 0.4,
        ..EditRecipe::default()
    };
    let accept = r#"{"decision":"accept","reasons":[]}"#.to_string();
    let (node, harness, seq) =
        scripted_model(&tree, &[serde_json::to_string(&proposed).unwrap(), accept]);
    let _env = scripted_model_env(&tree, &node, &harness, &seq);
    let config = Config::load();

    autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        Some("darken the sky a little"),
        Some(&base),
        GradeRequest {
            guide: autoshade::pipeline::Guide::Direction,
            ..GradeRequest::default()
        },
        false,
        autoshade::diag::silent(),
    )
    .unwrap();

    let request: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(seq.join("request-1.json")).expect("the first model request"),
    )
    .unwrap();
    let instruction = request["instruction"].as_str().expect("an instruction");
    let base_json = serde_json::to_string(&base).unwrap();
    assert!(
        instruction.contains(&base_json),
        "the current edit rides verbatim in the prompt"
    );
    // The envelope itself ends with the request; the full prompt appends the
    // control catalogue after it, so the public contract is that the request
    // is carried verbatim.
    assert!(
        instruction.contains("REQUEST: darken the sky a little"),
        "the request rides verbatim in the prompt: {}",
        instruction.chars().take(600).collect::<String>()
    );
    assert!(
        instruction.contains("COMPLETE EditRecipe that REPLACES"),
        "a full recipe, not a delta"
    );
    for what in autoshade::advisor::catalogue::AI_MASK_TARGETS {
        assert!(
            instruction.contains(&format!("what={what}")),
            "the envelope names `{what}` as the schema does"
        );
    }
    assert!(
        instruction.contains("byte-exact"),
        "an existing mask is edited by name, not duplicated"
    );
}

#[cfg(unix)]
#[test]
fn every_legacy_only_feature_stays_on_the_in_process_chain() {
    let proposed = EditRecipe {
        exposure_ev: 0.4,
        ..EditRecipe::default()
    };
    let accept = r#"{"decision":"accept","reasons":[]}"#.to_string();

    // Each legacy-only shape must reach the pi model (the in-process chain),
    // never the deferred harness: the scripted model records every request it
    // answers, so a request file is the evidence.
    let shapes = [
        ("saved pixels", None, None, false),
        ("direction", Some("warmer"), None, false),
        ("refine", None, Some(EditRecipe::default()), false),
        ("--deep", None, None, true),
    ];
    for (label, guidance, base, think) in shapes {
        let tree = TempTree::new("legacy-only");
        let photo = refine_photo(&tree);
        let (node, harness, seq) = scripted_model(
            &tree,
            &[serde_json::to_string(&proposed).unwrap(), accept.clone()],
        );
        let _env = scripted_model_env(&tree, &node, &harness, &seq);
        let config = Config::load();
        let pixels = if label == "saved pixels" { Some(photo.as_path()) } else { None };
        let request = GradeRequest {
            think,
            guide: if guidance.is_some() {
                autoshade::pipeline::Guide::Direction
            } else {
                autoshade::pipeline::Guide::Library
            },
            ..GradeRequest::default()
        };
        let result = autoshade::pipeline::produce_recipe(
            &photo,
            pixels,
            &config,
            false,
            guidance,
            base.as_ref(),
            request,
            false,
            autoshade::diag::silent(),
        );
        assert!(result.is_ok(), "{label}: {result:?}");
        assert!(
            seq.join("request-1.json").exists(),
            "{label} must go to the in-process pi chain, not the deferred harness"
        );
    }
}

#[cfg(unix)]
#[test]
fn the_domain_note_describes_the_recipe_after_the_carry_over() {
    let tree = TempTree::new("domain-note-order");
    let photo = refine_photo(&tree);
    // The photo's SAVED calibration: a lens profile with the component on.
    let saved = EditRecipe {
        lens_profile: LensProfile {
            vignette: vec![1.0, 1.1],
            vignette_on: true,
            ..LensProfile::default()
        },
        ..EditRecipe::default()
    };
    // The photographer's base: the same data with the switch turned OFF — an
    // unsaved toggle, exactly what the carry-over preserves.
    let base = EditRecipe {
        lens_profile: LensProfile {
            vignette: vec![1.0, 1.1],
            ..LensProfile::default()
        },
        ..EditRecipe::default()
    };
    let proposed = EditRecipe {
        exposure_ev: 0.4,
        ..EditRecipe::default()
    };
    let accept = r#"{"decision":"accept","reasons":[]}"#.to_string();
    let (node, harness, seq) =
        scripted_model(&tree, &[serde_json::to_string(&proposed).unwrap(), accept]);
    let _env = scripted_model_env(&tree, &node, &harness, &seq);
    let dev = autoshade::store::develop_dir(&photo);
    std::fs::create_dir_all(&dev).unwrap();
    std::fs::write(
        autoshade::store::recipe_target(&photo),
        serde_json::to_vec(&saved).unwrap(),
    )
    .unwrap();
    let config = Config::load();

    let (recipe, _, _) = autoshade::pipeline::produce_recipe(
        &photo,
        None,
        &config,
        false,
        None,
        Some(&base),
        GradeRequest::default(),
        false,
        autoshade::diag::silent(),
    )
    .unwrap();

    assert!(
        !recipe.lens_profile.vignette_on,
        "premise: the carry-over restored the base's toggle"
    );
    assert!(
        !recipe.rationale.contains("its lens profile"),
        "the delivered recipe applies no lens profile, so no shift may be claimed: {}",
        recipe.rationale
    );
}

#[test]
fn a_baked_image_with_legacy_coordinates_is_stamped_without_reframing() {
    let tree = TempTree::new("baked-coord-era");
    let raw = tree.path().join("baked.png");
    std::fs::write(&raw, b"synthetic baked image").unwrap();
    let mut recipe = EditRecipe {
        coord_era: 0,
        ..EditRecipe::default()
    };

    let result = autoshade::pipeline::migrate_recipe_coord_frame(&raw, &mut recipe).unwrap();

    assert!(result.is_none());
    assert_eq!(recipe.coord_era, autoshade::recipe::COORD_ERA);
}

#[test]
fn an_old_raw_recipe_migrates_its_crop_once_for_the_exif_turn() {
    let tree = TempTree::new("raw-coord-era");
    let raw = tree.path().join("portrait.dng");
    std::fs::write(
        &raw,
        support::synthetic_dng(16, 8, Orientation::Rotate90, None, false),
    )
    .unwrap();
    let mut recipe = EditRecipe {
        version: autoshade::recipe::CALIB_ERA,
        coord_era: 0,
        crop: Some(Crop {
            left: 0.1,
            top: 0.2,
            right: 0.6,
            bottom: 0.8,
        }),
        ..EditRecipe::default()
    };

    let migration = autoshade::pipeline::migrate_loaded_recipe(&raw, &mut recipe);

    let reframe = migration.reframe.expect("the rotated RAW needs a coordinate migration");
    assert_eq!(reframe.orientation, Orientation::Rotate90);
    let crop = recipe.crop.unwrap();
    assert!((crop.left - 0.2).abs() < 1e-6);
    assert!((crop.top - 0.1).abs() < 1e-6);
    assert!((crop.right - 0.8).abs() < 1e-6);
    assert!((crop.bottom - 0.6).abs() < 1e-6);
    assert_eq!(recipe.coord_era, autoshade::recipe::COORD_ERA);

    let once = recipe.clone();
    let second = autoshade::pipeline::migrate_loaded_recipe(&raw, &mut recipe);
    assert!(second.reframe.is_none());
    assert_eq!(recipe, once);
}

#[test]
fn decoding_a_baked_image_with_a_quarter_turn_swaps_pixels_and_meta_dimensions() {
    let tree = TempTree::new("baked-quarter-turn");
    let path = tree.path().join("baked.png");
    RgbImage::from_pixel(4, 2, image::Rgb([20, 40, 60])).save(&path).unwrap();

    let decoded = autoshade::decode::decode_any_turned(&path, 1).unwrap();

    assert_eq!(decoded.preview.dimensions(), (2, 4));
    assert_eq!((decoded.meta.width, decoded.meta.height), (2, 4));
}

#[test]
fn resolving_an_ai_mask_with_a_missing_sidecar_reports_unresolved_and_keeps_no_raster() {
    let tree = TempTree::new("resolve-ai-missing-sidecar");
    let raw = tree.path().join("photo.dng");
    let src = tree.path().join("photo.png");
    let mut env = ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    env.set("AUTOSHADE_SEGMENT_SCRIPT", tree.path().join("missing-segment.py"));
    let config = Config::load();
    let mut recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::AiMask {
                name: "sky".to_string(),
                subtype: 2,
                ref_x: 0.5,
                ref_y: 0.5,
                blend_mode: 0,
                value: 1.0,
                inverted: false,
                mask_version: 1,
                provenance: Vec::new(),
                gesture: Vec::new(),
                raster: None,
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };

    let resolution = autoshade::segment::resolve_ai_masks(&config, &raw, &src, &mut recipe);

    assert_eq!(resolution.unresolved.len(), 1);
    assert!(resolution.unresolved[0].1.contains("not at"));
    assert!(matches!(
        recipe.masks[0].mask,
        MaskGeometry::AiMask { raster: None, .. }
    ));
}

#[cfg(unix)]
#[test]
fn resolving_an_ai_mask_reuses_a_decodable_cached_alpha_without_the_sidecar() {
    let tree = TempTree::new("resolve-ai-cache-hit");
    let raw = tree.path().join("photo.dng");
    let src = tree.path().join("photo.png");
    let mask = tree.path().join("mask.png");
    RgbImage::from_pixel(8, 8, image::Rgb([40, 80, 120])).save(&src).unwrap();
    image::GrayImage::from_pixel(8, 8, image::Luma([255])).save(&mask).unwrap();
    let fake_sidecar = tree.path().join("fake-segment");
    let fake_script = tree.path().join("fake-segment.py");
    std::fs::write(
        &fake_sidecar,
        "#!/bin/sh\nset -eu\nout=\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --output) out=\"$2\"; shift 2;;\n    *) shift;;\n  esac\ndone\ncp \"$AUTOSHADE_FAKE_MASK\" \"$out\"\n",
    )
    .unwrap();
    std::fs::write(&fake_script, b"fake").unwrap();
    std::fs::set_permissions(&fake_sidecar, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut env = ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    env.set("AUTOSHADE_FAKE_MASK", &mask);
    let mut config = Config::load();
    config.python_bin = fake_sidecar.to_string_lossy().into_owned();
    config.segment_script = fake_script.to_string_lossy().into_owned();
    let mut recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::AiMask {
                name: "sky".to_string(),
                subtype: 2,
                ref_x: 0.5,
                ref_y: 0.5,
                blend_mode: 0,
                value: 1.0,
                inverted: false,
                mask_version: 1,
                provenance: Vec::new(),
                gesture: Vec::new(),
                raster: None,
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let first = autoshade::segment::resolve_ai_masks(&config, &raw, &src, &mut recipe);
    assert_eq!(first.resolved, 1);
    assert_eq!(first.cached, 0);
    assert!(first.unresolved.is_empty());
    assert!(matches!(
        recipe.masks[0].mask,
        MaskGeometry::AiMask { raster: Some(_), .. }
    ));

    std::fs::remove_file(&fake_sidecar).unwrap();
    std::fs::remove_file(&fake_script).unwrap();
    let second = autoshade::segment::resolve_ai_masks(&config, &raw, &src, &mut recipe);

    assert_eq!(second.resolved, 1);
    assert_eq!(second.cached, 1);
    assert!(second.unresolved.is_empty());
}

#[cfg(unix)]
#[test]
fn a_fallback_alpha_is_renewed_when_the_primary_segmenter_becomes_available() {
    let tree = TempTree::new("resolve-ai-renew");
    let raw = tree.path().join("photo.dng");
    let src = tree.path().join("photo.png");
    let first_mask = tree.path().join("first-mask.png");
    let second_mask = tree.path().join("second-mask.png");
    RgbImage::from_pixel(8, 8, image::Rgb([40, 80, 120])).save(&src).unwrap();
    image::GrayImage::from_pixel(8, 8, image::Luma([255])).save(&first_mask).unwrap();
    image::GrayImage::from_pixel(8, 8, image::Luma([64])).save(&second_mask).unwrap();
    let fake_sidecar = tree.path().join("fake-segment");
    let fake_script = tree.path().join("fake-segment.py");
    std::fs::write(
        &fake_sidecar,
        "#!/bin/sh\nset -eu\nprobe=0\nout=\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --probe-backend) probe=1; shift;;\n    --output) out=\"$2\"; shift 2;;\n    *) shift;;\n  esac\ndone\nif [ \"$probe\" -eq 1 ]; then\n  printf '%s\\n' 'segment.py: subject backend deps [ok]'\n  exit 0\nfi\ncp \"$AUTOSHADE_FAKE_MASK\" \"$out\"\nprintf '%s\\n' 'segment.py: subject mask [BiRefNet synthetic]'\nprintf '%s\\n' 'segment.py: subject backend deps [ok]'\n",
    )
    .unwrap();
    std::fs::write(&fake_script, b"fake").unwrap();
    std::fs::set_permissions(&fake_sidecar, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut env = ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    env.set("AUTOSHADE_FAKE_MASK", &first_mask);
    let mut config = Config::load();
    config.python_bin = fake_sidecar.to_string_lossy().into_owned();
    config.segment_script = fake_script.to_string_lossy().into_owned();
    let mut recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::AiMask {
                name: "subject".to_string(),
                subtype: 0,
                ref_x: 0.5,
                ref_y: 0.5,
                blend_mode: 0,
                value: 1.0,
                inverted: false,
                mask_version: 1,
                provenance: Vec::new(),
                gesture: Vec::new(),
                raster: None,
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let first = autoshade::segment::resolve_ai_masks(&config, &raw, &src, &mut recipe);
    assert_eq!(first.resolved, 1);
    let alpha = match &recipe.masks[0].mask {
        MaskGeometry::AiMask { raster: Some(path), .. } => std::path::PathBuf::from(path),
        other => panic!("the first resolve must install an alpha: {other:?}"),
    };
    let marker = alpha.with_extension("backend");
    std::fs::write(
        &marker,
        b"autoshade-ai-mask-backend v1\nbackend=U^2-Net (FALLBACK - BiRefNet did not run)\nbirefnet-deps=missing\n",
    )
    .unwrap();
    let old_alpha = std::fs::read(&alpha).unwrap();
    env.set("AUTOSHADE_FAKE_MASK", &second_mask);

    let second = autoshade::segment::resolve_ai_masks(&config, &raw, &src, &mut recipe);

    assert_eq!(second.resolved, 1);
    assert_eq!(second.renewed, 1);
    assert_eq!(second.cached, 0);
    assert_ne!(std::fs::read(&alpha).unwrap(), old_alpha);
}

#[cfg(unix)]
#[test]
fn a_fallback_alpha_is_not_renewed_when_the_backend_was_already_available() {
    let tree = TempTree::new("resolve-ai-termination");
    let raw = tree.path().join("photo.dng");
    let src = tree.path().join("photo.png");
    let first_mask = tree.path().join("first-mask.png");
    let second_mask = tree.path().join("second-mask.png");
    RgbImage::from_pixel(8, 8, image::Rgb([40, 80, 120]))
        .save(&src)
        .unwrap();
    image::GrayImage::from_pixel(8, 8, image::Luma([255]))
        .save(&first_mask)
        .unwrap();
    image::GrayImage::from_pixel(8, 8, image::Luma([64]))
        .save(&second_mask)
        .unwrap();
    let fake_sidecar = tree.path().join("fake-segment");
    let fake_script = tree.path().join("fake-segment.py");
    std::fs::write(
        &fake_sidecar,
        "#!/bin/sh\nset -eu\nprobe=0\nout=\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --probe-backend) probe=1; shift;;\n    --output) out=\"$2\"; shift 2;;\n    *) shift;;\n  esac\ndone\nif [ \"$probe\" -eq 1 ]; then\n  printf '%s\\n' 'segment.py: subject backend deps [ok]'\n  exit 0\nfi\ncp \"$AUTOSHADE_FAKE_MASK\" \"$out\"\nprintf '%s\\n' 'segment.py: subject mask [BiRefNet synthetic]'\nprintf '%s\\n' 'segment.py: subject backend deps [ok]'\n",
    )
    .unwrap();
    std::fs::write(&fake_script, b"fake").unwrap();
    std::fs::set_permissions(&fake_sidecar, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut env = ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    env.set("AUTOSHADE_FAKE_MASK", &first_mask);
    let mut config = Config::load();
    config.python_bin = fake_sidecar.to_string_lossy().into_owned();
    config.segment_script = fake_script.to_string_lossy().into_owned();
    let mut recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::AiMask {
                name: "subject".to_string(),
                subtype: 0,
                ref_x: 0.5,
                ref_y: 0.5,
                blend_mode: 0,
                value: 1.0,
                inverted: false,
                mask_version: 1,
                provenance: Vec::new(),
                gesture: Vec::new(),
                raster: None,
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let first = autoshade::segment::resolve_ai_masks(&config, &raw, &src, &mut recipe);
    assert_eq!(first.resolved, 1);
    let alpha = match &recipe.masks[0].mask {
        MaskGeometry::AiMask {
            raster: Some(path), ..
        } => std::path::PathBuf::from(path),
        other => panic!("the first resolve must install an alpha: {other:?}"),
    };
    let marker = alpha.with_extension("backend");
    std::fs::write(
        &marker,
        b"autoshade-ai-mask-backend v1\nbackend=U^2-Net (FALLBACK - BiRefNet did not run)\nbirefnet-deps=ok\n",
    )
    .unwrap();
    let old_alpha = std::fs::read(&alpha).unwrap();
    env.set("AUTOSHADE_FAKE_MASK", &second_mask);

    let second = autoshade::segment::resolve_ai_masks(&config, &raw, &src, &mut recipe);

    assert_eq!(second.resolved, 1);
    assert_eq!(second.renewed, 0);
    assert_eq!(second.cached, 1);
    assert_eq!(
        std::fs::read(&alpha).unwrap(),
        old_alpha,
        "a fallback that already had the backend must not be retried"
    );
}

#[test]
fn a_staged_export_publish_replaces_the_delivery_once_written() {
    let tree = TempTree::new("stage-publish-success");
    let out = tree.path().join("delivery.bin");
    std::fs::write(&out, b"old bytes").unwrap();

    autoshade::render::stage_and_publish(&out, |staged| {
        std::fs::write(staged, b"new bytes").map_err(Into::into)
    })
    .unwrap();

    assert_eq!(std::fs::read(&out).unwrap(), b"new bytes");
    assert_eq!(std::fs::read_dir(tree.path()).unwrap().count(), 1);
}

#[test]
fn a_failed_staged_export_publish_leaves_the_existing_delivery_untouched() {
    let tree = TempTree::new("stage-publish-failure");
    let out = tree.path().join("delivery.bin");
    std::fs::write(&out, b"old bytes").unwrap();

    let error = autoshade::render::stage_and_publish(&out, |staged| {
        std::fs::write(staged, b"partial bytes")?;
        Err(anyhow::anyhow!("synthetic encode failure"))
    })
    .unwrap_err();

    assert!(error.to_string().contains("synthetic encode failure"));
    assert_eq!(std::fs::read(&out).unwrap(), b"old bytes");
    assert_eq!(std::fs::read_dir(tree.path()).unwrap().count(), 1);
}

#[test]
fn same_frame_plausibility_rejects_a_cropped_aspect() {
    assert!(autoshade::fit::same_frame_plausible_dims((3000, 2000), (3000, 2000)));
    assert!(!autoshade::fit::same_frame_plausible_dims((3000, 2000), (1600, 900)));
}

#[test]
fn structure_divergence_abstains_when_the_eroded_core_is_too_small() {
    let (w, h) = (8, 8);
    let pixels = vec![[0.5, 0.5, 0.5]; w * h];
    let weights = vec![1.0; w * h];

    assert!(autoshade::fit::structure_divergence(
        &pixels,
        &pixels,
        w as u32,
        h as u32,
        &weights,
    )
    .is_none());
}

#[test]
fn writing_an_xmp_projection_publishes_a_readable_sidecar() {
    let tree = TempTree::new("write-xmp-projection");
    let out = tree.path().join("projection.xmp");
    let recipe = EditRecipe {
        exposure_ev: 0.75,
        ..EditRecipe::default()
    };

    let (path, _note, _losses) = autoshade::pipeline::write_xmp_at(
        out.clone(),
        &recipe,
        &autoshade::diag::dropped(),
    )
    .unwrap();

    assert_eq!(path, out);
    let text = std::fs::read_to_string(&out).unwrap();
    let restored = autoshade::xmp::xmp_to_recipe(&text);
    assert!((restored.exposure_ev - recipe.exposure_ev).abs() < 0.011);
}

#[test]
fn an_unparsable_xmp_number_is_reported() {
    let xmp = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" crs:Exposure2012="not-a-number"/></rdf:RDF></x:xmpmeta>"#;

    assert!(
        autoshade::xmp::unparsable_crs_numbers(xmp)
            .iter()
            .any(|key| key == "Exposure2012")
    );
}

#[test]
fn the_sha256_known_answer_matches_the_standard_vector() {
    assert_eq!(
        autoshade::sha256::sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    );
}

#[test]
fn the_sha256_empty_input_matches_the_standard_vector() {
    assert_eq!(
        autoshade::sha256::sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    );
}

#[test]
fn the_sha256_multi_block_input_matches_the_standard_vector() {
    assert_eq!(
        autoshade::sha256::sha256_hex(
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
        ),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
    );
}

#[test]
fn the_sha256_million_byte_input_matches_the_standard_vector() {
    assert_eq!(
        autoshade::sha256::sha256_hex(&vec![b'a'; 1_000_000]),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
    );
}

#[test]
fn deleting_a_recipe_library_entry_removes_only_the_named_entry() {
    let tree = TempTree::new("recipe-library-delete");
    autoshade::recipe_library::create_in(tree.path(), "keep", &EditRecipe::default()).unwrap();
    autoshade::recipe_library::create_in(tree.path(), "remove", &EditRecipe::default()).unwrap();

    autoshade::recipe_library::delete_in(tree.path(), "remove").unwrap();

    assert!(autoshade::recipe_library::entry_path_in(tree.path(), "keep").is_file());
    assert!(!autoshade::recipe_library::entry_path_in(tree.path(), "remove").exists());
}

#[test]
fn a_recipe_library_name_with_a_path_separator_is_refused() {
    assert!(matches!(
        autoshade::recipe_library::check_name("../escape"),
        Err(autoshade::recipe_library::NameError::Illegal('/')),
    ));
}

#[test]
fn a_store_read_past_its_byte_cap_is_refused() {
    let tree = TempTree::new("store-cap");
    let file = tree.path().join("oversized.json");
    std::fs::write(&file, b"12345678").unwrap();
    assert_eq!(
        autoshade::store::read_text_capped(&file, 8).unwrap(),
        "12345678"
    );

    let error = autoshade::store::read_text_capped(&file, 7).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert!(error.to_string().contains("limit"), "error={error}");
    assert_eq!(
        autoshade::store::read_text_capped(&tree.path().join("missing.json"), 8)
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::NotFound
    );
    std::fs::write(&file, [0xff, 0xfe]).unwrap();
    assert_eq!(
        autoshade::store::read_text_capped(&file, 8)
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::InvalidData
    );
}

#[test]
fn an_empty_tone_curve_lut_is_the_identity() {
    let lut = autoshade::render::curve_lut(&[]);

    assert_eq!(lut.len(), 256);
    assert_eq!(lut[0], 0.0);
    assert!((lut[255] - 1.0).abs() < 1e-6);
    assert!(lut.windows(2).all(|pair| pair[0] <= pair[1]));
}

#[test]
fn a_sixteen_bit_stack_round_trip_preserves_pixels() {
    let pixels = vec![[0.0, 0.5, 1.0], [0.25, 0.75, 0.0]];
    let image = autoshade::stack::image16(&pixels, 2, 1).unwrap();

    let restored = autoshade::stack::pixels16(&image);

    for (want, got) in pixels.iter().flatten().zip(restored.iter().flatten()) {
        assert!((want - got).abs() <= 1.0 / 65_535.0);
    }
}

#[test]
fn keep_skin_natural_clamps_each_skin_control_to_its_limit() {
    let mut mask = autoshade::recipe::LocalAdjustment {
        role: autoshade::recipe::MaskRole::Skin,
        saturation: 50.0,
        hue: 100.0,
        temperature: 50.0,
        texture: -100.0,
        clarity: -100.0,
        sharpness: 50.0,
        ..Default::default()
    };

    let moved = autoshade::face::keep_skin_natural(&mut mask);

    assert!(moved);
    assert_eq!(mask.saturation, autoshade::face::SKIN_SATURATION_MAX);
    assert_eq!(mask.hue, autoshade::face::skin_hue_max());
    assert_eq!(mask.temperature, autoshade::face::SKIN_TEMPERATURE_MAX);
    assert_eq!(mask.texture, autoshade::face::SKIN_TEXTURE_MIN);
    assert_eq!(mask.clarity, autoshade::face::SKIN_CLARITY_MIN);
    assert_eq!(mask.sharpness, autoshade::face::SKIN_SHARPNESS_MAX);
}

#[test]
fn quarter_turns_compose_and_invert_across_every_exif_orientation() {
    let orientations = [
        Orientation::Normal,
        Orientation::HorizontalFlip,
        Orientation::Rotate180,
        Orientation::VerticalFlip,
        Orientation::Transpose,
        Orientation::Rotate90,
        Orientation::Transverse,
        Orientation::Rotate270,
    ];

    for exif in orientations {
        for turns in 0..4 {
            let composed = autoshade::render::compose_orientation(exif, turns);
            assert_eq!(
                autoshade::render::quarter_turns_between(exif, composed),
                Some(turns)
            );
        }
    }
}

#[test]
fn a_radial_mask_covers_its_centre_and_not_the_far_corner() {
    let mask = LocalAdjustment {
        mask: test_radial(0.0),
        ..Default::default()
    };
    let reference = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        20,
        20,
        image::Rgb([128, 128, 128]),
    ));

    let coverage = autoshade::render::mask_coverage(
        &mask,
        &reference,
        autoshade::render::MaskFrame::AsRendered,
    );

    assert_eq!(coverage.get_pixel(10, 10)[0], 255);
    assert_eq!(coverage.get_pixel(0, 0)[0], 0);
}

#[test]
fn a_disabled_mask_has_zero_coverage() {
    let mask = LocalAdjustment {
        mask: test_radial(0.0),
        enabled: false,
        ..Default::default()
    };
    let reference = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        20,
        20,
        image::Rgb([128, 128, 128]),
    ));

    let coverage = autoshade::render::mask_coverage(
        &mask,
        &reference,
        autoshade::render::MaskFrame::AsRendered,
    );

    assert!(coverage.pixels().all(|pixel| pixel[0] == 0));
}

#[test]
fn a_luminance_range_keeps_its_upper_bound_inclusive() {
    let range = RangeMask::Luminance {
        lo_outer: 0.0,
        lo: 0.2,
        hi: 0.8,
        hi_outer: 0.8,
    };

    assert_eq!(
        autoshade::render::range_weight(&range, &[0.8, 0.8, 0.8]),
        1.0
    );
}

#[test]
fn a_colour_range_ignores_brightness_but_rejects_a_different_hue() {
    let range = RangeMask::Color {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        amount: 0.5,
        px: 0.5,
        py: 0.5,
    };

    assert_eq!(
        autoshade::render::range_weight(&range, &[0.4, 0.0, 0.0]),
        1.0
    );
    assert_eq!(
        autoshade::render::range_weight(&range, &[0.0, 0.0, 1.0]),
        0.0
    );
}

#[test]
fn local_effect_activity_tracks_controls_that_render_pixels() {
    assert!(!autoshade::render::engine_active(&LocalAdjustment::default()));
    for adjustment in [
        LocalAdjustment {
            clarity: 50.0,
            ..LocalAdjustment::default()
        },
        LocalAdjustment {
            dehaze: -30.0,
            ..LocalAdjustment::default()
        },
        LocalAdjustment {
            texture: 15.0,
            ..LocalAdjustment::default()
        },
        LocalAdjustment {
            hue: 40.0,
            ..LocalAdjustment::default()
        },
        LocalAdjustment {
            sharpness: -60.0,
            ..LocalAdjustment::default()
        },
    ] {
        assert!(autoshade::render::engine_active(&adjustment));
    }
}

#[test]
fn local_noise_reduction_is_active_only_above_its_render_gate() {
    let adjustment = |noise_reduction| LocalAdjustment {
        noise_reduction,
        ..LocalAdjustment::default()
    };

    assert!(!autoshade::render::engine_active(&adjustment(0.05)));
    assert!(!autoshade::render::engine_active(&adjustment(0.10)));
    assert!(autoshade::render::engine_active(&adjustment(0.15)));
}

#[test]
fn local_point_curves_make_a_mask_active_without_gating_other_edits() {
    let point = || {
        vec![CurvePoint {
            input: 64,
            output: 96,
        }]
    };
    for adjustment in [
        LocalAdjustment {
            main_curve: point(),
            ..LocalAdjustment::default()
        },
        LocalAdjustment {
            red_curve: point(),
            ..LocalAdjustment::default()
        },
        LocalAdjustment {
            green_curve: point(),
            ..LocalAdjustment::default()
        },
        LocalAdjustment {
            blue_curve: point(),
            ..LocalAdjustment::default()
        },
    ] {
        assert!(autoshade::render::engine_active(&adjustment));
        let mut without_curve = adjustment;
        without_curve.main_curve.clear();
        without_curve.red_curve.clear();
        without_curve.green_curve.clear();
        without_curve.blue_curve.clear();
        without_curve.exposure_ev = 1.0;
        assert!(autoshade::render::engine_active(&without_curve));
    }
}

#[test]
fn a_float_thumbnail_does_not_gain_half_a_code() {
    let (width, height) = (37u32, 23u32);
    let value = |x: u32, y: u32, channel: u32| {
        ((x * 7 + y * 13 + channel * 5) % 64) as f32 * 1024.0 / 65535.0
    };
    let float = image::DynamicImage::ImageRgb32F(image::ImageBuffer::from_fn(
        width,
        height,
        |x, y| image::Rgb([value(x, y, 0), value(x, y, 1), value(x, y, 2)]),
    ));
    let integer = image::DynamicImage::ImageRgb16(image::ImageBuffer::from_fn(
        width,
        height,
        |x, y| {
            image::Rgb(
                [0, 1, 2].map(|channel| {
                    (value(x, y, channel) * 65535.0).round() as u16
                }),
            )
        },
    ));
    for (target_width, target_height) in [(9, 9), (37, 23), (50, 50), (20, 40)] {
        let actual =
            autoshade::render::thumbnail(&float, target_width, target_height).to_rgb32f();
        let expected = integer.thumbnail(target_width, target_height).to_rgb32f();
        assert_eq!(actual.dimensions(), expected.dimensions());
        let worst = actual
            .as_raw()
            .iter()
            .zip(expected.as_raw())
            .map(|(left, right)| (left - right).abs())
            .fold(0.0f32, f32::max);
        assert!(worst < 1.0 / 65535.0, "{target_width}x{target_height}: {worst}");
    }

    let tiny = image::DynamicImage::ImageRgb32F(image::ImageBuffer::from_fn(
        2,
        2,
        |x, y| image::Rgb([(x + 2 * y) as f32 * 0.25, 1.5, -0.25]),
    ));
    let one = autoshade::render::thumbnail_exact(&tiny, 1, 1).to_rgb32f();
    assert_eq!(one.get_pixel(0, 0).0, [0.375, 1.5, -0.25]);
}

#[test]
fn base_part_contains_only_the_named_profile_stage() {
    let look = autoshade::recipe::CreativeLook {
        name: "A Look".to_string(),
        amount: 1.0,
        base_profile: "A Profile".to_string(),
        table: "00000000000000000000000000000000".to_string(),
        tone_curve: vec![
            CurvePoint {
                input: 0,
                output: 0,
            },
            CurvePoint {
                input: 64,
                output: 50,
            },
            CurvePoint {
                input: 255,
                output: 255,
            },
        ],
        ..autoshade::recipe::CreativeLook::default()
    };
    let named = EditRecipe {
        camera_profile: "A Profile".to_string(),
        look: Some(look.clone()),
        ..EditRecipe::default()
    };
    let part = autoshade::render::BasePart::of(&named);
    assert!(!part.is_neutral());
    let base = part.recipe();
    assert_eq!(base.camera_profile, "A Profile");
    let kept = base.look.as_ref().expect("the Look identity belongs to the base");
    assert_eq!(
        (
            kept.name.as_str(),
            kept.amount,
            kept.base_profile.as_str(),
            kept.table.as_str(),
        ),
        (
            look.name.as_str(),
            look.amount,
            look.base_profile.as_str(),
            look.table.as_str(),
        )
    );
    assert!(kept.tone_curve.is_empty());
    assert!(base.base_curve.is_empty());
    assert!(base.tone_curve.is_empty());
    assert_eq!((base.exposure_ev, base.contrast, base.saturation), (0.0, 0.0, 0.0));

    let edited = EditRecipe {
        exposure_ev: 0.7,
        base_curve: vec![[0.0, 0.0], [1.0, 1.0]],
        ..named.clone()
    };
    assert_eq!(autoshade::render::BasePart::of(&edited), part);
    let unnamed = EditRecipe {
        look: Some(autoshade::recipe::CreativeLook {
            base_profile: String::new(),
            ..look
        }),
        ..EditRecipe::default()
    };
    assert!(autoshade::render::BasePart::of(&unnamed).is_neutral());

    let neutral = autoshade::render::BasePart::default().recipe();
    assert_eq!(neutral.resolved("sharpening"), 0.0);
    assert_eq!(neutral.capture_sharpening(true), 0.0);
    assert_eq!(base.capture_sharpening(true), 0.0);
}

fn p39_raw() -> std::path::PathBuf {
    let root = std::env::var_os("AUTOSHADE_FIT_CALIBRATION_DIR")
        .map(std::path::PathBuf::from)
        .expect("set AUTOSHADE_FIT_CALIBRATION_DIR to run the p39 render gates");
    let raw = root.join("p39.arw");
    assert!(raw.is_file(), "{} is missing", raw.display());
    raw
}

fn fnv1a64_u16(values: &[u16]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for value in values {
        for byte in value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

fn mean_rgb_code_difference(
    actual: &image::DynamicImage,
    expected: &image::DynamicImage,
) -> f64 {
    let expected = expected.to_rgb8();
    let actual = if actual.dimensions() == expected.dimensions() {
        actual.to_rgb8()
    } else {
        actual
            .resize_exact(
                expected.width(),
                expected.height(),
                image::imageops::FilterType::Triangle,
            )
            .to_rgb8()
    };
    actual
        .as_raw()
        .iter()
        .zip(expected.as_raw())
        .map(|(left, right)| f64::from(left.abs_diff(*right)))
        .sum::<f64>()
        / actual.as_raw().len() as f64
}

#[test]
#[ignore = "requires AUTOSHADE_PROBE_RAW pointing to a real RAW with an embedded preview"]
fn real_raw_base_look_moves_the_render_toward_the_camera_preview() {
    let raw = std::env::var_os("AUTOSHADE_PROBE_RAW")
        .map(std::path::PathBuf::from)
        .expect("set AUTOSHADE_PROBE_RAW to a real RAW with an embedded preview");
    assert!(raw.is_file(), "{} is missing", raw.display());
    assert!(autoshade::decode::is_raw(&raw), "{} is not a RAW", raw.display());
    let camera = autoshade::decode::embedded_preview(&raw)
        .expect("the RAW preview probe must decode")
        .expect("the RAW preview probe requires an embedded preview");
    let knots =
        autoshade::pipeline::photo_base_knots_checked_in(&raw, &autoshade::diag::photo(&raw))
            .expect("the real RAW pair must be large enough to judge");
    assert!(!knots.is_empty(), "the probe RAW produced no camera base look");
    let neutral =
        autoshade::render::render_to_image(&raw, &EditRecipe::default(), None, Some(1536))
            .expect("the probe RAW must render");
    let based = autoshade::render::develop_preview(
        &neutral,
        &EditRecipe {
            base_curve: knots,
            ..EditRecipe::default()
        },
    );
    let median = |image: &image::DynamicImage| {
        let mut values = image
            .to_rgb8()
            .pixels()
            .map(|pixel| {
                (0.299 * f32::from(pixel[0])
                    + 0.587 * f32::from(pixel[1])
                    + 0.114 * f32::from(pixel[2]))
                    / 255.0
            })
            .collect::<Vec<_>>();
        values.sort_by(f32::total_cmp);
        values[values.len() / 2]
    };
    let camera_median = median(&camera);
    let before = (median(&neutral) - camera_median).abs();
    let after = (median(&based) - camera_median).abs();

    assert!(
        after < before,
        "base look did not improve median error: {before} -> {after}"
    );
    assert!(after < 0.06, "base-curved median remains {after} from camera");
}

#[test]
#[ignore = "requires AUTOSHADE_FIT_CALIBRATION_DIR/p39.arw"]
fn real_p39_old_recipe_keeps_its_historical_render_digest() {
    let recipe: EditRecipe = serde_json::from_str(
        r#"{"version":3,"base_curve":[[0.0,0.0],[0.1,0.13],[0.25,0.33],[0.5,0.6],[0.75,0.83],[1.0,1.0]],"exposure_ev":0.3,"contrast":12.0,"saturation":8.0}"#,
    )
    .unwrap();
    let rendered = autoshade::render::render_to_image(
        &p39_raw(),
        &recipe,
        None,
        Some(1000),
    )
    .unwrap()
    .to_rgb16();

    assert_eq!(fnv1a64_u16(rendered.as_raw()), 0xc5db_fee1_fdbe_f2dd);
}

#[test]
#[ignore = "requires AUTOSHADE_FIT_CALIBRATION_DIR/p39.arw"]
fn real_p39_profile_named_develop_matches_export_on_every_surface() {
    let raw = p39_raw();
    let mut recipe = autoshade::xmp::xmp_to_recipe(
        r#"<rdf:Description xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
 crs:Version="18.4" crs:ProcessVersion="15.4"
 crs:CameraProfile="Adobe Standard" crs:HasSettings="True"/>"#,
    );
    let calibration =
        autoshade::pipeline::calibration_recipe(autoshade::pipeline::photo_calibration(&raw));
    (
        recipe.lens_profile,
        recipe.as_shot_k,
        recipe.as_shot_tint,
        recipe.version,
    ) = (
        calibration.lens_profile,
        calibration.as_shot_k,
        calibration.as_shot_tint,
        calibration.version,
    );
    autoshade::pipeline::stamp_import_start(
        &raw,
        &mut recipe,
        &autoshade::diag::photo(&raw),
    );
    assert!(!recipe.camera_profile.is_empty());
    assert!(!recipe.base_curve.is_empty());

    const EDGE: u32 = 1000;
    let reference =
        autoshade::render::render_to_image(&raw, &recipe, None, Some(EDGE)).unwrap();
    let part = autoshade::render::BasePart::of(&recipe);
    let film = autoshade::decode::film_short_edge(&raw);
    let finish = |base: &image::DynamicImage, source: &autoshade::render::SourceFrame| {
        let developed = autoshade::render::develop_preview_film(
            base,
            &recipe,
            &autoshade::diag::pixels(),
            film,
            source,
        );
        let geometry = autoshade::render::geometry_profile(&recipe);
        let scale = autoshade::render::FilmScale::of(
            film,
            developed.width() as usize,
            developed.height() as usize,
        );
        autoshade::render::frame_and_finish(
            developed,
            &recipe,
            autoshade::render::tail_lens(&geometry, source.corrected()),
            scale,
            autoshade::render::CropPolicy::Cut,
        )
    };

    let base = autoshade::render::base_develop(&raw, &part, Some(EDGE)).unwrap();
    let canvas = finish(&base, &autoshade::render::SourceFrame::Raw);
    let master = autoshade::render::master_develop(&raw, &part, Some(EDGE)).unwrap();
    let from_master = autoshade::render::render_baked_to_image(
        &master,
        &recipe,
        None,
        None,
        None,
        &autoshade::diag::pixels(),
    )
    .unwrap();
    let source = autoshade::render::source_plate(&raw, &part, 2048).unwrap();
    assert!(!source.corrected());
    let fitted = finish(
        &image::DynamicImage::ImageRgb8(source.to_rgb8()),
        &autoshade::render::SourceFrame::Raw,
    );
    let fit_reference =
        autoshade::render::render_to_image(&raw, &recipe, None, Some(2048)).unwrap();

    assert!(mean_rgb_code_difference(&canvas, &reference) <= 1.0);
    assert!(mean_rgb_code_difference(&from_master, &reference) <= 1.0);
    assert!(mean_rgb_code_difference(&fitted, &fit_reference) <= 1.0);
}

#[test]
fn manual_distortion_and_its_inverse_return_the_same_point() {
    let point = (0.3, 0.7);
    let distorted = autoshade::render::distort_norm(point.0, point.1, (1_000.0, 800.0), 50.0);
    let restored =
        autoshade::render::undistort_norm(distorted.0, distorted.1, (1_000.0, 800.0), 50.0);

    assert!((restored.0 - point.0).abs() < 1e-4);
    assert!((restored.1 - point.1).abs() < 1e-4);
}

#[test]
fn stack_kind_store_spellings_round_trip() {
    for kind in autoshade::stack::merge::StackKind::ALL {
        assert_eq!(
            autoshade::stack::merge::StackKind::from_store_str(kind.store_str()),
            Some(kind)
        );
    }
}

#[test]
fn a_stack_with_one_frame_is_refused() {
    let frame = vec![[0.5, 0.5, 0.5]; 4];
    let error = autoshade::stack::merge::merge(
        &[frame],
        2,
        2,
        &autoshade::stack::merge::MergeOptions::new(autoshade::stack::merge::StackKind::Noise),
    )
    .unwrap_err();

    assert!(error.to_string().contains("at least two frames"));
}

#[test]
fn a_registered_noise_stack_averages_corresponding_pixels() {
    let first = vec![[0.2, 0.4, 0.6]; 4];
    let second = vec![[0.6, 0.8, 0.2]; 4];
    let merged = autoshade::stack::merge::merge(
        &[first, second],
        2,
        2,
        &autoshade::stack::merge::MergeOptions {
            kind: autoshade::stack::merge::StackKind::Noise,
            align: None,
        },
    )
    .unwrap();

    assert!(
        merged
            .pixels
            .iter()
            .all(|pixel| pixel[0] > 0.25 && pixel[0] < 0.55)
    );
}

#[test]
fn xmp_round_trip_preserves_a_radial_masks_geometry_and_inversion() {
    let mut recipe = EditRecipe::default();
    recipe.masks.push(LocalAdjustment {
        mask: test_radial(0.5),
        inverted: true,
        amount: 0.75,
        name: "portrait".to_string(),
        ..Default::default()
    });

    let xmp = autoshade::xmp::recipe_to_xmp(&recipe);
    assert!(xmp.contains("crs:MaskInverted=\"true\""));
    assert!(xmp.contains("crs:Flipped=\"false\""));
    let restored = autoshade::xmp::xmp_to_recipe(&xmp);

    assert_eq!(restored.masks.len(), 1);
    assert!(restored.masks[0].inverted);
    assert_eq!(restored.masks[0].amount, 0.75);
    let MaskGeometry::Radial { feather, .. } = restored.masks[0].mask else {
        panic!("the radial mask must stay radial");
    };
    assert!((feather - 0.5).abs() < 0.01);
}

#[test]
fn xmp_round_trip_preserves_crop_and_straighten() {
    let recipe = EditRecipe {
        crop: Some(Crop {
            left: 0.1,
            top: 0.2,
            right: 0.9,
            bottom: 0.8,
        }),
        straighten_deg: 3.5,
        ..Default::default()
    };

    let xmp = autoshade::xmp::recipe_to_xmp(&recipe);
    assert!(xmp.contains("CropLeft=\"0.100000\""));
    let restored = autoshade::xmp::xmp_to_recipe(&xmp);

    let crop = restored.crop.unwrap();
    assert!((crop.left - 0.1).abs() < 1e-4);
    assert!((crop.top - 0.2).abs() < 1e-4);
    assert!((crop.right - 0.9).abs() < 1e-4);
    assert!((crop.bottom - 0.8).abs() < 1e-4);
    assert!((restored.straighten_deg - 3.5).abs() < 1e-3);
}

#[test]
fn xmp_round_trip_preserves_tone_curve_and_point_colour() {
    let mut swatch = PointColor::sampled(0.2, 0.7, 0.5);
    swatch.hue_shift = 0.2;
    let recipe = EditRecipe {
        tone_curve: vec![
            CurvePoint {
                input: 0,
                output: 0,
            },
            CurvePoint {
                input: 128,
                output: 150,
            },
            CurvePoint {
                input: 255,
                output: 255,
            },
        ],
        point_colors: vec![swatch],
        ..Default::default()
    };

    let xmp = autoshade::xmp::recipe_to_xmp(&recipe);
    assert!(xmp.contains("crs:PointColors"));
    let restored = autoshade::xmp::xmp_to_recipe(&xmp);

    assert_eq!(restored.tone_curve.len(), 3);
    assert_eq!(restored.point_colors.len(), 1);
    assert!((restored.point_colors[0].hue_shift - 0.2).abs() < 1e-3);
}

#[test]
fn changing_a_point_colour_range_rebuilds_all_three_windows() {
    let mut swatch = PointColor::sampled(0.2, 0.7, 0.5);
    let before = (swatch.hue_range, swatch.sat_range, swatch.lum_range);

    swatch.set_range(0.9);

    assert!((swatch.range_amount - 0.9).abs() < 1e-6);
    assert_ne!(swatch.hue_range, before.0);
    assert_ne!(swatch.sat_range, before.1);
    assert_ne!(swatch.lum_range, before.2);
    assert!(swatch.hue_range[0] <= 0.5 && swatch.hue_range[3] >= 0.5);
    assert!(swatch.sat_range[0] <= swatch.src_sat && swatch.sat_range[3] >= swatch.src_sat);
    assert!(swatch.lum_range[0] <= swatch.src_lum && swatch.lum_range[3] >= swatch.src_lum);
}

#[test]
fn a_synthetic_face_report_rejects_an_outline_with_too_few_points() {
    let json = r#"{
        "version": 1,
        "backend": "synthetic",
        "width": 32,
        "height": 32,
        "faces": [{
            "confidence": 0.9,
            "box": [8, 8, 24, 24],
            "oval": [[8, 8], [24, 24]],
            "left_eye": [[10, 12], [12, 12], [11, 14]],
            "right_eye": [[20, 12], [22, 12], [21, 14]]
        }]
    }"#;

    let error = autoshade::face::parse_faces(json).unwrap_err();

    assert!(error.to_string().contains("face outline"));
}

#[test]
fn a_face_mask_covers_the_face_centre_and_not_the_corner() {
    let report = autoshade::face::FaceReport {
        backend: "synthetic".to_string(),
        width: 32,
        height: 32,
        faces: vec![autoshade::face::Face {
            confidence: Some(0.9),
            bbox: [8.0, 8.0, 24.0, 24.0],
            oval: vec![[8.0, 24.0], [24.0, 24.0], [16.0, 8.0]],
            left_eye: Vec::new(),
            right_eye: Vec::new(),
        }],
    };

    let mask = autoshade::face::face_mask(&report, 32, 32);

    assert!(mask.get_pixel(16, 18)[0] > 200);
    assert_eq!(mask.get_pixel(0, 0)[0], 0);
}

#[test]
fn a_manifest_plane_path_cannot_escape_the_manifest_folder() {
    let tree = TempTree::new("semantic-path");
    let manifest = r#"{
        "version": 1,
        "width": 4,
        "height": 4,
        "planes": [{
            "class_id": 1,
            "label": "sky",
            "mean_confidence": 0.9,
            "share": 0.5,
            "path": "../escape.png"
        }]
    }"#;

    let error = autoshade::segment::parse_multi_manifest(manifest, tree.path()).unwrap_err();

    assert!(error.to_string().contains("one relative file name"));
}

#[test]
fn an_oversized_semantic_manifest_is_refused_before_parsing() {
    let tree = TempTree::new("semantic-oversized");
    image::GrayImage::from_pixel(1, 1, image::Luma([255]))
        .save(tree.path().join("plane.png"))
        .unwrap();
    let manifest = tree.path().join("manifest.json");
    let mut bytes = br#"{"version":1,"width":1,"height":1,"planes":[{"class_id":1,"label":"sky","mean_confidence":0.9,"share":1.0,"path":"plane.png"}]}"#.to_vec();
    bytes.resize(65 * 1024, b' ');
    std::fs::write(&manifest, &bytes).unwrap();

    let error = autoshade::segment::read_multi_manifest(&manifest).unwrap_err();

    assert!(error.to_string().contains("too large"), "error={error}");
}

#[test]
fn a_malformed_multi_class_manifest_is_refused_as_a_whole() {
    let tree = TempTree::new("semantic-malformed");
    image::GrayImage::from_pixel(2, 2, image::Luma([255]))
        .save(tree.path().join("class-2.png"))
        .unwrap();
    let manifest = r#"{"version":1,"width":2,"height":2,"planes":[{"class_id":2,"label":"sky","mean_confidence":1.5,"share":0.5,"path":"class-2.png"}]}"#;

    let error = autoshade::segment::parse_multi_manifest(manifest, tree.path()).unwrap_err();

    assert!(error.to_string().contains("invalid plane"), "error={error}");
}

#[cfg(any(unix, windows))]
#[test]
fn a_linked_manifest_plane_is_refused() {
    let tree = TempTree::new("semantic-linked-plane");
    let target = tree.path().join("class-2.png");
    image::GrayImage::from_pixel(2, 2, image::Luma([255]))
        .save(&target)
        .unwrap();
    let link = tree.path().join("linked.png");
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(&target, &link).is_ok();
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_file(&target, &link).is_ok();
    assert!(linked, "the platform must create the symlink fixture");
    let manifest = r#"{"version":1,"width":2,"height":2,"planes":[{"class_id":2,"label":"sky","mean_confidence":0.9,"share":0.5,"path":"linked.png"}]}"#;

    let error = autoshade::segment::parse_multi_manifest(manifest, tree.path()).unwrap_err();

    assert!(error.to_string().contains("not a regular file"), "error={error}");
}

#[test]
fn a_multi_class_manifest_sorts_planes_by_class_id() {
    let tree = TempTree::new("semantic-sort");
    image::GrayImage::from_pixel(4, 4, image::Luma([10]))
        .save(tree.path().join("seven.png"))
        .unwrap();
    image::GrayImage::from_pixel(4, 4, image::Luma([20]))
        .save(tree.path().join("two.png"))
        .unwrap();
    let manifest = r#"{
        "version": 1,
        "width": 4,
        "height": 4,
        "planes": [
            {"class_id": 7, "label": "seven", "mean_confidence": 0.9, "share": 0.5, "path": "seven.png"},
            {"class_id": 2, "label": "two", "mean_confidence": 0.8, "share": 0.5, "path": "two.png"}
        ]
    }"#;

    let parsed = autoshade::segment::parse_multi_manifest(manifest, tree.path()).unwrap();

    assert_eq!(
        parsed.planes.iter().map(|p| p.class_id).collect::<Vec<_>>(),
        [2, 7]
    );
}

#[test]
fn an_ai_mask_disclosure_names_unresolved_masks_and_reasons() {
    let disclosure = autoshade::segment::AiMaskResolution {
        resolved: 1,
        cached: 1,
        renewed: 0,
        unresolved: vec![("sky".to_string(), "sidecar unavailable".to_string())],
    };

    let text = disclosure.describe().unwrap();

    assert!(text.contains("sky"));
    assert!(text.contains("sidecar unavailable"));
}

#[test]
fn a_recipe_with_too_many_masks_is_truncated_and_reported() {
    let mut recipe = EditRecipe::default();
    for _ in 0..65 {
        recipe.masks.push(LocalAdjustment::default());
    }

    let summary = recipe.clamp();

    assert_eq!(recipe.masks.len(), 64);
    assert_eq!(summary.dropped_masks, 1);
}

#[test]
fn direction_adherence_clamps_and_reports_its_tier() {
    let direct = autoshade::recipe::DirectionAdherence::new(0.6);
    let nan = autoshade::recipe::DirectionAdherence::new(f32::NAN);

    assert_eq!(direct.tier(), autoshade::recipe::AdherenceTier::Direct);
    assert_eq!(nan.get(), autoshade::recipe::DirectionAdherence::DEFAULT);
}

#[test]
fn grade_strength_clamps_and_reports_its_tier() {
    let committed = autoshade::recipe::GradeStrength::new(2.0);
    let nan = autoshade::recipe::GradeStrength::new(f32::NAN);

    assert_eq!(committed.get(), 1.0);
    assert_eq!(committed.tier(), autoshade::recipe::StrengthTier::Committed);
    assert_eq!(nan.get(), autoshade::recipe::GradeStrength::DEFAULT);
}

#[test]
fn a_library_settings_line_lists_only_non_neutral_controls() {
    let recipe = EditRecipe {
        exposure_ev: 1.0,
        contrast: -10.0,
        masks: vec![LocalAdjustment::default()],
        tone_curve: vec![
            CurvePoint {
                input: 0,
                output: 0,
            },
            CurvePoint {
                input: 255,
                output: 255,
            },
        ],
        ..Default::default()
    };

    let line = autoshade::library::settings_line(&recipe);

    assert!(line.contains("exposure_ev=+1.00"));
    assert!(line.contains("contrast=-10.00"));
    assert!(line.contains("tone_curve=2 points"));
    assert!(line.contains("local_masks=1"));
}

#[test]
fn a_local_exposure_mask_changes_only_its_covered_pixels() {
    let source = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        11,
        11,
        image::Rgb([128, 128, 128]),
    ));
    let mut recipe = EditRecipe::default();
    recipe.masks.push(LocalAdjustment {
        mask: MaskGeometry::Radial {
            top: 0.3,
            left: 0.3,
            bottom: 0.7,
            right: 0.7,
            feather: 0.0,
            roundness: 0.0,
            flipped: false,
            angle: 0.0,
            midpoint: 50.0,
            mask_version: 2,
        },
        exposure_ev: 1.0,
        ..Default::default()
    });

    let developed = autoshade::render::develop_preview(&source, &recipe).to_rgb8();

    assert!(developed.get_pixel(5, 5)[0] > developed.get_pixel(0, 0)[0] + 5);
}

#[test]
fn a_cropped_render_returns_only_the_crop_rectangle() {
    let source = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        12,
        8,
        image::Rgb([80, 120, 160]),
    ));
    let recipe = EditRecipe {
        crop: Some(Crop {
            left: 0.25,
            top: 0.25,
            right: 0.75,
            bottom: 0.75,
        }),
        ..Default::default()
    };

    let rendered = autoshade::render::render_baked_to_image(
        &source,
        &recipe,
        None,
        None,
        None,
        &autoshade::diag::dropped(),
    )
    .unwrap();

    assert_eq!(rendered.dimensions(), (6, 4));
}

fn baked_geometry_recipe() -> EditRecipe {
    EditRecipe {
        lens_profile: LensProfile {
            distortion: (0..16)
                .map(|index| 1.0 + 0.004 * index as f32)
                .collect(),
            distortion_on: true,
            ..LensProfile::default()
        },
        ..EditRecipe::default()
    }
}

fn baked_geometry_rings(width: u32, height: u32) -> image::DynamicImage {
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(width, height, |x, y| {
        let dx = x as f32 - width as f32 * 0.5;
        let dy = y as f32 - height as f32 * 0.5;
        let radius = dx.hypot(dy);
        let value = ((radius * 0.45).sin() * 90.0 + 128.0).clamp(0.0, 255.0) as u8;
        image::Rgb([value, value / 2 + 32, 255 - value])
    }))
}

#[test]
fn saved_masters_carry_replace_and_omit_baked_geometry_markers() {
    let tree = TempTree::new("baked-geometry-formats");
    let image = baked_geometry_rings(64, 48);
    let marker =
        autoshade::render::BakedGeometry::frame_of(&baked_geometry_recipe()).unwrap();
    assert!(marker.corrects_frame());
    let replacement = autoshade::render::BakedGeometry {
        knots: "fnv1a64:0000000000000001".to_string(),
        ..marker.clone()
    };

    for name in ["master.png", "master.tif", "master.jpg"] {
        let path = tree.path().join(name);
        autoshade::pipeline::save_master(&path, image.clone(), Some(&marker)).unwrap();
        assert_eq!(
            autoshade::render::read_baked_geometry(&path).unwrap(),
            Some(marker.clone()),
            "{name}"
        );
        assert!(autoshade::render::SourceFrame::of(&path)
            .unwrap()
            .corrected());
        let before = image::open(&path).unwrap().to_rgb8();
        assert_eq!(before.dimensions(), (64, 48));
        if !name.ends_with(".jpg") {
            assert_eq!(before, image.to_rgb8(), "{name}");
        }

        autoshade::render::stamp_baked_geometry(&path, &replacement).unwrap();
        assert_eq!(
            autoshade::render::read_baked_geometry(&path).unwrap(),
            Some(replacement.clone()),
            "{name}"
        );
        assert_eq!(image::open(&path).unwrap().to_rgb8(), before, "{name}");

        let bare = tree.path().join(format!("bare-{name}"));
        autoshade::pipeline::save_master(&bare, image.clone(), None).unwrap();
        assert_eq!(autoshade::render::read_baked_geometry(&bare).unwrap(), None);
    }
}

#[test]
fn unmarked_master_is_corrected_once_and_marked_master_is_refused() {
    let tree = TempTree::new("baked-geometry-apply");
    let image = baked_geometry_rings(160, 120);
    let recipe = baked_geometry_recipe();
    let marker = autoshade::render::BakedGeometry::frame_of(&recipe).unwrap();
    let unmarked = tree.path().join("unmarked.png");
    let marked = tree.path().join("marked.png");
    autoshade::pipeline::save_master(&unmarked, image.clone(), None).unwrap();
    autoshade::pipeline::save_master(&marked, image.clone(), Some(&marker)).unwrap();

    let no_lens = EditRecipe {
        lens_profile: LensProfile::default(),
        ..recipe.clone()
    };
    let expected = autoshade::render::render_baked_to_image(
        &image,
        &recipe,
        None,
        None,
        None,
        &autoshade::diag::pixels(),
    )
    .unwrap()
    .to_rgb16();
    let unchanged = autoshade::render::render_baked_to_image(
        &image,
        &no_lens,
        None,
        None,
        None,
        &autoshade::diag::pixels(),
    )
    .unwrap()
    .to_rgb16();
    assert!(
        expected.as_raw() != unchanged.as_raw(),
        "the lens profile did not move the ring frame"
    );

    let delivered = tree.path().join("delivered.tif");
    autoshade::render::render_to_file(
        &unmarked,
        &recipe,
        &delivered,
        None,
        None,
        autoshade::diag::silent(),
    )
    .unwrap();
    assert_eq!(image::open(&delivered).unwrap().to_rgb16(), expected);

    let frame = autoshade::render::SourceFrame::of(&marked).unwrap();
    for candidate in [&recipe, &no_lens] {
        let error = frame.check(candidate).unwrap_err().to_string();
        assert!(error.contains("bake the master again"), "{error}");
        assert!(autoshade::render::render_to_file(
            &marked,
            candidate,
            &delivered,
            None,
            None,
            autoshade::diag::silent(),
        )
        .is_err());
        assert!(autoshade::render::master_pixels_for(
            &marked,
            &autoshade::render::BasePart::of(candidate),
            None,
        )
        .is_err());
    }
}

fn off_center_mask(width: u32, height: u32) -> image::GrayImage {
    image::GrayImage::from_fn(width, height, |x, y| {
        let dx = x as f32 + 0.5 - 0.78 * width as f32;
        let dy = y as f32 + 0.5 - 0.30 * height as f32;
        let radius = dx.hypot(dy) / (0.12 * width as f32);
        image::Luma([
            ((1.0 - (radius - 0.8) / 0.4).clamp(0.0, 1.0) * 255.0).round()
                as u8,
        ])
    })
}

fn mean_gray_code_difference(left: &image::GrayImage, right: &image::GrayImage) -> f32 {
    assert_eq!(left.dimensions(), right.dimensions());
    left.as_raw()
        .iter()
        .zip(right.as_raw())
        .map(|(left, right)| (f32::from(*left) - f32::from(*right)).abs())
        .sum::<f32>()
        / left.as_raw().len() as f32
}

#[test]
fn mask_raster_marker_names_its_frame_without_changing_pixels() {
    let tree = TempTree::new("mask-raster-frame");
    let recipe = baked_geometry_recipe();
    let marker = autoshade::render::RasterFrame::of(&recipe)
        .expect("the recipe moves the mask frame")
        .marker()
        .clone();
    assert!(marker.distortion && !marker.ca && !marker.vignette);
    let mask = off_center_mask(96, 64);
    let marked = tree.path().join("marked.png");
    let plain = tree.path().join("plain.png");
    autoshade::render::save_mask_raster(&mask, &marked, Some(&marker)).unwrap();
    autoshade::render::save_mask_raster(&mask, &plain, None).unwrap();

    let marked_raster = autoshade::render::open_mask_raster(&marked).unwrap();
    let plain_raster = autoshade::render::open_mask_raster(&plain).unwrap();
    assert_eq!(marked_raster.frame, Some(marker.clone()));
    assert_eq!(plain_raster.frame, None);
    assert_eq!(marked_raster.image.to_luma8(), mask);
    assert_eq!(plain_raster.image.to_luma8(), mask);

    let mut photometric_only = recipe.clone();
    photometric_only.ca_r = 40.0;
    photometric_only.lens_profile.vignette = vec![1.0, 1.3];
    photometric_only.lens_profile.vignette_on = true;
    assert_eq!(
        autoshade::render::BakedGeometry::frame_of(&photometric_only),
        Some(marker)
    );
    assert_eq!(
        autoshade::render::BakedGeometry::frame_of(&EditRecipe::default()),
        None
    );
}

#[test]
fn mask_raster_mismatched_frame_is_refused_but_sensor_frame_is_portable() {
    let tree = TempTree::new("mask-raster-mismatch");
    let recipe = baked_geometry_recipe();
    let marker = autoshade::render::BakedGeometry::frame_of(&recipe).unwrap();
    let marked = tree.path().join("zone.png");
    let plain = tree.path().join("plain.png");
    autoshade::render::save_mask_raster(
        &off_center_mask(64, 48),
        &marked,
        Some(&marker),
    )
    .unwrap();
    autoshade::render::save_mask_raster(&off_center_mask(64, 48), &plain, None)
        .unwrap();
    let raster = autoshade::render::open_mask_raster(&marked).unwrap();
    raster.check(&recipe, &marked).unwrap();

    let mut other = recipe.clone();
    other.lens_profile_distortion_scale = 50.0;
    let other_marker = autoshade::render::BakedGeometry::frame_of(&other).unwrap();
    let error = raster.check(&other, &marked).unwrap_err().to_string();
    assert!(error.contains(&marker.knots) && error.contains(&other_marker.knots));
    let error = raster
        .check(&EditRecipe::default(), &marked)
        .unwrap_err()
        .to_string();
    assert!(error.contains(&marker.knots) && error.contains("no lens geometry"));

    for candidate in [&recipe, &other, &EditRecipe::default()] {
        autoshade::render::open_mask_raster(&plain)
            .unwrap()
            .check(candidate, &plain)
            .unwrap();
    }

    let source = tree.path().join("source.png");
    image::RgbImage::from_pixel(64, 48, image::Rgb([128, 128, 128]))
        .save(&source)
        .unwrap();
    let mismatched = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap {
                path: marked.to_string_lossy().into_owned(),
            },
            exposure_ev: 1.0,
            ..LocalAdjustment::default()
        }],
        ..other
    };
    let error = autoshade::render::render_to_file(
        &source,
        &mismatched,
        &tree.path().join("out.png"),
        None,
        None,
        autoshade::diag::silent(),
    )
    .unwrap_err();
    let error = format!("{error:#}");
    assert!(error.contains(&other_marker.knots), "{error}");
}

#[test]
fn corrected_mask_raster_covers_the_same_pixels_as_its_sensor_twin() {
    let tree = TempTree::new("mask-raster-sampling");
    let recipe = baked_geometry_recipe();
    let profile = autoshade::render::geometry_profile(&recipe).into_owned();
    let (width, height) = (192, 128);
    let sensor = off_center_mask(width, height);
    let corrected =
        autoshade::render::sensor_raster_to_corrected(&sensor, &profile);
    assert!(mean_gray_code_difference(&sensor, &corrected) > 1.0);
    let sensor_path = tree.path().join("sensor.png");
    let corrected_path = tree.path().join("corrected.png");
    let unmarked_path = tree.path().join("unmarked-corrected.png");
    autoshade::render::save_mask_raster(&sensor, &sensor_path, None).unwrap();
    autoshade::render::save_mask_raster(
        &corrected,
        &corrected_path,
        autoshade::render::BakedGeometry::frame_of(&recipe).as_ref(),
    )
    .unwrap();
    autoshade::render::save_mask_raster(&corrected, &unmarked_path, None)
        .unwrap();
    let adjustment = |path: &Path| LocalAdjustment {
        mask: MaskGeometry::Bitmap {
            path: path.to_string_lossy().into_owned(),
        },
        ..LocalAdjustment::default()
    };
    let reference = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        width,
        height,
        image::Rgb([128, 128, 128]),
    ));
    for frame in [
        autoshade::render::MaskFrame::Corrected { profile: &profile },
        autoshade::render::MaskFrame::WarpedDownstream {
            profile: &profile,
            amount: 0.0,
        },
    ] {
        let expected = autoshade::render::mask_coverage(
            &adjustment(&sensor_path),
            &reference,
            frame,
        );
        let actual = autoshade::render::mask_coverage(
            &adjustment(&corrected_path),
            &reference,
            frame,
        );
        let unmarked = autoshade::render::mask_coverage(
            &adjustment(&unmarked_path),
            &reference,
            frame,
        );
        let matched = mean_gray_code_difference(&expected, &actual);
        let misplaced = mean_gray_code_difference(&expected, &unmarked);
        assert!(matched < 0.6, "{frame:?}: {matched}");
        assert!(misplaced > 3.0 * matched.max(0.1), "{frame:?}: {misplaced}");
    }
}

#[test]
fn corrected_mask_raster_reads_back_into_the_sensor_frame() {
    let tree = TempTree::new("mask-raster-to-sensor");
    let recipe = baked_geometry_recipe();
    let sensor = off_center_mask(192, 128);
    let corrected = autoshade::render::sensor_raster_to_corrected(
        &sensor,
        &autoshade::render::geometry_profile(&recipe),
    );
    let corrected_path = tree.path().join("corrected.png");
    let sensor_path = tree.path().join("sensor.png");
    autoshade::render::save_mask_raster(
        &corrected,
        &corrected_path,
        autoshade::render::BakedGeometry::frame_of(&recipe).as_ref(),
    )
    .unwrap();
    autoshade::render::save_mask_raster(&sensor, &sensor_path, None).unwrap();

    let restored = autoshade::render::open_mask_raster(&corrected_path)
        .unwrap()
        .into_sensor_gray(&recipe, &corrected_path)
        .unwrap();
    assert!(mean_gray_code_difference(&restored, &sensor) < 0.6);
    assert_eq!(
        autoshade::render::open_mask_raster(&sensor_path)
            .unwrap()
            .into_sensor_gray(&recipe, &sensor_path)
            .unwrap(),
        sensor
    );
    assert!(autoshade::render::open_mask_raster(&corrected_path)
        .unwrap()
        .into_sensor_gray(&EditRecipe::default(), &corrected_path)
        .is_err());
}

fn xmp_mask_block(document: &str) -> &str {
    let start = document.find("<crs:MaskGroupBasedCorrections>").unwrap();
    let close = "</crs:MaskGroupBasedCorrections>";
    let end = start + document[start..].find(close).unwrap() + close.len();
    &document[start..end]
}

#[test]
fn sensor_and_corrected_mask_rasters_export_the_same_public_mask_xml() {
    let tree = TempTree::new("mask-raster-xmp");
    let base = baked_geometry_recipe();
    let sensor = off_center_mask(192, 128);
    let path = tree.path().join("mask-zone-sky.png");
    let recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::select_sky(
                0.62,
                0.31,
                false,
                path.to_string_lossy().into_owned(),
            ),
            exposure_ev: -0.4,
            components: vec![autoshade::recipe::MaskComponent {
                geometry: MaskGeometry::Bitmap {
                    path: path.to_string_lossy().into_owned(),
                },
                mode: autoshade::recipe::MaskCombine::Intersect,
                inverted: false,
            }],
            ..LocalAdjustment::default()
        }],
        ..base.clone()
    };
    autoshade::render::save_mask_raster(&sensor, &path, None).unwrap();
    let sensor_xmp = autoshade::xmp::recipe_to_xmp(&recipe);
    let corrected = autoshade::render::sensor_raster_to_corrected(
        &sensor,
        &autoshade::render::geometry_profile(&base),
    );
    autoshade::render::save_mask_raster(
        &corrected,
        &path,
        autoshade::render::BakedGeometry::frame_of(&base).as_ref(),
    )
    .unwrap();
    assert!(autoshade::render::open_mask_raster(&path)
        .unwrap()
        .frame
        .is_some());
    let corrected_xmp = autoshade::xmp::recipe_to_xmp(&recipe);

    assert!(sensor_xmp.contains(r#"crs:MaskSubType="2""#));
    assert!(
        xmp_mask_block(&sensor_xmp) == xmp_mask_block(&corrected_xmp),
        "mask XML changed with only the raster frame marker"
    );
}

#[test]
fn render_to_file_clamps_extreme_finite_mask_geometry_before_work() {
    let tree = TempTree::new("render-mask-geometry-clamp");
    let source = tree.path().join("source.png");
    image::RgbImage::from_pixel(8, 4, image::Rgb([120, 120, 120]))
        .save(&source)
        .unwrap();
    let wild = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Linear {
                zero_x: 1e30,
                zero_y: 1e30,
                full_x: -1e30,
                full_y: -1e30,
            },
            exposure_ev: 1.0,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let mut clamped = wild.clone();
    clamped.clamp();
    let wild_out = tree.path().join("wild.png");
    let clamped_out = tree.path().join("clamped.png");
    autoshade::render::render_to_file(
        &source,
        &wild,
        &wild_out,
        None,
        None,
        autoshade::diag::silent(),
    )
    .unwrap();
    autoshade::render::render_to_file(
        &source,
        &clamped,
        &clamped_out,
        None,
        None,
        autoshade::diag::silent(),
    )
    .unwrap();

    let actual = image::open(wild_out).unwrap().to_rgb16();
    let expected = image::open(clamped_out).unwrap().to_rgb16();
    assert!(
        actual.as_raw() == expected.as_raw(),
        "entry-point clamp changed the delivered pixels"
    );
    assert!(actual.as_raw().iter().all(|channel| *channel != 0));
}

fn write_projected_png_header(path: &Path, width: u32, height: u32) {
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for byte in bytes {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }
    fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut output = (data.len() as u32).to_be_bytes().to_vec();
        output.extend_from_slice(kind);
        output.extend_from_slice(data);
        let mut crc_data = kind.to_vec();
        crc_data.extend_from_slice(data);
        output.extend_from_slice(&crc32(&crc_data).to_be_bytes());
        output
    }
    let mut header = width.to_be_bytes().to_vec();
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 0, 0, 0, 0]);
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    png.extend_from_slice(&chunk(b"IHDR", &header));
    png.extend_from_slice(&chunk(b"IDAT", &[]));
    std::fs::write(path, png).unwrap();
}

#[test]
fn mask_raster_write_budget_counts_existing_active_rasters() {
    let tree = TempTree::new("mask-raster-write-budget");
    let existing = tree.path().join("existing.png");
    let replaced = tree.path().join("replaced.png");
    let companion = tree.path().join("companion.png");
    for path in [&replaced, &companion] {
        image::GrayImage::from_pixel(64, 48, image::Luma([255]))
            .save(path)
            .unwrap();
    }
    write_projected_png_header(&existing, 9504, 6336);
    let bitmap = |name: &str, path: &Path| LocalAdjustment {
        name: name.to_string(),
        mask: MaskGeometry::Bitmap {
            path: path.to_string_lossy().into_owned(),
        },
        exposure_ev: 1.0,
        ..LocalAdjustment::default()
    };

    let first = EditRecipe {
        masks: vec![
            bitmap("companion", &companion),
            bitmap("incoming", &replaced),
        ],
        ..EditRecipe::default()
    };
    assert!(autoshade::render::mask_raster_write_fits_budget(
        &first,
        Some(&replaced.to_string_lossy()),
        9504,
        6336,
    ));

    let mut second = EditRecipe {
        masks: vec![bitmap("existing", &existing), bitmap("incoming", &replaced)],
        ..EditRecipe::default()
    };
    assert!(!autoshade::render::mask_raster_write_fits_budget(
        &second,
        Some(&replaced.to_string_lossy()),
        9504,
        6336,
    ));
    assert!(autoshade::render::mask_raster_write_fits_budget(
        &EditRecipe::default(),
        None,
        9504,
        6336,
    ));
    second.masks[0].enabled = false;
    assert!(autoshade::render::mask_raster_write_fits_budget(
        &second,
        Some(&replaced.to_string_lossy()),
        9504,
        6336,
    ));
}

#[test]
fn render_refuses_active_mask_rasters_over_the_aggregate_budget() {
    let tree = TempTree::new("mask-raster-load-budget");
    let source = tree.path().join("source.png");
    let first = tree.path().join("first.png");
    let second = tree.path().join("second.png");
    let output = tree.path().join("output.png");
    image::RgbImage::from_pixel(8, 4, image::Rgb([120, 120, 120]))
        .save(&source)
        .unwrap();
    image::GrayImage::from_pixel(9504, 6336, image::Luma([255]))
        .save(&first)
        .unwrap();
    std::fs::copy(&first, &second).unwrap();
    let bitmap = |name: &str, path: &Path| LocalAdjustment {
        name: name.to_string(),
        mask: MaskGeometry::Bitmap {
            path: path.to_string_lossy().into_owned(),
        },
        exposure_ev: 1.0,
        ..LocalAdjustment::default()
    };
    let recipe = EditRecipe {
        masks: vec![bitmap("first", &first), bitmap("second", &second)],
        ..EditRecipe::default()
    };

    let error = autoshade::render::render_to_file(
        &source,
        &recipe,
        &output,
        None,
        None,
        autoshade::diag::silent(),
    )
    .unwrap_err();

    assert!(
        error.to_string().contains("aggregate budget"),
        "unexpected refusal: {error:#}"
    );
    assert!(!output.exists());
}

#[test]
fn preview_uses_a_loaded_mask_after_its_file_is_deleted() {
    struct DeleteOnDiagnostic {
        path: std::path::PathBuf,
        fired: std::sync::atomic::AtomicBool,
    }

    impl autoshade::diag::Sink for DeleteOnDiagnostic {
        fn emit(&self, _line: autoshade::diag::Line) {
            if !self.fired.swap(true, std::sync::atomic::Ordering::SeqCst) {
                std::fs::remove_file(&self.path).unwrap();
            }
        }
    }

    let tree = TempTree::new("mask-raster-delete-after-load");
    let loaded = tree.path().join("loaded.png");
    let missing = tree.path().join("missing.png");
    image::GrayImage::from_pixel(2, 2, image::Luma([255]))
        .save(&loaded)
        .unwrap();
    let bitmap = |path: &Path| MaskGeometry::Bitmap {
        path: path.to_string_lossy().into_owned(),
    };
    let recipe = EditRecipe {
        masks: vec![
            LocalAdjustment {
                mask: bitmap(&loaded),
                exposure_ev: 1.0,
                ..LocalAdjustment::default()
            },
            LocalAdjustment {
                mask: bitmap(&missing),
                exposure_ev: 1.0,
                ..LocalAdjustment::default()
            },
        ],
        ..EditRecipe::default()
    };
    let source =
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(2, 2, image::Rgb([64; 3])));
    let sink = DeleteOnDiagnostic {
        path: loaded.clone(),
        fired: std::sync::atomic::AtomicBool::new(false),
    };
    let diag = autoshade::diag::Diag::new(&sink, autoshade::diag::Subject::PixelOnly);

    let preview = autoshade::render::develop_preview_with(&source, &recipe, &diag).to_rgb8();

    assert!(sink.fired.load(std::sync::atomic::Ordering::SeqCst));
    assert!(!loaded.exists());
    assert!(preview.get_pixel(0, 0)[0] > source.to_rgb8().get_pixel(0, 0)[0]);
}

#[test]
fn guided_refine_floors_hostile_eps() {
    let (width, height) = (64, 32);
    let guide = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(
        width,
        height,
        |x, _| {
            if x < width / 2 {
                image::Rgb([20, 20, 20])
            } else {
                image::Rgb([220, 220, 220])
            }
        },
    ));
    let small = image::GrayImage::from_fn(9, 5, |x, y| {
        image::Luma([((x * 41 + y * 59) % 256) as u8])
    });
    let expected = autoshade::render::refine_mask_guided(&small, &guide, 2, 1e-6);
    assert!(expected.as_raw().iter().any(|value| *value > 0));
    for eps in [f32::NAN, -1.0, 0.0] {
        let actual = autoshade::render::refine_mask_guided(&small, &guide, 2, eps);
        assert!(
            actual.as_raw() == expected.as_raw(),
            "eps {eps} changed the delivered mask"
        );
    }
}

#[test]
fn guided_refine_with_an_empty_guide_keeps_the_input_mask() {
    let small = image::GrayImage::from_fn(9, 5, |x, y| {
        image::Luma([((x * 41 + y * 59) % 256) as u8])
    });
    let empty = image::DynamicImage::ImageRgb8(image::RgbImage::new(0, 0));
    let actual = autoshade::render::refine_mask_guided(&small, &empty, 2, 1e-4);

    assert!(
        actual.as_raw() == small.as_raw(),
        "an empty guide changed the delivered mask"
    );
}

#[test]
fn guided_refine_keeps_a_smooth_mask_free_of_visible_seams() {
    let (width, height) = (2100, 16);
    let guide = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        width,
        height,
        image::Rgb([128, 128, 128]),
    ));
    let mask = image::GrayImage::from_raw(2, 1, vec![0, 255]).unwrap();

    let refined = autoshade::render::refine_mask_guided(&mask, &guide, 8, 1e-4);
    let row = (0..width)
        .map(|x| refined.get_pixel(x, height / 2)[0])
        .collect::<Vec<_>>();

    assert!(
        row.windows(2)
            .all(|pair| pair[0] <= pair[1] && pair[1] - pair[0] <= 1),
        "a smooth mask gained a visible jump or reversal"
    );
}

#[test]
fn pixel_layer_alpha_opacity_and_resampling_are_visible_in_public_preview() {
    let tree = TempTree::new("pixel-layer-composite");
    let layer_path = tree.path().join("layer.png");
    image::RgbaImage::from_fn(4, 2, |x, _| {
        if x < 2 {
            image::Rgba([255, 0, 0, 255])
        } else {
            image::Rgba([0, 255, 0, 0])
        }
    })
    .save(&layer_path)
    .unwrap();
    let source = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        4,
        2,
        image::Rgb([51, 51, 51]),
    ));
    let layer = |opacity| autoshade::render::PixelLayer {
        path: layer_path.to_string_lossy().into_owned(),
        enabled: true,
        opacity,
    };

    let full = autoshade::render::develop_preview(
        &source,
        &EditRecipe {
            pixel_layers: vec![layer(1.0)],
            ..EditRecipe::default()
        },
    )
    .to_rgb8();
    assert_eq!(full.get_pixel(0, 0).0, [255, 0, 0]);
    assert_eq!(full.get_pixel(3, 0).0, [51, 51, 51]);

    let half = autoshade::render::develop_preview(
        &source,
        &EditRecipe {
            pixel_layers: vec![layer(0.5)],
            ..EditRecipe::default()
        },
    )
    .to_rgb8();
    for (actual, expected) in half.get_pixel(0, 0).0.into_iter().zip([153, 26, 26]) {
        assert!(actual.abs_diff(expected) <= 1);
    }
    assert_eq!(half.get_pixel(3, 0).0, [51, 51, 51]);

    let large = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        8,
        4,
        image::Rgb([51, 51, 51]),
    ));
    let resampled = autoshade::render::develop_preview(
        &large,
        &EditRecipe {
            pixel_layers: vec![layer(1.0)],
            ..EditRecipe::default()
        },
    )
    .to_rgb8();
    assert_eq!(resampled.get_pixel(0, 2).0, [255, 0, 0]);
    assert_eq!(resampled.get_pixel(7, 2).0, [51, 51, 51]);
}

#[test]
fn pixel_layer_switch_and_missing_file_have_preview_and_export_contracts() {
    let tree = TempTree::new("pixel-layer-contract");
    let source_path = tree.path().join("source.png");
    let layer_path = tree.path().join("fill.png");
    image::RgbImage::from_pixel(6, 4, image::Rgb([90, 90, 90]))
        .save(&source_path)
        .unwrap();
    image::RgbaImage::from_fn(6, 4, |x, y| {
        image::Rgba(if (x, y) == (1, 1) {
            [10, 200, 30, 255]
        } else {
            [0, 0, 0, 0]
        })
    })
    .save(&layer_path)
    .unwrap();
    let source = image::open(&source_path).unwrap();
    let layer = autoshade::render::PixelLayer {
        path: layer_path.to_string_lossy().into_owned(),
        ..autoshade::render::PixelLayer::default()
    };
    let base = EditRecipe {
        exposure_ev: 0.3,
        ..EditRecipe::default()
    };
    let plain = autoshade::render::develop_preview(&source, &base).to_rgb8();
    let drawn = autoshade::render::develop_preview(
        &source,
        &EditRecipe {
            pixel_layers: vec![layer.clone()],
            ..base.clone()
        },
    )
    .to_rgb8();
    assert_eq!(drawn.get_pixel(1, 1).0, [10, 200, 30]);
    assert_eq!(drawn.get_pixel(4, 2), plain.get_pixel(4, 2));

    let off = autoshade::render::develop_preview(
        &source,
        &EditRecipe {
            pixel_layers: vec![autoshade::render::PixelLayer {
                enabled: false,
                ..layer
            }],
            ..base.clone()
        },
    )
    .to_rgb8();
    assert!(
        off.as_raw() == plain.as_raw(),
        "a disabled pixel layer changed the preview"
    );

    let missing = EditRecipe {
        pixel_layers: vec![autoshade::render::PixelLayer {
            path: tree.path().join("missing.png").to_string_lossy().into_owned(),
            ..autoshade::render::PixelLayer::default()
        }],
        ..base
    };
    let missing_preview = autoshade::render::develop_preview_with(
        &source,
        &missing,
        &autoshade::diag::dropped(),
    )
    .to_rgb8();
    assert!(
        missing_preview.as_raw() == plain.as_raw(),
        "missing pixel layer changed the preview"
    );
    let error = autoshade::render::render_to_file(
        &source_path,
        &missing,
        &tree.path().join("delivery.png"),
        None,
        None,
        autoshade::diag::silent(),
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("pixel layer"), "{error}");
}

#[test]
fn pixel_layers_round_trip_in_recipe_json_and_clamp_opacity() {
    let recipe = EditRecipe {
        pixel_layers: vec![autoshade::render::PixelLayer {
            path: "layer.png".to_string(),
            enabled: false,
            opacity: 0.4,
        }],
        ..EditRecipe::default()
    };
    let json = serde_json::to_string(&recipe).unwrap();
    assert_eq!(serde_json::from_str::<EditRecipe>(&json).unwrap(), recipe);
    assert!(serde_json::from_str::<EditRecipe>(
        r#"{"pixel_layers":[{"path":"layer.png","blend":"multiply"}]}"#
    )
    .is_err());

    let mut hostile = EditRecipe {
        pixel_layers: vec![
            autoshade::render::PixelLayer {
                opacity: f32::NAN,
                ..autoshade::render::PixelLayer::default()
            },
            autoshade::render::PixelLayer {
                opacity: 3.0,
                ..autoshade::render::PixelLayer::default()
            },
            autoshade::render::PixelLayer {
                opacity: -1.0,
                ..autoshade::render::PixelLayer::default()
            },
        ],
        ..EditRecipe::default()
    };
    hostile.clamp();
    assert_eq!(
        hostile
            .pixel_layers
            .iter()
            .map(|layer| layer.opacity)
            .collect::<Vec<_>>(),
        [1.0, 1.0, 0.0]
    );
}

#[test]
fn exporting_a_baked_photo_writes_a_decodable_deliverable() {
    let tree = TempTree::new("render-export");
    let source = tree.path().join("source.png");
    let out = tree.path().join("delivery.jpg");
    image::RgbImage::from_pixel(10, 6, image::Rgb([40, 80, 120]))
        .save(&source)
        .unwrap();

    let dimensions = autoshade::render::render_to_file(
        &source,
        &EditRecipe::default(),
        &out,
        None,
        None,
        autoshade::diag::silent(),
    )
    .unwrap();
    let decoded = image::open(&out).unwrap();

    assert_eq!(dimensions, (10, 6));
    assert_eq!(decoded.dimensions(), (10, 6));
}

#[test]
fn library_search_prefers_the_closest_scene_and_can_exclude_the_query_photo() {
    let tree = TempTree::new("library-search");
    let same_path = tree.path().join("same.jpg");
    let entry = |id: &str, path: &Path, image: Vec<f32>| autoshade::library::Entry {
        id: id.to_string(),
        path: path.display().to_string(),
        stamp: autoshade::library::Stamp {
            len: 1,
            modified: 0,
        },
        image,
        phrases: None,
        settings: None,
        settings_checked: None,
    };
    let library = autoshade::library::Library {
        version: autoshade::library::VERSION,
        dir: "fixtures".to_string(),
        model: "synthetic".to_string(),
        entries: vec![
            entry("same", &same_path, vec![1.0, 0.0]),
            entry("near", &tree.path().join("near.jpg"), vec![0.8, 0.6]),
            entry("far", &tree.path().join("far.jpg"), vec![-1.0, 0.0]),
        ],
    };
    let query = autoshade::library::Query {
        image: &[1.0, 0.0],
        exclude: Some(&same_path),
    };

    let hits = library.search(&query, 2);

    assert_eq!(
        hits.iter()
            .map(|hit| hit.entry.id.as_str())
            .collect::<Vec<_>>(),
        ["near", "far"]
    );
}

#[test]
fn a_shifted_frame_is_aligned_before_noise_stacking() {
    let (w, h) = (64, 64);
    let mut reference = vec![[0.0; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let value = (0.45 + 0.25 * (x as f32 * 0.31).sin() + 0.2 * (y as f32 * 0.23).cos())
                .clamp(0.0, 1.0);
            reference[y * w + x] = [value, value, value];
        }
    }
    let mut moving = reference.clone();
    for y in 0..h {
        for x in 0..w {
            let sx = x.saturating_sub(3);
            let sy = y.saturating_sub(2);
            moving[y * w + x] = reference[sy * w + sx];
        }
    }
    let params = autoshade::stack::align::AlignParams {
        levels: 3,
        iters: 20,
        blocks: 0,
        min_texture: 1e-4,
        max_residual: 24.0,
    };
    let warp = autoshade::stack::align::solve(&reference, &moving, w, h, &params);
    let aligned = autoshade::stack::align::warp_rgb(&moving, w, h, &warp);
    let mean_error = |image: &[[f32; 3]]| {
        let mut sum = 0.0;
        let mut count = 0;
        for y in 8..56 {
            for x in 8..56 {
                let i = y * w + x;
                sum += (image[i][0] - reference[i][0]).abs();
                count += 1;
            }
        }
        sum / count as f32
    };

    assert!(mean_error(&aligned) < mean_error(&moving) * 0.25);
}

#[test]
fn a_directory_output_target_is_refused_before_rendering() {
    let tree = TempTree::new("preflight-directory");
    let source = tree.path().join("source.dng");
    let target = tree.path().join("already-a-directory");
    std::fs::create_dir(&target).unwrap();

    let result = autoshade::pipeline::preflight_out(&target, &source);

    assert!(result.is_err());
    assert!(target.is_dir());
}

#[test]
fn an_existing_photo_at_the_output_path_is_not_replaced() {
    let tree = TempTree::new("preflight-existing-photo");
    let source = tree.path().join("source.dng");
    let target = tree.path().join("deliverable.jpg");
    std::fs::write(&target, b"existing photo bytes").unwrap();

    let result = autoshade::pipeline::preflight_out(&target, &source);

    assert!(result.is_err());
    assert_eq!(std::fs::read(&target).unwrap(), b"existing photo bytes");
}

#[test]
fn a_new_output_target_creates_its_parent_directory() {
    let tree = TempTree::new("preflight-new-target");
    let source = tree.path().join("source.dng");
    let target = tree.path().join("nested").join("deliverable.png");

    autoshade::pipeline::preflight_out(&target, &source).unwrap();

    assert!(target.parent().unwrap().is_dir());
}

#[cfg(unix)]
#[test]
fn a_read_only_output_directory_is_refused_before_rendering() {
    let tree = TempTree::new("preflight-read-only-dir");
    let source = tree.path().join("source.dng");
    let directory = tree.path().join("read-only");
    std::fs::create_dir(&directory).unwrap();
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o555)).unwrap();

    let result = autoshade::pipeline::preflight_out(&directory.join("deliverable.png"), &source);

    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(result.is_err());
}

#[cfg(unix)]
#[test]
fn an_output_symlink_to_a_photo_is_refused() {
    let tree = TempTree::new("preflight-photo-symlink");
    let source = tree.path().join("source.dng");
    std::fs::write(&source, b"photo bytes").unwrap();
    let target = tree.path().join("deliverable.jpg");
    std::os::unix::fs::symlink(&source, &target).unwrap();

    let result = autoshade::pipeline::preflight_out(&target, &source);

    assert!(result.is_err());
    assert!(target.symlink_metadata().unwrap().file_type().is_symlink());
    assert_eq!(std::fs::read(&source).unwrap(), b"photo bytes");
}
