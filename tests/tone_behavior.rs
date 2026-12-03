use autoshade::recipe::{
    ColorGrade, Crop, CurvePoint, EditRecipe, LocalAdjustment, MaskGeometry, RangeMask,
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

#[test]
fn calibration_turns_its_own_primary_and_keeps_grey_grey() {
    let chroma = |p: [u8; 3]| i32::from(p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]));
    for value in [100.0f32, -100.0] {
        for patch in [51u8, 128, 230] {
            let recipe = EditRecipe { cal_red_hue: value, cal_blue_sat: value, ..EditRecipe::default() };
            let out = render_one(&recipe, [patch; 3]);
            assert!(chroma(out) <= 2, "a grey became coloured under calibration: {out:?}");
            assert!(out[1].abs_diff(patch) <= 2, "a grey shifted under calibration: {out:?}");
        }
    }
    let red = render_one(&EditRecipe { cal_red_hue: 100.0, ..EditRecipe::default() }, [204, 51, 51]);
    assert!(red[1] > red[2] + 5, "red hue + must turn red toward yellow: {red:?}");
    let red = render_one(&EditRecipe { cal_red_hue: -100.0, ..EditRecipe::default() }, [204, 51, 51]);
    assert!(red[2] > red[1] + 5, "red hue - must turn red toward magenta: {red:?}");
    let green = render_one(&EditRecipe { cal_green_hue: 100.0, ..EditRecipe::default() }, [51, 204, 51]);
    assert!(green[2] > green[0] + 5, "green hue + must turn green toward cyan: {green:?}");
    let blue = render_one(&EditRecipe { cal_blue_hue: 100.0, ..EditRecipe::default() }, [51, 51, 204]);
    assert!(blue[0] > blue[1] + 5, "blue hue + must turn blue toward magenta: {blue:?}");
    let plain = render_one(&EditRecipe::default(), [204, 51, 51]);
    let saturated = render_one(&EditRecipe { cal_red_sat: 100.0, ..EditRecipe::default() }, [204, 51, 51]);
    assert!(chroma(saturated) > chroma(plain) + 5, "red saturation + must add chroma");
    let dark = render_one(&EditRecipe { cal_shadow_tint: 100.0, ..EditRecipe::default() }, [38; 3]);
    assert!(dark[0] > dark[1] + 3 && dark[2] > dark[1] + 3, "+ must tint shadows magenta: {dark:?}");
    let light = render_one(&EditRecipe { cal_shadow_tint: 100.0, ..EditRecipe::default() }, [230; 3]);
    assert!(chroma(light) <= 2, "a light grey is not a shadow: {light:?}");
    assert_eq!(render_one(&EditRecipe::default(), [204, 51, 51]), plain, "no slider, no stage");
}

#[test]
fn black_and_white_mixes_by_band_and_still_takes_toning() {
    let frame = RgbImage::from_fn(4, 1, |x, _| match x {
        0 => Rgb([204, 51, 51]),
        1 => Rgb([51, 77, 204]),
        2 => Rgb([128, 128, 128]),
        _ => Rgb([77, 179, 51]),
    });
    let source = DynamicImage::ImageRgb8(frame);
    let run = |recipe: &EditRecipe| develop_preview(&source, recipe).to_rgb8();
    let chroma = |p: image::Rgb<u8>| i32::from(p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]));
    let bw = EditRecipe { convert_to_grayscale: true, ..EditRecipe::default() };
    let flat = run(&bw);
    for (x, _, p) in flat.enumerate_pixels() {
        assert!(chroma(*p) <= 2, "black and white left colour at {x}: {p:?}");
    }
    assert!(flat.get_pixel(2, 0)[0].abs_diff(128) <= 3, "a grey keeps its value");
    let lighter = run(&EditRecipe { gray_red: 100.0, ..bw.clone() });
    assert!(lighter.get_pixel(0, 0)[0] > flat.get_pixel(0, 0)[0] + 10, "red +100 must lighten the red");
    for x in 1..4 {
        assert!(
            lighter.get_pixel(x, 0)[0].abs_diff(flat.get_pixel(x, 0)[0]) <= 1,
            "red +100 moved pixel {x}"
        );
    }
    let hsl = run(&EditRecipe {
        hsl: autoshade::recipe::Hsl { luminance: [100.0; 8], ..Default::default() },
        ..bw.clone()
    });
    assert_eq!(hsl.as_raw(), flat.as_raw(), "the colour mixer does not act in black and white");
    let plain = run(&EditRecipe { gray_red: 100.0, ..EditRecipe::default() });
    assert_eq!(plain.as_raw(), source.to_rgb8().as_raw(), "a mixer is not a treatment");
    let graded = run(&EditRecipe {
        color_grade: ColorGrade { shadow_hue: 30.0, shadow_sat: 60.0, ..ColorGrade::default() },
        ..bw.clone()
    });
    assert!(chroma(*graded.get_pixel(1, 0)) > 3, "the grade must tone the grey");
    let curved = run(&EditRecipe {
        red_curve: vec![
            CurvePoint { input: 0, output: 0 },
            CurvePoint { input: 128, output: 160 },
            CurvePoint { input: 255, output: 255 },
        ],
        ..bw.clone()
    });
    let c = *curved.get_pixel(2, 0);
    assert!(c[0] > c[1] + 5, "a red-channel curve must tone the grey: {c:?}");
    let saturated = run(&EditRecipe { saturation: 100.0, ..bw });
    assert_eq!(saturated.as_raw(), flat.as_raw(), "Saturation has no colour to move in black and white");
}

#[test]
fn the_point_colour_eyedropper_samples_the_frame_the_point_colours_see() {
    let frame: Vec<[u8; 3]> = (0..64)
        .map(|i| {
            let t = i as f32 / 63.0;
            [
                (0.2 + 0.6 * t) * 255.0,
                (0.5 - 0.3 * t) * 255.0,
                (0.3 + 0.2 * (t * 7.0).sin().abs()) * 255.0,
            ]
            .map(|v| v.round() as u8)
        })
        .collect();
    let source = DynamicImage::ImageRgb8(RgbImage::from_fn(8, 8, |x, y| {
        Rgb(frame[(y * 8 + x) as usize])
    }));
    let upstream = EditRecipe {
        exposure_ev: 0.3,
        hsl: autoshade::recipe::Hsl { hue: [40.0; 8], ..Default::default() },
        ..EditRecipe::default()
    };
    let downstream = EditRecipe {
        color_grade: ColorGrade { shadow_hue: 200.0, shadow_sat: 80.0, ..ColorGrade::default() },
        clarity: 60.0,
        texture: 40.0,
        saturation: 70.0,
        vibrance: -50.0,
        ..upstream.clone()
    };
    let swatch = |recipe: &EditRecipe| {
        let sampled = autoshade::render::develop_preview(
            &source,
            &autoshade::render::point_color_sampling_recipe(recipe),
        )
        .to_rgb8();
        let p = sampled.get_pixel(1, 1);
        autoshade::render::point_color_at([
            f32::from(p[0]) / 255.0,
            f32::from(p[1]) / 255.0,
            f32::from(p[2]) / 255.0,
        ])
    };
    let quiet = swatch(&upstream).expect("the sampled colour has a swatch");
    assert_eq!(
        swatch(&downstream),
        Some(quiet.clone()),
        "the stages after the point colours are not in the sample"
    );
    assert_ne!(swatch(&EditRecipe::default()), Some(quiet), "the stages before them are");
}

#[test]
fn a_warmer_temperature_target_renders_redder_than_a_cooler_one() {
    let source = DynamicImage::ImageRgb8(RgbImage::from_pixel(1, 1, Rgb([128; 3])));
    let render = |kelvin: f32| {
        develop_preview(
            &source,
            &EditRecipe { temperature_k: Some(kelvin), ..EditRecipe::default() },
        )
        .to_rgb8()
        .get_pixel(0, 0)
        .0
    };
    let warm = render(7000.0);
    let cool = render(4000.0);
    assert!(warm[0] > cool[0], "a warmer target must be redder: {warm:?} vs {cool:?}");
    assert!(warm[2] < cool[2], "a warmer target must be less blue: {warm:?} vs {cool:?}");
    // An explicit target equal to the default anchor is a no-op on a neutral.
    let neutral = render(5500.0);
    assert!(neutral[0].abs_diff(128) <= 2, "5500 K must leave a neutral alone: {neutral:?}");
}

