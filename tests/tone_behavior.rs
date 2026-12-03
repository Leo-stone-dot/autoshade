use autoshade::recipe::{
    ColorGrade, Crop, CurvePoint, EditRecipe, LocalAdjustment, MaskGeometry,
};
use autoshade::render::{develop_preview, rotate_straighten};
use image::{DynamicImage, Rgb, RgbImage};

mod support;

fn png(tree: &support::TempTree, name: &str, img: &RgbImage) -> std::path::PathBuf {
    let path = tree.path().join(name);
    img.save(&path).unwrap();
    path
}

#[test]
fn the_exported_crop_rectangle_is_origin_plus_extent_on_the_baked_path() {
    let tree = support::TempTree::new("crop-rule");
    let source = png(&tree, "src.png", &RgbImage::from_fn(100, 50, |x, y| Rgb([x as u8, y as u8, 0])));
    let out = tree.path().join("cropped.png");
    let recipe = EditRecipe {
        crop: Some(Crop { left: 0.2, top: 0.1, right: 0.7, bottom: 0.9 }),
        ..EditRecipe::default()
    };
    let (w, h) = autoshade::render::render_to_file(
        &source,
        &recipe,
        &out,
        None,
        None,
        autoshade::diag::silent(),
    )
    .unwrap();
    assert_eq!((w, h), (50, 40), "the size comes from the crop's extent");
    let cropped = image::open(&out).unwrap().to_rgb8();
    assert_eq!(cropped.get_pixel(0, 0).0, [20, 5, 0], "the origin is (left, top)");
}

#[test]
fn a_degenerate_or_absent_crop_leaves_the_frame_alone() {
    let tree = support::TempTree::new("crop-degenerate");
    let source = png(&tree, "src.png", &RgbImage::from_fn(100, 50, |x, y| Rgb([x as u8, y as u8, 0])));
    for (label, crop) in [
        ("absent", None),
        ("flat", Some(Crop { left: 0.5, top: 0.1, right: 0.5, bottom: 0.9 })),
        ("wild", Some(Crop { left: -1.0, top: -1.0, right: 2.0, bottom: 2.0 })),
    ] {
        let out = tree.path().join(format!("{label}.png"));
        let recipe = EditRecipe { crop, ..EditRecipe::default() };
        let (w, h) = autoshade::render::render_to_file(
            &source,
            &recipe,
            &out,
            None,
            None,
            autoshade::diag::silent(),
        )
        .unwrap();
        assert_eq!((w, h), (100, 50), "{label}: a degenerate crop is a no-op");
    }
}

fn staging_residue(dir: &std::path::Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".tmp."))
        .collect()
}

#[test]
fn a_failed_export_leaves_no_staging_file_and_keeps_the_old_deliverable() {
    let tree = support::TempTree::new("export-atomic");
    let source = png(&tree, "src.png", &RgbImage::new(4, 3));
    let out = tree.path().join("shot.png");
    autoshade::render::render_to_file(&source, &EditRecipe::default(), &out, None, None, autoshade::diag::silent())
        .unwrap();
    assert!(out.exists(), "the deliverable is published");
    assert!(staging_residue(tree.path()).is_empty(), "no staging residue after a success");
    autoshade::render::render_to_file(&source, &EditRecipe::default(), &out, None, None, autoshade::diag::silent())
        .unwrap();
    assert!(out.exists(), "a re-export replaces in place");
    assert!(staging_residue(tree.path()).is_empty());

    let keeper = tree.path().join("keeper.unknownext");
    std::fs::write(&keeper, b"a previous deliverable").unwrap();
    let error = autoshade::render::render_to_file(
        &source,
        &EditRecipe::default(),
        &keeper,
        None,
        None,
        autoshade::diag::silent(),
    );
    assert!(error.is_err(), "an unknown extension must fail the export");
    assert_eq!(std::fs::read(&keeper).unwrap(), b"a previous deliverable");
    assert!(staging_residue(tree.path()).is_empty(), "a failed export cleans its staging file");

    // A failure AFTER the encode: the target is a directory, so the publish
    // rename fails with the staged bytes already on disk.
    let blocked = tree.path().join("blocked.png");
    std::fs::create_dir_all(&blocked).unwrap();
    let error = autoshade::render::render_to_file(
        &source,
        &EditRecipe::default(),
        &blocked,
        None,
        None,
        autoshade::diag::silent(),
    );
    assert!(error.is_err(), "publishing over a directory must fail");
    assert!(blocked.is_dir(), "the blocked target is untouched");
    assert!(
        staging_residue(tree.path()).is_empty(),
        "a publish failure must clean its staging file"
    );
}

