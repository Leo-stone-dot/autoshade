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