#[test]
fn the_white_balance_eyedropper_neutralises_a_cast() {
    let neutral = DynamicImage::ImageRgb8(RgbImage::from_pixel(1, 1, Rgb([128; 3])));
    let render = |recipe: &EditRecipe, img: &DynamicImage| {
        develop_preview(img, recipe).to_rgb8().get_pixel(0, 0).0
    };
    for (target, tint) in [(3200.0f32, 12.0f32), (7500.0, -18.0)] {
        // The cast is what a neutral grey looks like under the wrong white
        // balance; the eyedropper must solve gains that put it back.
        let cast = render(
            &EditRecipe { temperature_k: Some(target), tint, ..EditRecipe::default() },
            &neutral,
        );
        let cast_img = DynamicImage::ImageRgb8(RgbImage::from_pixel(1, 1, Rgb(cast)));
        let (k, t) = autoshade::render::solve_wb_from_neutral(
            [
                f32::from(cast[0]) / 255.0,
                f32::from(cast[1]) / 255.0,
                f32::from(cast[2]) / 255.0,
            ],
            5500.0,
        );
        let fixed = render(
            &EditRecipe { temperature_k: Some(k), tint: t, ..EditRecipe::default() },
            &cast_img,
        );
        let spread = fixed[0].max(fixed[1]).max(fixed[2]) - fixed[0].min(fixed[1]).min(fixed[2]);
        assert!(
            spread <= 6,
            "the cast from ({target}, {tint}) was not neutralised: solved ({k:.0}, {t:.1}) -> {fixed:?}"
        );
    }
    let (k, t) = autoshade::render::solve_wb_from_neutral([0.5, 0.5, 0.5], 5500.0);
    assert!((k - 5500.0).abs() < 300.0 && t.abs() < 2.0, "neutral -> ({k:.0},{t:.1})");
}

#[test]
fn a_stamped_as_shot_anchor_only_moves_kelvin_edits() {
    let grey = DynamicImage::ImageRgb8(RgbImage::from_pixel(1, 1, Rgb([128; 3])));
    let render = |recipe: &EditRecipe| develop_preview(&grey, recipe).to_rgb8().get_pixel(0, 0).0;
    let legacy = render(&EditRecipe { tint: 20.0, ..EditRecipe::default() });
    let stamped = render(&EditRecipe {
        tint: 20.0,
        as_shot_k: Some(4000.0),
        ..EditRecipe::default()
    });
    assert_eq!(legacy, stamped, "a tint-only edit must ignore the anchor");
    let at_as_shot = render(&EditRecipe {
        temperature_k: Some(4000.0),
        as_shot_k: Some(4000.0),
        ..EditRecipe::default()
    });
    assert!(at_as_shot.iter().all(|c| c.abs_diff(128) <= 1), "target == as-shot must not shift: {at_as_shot:?}");
}

#[test]
fn local_noise_reduction_smooths_only_inside_the_mask() {
    let source = DynamicImage::ImageRgb8(RgbImage::from_fn(8, 1, |x, _| {
        let v = if x % 2 == 0 { 120u8 } else { 135 };
        Rgb([v; 3])
    }));
    let recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.5, full_x: 1.0, full_y: 0.5 },
            amount: 1.0,
            noise_reduction: 100.0,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let control = develop_preview(&source, &EditRecipe::default()).to_rgb8();
    let smoothed = develop_preview(&source, &recipe).to_rgb8();
    let spread = |img: &RgbImage, from: u32| {
        let values: Vec<i32> = (from..8).map(|x| i32::from(img.get_pixel(x, 0)[0])).collect();
        values.iter().max().unwrap() - values.iter().min().unwrap()
    };
    assert!(
        spread(&smoothed, 4) < spread(&control, 4),
        "the masked half must smooth: {} against {}",
        spread(&smoothed, 4),
        spread(&control, 4)
    );
    for x in 0..4 {
        assert_eq!(smoothed.get_pixel(x, 0), control.get_pixel(x, 0), "the unmasked half moved at {x}");
    }
}

#[test]
fn a_luminance_range_gates_the_mask_by_pixel_brightness() {
    let source = DynamicImage::ImageRgb8(RgbImage::from_fn(3, 1, |x, _| {
        Rgb([[38u8; 3], [159; 3], [217; 3]][x as usize])
    }));
    let recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.5, full_x: 0.5, full_y: 0.5 },
            range: Some(RangeMask::Luminance { lo_outer: 0.55, lo: 0.7, hi: 1.0, hi_outer: 1.0 }),
            amount: 1.0,
            exposure_ev: -2.0,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let control = develop_preview(&source, &EditRecipe::default()).to_rgb8();
    let out = develop_preview(&source, &recipe).to_rgb8();
    assert_eq!(out.get_pixel(0, 0), control.get_pixel(0, 0), "below the range must be skipped");
    assert!(
        i32::from(out.get_pixel(2, 0)[0]) < i32::from(control.get_pixel(2, 0)[0]) - 20,
        "the bright pixel must darken"
    );
    let mid = i32::from(control.get_pixel(1, 0)[0]) - i32::from(out.get_pixel(1, 0)[0]);
    let bright = i32::from(control.get_pixel(2, 0)[0]) - i32::from(out.get_pixel(2, 0)[0]);
    assert!(mid > 2 && mid < bright, "the ramp midpoint must be partial: {mid} against {bright}");
}

#[test]
fn a_colour_range_selects_chroma_not_brightness() {
    let source = DynamicImage::ImageRgb8(RgbImage::from_fn(3, 1, |x, _| {
        Rgb([[230u8, 120, 40], [40, 120, 230], [128, 128, 128]][x as usize])
    }));
    let recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.5, full_x: 0.5, full_y: 0.5 },
            range: Some(RangeMask::Color { r: 0.9, g: 0.47, b: 0.16, amount: 0.5, px: 0.0, py: 0.0 }),
            amount: 1.0,
            saturation: -100.0,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let control = develop_preview(&source, &EditRecipe::default()).to_rgb8();
    let out = develop_preview(&source, &recipe).to_rgb8();
    let spread = |p: image::Rgb<u8>| i32::from(p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]));
    assert!(spread(*out.get_pixel(0, 0)) < 10, "the keyed orange must desaturate: {:?}", out.get_pixel(0, 0));
    assert_eq!(out.get_pixel(1, 0), control.get_pixel(1, 0), "blue is outside the colour range");
    assert_eq!(out.get_pixel(2, 0), control.get_pixel(2, 0), "a grey has no chroma to match");
}

#[test]
fn a_full_frame_local_white_balance_matches_the_global_stage() {
    let source = DynamicImage::ImageRgb8(RgbImage::from_fn(3, 1, |x, _| {
        Rgb([[179u8, 140, 89], [51, 89, 153], [128, 128, 128]][x as usize])
    }));
    let (temperature, tint) = (60.0f32, -25.0f32);
    let global = develop_preview(
        &source,
        &EditRecipe {
            temperature_k: Some(autoshade::render::local_temp_to_kelvin(temperature)),
            tint,
            ..EditRecipe::default()
        },
    )
    .to_rgb8();
    let local = develop_preview(
        &source,
        &EditRecipe {
            masks: vec![LocalAdjustment {
                mask: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.5, full_x: 0.5, full_y: 0.5 },
                amount: 1.0,
                temperature,
                tint,
                ..LocalAdjustment::default()
            }],
            ..EditRecipe::default()
        },
    )
    .to_rgb8();
    for x in 0..3 {
        let (a, b) = (global.get_pixel(x, 0), local.get_pixel(x, 0));
        for c in 0..3 {
            assert!(
                a[c].abs_diff(b[c]) <= 3,
                "full-frame local WB drifted from the global stage at ({x},{c}): {a:?} vs {b:?}"
            );
        }
    }
}

#[test]
fn the_vignette_gain_is_radial_and_keeps_the_centre() {
    let source = DynamicImage::ImageRgb8(RgbImage::from_pixel(64, 64, Rgb([160; 3])));
    let recipe = EditRecipe { lens_vignette: 60.0, ..EditRecipe::default() };
    let out = develop_preview(&source, &recipe).to_rgb8();
    let centre = out.get_pixel(32, 32)[0];
    let corner = out.get_pixel(0, 0)[0];
    assert!(centre.abs_diff(160) <= 3, "the centre must be untouched: {centre}");
    assert!(corner > centre + 20, "the corner must brighten under a positive vignette: {corner} against {centre}");
    // Radial, not linear: the midpoint radius sits between the two.
    let mid = out.get_pixel(32, 12)[0];
    assert!(corner > mid && mid > centre, "the falloff must be radial: {corner} > {mid} > {centre}");
}

fn export_bytes(tree: &support::TempTree, name: &str, source: &std::path::Path, opts: Option<&autoshade::render::ExportOpts>) -> Vec<u8> {
    let out = tree.path().join(name);
    autoshade::render::render_to_file(source, &EditRecipe::default(), &out, None, opts, autoshade::diag::silent())
        .unwrap();
    std::fs::read(&out).unwrap()
}