#[test]
fn a_zero_size_frame_survives_straighten_and_develop() {
    let empty = DynamicImage::ImageRgb8(RgbImage::new(0, 0));
    let turned = rotate_straighten(&empty, 5.0);
    assert_eq!((turned.width(), turned.height()), (0, 0));
    let recipe = EditRecipe {
        lens_vignette: 60.0,
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Linear { zero_x: 0.0, zero_y: 0.0, full_x: 1.0, full_y: 1.0 },
            amount: 1.0,
            exposure_ev: 1.0,
            noise_reduction: 50.0,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let out = develop_preview(&empty, &recipe);
    assert_eq!((out.width(), out.height()), (0, 0));
}

fn develop_pixel(recipe: &EditRecipe, value: u8) -> [u8; 3] {
    let source = DynamicImage::ImageRgb8(RgbImage::from_pixel(1, 1, Rgb([value; 3])));
    develop_preview(&source, recipe).to_rgb8().get_pixel(0, 0).0
}

#[test]
fn grading_blending_shapes_the_region_split_not_the_amplitude() {
    let grade = |blending: f32| EditRecipe {
        color_grade: ColorGrade {
            blending,
            shadow_sat: 100.0,
            shadow_hue: 210.0,
            ..ColorGrade::default()
        },
        ..EditRecipe::default()
    };
    // A legal Blending of 0 still grades.
    let dark = develop_pixel(&grade(0.0), 20);
    assert!(
        i32::from(dark[2]).abs_diff(i32::from(dark[0])) > 2,
        "blending 0 must still apply the shadow wheel: {dark:?}"
    );
    // Blending 100 keeps the shadow wheel off the midtone.
    let mid = develop_pixel(&grade(100.0), 128);
    assert!(
        i32::from(mid[0]).abs_diff(i32::from(mid[2])) <= 2,
        "the shadow wheel reached the midtone: {mid:?}"
    );
    // Amplitude invariance on a deep shadow, end to end.
    let sweep: Vec<[u8; 3]> = [0.0f32, 50.0, 100.0].into_iter().map(|b| develop_pixel(&grade(b), 5)).collect();
    for (a, b) in sweep[0].iter().zip(&sweep[2]) {
        assert!(a.abs_diff(*b) <= 2, "blending changed the shadow amplitude: {sweep:?}");
    }
}

#[test]
fn a_duplicate_curve_point_does_not_cliff() {
    let source = DynamicImage::ImageRgb8(RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3])));
    let recipe = EditRecipe {
        tone_curve: vec![
            CurvePoint { input: 0, output: 0 },
            CurvePoint { input: 128, output: 200 },
            CurvePoint { input: 128, output: 50 },
            CurvePoint { input: 255, output: 255 },
        ],
        ..EditRecipe::default()
    };
    let out = develop_preview(&source, &recipe).to_rgb8();
    let at = |x: u32| i32::from(out.get_pixel(x, 0)[0]);
    assert!(at(129).abs_diff(at(128)) <= 12, "one-bin cliff at the duplicate: {} -> {}", at(128), at(129));
    assert!(at(128) > 150, "the first point must win at the duplicate: {}", at(128));
}

