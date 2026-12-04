use autoshade::pipeline::{fit_target, TargetGeometry, GEOMETRY_WIN_RATIO};
use autoshade::recipe::{EditRecipe, LensProfile};
use autoshade::render::Plate;

/// A synthetic sensor-frame texture: three octaves of block noise, enough
/// structure for the pairing probe to read a shift.
fn sensor_texture(w: u32, h: u32, seed: u64) -> image::DynamicImage {
    let mut s = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    let mut next = move || {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((s >> 33) as f32) / (1u64 << 31) as f32
    };
    let grids: Vec<(u32, Vec<f32>)> = [7u32, 19, 53]
        .iter()
        .map(|&b| {
            (
                b,
                (0..(w / b + 1) * (h / b + 1) * 3).map(|_| next()).collect(),
            )
        })
        .collect();
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| {
        let mut px = [0.0f32; 3];
        for (b, cells) in &grids {
            let i = ((y / b) * (w / b + 1) + x / b) as usize * 3;
            for c in 0..3 {
                px[c] += cells[i + c] / 3.0;
            }
        }
        image::Rgb(px.map(|v| (40.0 + 180.0 * v).round() as u8))
    }))
}

/// A lens whose profile moves the frame: the in-camera knots of the pair that
/// exposed the misalignment.
fn distorting_base() -> EditRecipe {
    EditRecipe {
        lens_profile: LensProfile {
            distortion: vec![
                1.0, 1.0002441, 1.0008545, 1.0019531, 1.00354, 1.0054932, 1.0078735, 1.0108643,
                1.0143433, 1.0183105, 1.0228271, 1.027832, 1.0335693, 1.0397949, 1.0466919,
                1.0542603,
            ],
            distortion_on: true,
            ..LensProfile::default()
        },
        ..EditRecipe::default()
    }
}

/// A Lightroom-style export of `src` made WITH the profile on.
fn corrected_export(src: &image::DynamicImage, base: &EditRecipe) -> image::DynamicImage {
    let look = autoshade::render::develop_preview(src, base);
    image::DynamicImage::ImageRgb8(
        autoshade::render::apply_lens_geometry(
            &look,
            &autoshade::render::geometry_profile(base),
            0.0,
        )
        .to_rgb8(),
    )
}

#[test]
fn a_lens_corrected_target_is_paired_in_the_corrected_frame() {
    let pixels = sensor_texture(600, 400, 39);
    let mut base = distorting_base();
    let target = corrected_export(&pixels, &base);
    let mut src = Plate::baked(pixels.clone());
    assert!(!src.corrected(), "premise: a sensor-frame source");

    let fitted = fit_target(&mut src, None, &target, &mut base).expect("no RAW to develop");

    let TargetGeometry::Corrected { corrected, as_shot } = fitted.geometry else {
        panic!("a corrected export reads corrected: {:?}", fitted.geometry)
    };
    assert!(
        corrected >= GEOMETRY_WIN_RATIO * as_shot,
        "the corrected frame must win by the documented ratio: {corrected} vs {as_shot}"
    );
    assert!(
        base.lens_profile.distortion_on,
        "the recipe keeps the correction the target was made with"
    );
    assert!(
        fitted.image.as_bytes() == target.as_bytes(),
        "the target is paired as it was exported"
    );
    assert!(src.corrected(), "the source now says it is in the corrected frame");
    let moved = autoshade::render::apply_lens_geometry(
        &pixels,
        &autoshade::render::geometry_profile(&base),
        0.0,
    );
    assert!(
        src.as_bytes() == moved.as_bytes(),
        "the source moved through the engine's own geometry stage"
    );
}

#[test]
fn a_corrected_source_pairs_a_corrected_target_as_both_stand() {
    let pixels = sensor_texture(600, 400, 43);
    let mut base = distorting_base();
    let target = corrected_export(&pixels, &base);
    let corrected_pixels = autoshade::render::apply_lens_geometry(
        &pixels,
        &autoshade::render::geometry_profile(&base),
        0.0,
    );
    let mut src = Plate::baked_in(corrected_pixels.clone(), true);

    let fitted = fit_target(&mut src, None, &target, &mut base).expect("no RAW to develop");

    assert!(
        matches!(fitted.geometry, TargetGeometry::Corrected { .. }),
        "{:?}",
        fitted.geometry
    );
    assert!(src.corrected());
    assert!(
        src.as_bytes() == corrected_pixels.as_bytes(),
        "the source is not moved again"
    );
    assert!(
        fitted.image.as_bytes() == target.as_bytes(),
        "nor is the target"
    );
    assert!(base.lens_profile.distortion_on);
}

#[test]
fn an_uncorrected_target_over_a_corrected_master_is_undecided() {
    let pixels = sensor_texture(600, 400, 45);
    let mut base = distorting_base();
    let target = autoshade::render::develop_preview(&pixels, &base);
    let corrected_pixels = autoshade::render::apply_lens_geometry(
        &pixels,
        &autoshade::render::geometry_profile(&base),
        0.0,
    );
    let mut src = Plate::baked_in(corrected_pixels, true);
    let was = base.clone();

    let fitted = fit_target(&mut src, None, &target, &mut base).expect("no RAW to develop");

    let TargetGeometry::Ambiguous { corrected, as_shot } = fitted.geometry else {
        panic!("an as-shot export over a corrected master: {:?}", fitted.geometry)
    };
    assert!(
        as_shot >= GEOMETRY_WIN_RATIO * corrected,
        "it does read as shot: {as_shot} vs {corrected}"
    );
    assert_eq!(base, was, "the profile is left as it was");
}