#[test]
fn every_export_format_carries_an_srgb_profile() {
    let tree = support::TempTree::new("icc-tagging");
    let source = png(&tree, "src.png", &RgbImage::from_fn(32, 16, |x, y| Rgb([(x * 8) as u8, (y * 16) as u8, 128])));
    for name in ["shot.jpg", "shot.png", "shot.tif"] {
        let out = tree.path().join(name);
        autoshade::render::render_to_file(&source, &EditRecipe::default(), &out, None, None, autoshade::diag::silent())
            .unwrap();
        let bytes = std::fs::read(&out).unwrap();
        let marker: &[u8] = match name.rsplit('.').next().unwrap() {
            "jpg" => b"ICC_PROFILE",
            "png" => b"iCCP",
            _ => b"acsp",
        };
        assert!(
            bytes.windows(marker.len()).any(|w| w == marker),
            "{name} must carry an ICC marker"
        );
        if name.ends_with(".png") {
            let mut decoder = image::codecs::png::PngDecoder::new(std::io::BufReader::new(
                std::fs::File::open(&out).unwrap(),
            ))
            .unwrap();
            let profile = image::ImageDecoder::icc_profile(&mut decoder)
                .unwrap()
                .expect("the PNG must embed a profile");
            assert!(
                String::from_utf8_lossy(&profile).contains("sRGB"),
                "{name}: the embedded profile is not sRGB"
            );
        } else {
            assert!(
                bytes.windows(4).any(|w| w == b"sRGB"),
                "{name}: the embedded profile is not sRGB"
            );
        }
    }
}

#[test]
fn the_gamut_transform_is_colorimetric_not_a_tag_swap() {
    use autoshade::render::ExportColorSpace;
    let grey = DynamicImage::ImageRgb16(image::ImageBuffer::from_pixel(2, 2, Rgb([32896u16, 32896, 32896])));
    let p3 = autoshade::render::convert_export_color_space(grey.clone(), ExportColorSpace::DisplayP3).to_rgb16();
    let p = p3.get_pixel(0, 0);
    assert!(p[0] == p[1] && p[1] == p[2], "P3 grey must stay neutral: {p:?}");
    assert!((i32::from(p[0]) - 32896).abs() <= 4, "P3 shares sRGB's TRC, so the grey keeps its value");
    let adobe = autoshade::render::convert_export_color_space(grey.clone(), ExportColorSpace::AdobeRgb).to_rgb16();
    let a = adobe.get_pixel(0, 0);
    assert!(a[0] == a[1] && a[1] == a[2], "AdobeRGB grey must stay neutral: {a:?}");
    assert!(i32::from(a[0]) < i32::from(p[0]) - 64, "AdobeRGB's gamma encodes grey darker: {a:?} vs {p:?}");

    let red = DynamicImage::ImageRgb16(image::ImageBuffer::from_pixel(1, 1, Rgb([65535u16, 0, 0])));
    let p3r = autoshade::render::convert_export_color_space(red.clone(), ExportColorSpace::DisplayP3).to_rgb16();
    let r = p3r.get_pixel(0, 0);
    assert!(r[0] > 55000 && r[1] > 0 && r[2] > 0 && r[1] < r[0] && r[2] < r[0], "P3: sRGB red lands inside the gamut: {r:?}");
    let adr = autoshade::render::convert_export_color_space(red, ExportColorSpace::AdobeRgb).to_rgb16();
    let q = adr.get_pixel(0, 0);
    assert!(q[0] > 50000 && q[0] < 62000 && q[1] <= 300 && q[2] <= 300, "AdobeRGB: sRGB red stays a rescaled pure red: {q:?}");

    let green = DynamicImage::ImageRgb16(image::ImageBuffer::from_pixel(1, 1, Rgb([0u16, 65535, 0])));
    let blue = DynamicImage::ImageRgb16(image::ImageBuffer::from_pixel(1, 1, Rgb([0u16, 0, 65535])));
    for space in [ExportColorSpace::DisplayP3, ExportColorSpace::AdobeRgb] {
        let g = autoshade::render::convert_export_color_space(green.clone(), space).to_rgb16();
        let p = g.get_pixel(0, 0);
        assert!(p[1] > 50000 && p[0] < p[1] && p[2] < p[1], "{space:?}: green must stay dominant-green: {p:?}");
        let b = autoshade::render::convert_export_color_space(blue.clone(), space).to_rgb16();
        let p = b.get_pixel(0, 0);
        assert!(p[2] > 55000 && p[0] < 1000 && p[1] < 1000, "{space:?}: blue must stay pure: {p:?}");
    }
    let same = autoshade::render::convert_export_color_space(grey, ExportColorSpace::Srgb).to_rgb16();
    assert_eq!(same.get_pixel(1, 1)[0], 32896, "sRGB is the identity");
}

#[test]
fn export_options_control_size_quality_and_output_sharpening() {
    let tree = support::TempTree::new("export-opts");
    let source = png(&tree, "src.png", &RgbImage::from_fn(200, 100, |x, y| Rgb([(x % 256) as u8, (y * 2 % 256) as u8, ((x + y) % 256) as u8])));
    let small = autoshade::render::ExportOpts { long_edge: Some(50), sharpen: 25.0, ..Default::default() };
    let out = tree.path().join("le50.png");
    let (w, h) = autoshade::render::render_to_file(&source, &EditRecipe::default(), &out, None, Some(&small), autoshade::diag::silent()).unwrap();
    assert_eq!((w, h), (50, 25), "long edge 50 fits 200x100 to 50x25");
    assert_eq!(image::image_dimensions(&out).unwrap(), (50, 25), "the saved file matches the report");
    let big = autoshade::render::ExportOpts { long_edge: Some(400), ..Default::default() };
    let (w, h) = autoshade::render::render_to_file(&source, &EditRecipe::default(), &tree.path().join("le400.png"), None, Some(&big), autoshade::diag::silent()).unwrap();
    assert_eq!((w, h), (200, 100), "a long edge past the source must not upscale");

    let q30 = export_bytes(&tree, "q30.jpg", &source, Some(&autoshade::render::ExportOpts { jpeg_quality: 30, ..Default::default() }));
    let q95 = export_bytes(&tree, "q95.jpg", &source, Some(&autoshade::render::ExportOpts { jpeg_quality: 95, ..Default::default() }));
    assert!(q30.len() < q95.len(), "q30 ({} B) must be smaller than q95 ({} B)", q30.len(), q95.len());

    let edge = png(&tree, "edge.png", &RgbImage::from_fn(200, 100, |x, _| Rgb([if x < 100 { 40 } else { 215 }; 3])));
    let energy = |sharpen: f32, name: &str| {
        let opts = autoshade::render::ExportOpts { long_edge: Some(100), sharpen, ..Default::default() };
        let out = tree.path().join(name);
        autoshade::render::render_to_file(&edge, &EditRecipe::default(), &out, None, Some(&opts), autoshade::diag::silent()).unwrap();
        let px = image::open(&out).unwrap().to_rgb8();
        let (w, h) = px.dimensions();
        let mut e = [0u64; 3];
        for y in 0..h {
            for x in 1..w {
                for (c, slot) in e.iter_mut().enumerate() {
                    *slot += (i64::from(px[(x, y)][c]) - i64::from(px[(x - 1, y)][c])).unsigned_abs();
                }
            }
        }
        ((w, h), e)
    };
    let (flat_dims, flat) = energy(0.0, "sharp0.png");
    let (sharp_dims, sharp) = energy(100.0, "sharp100.png");
    assert_eq!(flat_dims, sharp_dims, "only the sharpen knob differs");
    for c in 0..3 {
        assert!(sharp[c] > flat[c], "output sharpening must raise edge energy on channel {c}: {sharp:?} vs {flat:?}");
    }
}

#[test]
fn a_wide_gamut_export_embeds_the_selected_profile() {
    use autoshade::render::{ExportColorSpace, ExportOpts};
    let tree = support::TempTree::new("wide-profile");
    let source = png(&tree, "src.png", &RgbImage::from_fn(32, 16, |x, y| Rgb([(x * 8) as u8, (y * 16) as u8, 128])));
    for space in [ExportColorSpace::DisplayP3, ExportColorSpace::AdobeRgb] {
        for name in ["shot.jpg", "shot.png", "shot.tif"] {
            let out = tree.path().join(format!("{space:?}-{name}"));
            let opts = ExportOpts { color_space: space, ..ExportOpts::default() };
            autoshade::render::render_to_file(&source, &EditRecipe::default(), &out, None, Some(&opts), autoshade::diag::silent())
                .unwrap();
            let bytes = std::fs::read(&out).unwrap();
            let marker: &[u8] = match name.rsplit('.').next().unwrap() {
                "jpg" => b"ICC_PROFILE",
                "png" => b"iCCP",
                _ => b"acsp",
            };
            assert!(bytes.windows(marker.len()).any(|w| w == marker), "{space:?} {name}: no ICC marker");
            if name.ends_with(".png") {
                let mut decoder = image::codecs::png::PngDecoder::new(std::io::BufReader::new(
                    std::fs::File::open(&out).unwrap(),
                ))
                .unwrap();
                let profile = image::ImageDecoder::icc_profile(&mut decoder).unwrap().expect("profile");
                let text = String::from_utf8_lossy(&profile);
                let want = match space {
                    ExportColorSpace::DisplayP3 => "sP3",
                    _ => "ADBE",
                };
                assert!(text.contains(want), "{space:?} {name}: embedded {text:?} is not {want}");
                assert!(!text.contains("sRGB") || space == ExportColorSpace::Srgb, "{space:?}: sRGB leaked");
            }
        }
    }
}