#[test]
fn highlights_never_move_the_white_point() {
    for highlights in [-100.0f32, -78.81, -30.0, 30.0, 100.0] {
        let recipe = EditRecipe { highlights, ..EditRecipe::default() };
        let white = develop_pixel(&recipe, 255);
        assert!(
            white.iter().all(|c| c.abs_diff(255) <= 2),
            "highlights {highlights} moved the white point: {white:?}"
        );
    }
}

fn render_one(recipe: &EditRecipe, colour: [u8; 3]) -> [u8; 3] {
    let source = DynamicImage::ImageRgb8(RgbImage::from_pixel(1, 1, Rgb(colour)));
    develop_preview(&source, recipe).to_rgb8().get_pixel(0, 0).0
}

fn overcooked() -> EditRecipe {
    EditRecipe {
        highlights: -78.81,
        shadows: 36.56,
        whites: 10.27,
        blacks: -14.59,
        contrast: 4.68,
        exposure_ev: -0.177,
        vibrance: 11.19,
        saturation: 2.9,
        ..EditRecipe::default()
    }
}

#[test]
fn a_tempered_recipe_keeps_foam_light_and_water_turquoise() {
    let mut recipe = overcooked();
    recipe.clamp();
    recipe.temper(autoshade::recipe::GradeStrength::calibrated());
    let foam = render_one(&recipe, [230, 237, 245]);
    let foam_luma = 0.299 * f64::from(foam[0]) + 0.587 * f64::from(foam[1]) + 0.114 * f64::from(foam[2]);
    assert!(foam_luma > 0.80 * 255.0, "foam crushed: {foam:?} luma {foam_luma:.0}");
    let water = render_one(&recipe, [89, 158, 168]);
    assert!(
        water[1] > water[0] + 20 && water[2] > water[0] + 20,
        "water lost its turquoise: {water:?}"
    );
}

#[test]
fn an_overcooked_tone_curve_stays_monotone_and_keeps_the_midtones_apart() {
    let source = DynamicImage::ImageRgb8(RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3])));
    let out = develop_preview(&source, &overcooked()).to_rgb8();
    let at = |x: u32| i32::from(out.get_pixel(x, 0)[0]);
    for x in 1..256 {
        assert!(at(x) + 1 >= at(x - 1), "the tone curve inverts at {x}: {} then {}", at(x - 1), at(x));
    }
    assert!(at(168) - at(128) > 12, "midtone separation crushed: {}..{}", at(128), at(168));
    assert!(at(128) > 115, "the midtone is crushed into shadow: {}", at(128));
}

#[test]
fn aggressive_highlights_do_not_grey_saturated_water() {
    let source = [70u8, 200, 215];
    let water = render_one(&overcooked(), source);
    let plain = render_one(&EditRecipe::default(), source);
    let [r, g, b] = water;
    assert!(g > r + 60 && b > r + 60, "the water greyed out: {water:?}");
    let spread = |p: [u8; 3]| i32::from(p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]));
    assert!(
        spread(water) * 10 >= spread(plain) * 6,
        "the channels converged toward grey: {} against {} untouched",
        spread(water),
        spread(plain)
    );
}

#[test]
fn a_red_point_curve_moves_red_only_and_naming_a_profile_changes_nothing() {
    let curve = vec![
        CurvePoint { input: 0, output: 0 },
        CurvePoint { input: 128, output: 180 },
        CurvePoint { input: 255, output: 255 },
    ];
    let recipe = EditRecipe { red_curve: curve, ..EditRecipe::default() };
    let plain = render_one(&recipe, [128, 128, 128]);
    let untuned = render_one(&EditRecipe::default(), [128, 128, 128]);
    assert!(plain[0] > untuned[0] + 20, "the red curve did not lift red: {plain:?}");
    assert!(plain[1].abs_diff(untuned[1]) <= 1 && plain[2].abs_diff(untuned[2]) <= 1,
        "the red curve moved another channel: {plain:?} vs {untuned:?}");
    let named = EditRecipe { camera_profile: "Adobe Standard".into(), ..recipe.clone() };
    assert_eq!(render_one(&named, [128, 128, 128]), plain, "the profile changed the curve law");
}
