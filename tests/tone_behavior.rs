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

#[test]
fn every_mask_family_samples_at_pixel_centres() {
    let flat = DynamicImage::ImageRgb8(RgbImage::from_pixel(4, 4, Rgb([128; 3])));
    let centred = LocalAdjustment {
        mask: MaskGeometry::Radial {
            top: 0.25,
            left: 0.25,
            bottom: 0.75,
            right: 0.75,
            feather: 0.0,
            roundness: 0.0,
            flipped: false,
            angle: 0.0,
            midpoint: 50.0,
            mask_version: 2,
        },
        ..LocalAdjustment::default()
    };
    let cov = autoshade::render::mask_coverage(&centred, &flat, autoshade::render::MaskFrame::AsRendered);
    let inside: Vec<(u32, u32)> = (0..4)
        .flat_map(|y| (0..4).map(move |x| (x, y)))
        .filter(|&(x, y)| cov.get_pixel(x, y)[0] == 255)
        .collect();
    assert_eq!(
        inside,
        vec![(1, 1), (2, 1), (1, 2), (2, 2)],
        "a centred ellipse must cover a centred block"
    );
    for (x, y, p) in cov.enumerate_pixels() {
        assert!(p[0] == 0 || p[0] == 255, "a hard edge has no partial texel at ({x},{y}): {}", p[0]);
    }

    let ramp = LocalAdjustment {
        mask: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.125, full_x: 0.5, full_y: 0.875 },
        ..LocalAdjustment::default()
    };
    let lcov = autoshade::render::mask_coverage(&ramp, &flat, autoshade::render::MaskFrame::AsRendered);
    let column: Vec<u8> = (0..4).map(|y| lcov.get_pixel(2, y)[0]).collect();
    assert_eq!(column, vec![0, 52, 178, 255], "the shipped ramp must span its ends exactly");

    let tree = support::TempTree::new("mask-centres");
    let mut raster = image::GrayImage::new(2, 1);
    raster.put_pixel(0, 0, image::Luma([0]));
    raster.put_pixel(1, 0, image::Luma([255]));
    let raster_path = tree.path().join("two.png");
    raster.save(&raster_path).unwrap();
    let bitmap = LocalAdjustment {
        mask: MaskGeometry::Bitmap { path: raster_path.to_string_lossy().into_owned() },
        ..LocalAdjustment::default()
    };
    let bcov = autoshade::render::mask_coverage(&bitmap, &flat, autoshade::render::MaskFrame::AsRendered);
    let row: Vec<u8> = (0..4).map(|x| bcov.get_pixel(x, 2)[0]).collect();
    assert_eq!(row, vec![0, 64, 191, 255], "the bitmap must reach both ends symmetrically");
    assert_eq!(u16::from(row[0]) + u16::from(row[3]), 255);
    assert_eq!(u16::from(row[1]) + u16::from(row[2]), 255);

    let square = DynamicImage::ImageRgb8(RgbImage::from_pixel(16, 16, Rgb([128; 3])));
    let brush = LocalAdjustment {
        mask: MaskGeometry::Brush {
            name: "Brush 1".into(),
            blend_mode: 0,
            value: 1.0,
            inverted: false,
            strokes: vec![autoshade::recipe::BrushStroke {
                value: 1.0,
                radius: 0.25,
                flow: 1.0,
                center_weight: 0.5,
                dabs: "d 0.5 0.5".into(),
                ..autoshade::recipe::BrushStroke::default()
            }],
        },
        ..LocalAdjustment::default()
    };
    let gcov = autoshade::render::mask_coverage(&brush, &square, autoshade::render::MaskFrame::AsRendered);
    for i in 0..16u32 {
        assert_eq!(gcov.get_pixel(i, 7)[0], gcov.get_pixel(15 - i, 7)[0], "the dab is not mirrored in x at {i}");
        assert_eq!(gcov.get_pixel(7, i)[0], gcov.get_pixel(7, 15 - i)[0], "the dab is not mirrored in y at {i}");
    }
    assert!(gcov.get_pixel(7, 7)[0] > 230, "premise: the dab covers the centre");
    assert_eq!(gcov.get_pixel(7, 7)[0], gcov.get_pixel(8, 8)[0], "the centre must be shared");
    assert_eq!(gcov.get_pixel(0, 7)[0], 0, "the dab still ends");
}

#[test]
fn each_parametric_region_slider_moves_its_own_tones_only() {
    let ramp = DynamicImage::ImageRgb8(RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3])));
    let render = |recipe: &EditRecipe| develop_preview(&ramp, recipe).to_rgb8();
    let base = render(&EditRecipe::default());
    let at = |img: &RgbImage, x: u32| i32::from(img.get_pixel(x, 0)[1]);
    // A split move alone changes nothing.
    let split_only = render(&EditRecipe { param_midtone_split: 70.0, ..EditRecipe::default() });
    for x in [32u32, 96, 160, 224] {
        assert!(at(&split_only, x).abs_diff(at(&base, x)) <= 1, "a split moved tone at {x}");
    }
    for (label, recipe, centre, far, sign) in [
        ("shadows", EditRecipe { param_shadows: 100.0, ..EditRecipe::default() }, 32u32, 224u32, 1),
        ("darks", EditRecipe { param_darks: 100.0, ..EditRecipe::default() }, 96, 224, 1),
        ("lights", EditRecipe { param_lights: -100.0, ..EditRecipe::default() }, 160, 32, -1),
        ("highlights", EditRecipe { param_highlights: -100.0, ..EditRecipe::default() }, 224, 32, -1),
    ] {
        let out = render(&recipe);
        let moved = at(&out, centre) - at(&base, centre);
        assert!(moved * sign > 5, "{label}: its own region moved {moved}");
        assert!(at(&out, far).abs_diff(at(&base, far)) <= 3, "{label}: the far end moved");
    }
    // Monotone at every extreme.
    for signs in 0..16u32 {
        let pick = |k: u32| if (signs >> k) & 1 == 1 { 100.0 } else { -100.0 };
        let out = render(&EditRecipe {
            param_shadows: pick(0),
            param_darks: pick(1),
            param_lights: pick(2),
            param_highlights: pick(3),
            ..EditRecipe::default()
        });
        for x in 1..256 {
            assert!(
                at(&out, x) + 1 >= at(&out, x - 1),
                "signs {signs:04b}: the curve inverts at {x}"
            );
        }
    }
}

#[test]
fn a_binding_white_slider_does_not_drag_the_shadow_slider_down() {
    // Whites -100 alone closes the top interval; shadows +50 was not involved
    // and must keep its lift. Before the per-slider limit the shadow lift
    // rendered at 22.5 instead of 50.
    let ramp = DynamicImage::ImageRgb8(RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3])));
    let render = |shadows: f32| {
        develop_preview(&ramp, &EditRecipe { shadows, whites: -100.0, ..EditRecipe::default() })
            .to_rgb8()
    };
    let lifted = render(50.0);
    let neutral = render(0.0);
    let at = |img: &RgbImage| i32::from(img.get_pixel(32, 0)[1]);
    assert!(
        at(&lifted) - at(&neutral) > 10,
        "the shadow lift was dragged down by the binding whites: {} against {}",
        at(&lifted),
        at(&neutral)
    );
}