#[test]
fn an_export_at_a_long_edge_is_exactly_a_downscale_of_the_full_render() {
    use autoshade::render::ExportOpts;
    let tree = support::TempTree::new("export-at-size");
    let source = png(
        &tree,
        "src.png",
        &RgbImage::from_fn(800, 600, |x, y| {
            let hash = (x * 7919 + y * 104_729) % 251;
            let wave = (((x as f32 / 37.0).sin() + (y as f32 / 23.0).cos()) * 40.0 + 128.0) as u8;
            Rgb([hash as u8, wave, ((x + y) % 256) as u8])
        }),
    );
    let recipe = EditRecipe { sharpening: 60.0, clarity: 40.0, texture: 50.0, ..EditRecipe::default() };
    let full_out = tree.path().join("full.png");
    autoshade::render::render_to_file(&source, &recipe, &full_out, None, None, autoshade::diag::silent()).unwrap();
    let full = image::open(&full_out).unwrap().to_rgb16();
    for edge in [400u32, 200] {
        let out = tree.path().join(format!("le{edge}.png"));
        let opts = ExportOpts { long_edge: Some(edge), ..ExportOpts::default() };
        autoshade::render::render_to_file(&source, &recipe, &out, None, Some(&opts), autoshade::diag::silent()).unwrap();
        let got = image::open(&out).unwrap().to_rgb16();
        let want = image::imageops::resize(
            &full,
            got.width(),
            got.height(),
            image::imageops::FilterType::Lanczos3,
        );
        let mut worst = 0i32;
        for (a, b) in got.pixels().zip(want.pixels()) {
            for c in 0..3 {
                worst = worst.max((i32::from(a[c]) - i32::from(b[c])).abs());
            }
        }
        assert_eq!((got.width(), got.height()), (edge, edge * 3 / 4), "long edge {edge}");
        assert!(worst <= 2, "long edge {edge}: the export differs from a Lanczos3 downscale by {worst} codes");
    }
}

#[test]
fn the_clarity_radius_scales_with_the_frame_not_with_pixels() {
    let halo = |w: u32, h: u32| -> u32 {
        let source = DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, _| {
            let v = if x < w / 2 { 64u8 } else { 191 };
            Rgb([v; 3])
        }));
        let out = develop_preview(&source, &EditRecipe { clarity: 60.0, ..EditRecipe::default() }).to_rgb8();
        let row = h / 2;
        let plateau = i32::from(out.get_pixel(0, row)[0]);
        (0..w / 2)
            .rev()
            .take_while(|&x| (i32::from(out.get_pixel(x, row)[0]) - plateau).abs() > 1)
            .count() as u32
    };
    let (big, small) = (halo(1600, 1200), halo(800, 600));
    assert!(big > 0 && small > 0, "clarity must produce a halo: {big} / {small}");
    let ratio = f64::from(big) / f64::from(small);
    assert!(
        (ratio - 2.0).abs() < 0.35,
        "clarity's radius must scale with the frame: {big} px at 1600x1200 vs {small} at 800x600 (ratio {ratio:.3})"
    );
    for (short, measured) in [(1200u32, big), (600, small)] {
        let radius = (0.02 * f64::from(short)).round() as u32;
        let reach = 3 * radius;
        assert!(
            measured <= reach && measured * 10 >= reach * 6,
            "a {short} px short edge gives clarity a {radius} px radius, so the halo must land in {}-{reach} px, measured {measured}",
            reach * 6 / 10
        );
    }
}

fn linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn encode(v: f32) -> f32 {
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

fn hazy(width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, y| {
        let l = x as f32 / (width - 1) as f32;
        let p = match y * 4 / height {
            0 => [l, l, l],
            1 => [l, l * 0.6, l * 0.2],
            2 => [l * 0.2, l * 0.7, l],
            _ => [l * 0.3, l, l * 0.4],
        };
        let q = p.map(|c| encode(linear(c) * 0.55 + 0.90 * 0.45));
        Rgb(q.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
    })
}

fn render_with(source: &RgbImage, recipe: &EditRecipe) -> RgbImage {
    develop_preview(&DynamicImage::ImageRgb8(source.clone()), recipe).to_rgb8()
}

#[test]
fn dehaze_zero_is_an_exact_identity() {
    let source = hazy(64, 32);
    let control = render_with(&source, &EditRecipe::default());
    let zero = render_with(&source, &EditRecipe { dehaze: 0.0, ..EditRecipe::default() });
    assert_eq!(zero.as_raw(), control.as_raw(), "dehaze 0 must be a no-op");
}

#[test]
fn dehaze_protects_a_bright_sky_pixel() {
    let mut source = hazy(64, 32);
    let sky = Rgb([204u8, 217, 235]);
    source.put_pixel(32, 0, sky);
    let out = render_with(&source, &EditRecipe { dehaze: 75.0, ..EditRecipe::default() });
    let p = out.get_pixel(32, 0).0;
    assert!(p[2] > p[1] && p[1] > p[0], "the sky channel order flipped: {p:?}");
    assert!(p[2] < 254, "the sky blew out: {p:?}");
    let moved = (0..3).map(|c| i32::from(p[c]).abs_diff(i32::from(sky.0[c]))).max().unwrap();
    assert!(moved < 38, "the near-airlight pixel moved {moved} codes: {p:?}");
}

#[test]
fn negative_dehaze_adds_a_veil_without_clipping() {
    let ramp = RgbImage::from_fn(64, 1, |x, _| {
        let v = (x as f32 / 63.0 * 178.0).round() as u8;
        Rgb([v; 3])
    });
    let out = render_with(&ramp, &EditRecipe { dehaze: -50.0, ..EditRecipe::default() });
    assert!(out.get_pixel(0, 0)[0] > 12, "the black point must lift: {}", out.get_pixel(0, 0)[0]);
    for x in 1..64 {
        assert!(
            out.get_pixel(x, 0)[0] >= out.get_pixel(x - 1, 0)[0],
            "the veiled ramp must stay monotone at {x}"
        );
    }
    assert!(
        i32::from(out.get_pixel(63, 0)[0]) > i32::from(out.get_pixel(0, 0)[0]) + 40,
        "the veiled ramp must keep its span: {} -> {}",
        out.get_pixel(0, 0)[0],
        out.get_pixel(63, 0)[0]
    );
    for (_, _, p) in out.enumerate_pixels() {
        assert!(p[0] > 0 && p[0] < 255, "the veil must not clip: {p:?}");
    }
    // A colour frame loses chroma under the veil.
    let colour = hazy(64, 32);
    let spread = |img: &RgbImage| {
        img.pixels().map(|p| f32::from(p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]))).sum::<f32>()
            / (img.width() * img.height()) as f32
    };
    let veiled = render_with(&colour, &EditRecipe { dehaze: -50.0, ..EditRecipe::default() });
    let plain = render_with(&colour, &EditRecipe::default());
    assert!(spread(&veiled) < spread(&plain), "a veil must desaturate: {} vs {}", spread(&veiled), spread(&plain));
}

#[test]
fn dehaze_is_gentle_on_an_already_clean_frame() {
    let source = RgbImage::from_fn(64, 4, |x, y| {
        let l = x as f32 / 63.0;
        let p = if y == 0 { [l, l, l] } else { [l, l * 0.5, l * 0.15] };
        Rgb(p.map(|v| (v * 255.0).round() as u8))
    });
    let plain = render_with(&source, &EditRecipe::default());
    let out = render_with(&source, &EditRecipe { dehaze: 50.0, ..EditRecipe::default() });
    let probe = (32u32, 1u32);
    let moved = (0..3)
        .map(|c| i32::from(out.get_pixel(probe.0, probe.1)[c]).abs_diff(i32::from(plain.get_pixel(probe.0, probe.1)[c])))
        .max()
        .unwrap();
    assert!(moved < 13, "a clean saturated midtone moved {moved} codes");
}

#[test]
fn the_dehaze_airlight_does_not_phase_lock_to_a_pattern() {
    let (w, h) = (1024u32, 512u32);
    const W: usize = 1024;
    fn stripes(phase: usize, i: usize) -> bool {
        (i % W + phase).is_multiple_of(2)
    }
    fn checker(phase: usize, i: usize) -> bool {
        (i % W + i / W + phase).is_multiple_of(2)
    }
    for (name, pattern) in [
        ("columns", stripes as fn(usize, usize) -> bool),
        ("checkerboard", checker as fn(usize, usize) -> bool),
    ] {
        let frame = |phase: usize| {
            RgbImage::from_fn(w, h, |x, y| {
                let i = y as usize * w as usize + x as usize;
                let v = if pattern(phase, i) { 13u8 } else { 217 };
                Rgb([v; 3])
            })
        };
        let a = render_with(&frame(0), &EditRecipe { dehaze: 50.0, ..EditRecipe::default() });
        let b = render_with(&frame(1), &EditRecipe { dehaze: 50.0, ..EditRecipe::default() });
        // One-pixel-shifted copies: the same input value must map the same way.
        let (pa, pb) = (a.get_pixel(1, 0)[0], b.get_pixel(0, 0)[0]);
        assert!(pa.abs_diff(pb) <= 2, "{name}: the airlight phase-locked to the pattern: {pa} vs {pb}");
    }
}