#[test]
fn an_uncorrected_target_keeps_its_evidence_and_drops_the_profile_geometry() {
    let src = sensor_texture(300, 200, 41);
    let mut base = distorting_base();
    base.lens_profile.ca_r = vec![1.0, 1.0002];
    base.lens_profile.ca_b = vec![1.0, 0.9998];
    base.lens_profile.ca_on = true;
    let before_base = base.clone();
    let target = autoshade::render::develop_preview(&src, &base);
    let mut src_plate = Plate::baked(src);

    let fitted = fit_target(&mut src_plate, None, &target, &mut base).expect("no RAW to develop");

    assert!(
        matches!(fitted.geometry, TargetGeometry::AsShot { .. }),
        "an as-shot export reads as shot: {:?}",
        fitted.geometry
    );
    assert!(
        fitted.image.as_bytes() == target.as_bytes(),
        "paired as it stands"
    );
    assert!(
        !base.lens_profile.distortion_on && !base.lens_profile.ca_on,
        "the profile's geometry is switched off so the render keeps the target's frame"
    );
    assert_eq!(
        EditRecipe {
            lens_profile: before_base.lens_profile.clone(),
            ..base.clone()
        },
        before_base,
        "nothing but the two geometry switches moved"
    );
    assert_eq!(
        base.lens_profile.vignette_on, before_base.lens_profile.vignette_on,
        "the vignette switch is not part of the frame question"
    );
}

#[ignore = "slow fit workflow: run with scripts/fit_battery.sh"]
#[test]
fn an_as_shot_pair_keeps_the_fits_evidence_to_the_bit() {
    let src = sensor_texture(300, 200, 41);
    let mut base = distorting_base();
    base.lens_profile.ca_r = vec![1.0, 1.0002];
    base.lens_profile.ca_b = vec![1.0, 0.9998];
    base.lens_profile.ca_on = true;
    let before_base = base.clone();
    let target = autoshade::render::develop_preview(&src, &base);
    let mut src_plate = Plate::baked(src);
    let fitted = fit_target(&mut src_plate, None, &target, &mut base).expect("no RAW to develop");
    let (was, now) = (
        autoshade::fit::fit_recipe_from(&src_plate, &target, &before_base),
        autoshade::fit::fit_recipe_from(&src_plate, &fitted.image, &base),
    );
    assert_eq!(
        was.err_before.to_bits(),
        now.err_before.to_bits(),
        "the same evidence, to the bit"
    );
    assert_eq!(was.divergence, now.divergence);
}

#[test]
fn no_zone_pair_weight_survives_where_the_target_is_absent() {
    let (w, h) = (96u32, 64u32);
    let src = sensor_texture(w, h, 5);
    let sp = autoshade::fit::pixels_of(&src);
    let presence: Vec<f32> = (0..w * h).map(|i| f32::from(i % w >= 8)).collect();
    let model = autoshade::fit::evidence_model_paired(&sp, &sp, Some(&presence), w, h);
    let zone = vec![1.0f32; sp.len()];

    let scoped = model.scoped(&sp, &zone, &zone);

    let mut absent = 0;
    for (i, p) in presence.iter().enumerate() {
        if *p == 0.0 {
            absent += 1;
            assert_eq!(
                scoped.source_membership[i], 0.0,
                "an absent pixel has no membership"
            );
            assert_eq!(scoped.source_weights[i], 0.0, "…and no source weight");
            assert_eq!(scoped.target_weights[i], 0.0, "…and no target weight");
            assert_eq!(
                model.present_weights(&zone)[i],
                0.0,
                "the one rule every pair weight passes through says so too"
            );
        }
    }
    assert!(absent > 0, "premise: the presence raster has absent pixels");
    let present = presence.iter().position(|p| *p > 0.0).expect("a present pixel");
    assert!(
        model.present_weights(&zone)[present] > 0.0,
        "a present pixel keeps its weight"
    );
}

#[test]
fn a_calibration_with_no_geometry_leaves_the_pair_as_it_was() {
    let mut src = Plate::baked(sensor_texture(300, 200, 7));
    let target = sensor_texture(300, 200, 8);

    for lens_profile in [
        LensProfile::default(),
        LensProfile {
            vignette: vec![1.0, 1.2],
            vignette_on: true,
            ..LensProfile::default()
        },
        // The switch is ON but there are no knots to move a pixel with: the
        // base must come back with the switch still on.
        LensProfile {
            distortion_on: true,
            ..LensProfile::default()
        },
    ] {
        let mut base = EditRecipe {
            lens_profile,
            ..EditRecipe::default()
        };
        let was = base.clone();
        let fitted = fit_target(&mut src, None, &target, &mut base).expect("no RAW to develop");
        assert_eq!(fitted.geometry, TargetGeometry::Unmoved);
        assert!(
            fitted.image.as_bytes() == target.as_bytes(),
            "the target is the one the fit always had"
        );
        assert_eq!(base, was, "a calibration that moves no pixel asks no question");
    }
}
