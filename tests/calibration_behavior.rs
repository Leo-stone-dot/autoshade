use autoshade::pipeline::{
    calibration_recipe, note_post_stamp_domain, post_stamp_domain_shift, stamp_fit_calibration,
    PhotoCalibration,
};
use autoshade::recipe::{EditRecipe, LensProfile};

fn sample_calibration() -> PhotoCalibration {
    PhotoCalibration {
        version: 1,
        base_curve: vec![[0.0, 0.0], [0.25, 0.4], [0.6, 0.8], [1.0, 1.0]],
        lens_profile: LensProfile {
            vignette: vec![1.0, 1.05],
            vignette_on: true,
            ..LensProfile::default()
        },
        as_shot_k: Some(5476.0),
        as_shot_tint: Some(15.2),
        camera_profile: String::new(),
        look: None,
    }
}

#[test]
fn a_stamped_calibration_says_the_residual_was_read_on_another_frame() {
    let phrase = |r: &EditRecipe| post_stamp_domain_shift(r);

    // Nothing stamped: the fit already saw the delivered frame.
    assert_eq!(phrase(&EditRecipe::default()), None);

    let curve_only = EditRecipe {
        base_curve: vec![[0.0, 0.0], [0.4, 0.6], [1.0, 1.0]],
        ..EditRecipe::default()
    };
    assert_eq!(phrase(&curve_only).as_deref(), Some("its camera curve"));

    // A lens profile only counts when a switch is ON: arrays with every
    // switch off change no pixel.
    let lens_off = EditRecipe {
        lens_profile: LensProfile {
            vignette: vec![1.0, 1.1],
            ..LensProfile::default()
        },
        ..EditRecipe::default()
    };
    assert_eq!(phrase(&lens_off), None, "arrays without a switch move nothing");
    let mut lens_on = lens_off.clone();
    lens_on.lens_profile.vignette_on = true;
    assert_eq!(phrase(&lens_on).as_deref(), Some("its lens profile"));
    // …and a switch over an EMPTY array is not an active stage either.
    let mut switch_only = EditRecipe::default();
    switch_only.lens_profile.vignette_on = true;
    switch_only.lens_profile.distortion_on = true;
    switch_only.lens_profile.ca_on = true;
    assert_eq!(phrase(&switch_only), None, "a switch without data moves nothing");

    let mut both = curve_only.clone();
    both.lens_profile.distortion = vec![1.0, 0.99];
    both.lens_profile.distortion_on = true;
    assert_eq!(
        phrase(&both).as_deref(),
        Some("its camera curve and its lens profile")
    );

    // The note renders that phrase without claiming the frames are the same.
    let mut rationale = String::new();
    let mut notes: Vec<autoshade::rationale::Note> = Vec::new();
    note_post_stamp_domain(&mut rationale, &mut notes, phrase(&both));
    assert_eq!(notes.len(), 1, "one stamp, one disclosure");
    assert!(rationale.contains("camera curve and its lens profile"), "{rationale}");
    assert!(rationale.contains("embedded rendition"), "{rationale}");

    // No shift, no note.
    let mut quiet = String::new();
    let mut quiet_notes: Vec<autoshade::rationale::Note> = Vec::new();
    note_post_stamp_domain(&mut quiet, &mut quiet_notes, phrase(&EditRecipe::default()));
    assert!(quiet.is_empty() && quiet_notes.is_empty(), "a no-op stamp must stay silent");
}

#[test]
fn the_fit_stamp_carries_the_whole_calibration() {
    let cal = sample_calibration();
    let (version, curve, profile, k, tint) = (
        cal.version,
        cal.base_curve.clone(),
        cal.lens_profile.clone(),
        cal.as_shot_k,
        cal.as_shot_tint,
    );
    let mut r = EditRecipe::default();

    stamp_fit_calibration(&mut r, cal);

    assert_eq!(r.version, version, "the era stamp rides WITH the curve");
    assert_eq!(r.base_curve, curve);
    assert_eq!(r.lens_profile, profile);
    assert_eq!((r.as_shot_k, r.as_shot_tint), (k, tint));
}