fn detail_frame(w: u32, h: u32) -> RgbImage {
    RgbImage::from_fn(w, h, |x, y| {
        let hash = ((x * 7919 + y * 104_729) % 97) as f32 / 97.0;
        let wave = ((x as f32 / 7.0).sin() * (y as f32 / 5.0).cos() + 1.0) * 0.5;
        let ramp = x as f32 / (w - 1) as f32;
        let v = (0.15 + 0.55 * ramp + 0.15 * wave + 0.10 * hash).clamp(0.0, 1.0);
        let c = (v * 255.0).round() as u8;
        Rgb([c, (c as f32 * 0.85) as u8, (c as f32 * 0.7) as u8])
    })
}

fn full_coverage_mask() -> LocalAdjustment {
    LocalAdjustment {
        mask: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.5, full_x: 0.5, full_y: 0.5 },
        amount: 1.0,
        ..LocalAdjustment::default()
    }
}

#[test]
fn a_full_coverage_mask_equals_the_global_clarity() {
    let source = detail_frame(96, 96);
    let global = render_with(&source, &EditRecipe { clarity: 50.0, ..EditRecipe::default() });
    let local = render_with(
        &source,
        &EditRecipe {
            masks: vec![LocalAdjustment { clarity: 50.0, ..full_coverage_mask() }],
            ..EditRecipe::default()
        },
    );
    let plain = render_with(&source, &EditRecipe::default());
    assert_ne!(global.as_raw(), plain.as_raw(), "global clarity must move the frame");
    assert_eq!(local.as_raw(), global.as_raw(), "a full-coverage mask must equal the global clarity");
}

#[test]
fn a_full_coverage_mask_equals_the_global_texture() {
    let source = detail_frame(96, 96);
    let global = render_with(&source, &EditRecipe { texture: 50.0, ..EditRecipe::default() });
    let local = render_with(
        &source,
        &EditRecipe {
            masks: vec![LocalAdjustment { texture: 50.0, ..full_coverage_mask() }],
            ..EditRecipe::default()
        },
    );
    let plain = render_with(&source, &EditRecipe::default());
    assert_ne!(global.as_raw(), plain.as_raw(), "global texture must move the frame");
    assert_eq!(local.as_raw(), global.as_raw(), "a full-coverage mask must equal the global texture");
}

#[test]
fn a_full_coverage_mask_equals_the_global_negative_texture() {
    // Fine stripes: texture −100 removes a band the smooth detail frame does
    // not carry at 8 bits.
    let source = RgbImage::from_fn(256, 256, |x, y| {
        let v = if (x / 2 + y / 2).is_multiple_of(2) { 70u8 } else { 180 };
        Rgb([v, v, v])
    });
    let global = render_with(&source, &EditRecipe { texture: -100.0, ..EditRecipe::default() });
    let local = render_with(
        &source,
        &EditRecipe {
            masks: vec![LocalAdjustment { texture: -100.0, ..full_coverage_mask() }],
            ..EditRecipe::default()
        },
    );
    let plain = render_with(&source, &EditRecipe::default());
    assert_ne!(global.as_raw(), plain.as_raw(), "global texture -100 must move the frame");
    assert_eq!(local.as_raw(), global.as_raw(), "a full-coverage mask must equal the global negative texture");
}

#[test]
fn positive_contrast_pins_the_ends_and_steepens_the_midtones() {
    let ramp = DynamicImage::ImageRgb8(RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3])));
    let out = develop_preview(&ramp, &EditRecipe { contrast: 80.0, ..EditRecipe::default() }).to_rgb8();
    let at = |x: u32| i32::from(out.get_pixel(x, 0)[0]);
    assert!(at(0) < 3, "the black end must stay pinned: {}", at(0));
    assert!(at(255) > 252, "the white end must stay pinned: {}", at(255));
    assert!(at(64) < 64 - 4, "the shadow quarter must darken: {}", at(64));
    assert!(at(191) > 191 + 4, "the highlight quarter must brighten: {}", at(191));
    for x in 1..256 {
        assert!(at(x) >= at(x - 1), "the contrast curve must stay monotone at {x}");
    }
}

#[test]
fn each_region_slider_owns_its_own_tonal_zone() {
    let ramp = DynamicImage::ImageRgb8(RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3])));
    let render = |recipe: &EditRecipe| develop_preview(&ramp, recipe).to_rgb8();
    let base = render(&EditRecipe::default());
    let delta = |recipe: &EditRecipe, x: u32| {
        let out = render(recipe);
        i32::from(out.get_pixel(x, 0)[0]) - i32::from(base.get_pixel(x, 0)[0])
    };
    let highs = EditRecipe { highlights: 30.0, ..EditRecipe::default() };
    let shadows = EditRecipe { shadows: 30.0, ..EditRecipe::default() };
    let whites = EditRecipe { whites: 30.0, ..EditRecipe::default() };
    let blacks = EditRecipe { blacks: 30.0, ..EditRecipe::default() };
    assert!(delta(&highs, 128).abs() <= 3, "highlights must not touch the midtone: {}", delta(&highs, 128));
    assert!(delta(&shadows, 128).abs() <= 3, "shadows must not touch the midtone: {}", delta(&shadows, 128));
    assert!(delta(&highs, 191) > 5, "highlights lift the upper tones: {}", delta(&highs, 191));
    assert!(delta(&whites, 235) > 5, "whites lift the white point: {}", delta(&whites, 235));
    assert!(delta(&shadows, 64) > 5, "shadows lift the lower tones: {}", delta(&shadows, 64));
    assert!(delta(&blacks, 20) > 5, "blacks lift the black point: {}", delta(&blacks, 20));
    assert!(
        delta(&highs, 191) > delta(&highs, 248),
        "highlights concentrate below the white point: {} vs {}",
        delta(&highs, 191),
        delta(&highs, 248)
    );
    assert!(
        delta(&whites, 242) > delta(&whites, 179),
        "whites concentrate at the white point: {} vs {}",
        delta(&whites, 242),
        delta(&whites, 179)
    );
}

fn step_edge(width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, _| {
        let v = if x < width / 2 { 89u8 } else { 166 };
        Rgb([v; 3])
    })
}

fn halo_width(source: &RgbImage, recipe: &EditRecipe) -> u32 {
    let out = render_with(source, recipe);
    let plain = render_with(source, &EditRecipe::default());
    let row = source.height() / 2;
    (0..source.width())
        .filter(|&x| out.get_pixel(x, row)[0].abs_diff(plain.get_pixel(x, row)[0]) > 0)
        .map(|x| x.abs_diff(source.width() / 2))
        .max()
        .unwrap_or(0)
}

#[test]
fn the_texture_halo_is_far_narrower_than_the_clarity_halo() {
    let source = step_edge(128, 64);
    let clarity = halo_width(&source, &EditRecipe { clarity: 60.0, ..EditRecipe::default() });
    let texture = halo_width(&source, &EditRecipe { texture: 60.0, ..EditRecipe::default() });
    assert!(texture >= 2, "texture must actually reach the edge: {texture}");
    assert!(texture * 2 < clarity, "texture halo {texture}px must be far narrower than clarity's {clarity}px");
}

#[test]
fn the_masked_texture_halo_is_far_narrower_than_the_masked_clarity_halo() {
    let source = step_edge(128, 64);
    let masked = |clarity: f32, texture: f32| EditRecipe {
        masks: vec![LocalAdjustment { clarity, texture, ..full_coverage_mask() }],
        ..EditRecipe::default()
    };
    let clarity = halo_width(&source, &masked(60.0, 0.0));
    let texture = halo_width(&source, &masked(0.0, 60.0));
    assert!(texture >= 2, "texture must actually reach the edge: {texture}");
    assert!(texture * 2 < clarity, "masked texture halo {texture}px must be far narrower than clarity's {clarity}px");
}

#[test]
fn the_preview_runs_the_same_white_balance_stage_as_the_export() {
    let tree = support::TempTree::new("preview-wb");
    let source = png(&tree, "src.png", &RgbImage::from_pixel(8, 8, Rgb([128; 3])));
    for recipe in [
        EditRecipe { temperature_k: Some(8000.0), ..EditRecipe::default() },
        EditRecipe { tint: 60.0, ..EditRecipe::default() },
    ] {
        let out = tree.path().join("out.png");
        autoshade::render::render_to_file(&source, &recipe, &out, None, None, autoshade::diag::silent()).unwrap();
        let exported = image::open(&out).unwrap().to_rgb8();
        let preview = autoshade::render::develop_preview(
            &DynamicImage::ImageRgb8(image::open(&source).unwrap().to_rgb8()),
            &recipe,
        )
        .to_rgb8();
        assert_eq!(preview.as_raw(), exported.as_raw(), "the preview must be the export's stage");
        if recipe.temperature_k.is_some() {
            let p = preview.get_pixel(0, 0);
            assert!(p[0] > p[2] + 5, "a warm target must warm the preview: {p:?}");
        } else {
            let p = preview.get_pixel(0, 0);
            assert!(p[1] < 126, "a positive tint must cut green: {p:?}");
        }
    }
}

#[test]
fn a_blue_luminance_push_leaves_near_white_foam_bright() {
    let white = render_one(&EditRecipe::default(), [255, 255, 255]);
    assert!(white.iter().all(|c| *c >= 252), "a neutral recipe must keep white: {white:?}");
    let foam = [224u8, 237, 255];
    let vivid = [51u8, 115, 217];
    let mut blue = autoshade::recipe::Hsl::default();
    blue.luminance[5] = -60.0;
    let recipe = EditRecipe { hsl: blue, ..EditRecipe::default() };
    let foam_out = render_one(&recipe, foam);
    let vivid_out = render_one(&recipe, vivid);
    let luma = |p: [u8; 3]| 0.299 * f64::from(p[0]) + 0.587 * f64::from(p[1]) + 0.114 * f64::from(p[2]);
    assert!(
        luma(foam_out) > 0.80 * 255.0,
        "near-white foam must stay bright: {foam_out:?} luma {:.0}",
        luma(foam_out)
    );
    assert!(
        luma(vivid_out) < 0.90 * luma(vivid),
        "a vivid blue must still darken: {vivid_out:?} vs {vivid:?}"
    );
}

#[test]
fn the_texture_radius_tracks_the_frames_short_edge() {
    let halo = |w: u32, h: u32| -> u32 {
        let source = step_edge(w, h);
        halo_width(&source, &EditRecipe { texture: -60.0, ..EditRecipe::default() })
    };
    // Both frames stay off the 2 px floor: 0.5 % of 2400 and of 1200.
    let (big, small) = (halo(3200, 2400), halo(1600, 1200));
    assert!(big > 0 && small > 0, "texture must reach the edge: {big} / {small}");
    let ratio = f64::from(big) / f64::from(small);
    assert!(
        (ratio - 2.0).abs() < 0.6,
        "the texture radius must scale with the frame: {big} px at 3200x2400 vs {small} at 1600x1200 (ratio {ratio:.3})"
    );
}

fn stripe_contrast(img: &RgbImage) -> f32 {
    let row = img.height() / 2;
    let values: Vec<i32> = (0..img.width()).map(|x| i32::from(img.get_pixel(x, row)[1])).collect();
    let (lo, hi) = (values.iter().min().unwrap(), values.iter().max().unwrap());
    (hi - lo) as f32
}

fn stripes(width: u32, height: u32, period: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, _| {
        let v = if (x / (period / 2).max(1)).is_multiple_of(2) { 90u8 } else { 165 };
        Rgb([v; 3])
    })
}

#[test]
fn negative_texture_is_a_monotone_high_shelf() {
    let (w, h) = (1024u32, 1024u32);
    let mut curve = Vec::new();
    for period in [256u32, 128, 64, 32, 16, 8, 6] {
        let source = stripes(w, h, period);
        let before = stripe_contrast(&source);
        let after = stripe_contrast(&render_with(&source, &EditRecipe { texture: -100.0, ..EditRecipe::default() }));
        curve.push((period, after / before));
    }
    // A high shelf: the transfer never rises as the pattern gets finer.
    for pair in curve.windows(2) {
        let (coarse, a) = pair[0];
        let (fine, b) = pair[1];
        assert!(
            b <= a + 0.02,
            "a high shelf never turns back up: {coarse} px keeps {a:.3} but {fine} px keeps {b:.3}"
        );
    }
    // The finest pattern loses the most; the coarsest is nearly untouched.
    let (_, finest) = *curve.last().unwrap();
    let (_, coarsest) = curve[0];
    assert!(
        (0.5..0.90).contains(&finest),
        "the finest pattern must lose visible contrast WITHOUT being erased (a plain blur takes it to ~0), kept {finest:.3}"
    );
    assert!(coarsest > 0.98, "a 256 px pattern must survive at -100, kept {coarsest:.3}");
}

#[test]
fn lens_distortion_fills_the_frame_and_moves_content_radially() {
    use autoshade::render::apply_lens_distortion;
    let img = DynamicImage::ImageRgb8(RgbImage::from_pixel(121, 81, Rgb([9, 200, 30])));
    assert_eq!(
        apply_lens_distortion(&img, 0.0).to_rgb8().as_raw(),
        img.to_rgb8().as_raw(),
        "distortion 0 must be the identity"
    );
    let out = apply_lens_distortion(&img, 70.0);
    assert_eq!((out.width(), out.height()), (121, 81), "the frame size never changes");

    let white = DynamicImage::ImageRgb8(RgbImage::from_pixel(121, 81, Rgb([255; 3])));
    for amount in [100.0f32, -100.0, 55.0, -55.0] {
        let r = apply_lens_distortion(&white, amount).to_rgb16();
        let min = r.pixels().flat_map(|p| p.0).min().unwrap();
        assert!(min >= 65000, "unfilled pixels at amount {amount}: min {min}");
    }

    let mut centre = RgbImage::from_pixel(121, 81, Rgb([0; 3]));
    centre.put_pixel(60, 40, Rgb([255; 3]));
    for amount in [100.0f32, -100.0] {
        let m = apply_lens_distortion(&DynamicImage::ImageRgb8(centre.clone()), amount).to_rgb16();
        assert!(m.get_pixel(60, 40)[0] > 30000, "the centre must be a fixed point at {amount}");
    }

    // A +100 barrel fix pushes content outward: a dot at x=30 (centre x=60)
    // must land further left.
    let mut dot = RgbImage::from_pixel(121, 81, Rgb([0; 3]));
    for y in 39..=41 {
        for x in 29..=31 {
            dot.put_pixel(x, y, Rgb([255; 3]));
        }
    }
    let bright_at = |amount: f32| {
        let moved = apply_lens_distortion(&DynamicImage::ImageRgb8(dot.clone()), amount).to_rgb16();
        let x = (0..121u32).max_by_key(|&x| moved.get_pixel(x, 40)[0]).unwrap();
        (x, moved.get_pixel(x, 40)[0])
    };
    let (outward, lit) = bright_at(100.0);
    let (inward, _) = bright_at(-100.0);
    assert!(lit > 30000, "the dot must stay visible");
    assert!(outward < 30, "a barrel fix must move the dot off its stored x, got {outward}");
    // The two signs really do map differently, even though both land left of
    // the dot's stored x at this radius.
    assert_ne!(outward, inward, "the sign must change the mapping");
}

#[test]
fn a_mask_stays_on_the_photograph_under_lens_geometry() {
    // A bright marker well outside the mask: whatever the distortion does to
    // the picture, the darkened region must move by the same displacement.
    let mut source = RgbImage::from_pixel(480, 320, Rgb([128; 3]));
    for y in 157..=163 {
        for x in 297..=303 {
            source.put_pixel(x, y, Rgb([250; 3]));
        }
    }
    let mask = LocalAdjustment {
        mask: MaskGeometry::Radial {
            top: 0.30,
            left: 0.05,
            bottom: 0.70,
            right: 0.28,
            feather: 0.0,
            roundness: 0.0,
            flipped: false,
            angle: 0.0,
            midpoint: 50.0,
            mask_version: 0,
        },
        exposure_ev: -4.0,
        ..LocalAdjustment::default()
    };
    let profile = autoshade::recipe::LensProfile {
        distortion: (0..16).map(|i| 1.0 - 0.12 * (i as f32 / 15.0).powi(2)).collect(),
        distortion_on: true,
        ..autoshade::recipe::LensProfile::default()
    };
    let centroid = |img: &RgbImage, bright: bool| -> (f64, f64) {
        let (mut sx, mut sy, mut n) = (0.0f64, 0.0f64, 0.0f64);
        for (x, y, p) in img.enumerate_pixels() {
            let v = f64::from(p[1]);
            let w = if bright { (v - 150.0).max(0.0) } else { (100.0 - v).max(0.0) };
            sx += f64::from(x) * w;
            sy += f64::from(y) * w;
            n += w;
        }
        (sx / n, sy / n)
    };
    let tree = support::TempTree::new("mask-rides-geometry");
    let path = png(&tree, "src.png", &source);
    let export = |name: &str, recipe: &EditRecipe| {
        let out = tree.path().join(name);
        autoshade::render::render_to_file(&path, recipe, &out, None, None, autoshade::diag::silent()).unwrap();
        image::open(&out).unwrap().to_rgb8()
    };
    let off = export("off.png", &EditRecipe { masks: vec![mask.clone()], ..EditRecipe::default() });
    let on = export("on.png", &EditRecipe { masks: vec![mask], lens_profile: profile, ..EditRecipe::default() });
    let (marker_off, dark_off) = (centroid(&off, true), centroid(&off, false));
    let (marker_on, dark_on) = (centroid(&on, true), centroid(&on, false));
    let moved = (marker_on.0 - marker_off.0, marker_on.1 - marker_off.1);
    let mask_moved = (dark_on.0 - dark_off.0, dark_on.1 - dark_off.1);
    assert!(moved.0.abs() > 1.0, "premise: the geometry moves the picture ({moved:?})");
    assert!(
        (mask_moved.0 - moved.0).abs() < 3.0 && (mask_moved.1 - moved.1).abs() < 3.0,
        "the mask must ride the photograph: picture moved {moved:?}, mask moved {mask_moved:?}"
    );
}