#[test]
fn the_calibration_recipe_is_calibration_only() {
    let cal = sample_calibration();
    let r = calibration_recipe(cal);

    assert_eq!(r.version, 1);
    assert_eq!(r.base_curve.len(), 4);
    assert!(r.lens_profile.vignette_active());
    assert_eq!((r.as_shot_k, r.as_shot_tint), (Some(5476.0), Some(15.2)));

    let stripped = EditRecipe {
        version: EditRecipe::default().version,
        base_curve: Vec::new(),
        lens_profile: LensProfile::default(),
        as_shot_k: None,
        as_shot_tint: None,
        ..r
    };
    assert!(
        serde_json::to_string(&stripped).unwrap()
            == serde_json::to_string(&EditRecipe::default()).unwrap(),
        "beyond the calibration halves the base must be a default recipe"
    );
}

#[ignore = "slow fit workflow: run with scripts/fit_battery.sh"]
#[test]
fn the_composed_fit_preserves_and_solves_on_its_calibration() {
    let src = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, y| {
        image::Rgb([
            (40 + x * 2).min(255) as u8,
            (30 + y * 3).min(255) as u8,
            (60 + x + y).min(255) as u8,
        ])
    }));
    let base = calibration_recipe(PhotoCalibration {
        version: autoshade::recipe::CALIB_ERA,
        base_curve: vec![[0.0, 0.0], [0.22, 0.26], [0.48, 0.74], [1.0, 1.0]],
        lens_profile: LensProfile::default(),
        as_shot_k: Some(5476.0),
        as_shot_tint: Some(15.2),
        camera_profile: String::new(),
        look: None,
    });
    let graded = EditRecipe {
        exposure_ev: 0.3,
        contrast: 20.0,
        saturation: 25.0,
        ..base.clone()
    };
    let target = autoshade::render::develop_preview(&src, &graded);

    let rep = autoshade::fit::fit_recipe_from(&src, &target, &base);

    assert_eq!(
        rep.recipe.base_curve, base.base_curve,
        "the solve must not touch the calibration curve"
    );
    assert_eq!(
        (rep.recipe.as_shot_k, rep.recipe.as_shot_tint),
        (Some(5476.0), Some(15.2)),
        "the as-shot anchors ride through the solve"
    );
    assert!(
        rep.err_after <= rep.err_before * 1.25 + 1.3e-3,
        "the composed fit broke its own do-no-harm ceiling ({:.4} -> {:.4})",
        rep.err_before,
        rep.err_after
    );
    assert!(
        rep.recipe.saturation.abs() < 60.0,
        "the saturation cap must not burn on the base look: {}",
        rep.recipe.saturation
    );
}

#[ignore = "slow fit workflow: run with scripts/fit_battery.sh"]
#[test]
fn a_degenerate_pair_still_carries_the_calibration() {
    let flat = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        32,
        24,
        image::Rgb([128, 128, 128]),
    ));
    let base = calibration_recipe(PhotoCalibration {
        version: autoshade::recipe::CALIB_ERA,
        base_curve: vec![[0.0, 0.0], [0.25, 0.4], [0.6, 0.8], [1.0, 1.0]],
        lens_profile: LensProfile::default(),
        as_shot_k: None,
        as_shot_tint: None,
        camera_profile: String::new(),
        look: None,
    });

    let rep = autoshade::fit::fit_recipe_from(&flat, &flat, &base);

    assert_eq!(
        rep.recipe.base_curve, base.base_curve,
        "the degenerate refusal must keep the camera look"
    );
    assert!(
        (rep.err_after - rep.err_before).abs() < 1e-6,
        "a refusal reports the base look's own error on both sides"
    );
}