#[test]
fn the_coverage_overlay_matches_what_the_render_applies_under_geometry() {
    use autoshade::render::{MaskFrame, apply_lens_geometry};
    let (w, h) = (480u32, 320u32);
    let base = DynamicImage::ImageRgb8(RgbImage::from_pixel(w, h, Rgb([255; 3])));
    let profile = autoshade::recipe::LensProfile {
        distortion: (0..16).map(|i| 1.0 - 0.25 * (i as f32 / 15.0).powi(2)).collect(),
        distortion_on: true,
        ..autoshade::recipe::LensProfile::default()
    };
    let adjustment = LocalAdjustment {
        mask: MaskGeometry::Radial {
            top: 0.42,
            left: 0.12,
            bottom: 0.58,
            right: 0.28,
            feather: 0.0,
            roundness: 0.0,
            flipped: false,
            angle: 0.0,
            midpoint: 50.0,
            mask_version: 0,
        },
        exposure_ev: -4.0,
        ..LocalAdjustment::default()
    };
    let frame = MaskFrame::downstream(&profile, 0.0);
    assert!(frame.warps(), "premise: this fixture's geometry is active");
    let cov = DynamicImage::ImageLuma8(autoshade::render::mask_coverage(&adjustment, &base, frame));
    let cov = apply_lens_geometry(&cov, &profile, 0.0).to_luma8();
    let recipe = EditRecipe {
        masks: vec![adjustment],
        lens_profile: profile.clone(),
        ..EditRecipe::default()
    };
    let rendered = apply_lens_geometry(&develop_preview(&base, &recipe), &profile, 0.0).to_rgb8();
    let (mut claimed, mut agreed, mut clear, mut clean) = (0u32, 0u32, 0u32, 0u32);
    for (x, y, p) in cov.enumerate_pixels() {
        let lit = rendered.get_pixel(x, y).0[1];
        if p.0[0] > 200 {
            claimed += 1;
            if lit < 160 {
                agreed += 1;
            }
        } else if p.0[0] < 20 {
            clear += 1;
            if lit > 200 {
                clean += 1;
            }
        }
    }
    assert!(claimed > 200 && clear > 200, "premise: {claimed} covered / {clear} clear px");
    assert!(agreed * 100 >= claimed * 97, "the overlay claims coverage the render does not apply: {agreed}/{claimed}");
    assert!(clean * 100 >= clear * 97, "the render applies an effect the overlay does not show: {clean}/{clear}");
}

#[test]
fn the_profile_vignetting_strength_scales_the_corner_lift() {
    let profile = autoshade::recipe::LensProfile {
        vignette: (0..16).map(|i| 1.0 + 0.42 * (i as f32 / 15.0).powi(2)).collect(),
        distortion: (0..16).map(|i| 1.0008 - 0.053 * (i as f32 / 15.0).powi(2)).collect(),
        vignette_on: true,
        distortion_on: true,
        ..autoshade::recipe::LensProfile::default()
    };
    let tree = support::TempTree::new("profile-strength");
    let source = png(&tree, "src.png", &RgbImage::from_pixel(120, 80, Rgb([100; 3])));
    let corner = |vig: f32| -> u8 {
        let recipe = EditRecipe {
            lens_profile: profile.clone(),
            lens_profile_vignetting_scale: vig,
            lens_profile_distortion_scale: 100.0,
            ..EditRecipe::default()
        };
        let out = tree.path().join(format!("v{vig}.png"));
        autoshade::render::render_to_file(&source, &recipe, &out, None, None, autoshade::diag::silent()).unwrap();
        image::open(&out).unwrap().to_rgb8().get_pixel(0, 0)[0]
    };
    let (full, half, none, double) = (corner(100.0), corner(50.0), corner(0.0), corner(200.0));
    assert_eq!(none, 100, "0 is exactly no profile vignetting: the corner is untouched");
    assert!(half > none && full > half && double > full, "the strength must scale the lift: {none} {half} {full} {double}");
}

fn probe_radial(cx: f32, cy: f32, r: f32) -> LocalAdjustment {
    LocalAdjustment {
        mask: MaskGeometry::Radial {
            top: cy - r,
            left: cx - r,
            bottom: cy + r,
            right: cx + r,
            feather: 0.0,
            roundness: 0.0,
            flipped: false,
            angle: 0.0,
            midpoint: 50.0,
            mask_version: 0,
        },
        exposure_ev: -4.0,
        ..LocalAdjustment::default()
    }
}

fn barrel_profile() -> autoshade::recipe::LensProfile {
    autoshade::recipe::LensProfile {
        distortion: (0..16).map(|i| 1.0 - 0.12 * (i as f32 / 15.0).powi(2)).collect(),
        distortion_on: true,
        ..autoshade::recipe::LensProfile::default()
    }
}

#[test]
fn an_inactive_geometry_profile_leaves_the_mask_chain_untouched() {
    use autoshade::render::MaskFrame;
    let masks = vec![probe_radial(0.24, 0.5, 0.1)];
    let none = EditRecipe { masks: masks.clone(), ..EditRecipe::default() };
    let toggled_off = EditRecipe {
        lens_profile: autoshade::recipe::LensProfile { distortion_on: false, ..barrel_profile() },
        ..none.clone()
    };
    let reference = render_with(&RgbImage::from_pixel(240, 160, Rgb([128; 3])), &none);
    let a = render_with(&RgbImage::from_pixel(240, 160, Rgb([128; 3])), &toggled_off);
    assert_eq!(a.as_raw(), reference.as_raw(), "a toggled-off profile moved a mask");

    // A profile that IS active by the gate but whose map is the identity must
    // still leave the picture alone.
    let flat = EditRecipe {
        lens_profile: autoshade::recipe::LensProfile {
            distortion: vec![1.0; 16],
            distortion_on: true,
            ..autoshade::recipe::LensProfile::default()
        },
        ..none.clone()
    };
    assert!(
        MaskFrame::downstream(&flat.lens_profile, 0.0).warps(),
        "premise: a flat profile is still active by the gate"
    );
    let d = render_with(&RgbImage::from_pixel(240, 160, Rgb([128; 3])), &flat);
    assert_eq!(d.as_raw(), reference.as_raw(), "a distortion-free profile moved a mask");

    let inert = autoshade::recipe::LensProfile::default();
    assert!(!MaskFrame::downstream(&inert, 0.0).warps(), "an absent profile must not warp");
    assert!(!MaskFrame::downstream(&toggled_off.lens_profile, 0.0).warps(), "a toggled-off profile must not warp");
    assert!(MaskFrame::downstream(&barrel_profile(), 0.0).warps(), "profile knots warp");
    assert!(MaskFrame::downstream(&inert, 25.0).warps(), "the manual amount alone warps");
    let manual = EditRecipe { lens_distortion: 25.0, ..EditRecipe::default() };
    let warped = render_with(&RgbImage::from_pixel(240, 160, Rgb([128; 3])), &manual);
    assert_eq!((warped.width(), warped.height()), (240, 160), "the manual amount keeps the frame");
}

#[test]
fn a_brush_is_not_frame_adapted_but_a_radial_is() {
    use autoshade::render::MaskFrame;
    let reference = DynamicImage::ImageRgb8(RgbImage::from_pixel(480, 320, Rgb([128; 3])));
    let profile = barrel_profile();
    let frame = MaskFrame::downstream(&profile, 0.0);
    assert!(frame.warps(), "premise: this profile is active");
    let brush = LocalAdjustment {
        mask: MaskGeometry::Brush {
            name: "Brush 1".into(),
            blend_mode: 0,
            value: 1.0,
            inverted: false,
            strokes: vec![autoshade::recipe::BrushStroke {
                value: 1.0,
                radius: 0.05,
                flow: 1.0,
                center_weight: 1.0,
                dabs: "d 0.2 0.5".into(),
                ..autoshade::recipe::BrushStroke::default()
            }],
        },
        ..LocalAdjustment::default()
    };
    let plain = autoshade::render::mask_coverage(&brush, &reference, MaskFrame::AsRendered);
    let warped = autoshade::render::mask_coverage(&brush, &reference, frame);
    assert_eq!(plain.as_raw(), warped.as_raw(), "a brush must not be frame-adapted");

    let radial = probe_radial(0.24, 0.5, 0.1);
    let plain = autoshade::render::mask_coverage(&radial, &reference, MaskFrame::AsRendered);
    let warped = autoshade::render::mask_coverage(&radial, &reference, frame);
    assert_ne!(plain.as_raw(), warped.as_raw(), "a radial must be asked at the adapted point");
}

#[test]
fn a_centred_radial_reaches_camera_raws_edge_under_lens_geometry() {
    use autoshade::render::apply_lens_geometry;
    const CAMERA_RAW_EDGE: f64 = 1.0052;
    let (w, h) = (1200u32, 800u32);
    let base = DynamicImage::ImageRgb8(RgbImage::from_pixel(w, h, Rgb([128; 3])));
    let profile = autoshade::recipe::LensProfile {
        distortion: (0..16).map(|i| 1.0 + 0.10 * (i as f32 / 15.0).powi(2)).collect(),
        distortion_on: true,
        ..autoshade::recipe::LensProfile::default()
    };
    let r = 0.3f32;
    let recipe = EditRecipe {
        masks: vec![probe_radial(0.5, 0.5, r)],
        lens_profile: profile.clone(),
        ..EditRecipe::default()
    };
    let wired = apply_lens_geometry(&develop_preview(&base, &recipe), &profile, 0.0).to_rgb8();
    let run = (0..w).filter(|&x| wired.get_pixel(x, h / 2)[1] < 90).count() as f64;
    let edge = run / (2.0 * f64::from(r * w as f32));
    let quantum = 1.0 / (2.0 * f64::from(r * w as f32));
    assert!(
        (edge - CAMERA_RAW_EDGE).abs() < 0.005 + quantum,
        "the radial must end where Camera Raw's does: edge {edge:.4} against {CAMERA_RAW_EDGE}"
    );
}

#[test]
fn the_mask_warp_point_map_round_trips() {
    use autoshade::render::{lr_mask_unwarp_norm, lr_mask_warp_norm};
    let dims = (9504.0f32, 6336.0f32);
    let profile = autoshade::recipe::LensProfile {
        mask_warp: (0..16).map(|i| 1.0 - 0.05 * (i as f32 / 15.0).powi(2)).collect(),
        mask_warp_src: autoshade::recipe::MaskWarpSource::Lcp,
        ..autoshade::recipe::LensProfile::default()
    };
    let mut moved = 0.0f32;
    for i in 0..=10 {
        for j in 0..=10 {
            let (nx, ny) = (i as f32 / 10.0, j as f32 / 10.0);
            let (wx, wy) = lr_mask_warp_norm(nx, ny, dims, &profile);
            let (bx, by) = lr_mask_unwarp_norm(wx, wy, dims, &profile);
            assert!((bx - nx).abs() < 1e-4 && (by - ny).abs() < 1e-4, "({nx},{ny}) -> ({bx},{by})");
            moved = moved.max(((wx - nx) * dims.0).abs());
        }
    }
    assert!(moved > 50.0, "the map moved at most {moved:.1} px — it is not a warp");
    assert_eq!(lr_mask_warp_norm(0.5, 0.5, dims, &profile), (0.5, 0.5), "the centre is a fixed point");
}

#[test]
fn an_absent_profile_leaves_the_mask_warp_point_map_at_identity() {
    use autoshade::render::{lr_mask_unwarp_norm, lr_mask_warp_norm};
    let dims = (9504.0f32, 6336.0f32);
    let absent = autoshade::recipe::LensProfile::default();
    assert_eq!(absent.mask_warp_src, autoshade::recipe::MaskWarpSource::Absent);
    for i in 0..=7 {
        for j in 0..=7 {
            let (nx, ny) = (i as f32 / 7.0, j as f32 / 7.0);
            assert_eq!(lr_mask_warp_norm(nx, ny, dims, &absent), (nx, ny));
            assert_eq!(lr_mask_unwarp_norm(nx, ny, dims, &absent), (nx, ny));
        }
    }
    // A source that is not SOLVED cannot keep knots: the clamp drops them, so
    // a hand-edited recipe cannot claim "fisheye refused" and still warp.
    let mut refused = autoshade::recipe::LensProfile {
        mask_warp_src: autoshade::recipe::MaskWarpSource::FisheyeRefused,
        mask_warp: vec![1.02; 16],
        ..autoshade::recipe::LensProfile::default()
    };
    refused.clamp();
    assert!(refused.mask_warp.is_empty(), "an unsolved source kept knots it has no claim to");
    assert_eq!(lr_mask_warp_norm(0.3, 0.7, dims, &refused), (0.3, 0.7));
    assert!(autoshade::render::mask_warp_from_camera_knots(&[], dims, 16).is_empty(), "no data is not a warp of 1.0");
}

#[test]
fn the_view_and_original_point_maps_round_trip_and_are_inert_at_zero() {
    use autoshade::render::{original_to_view_norm, view_to_original_norm};
    let dims = (1200.0f32, 800.0f32);
    let off = autoshade::recipe::LensProfile::default();
    assert_eq!(view_to_original_norm(0.31, 0.77, dims, 0.0, &off, 0.0), (0.31, 0.77));
    assert_eq!(original_to_view_norm(0.31, 0.77, dims, 0.0, &off, 0.0), (0.31, 0.77));
    for (deg, amount) in [(4.5f32, 0.0f32), (0.0, 35.0), (-3.0, -60.0), (7.0, 80.0)] {
        for (nx, ny) in [(0.3f32, 0.4f32), (0.55, 0.6), (0.42, 0.35), (0.5, 0.5)] {
            let (ox, oy) = view_to_original_norm(nx, ny, dims, deg, &off, amount);
            let (bx, by) = original_to_view_norm(ox, oy, dims, deg, &off, amount);
            assert!(
                (bx - nx).abs() < 3e-3 && (by - ny).abs() < 3e-3,
                "deg={deg} amt={amount}: ({nx},{ny}) -> ({ox},{oy}) -> ({bx},{by})"
            );
            if (deg != 0.0 || amount != 0.0) && (nx, ny) != (0.5, 0.5) {
                assert!(
                    (ox - nx).abs() > 1e-4 || (oy - ny).abs() > 1e-4,
                    "deg={deg} amt={amount} left ({nx},{ny}) unmoved — the map is inert"
                );
            }
        }
    }
}

#[test]
fn a_full_coverage_mask_curve_matches_the_global_curves_within_one_code() {
    let source = RgbImage::from_fn(61, 97, |x, y| {
        let t = (y * 61 + x) as f32 / (61.0 * 97.0);
        Rgb([
            (t * t * 255.0) as u8,
            ((1.0 - t) * 255.0) as u8,
            (((0.5 - t).abs() * 1.8 + 0.002).clamp(0.0, 1.0) * 255.0) as u8,
        ])
    });
    let main = vec![
        CurvePoint { input: 0, output: 0 },
        CurvePoint { input: 64, output: 40 },
        CurvePoint { input: 192, output: 210 },
        CurvePoint { input: 255, output: 255 },
    ];
    let red = vec![CurvePoint { input: 0, output: 10 }, CurvePoint { input: 255, output: 250 }];
    let green = vec![
        CurvePoint { input: 0, output: 0 },
        CurvePoint { input: 128, output: 120 },
        CurvePoint { input: 255, output: 255 },
    ];
    let blue = vec![
        CurvePoint { input: 0, output: 5 },
        CurvePoint { input: 128, output: 140 },
        CurvePoint { input: 255, output: 255 },
    ];
    let global = render_with(
        &source,
        &EditRecipe {
            tone_curve: main.clone(),
            red_curve: red.clone(),
            green_curve: green.clone(),
            blue_curve: blue.clone(),
            ..EditRecipe::default()
        },
    );
    let local = render_with(
        &source,
        &EditRecipe {
            masks: vec![LocalAdjustment {
                mask: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.5, full_x: 0.5, full_y: 0.5 },
                amount: 1.0,
                main_curve: main,
                red_curve: red,
                green_curve: green,
                blue_curve: blue,
                ..LocalAdjustment::default()
            }],
            ..EditRecipe::default()
        },
    );
    let plain = render_with(&source, &EditRecipe::default());
    assert_ne!(global.as_raw(), plain.as_raw(), "premise: the curves move this frame");
    let mut worst = 0u8;
    for (g, l) in global.pixels().zip(local.pixels()) {
        for c in 0..3 {
            worst = worst.max(g[c].abs_diff(l[c]));
        }
    }
    assert!(worst <= 1, "the fused mask curve stage drifted {worst} codes from the global chain");
}
