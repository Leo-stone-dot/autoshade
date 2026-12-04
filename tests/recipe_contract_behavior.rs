use autoshade::recipe::{
    AdherenceTier, BrushStroke, ClampSummary, ColourField, CreativeLook, Crop, CurvePoint,
    DirectionAdherence, EditRecipe,
    GradeStrength, LensProfile, LocalAdjustment, MaskGeometry, MaskWarpSource, PointColor,
    RangeMask, StrengthTier, COORD_ERA, PARAMETRIC_SPLITS,
};

#[test]
fn upright_matrices_past_the_sixth_are_dropped() {
    let mut recipe = EditRecipe {
        upright_transform: vec![[1.0; 9]; 9],
        ..EditRecipe::default()
    };
    recipe.clamp();
    assert_eq!(recipe.upright_transform.len(), 6);

    let mut nan = EditRecipe {
        upright_transform: vec![[f32::NAN; 9]; 2],
        ..EditRecipe::default()
    };
    nan.clamp();
    assert!(nan.upright_transform.is_empty(), "a non-finite matrix is not a transform");
}

#[test]
fn transform_scale_is_clamped_to_lightrooms_band() {
    for (given, want) in [
        (0.0, 50.0),
        (49.9, 50.0),
        (100.0, 100.0),
        (150.0, 150.0),
        (200.0, 150.0),
    ] {
        let mut recipe = EditRecipe {
            perspective_scale: given,
            ..EditRecipe::default()
        };
        recipe.clamp();
        assert_eq!(recipe.perspective_scale, want, "scale {given}");
    }
}

#[test]
fn clamp_bounds_strings_and_can_neutralise_a_recipe() {
    let mut recipe = EditRecipe {
        rationale: "r".repeat(600_000),
        masks: vec![LocalAdjustment {
            name: "n".repeat(10_000),
            mask: MaskGeometry::Bitmap {
                path: "p".repeat(50_000),
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    recipe.clamp();
    assert!(
        recipe.rationale.len() < 600_000,
        "rationale unbounded: {}",
        recipe.rationale.len()
    );
    assert!(
        recipe.masks[0].name.len() <= 256,
        "mask name unbounded: {}",
        recipe.masks[0].name.len()
    );
    let MaskGeometry::Bitmap { path } = &recipe.masks[0].mask else {
        panic!("the bitmap mask was replaced by {:?}", recipe.masks[0].mask)
    };
    assert!(path.len() <= 4096, "bitmap path unbounded: {}", path.len());

    // A multi-byte rationale must not be cut mid-character.
    let mut multi = EditRecipe {
        rationale: "é".repeat(300_000),
        ..EditRecipe::default()
    };
    multi.clamp();
    assert!(multi.rationale.len() < 600_000, "the rationale was not bounded");
    let body = multi.rationale.split("bytes] ").nth(1).unwrap();
    assert!(!body.is_empty(), "the marker ate the whole budget");
    assert!(body.chars().all(|c| c == 'é'), "cut mid-character");

    // A zero-area crop is neutralised by the clamp.
    let mut degenerate = EditRecipe {
        crop: Some(Crop {
            left: 0.5,
            top: 0.5,
            right: 0.5,
            bottom: 0.5,
        }),
        ..EditRecipe::default()
    };
    assert!(!degenerate.is_noop(), "a crop-bearing recipe is not a no-op as sent");
    degenerate.clamp();
    assert!(
        degenerate.is_noop(),
        "clamp no longer neutralises a degenerate crop"
    );
}

#[test]
fn clamp_bounds_sizes_and_coordinates_not_just_values() {
    let mut recipe = EditRecipe {
        masks: (0..500)
            .map(|_| LocalAdjustment {
                mask: MaskGeometry::Linear {
                    zero_x: 1e30,
                    zero_y: -1e30,
                    full_x: 1e30,
                    full_y: 0.0,
                },
                ..LocalAdjustment::default()
            })
            .collect(),
        tone_curve: (0..5000)
            .map(|i| CurvePoint {
                input: (i % 256) as u8,
                output: 0,
            })
            .collect(),
        base_curve: (0..5000).map(|_| [5.0f32, -3.0]).collect(),
        ..EditRecipe::default()
    };
    recipe.clamp();
    assert!(recipe.masks.len() <= 64, "mask count uncapped: {}", recipe.masks.len());
    assert!(recipe.tone_curve.len() <= 256, "curve uncapped: {}", recipe.tone_curve.len());
    assert!(recipe.base_curve.len() <= 256, "base curve uncapped: {}", recipe.base_curve.len());
    for k in &recipe.base_curve {
        assert!(
            (0.0..=1.0).contains(&k[0]) && (0.0..=1.0).contains(&k[1]),
            "knot {k:?}"
        );
    }
    let MaskGeometry::Linear { zero_x, .. } = &recipe.masks[0].mask else {
        panic!()
    };
    assert!(zero_x.abs() <= 8.0, "coordinate magnitude uncapped: {zero_x}");
}

#[test]
fn clamp_normalizes_untrusted_crop() {
    // Out-of-range + inverted edges: clamp into the frame and reorder.
    let mut recipe = EditRecipe {
        crop: Some(Crop {
            left: 1.2,
            top: 0.8,
            right: -0.1,
            bottom: 0.2,
        }),
        ..EditRecipe::default()
    };
    recipe.clamp();
    let c = recipe.crop.expect("a real rectangle survives");
    assert!(
        (c.left, c.top, c.right, c.bottom) == (0.0, 0.2, 1.0, 0.8),
        "{c:?}"
    );

    // A degenerate rectangle is dropped: the geometry stage must never see an
    // empty crop.
    let mut degenerate = EditRecipe {
        crop: Some(Crop {
            left: 0.5,
            top: 0.1,
            right: 0.5,
            bottom: 0.9,
        }),
        ..EditRecipe::default()
    };
    degenerate.clamp();
    assert_eq!(degenerate.crop, None);
}

fn camera_profile() -> LensProfile {
    LensProfile {
        vignette: vec![1.0, 1.2],
        distortion: vec![1.0, 0.95],
        ca_r: vec![1.0],
        ca_b: vec![1.0],
        vignette_on: true,
        distortion_on: true,
        ca_on: true,
        mask_warp_src: MaskWarpSource::CameraMetadata,
        ..LensProfile::default()
    }
}

#[test]
fn lens_profile_as_opened_distinguishes_the_two_stamps_from_edits() {
    assert!(
        LensProfile::default().is_as_opened(),
        "no calibration is an open state too"
    );
    let camera = camera_profile();
    // The all-off exception belongs to the sidecar's stamp alone.
    let cases = [
        ((false, false, false), false, true),
        ((false, false, true), false, false),
        ((false, true, false), false, false),
        ((false, true, true), false, false),
        ((true, false, false), false, false),
        ((true, false, true), false, false),
        ((true, true, false), false, false),
        ((true, true, true), true, true),
    ];
    for source in MaskWarpSource::ALL {
        for ((vignette_on, distortion_on, ca_on), other, sidecar) in cases {
            let p = LensProfile {
                vignette_on,
                distortion_on,
                ca_on,
                mask_warp_src: source,
                ..camera.clone()
            };
            let expected = if source == MaskWarpSource::DisabledInSidecar {
                sidecar
            } else {
                other
            };
            assert_eq!(
                p.is_as_opened(),
                expected,
                "{source:?}, toggles {vignette_on}/{distortion_on}/{ca_on}: only the two open stamps are neutral"
            );
        }
        for (vignette_on, distortion_on, ca_on) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            let p = LensProfile {
                vignette_on,
                distortion_on,
                ca_on,
                mask_warp_src: source,
                ..LensProfile::default()
            };
            assert!(
                !p.is_as_opened(),
                "{source:?}: enabling a component without data is an edit"
            );
        }
    }
    // A half-damaged CA pair is unavailable: its toggle must stay off.
    for (ca_r, ca_b) in [(vec![1.0], vec![]), (vec![], vec![1.0])] {
        let mut p = LensProfile {
            ca_r,
            ca_b,
            ca_on: false,
            ..camera.clone()
        };
        assert!(p.is_as_opened(), "an unavailable CA pair is stamped off");
        p.ca_on = true;
        assert!(!p.is_as_opened(), "a half-damaged CA pair enabled is not an open stamp");
    }
    assert!(EditRecipe {
        lens_profile: camera.clone(),
        ..EditRecipe::default()
    }
    .is_noop());
    let disabled = LensProfile {
        vignette_on: false,
        distortion_on: false,
        ca_on: false,
        mask_warp_src: MaskWarpSource::DisabledInSidecar,
        ..camera
    };
    assert!(disabled.is_as_opened());
    assert!(!disabled.is_as_stamped());
    assert!(
        !EditRecipe {
            lens_profile: disabled,
            ..EditRecipe::default()
        }
        .is_noop(),
        "header neutrality must not change SavedDevelop precedence or the unsaved badge"
    );
}

#[test]
fn lens_profile_legacy_json_noop_and_toggle_semantics() {
    // A pre-profile recipe.json has no lens_profile: the byte-identical legacy
    // render contract.
    let legacy: EditRecipe = serde_json::from_str(r#"{"exposure_ev":0.5}"#).unwrap();
    assert_eq!(legacy.lens_profile, LensProfile::default());

    // As-stamped is calibration, not an edit.
    let stamped = EditRecipe {
        lens_profile: camera_profile(),
        ..EditRecipe::default()
    };
    assert!(stamped.is_noop(), "as-stamped profile must stay a no-op");
    let mut toggled = stamped.clone();
    toggled.lens_profile.distortion_on = false;
    assert!(!toggled.is_noop(), "a toggle away from the stamp is an edit");

    // The pass-through blocks are provenance too: a Lightroom Transform block
    // must not out-rank the stored develop on open.
    let carried = EditRecipe {
        passthrough: [
            ("PerspectiveUpright".to_string(), "0".to_string()),
            ("CameraProfile".to_string(), "Adobe Standard".to_string()),
        ]
        .into_iter()
        .collect(),
        ..EditRecipe::default()
    };
    assert!(carried.is_noop(), "a Lightroom Transform block is not an edit");
    let edited = EditRecipe {
        exposure_ev: 0.5,
        ..carried.clone()
    };
    assert!(!edited.is_noop(), "…and it does not mask a real one either");

    // Round-trip.
    let json = serde_json::to_string(&toggled).unwrap();
    let back: EditRecipe = serde_json::from_str(&json).unwrap();
    assert_eq!(back.lens_profile, toggled.lens_profile);
}

#[test]
fn base_curve_legacy_json_noop_and_round_trip() {
    // A pre-0.14 recipe.json has no base_curve.
    let legacy: EditRecipe = serde_json::from_str(r#"{"exposure_ev":0.5}"#).unwrap();
    assert!(legacy.base_curve.is_empty(), "legacy files must deserialise to NO base look");
    // A stamped-but-untouched recipe is still a no-op.
    let stamped = EditRecipe {
        base_curve: vec![[0.0, 0.0], [0.5, 0.7], [1.0, 1.0]],
        ..EditRecipe::default()
    };
    assert!(stamped.is_noop());
    let back: EditRecipe =
        serde_json::from_str(&serde_json::to_string(&stamped).unwrap()).unwrap();
    assert_eq!(back.base_curve, stamped.base_curve);
    // clamp() sanitises corrupt knot coordinates into [0,1].
    let mut wild = EditRecipe {
        base_curve: vec![[-0.5, 2.0], [0.5, 0.7]],
        ..EditRecipe::default()
    };
    wild.clamp();
    assert_eq!(wild.base_curve, vec![[0.0, 1.0], [0.5, 0.7]]);
}

#[test]
fn as_shot_anchor_is_calibration_not_an_edit() {
    // Legacy JSON (no as-shot fields) deserialises to None.
    let legacy: EditRecipe = serde_json::from_str(r#"{"exposure_ev":0.5}"#).unwrap();
    assert_eq!((legacy.as_shot_k, legacy.as_shot_tint), (None, None));
    // A stamped-but-untouched recipe is still a no-op, and the stamp survives
    // the JSON round trip.
    let stamped = EditRecipe {
        as_shot_k: Some(4830.0),
        as_shot_tint: Some(6.0),
        ..EditRecipe::default()
    };
    assert!(stamped.is_noop(), "an as-shot stamp must stay a no-op");
    let back: EditRecipe =
        serde_json::from_str(&serde_json::to_string(&stamped).unwrap()).unwrap();
    assert_eq!((back.as_shot_k, back.as_shot_tint), (Some(4830.0), Some(6.0)));
    // clamp() sanitises: NaN becomes unknown, out-of-band goes to the band.
    let mut wild = EditRecipe {
        as_shot_k: Some(f32::NAN),
        as_shot_tint: Some(900.0),
        ..EditRecipe::default()
    };
    wild.clamp();
    assert_eq!((wild.as_shot_k, wild.as_shot_tint), (None, Some(150.0)));
}

#[test]
fn adherence_door_clamps_and_a_non_finite_dial_is_the_default() {
    assert_eq!(DirectionAdherence::new(-1.0).get(), 0.0);
    assert_eq!(DirectionAdherence::new(4.0).get(), 1.0);
    assert_eq!(
        DirectionAdherence::new(f32::NAN).get(),
        DirectionAdherence::DEFAULT
    );
    assert_eq!(
        DirectionAdherence::new(f32::INFINITY).get(),
        DirectionAdherence::DEFAULT
    );
    assert_eq!(
        DirectionAdherence::new(f32::NEG_INFINITY).get(),
        DirectionAdherence::DEFAULT
    );
    assert_eq!(
        DirectionAdherence::default().get(),
        DirectionAdherence::DEFAULT
    );
    // The bands, at the edges.
    for (v, want) in [
        (0.0, AdherenceTier::Hint),
        (0.4, AdherenceTier::Hint),
        (0.401, AdherenceTier::Direct),
        (0.65, AdherenceTier::Direct),
        (0.7, AdherenceTier::Direct),
        (0.701, AdherenceTier::Brief),
        (1.0, AdherenceTier::Brief),
    ] {
        assert_eq!(DirectionAdherence::new(v).tier(), want, "band edge moved at {v}");
    }
    assert_eq!(
        DirectionAdherence::default().tier(),
        AdherenceTier::Direct
    );
    assert!((DirectionAdherence::new(0.5).pct() - 50.0).abs() < 1e-4);
}

#[test]
fn the_strength_axis_has_two_named_points_three_bands_and_one_door() {
    assert_eq!(GradeStrength::CALIBRATED, 0.5);
    assert_eq!(GradeStrength::DEFAULT, 0.65);
    assert_eq!(GradeStrength::default().get(), GradeStrength::DEFAULT);
    assert_eq!(GradeStrength::calibrated().get(), GradeStrength::CALIBRATED);

    for (v, want) in [
        (0.0, StrengthTier::Restrained),
        (0.4, StrengthTier::Restrained),
        (0.401, StrengthTier::Balanced),
        (0.5, StrengthTier::Balanced),
        (0.65, StrengthTier::Balanced),
        (0.7, StrengthTier::Balanced),
        (0.701, StrengthTier::Committed),
        (1.0, StrengthTier::Committed),
    ] {
        assert_eq!(GradeStrength::new(v).tier(), want, "band edge moved at {v}");
    }

    // The door: clamped, and a non-finite dial is the DEFAULT.
    assert_eq!(GradeStrength::new(-1.0).get(), 0.0);
    assert_eq!(GradeStrength::new(4.0).get(), 1.0);
    assert_eq!(GradeStrength::new(f32::NAN).get(), GradeStrength::DEFAULT);
    assert_eq!(GradeStrength::new(f32::INFINITY).get(), GradeStrength::DEFAULT);

    // The one-sided ramp the prompt's numbers ride.
    assert_eq!(GradeStrength::new(0.0).above_calibration(), 0.0);
    assert_eq!(GradeStrength::calibrated().above_calibration(), 0.0);
    assert_eq!(GradeStrength::new(0.75).above_calibration(), 0.5);
    assert_eq!(GradeStrength::new(1.0).above_calibration(), 1.0);
}

#[test]
fn temper_lifts_white_point_and_soft_caps_extremes() {
    // The reported over-cooked recipe: strong -Highlights with low Whites
    // greys the foam. At the calibration point temper lifts the white point
    // and softens the extremes without touching a modest recipe's tone moves.
    let mut hot = EditRecipe {
        highlights: -78.81,
        whites: 10.27,
        shadows: 95.0,
        ..EditRecipe::default()
    };
    hot.temper(GradeStrength::calibrated());
    assert!(hot.whites >= 23.0, "recovery must lift the white point: whites={}", hot.whites);
    assert!(hot.highlights >= -65.0, "highlights not tempered: {}", hot.highlights);
    assert!(hot.highlights <= -55.0, "highlights over-tempered: {}", hot.highlights);
    assert!(
        hot.shadows >= 55.0 && hot.shadows < 70.0,
        "shadows soft-cap off: {}",
        hot.shadows
    );

    let mut mild = EditRecipe {
        highlights: -30.0,
        shadows: 20.0,
        whites: 5.0,
        ..EditRecipe::default()
    };
    mild.temper(GradeStrength::calibrated());
    assert_eq!(mild.highlights, -30.0, "modest highlights must pass through");
    assert_eq!(mild.shadows, 20.0, "modest shadows must pass through");
    assert!(mild.whites >= 9.0, "modest recovery still protects speculars: {}", mild.whites);
}

#[test]
fn temper_knees_scale_with_strength_but_the_white_point_guard_never_does() {
    let hot = |s: f32| {
        let mut r = EditRecipe {
            highlights: -78.81,
            shadows: 95.0,
            blacks: -60.0,
            ..EditRecipe::default()
        };
        r.temper(GradeStrength::new(s));
        r
    };
    let (timid, calib, bold) = (hot(0.2), hot(0.5), hot(0.9));
    assert!(
        timid.shadows < calib.shadows && calib.shadows < bold.shadows,
        "shadows must open up monotonically: {} < {} < {}",
        timid.shadows,
        calib.shadows,
        bold.shadows
    );
    assert!(
        timid.highlights > calib.highlights && calib.highlights > bold.highlights,
        "negative highlights must open up monotonically: {} > {} > {}",
        timid.highlights,
        calib.highlights,
        bold.highlights
    );
    assert!(
        timid.blacks > calib.blacks && calib.blacks > bold.blacks,
        "blacks must open up monotonically: {} > {} > {}",
        timid.blacks,
        calib.blacks,
        bold.blacks
    );
    // The calibration point reproduces the pre-R23 arithmetic to the bit.
    assert_eq!(GradeStrength::calibrated().soft_cap_factor(), 1.0);
    assert_eq!(calib.shadows, 50.0 + 20.0 * (45.0 / 65.0));
}

#[test]
fn masks_round_trip_and_v1_compatible() {
    assert!(EditRecipe::default().masks.is_empty());
    let mut recipe = EditRecipe {
        masks: vec![
            LocalAdjustment {
                mask: MaskGeometry::Linear {
                    zero_x: 0.5,
                    zero_y: 0.35,
                    full_x: 0.5,
                    full_y: 0.0,
                },
                // A deliberately ill-formed trapezoid: clamp sorts lo/hi and
                // pins the outers around them.
                range: Some(RangeMask::Luminance {
                    lo_outer: 0.9,
                    lo: 0.8,
                    hi: 0.5,
                    hi_outer: 0.2,
                }),
                name: "sky".into(),
                exposure_ev: -0.4,
                highlights: -200.0,
                ..LocalAdjustment::default()
            },
            LocalAdjustment {
                mask: MaskGeometry::Radial {
                    top: 0.3,
                    left: 0.35,
                    bottom: 0.7,
                    right: 0.65,
                    feather: 0.5,
                    roundness: 0.0,
                    flipped: false,
                    angle: 0.0,
                    midpoint: 50.0,
                    mask_version: 2,
                },
                range: Some(RangeMask::Color {
                    r: 0.9,
                    g: 0.6,
                    b: 0.2,
                    amount: 1.7,
                    px: 0.5,
                    py: 0.5,
                }),
                name: "subject".into(),
                shadows: 15.0,
                ..LocalAdjustment::default()
            },
        ],
        ..EditRecipe::default()
    };
    recipe.clamp();
    assert_eq!(recipe.masks[0].highlights, -100.0);
    assert_eq!(
        recipe.masks[0].range,
        Some(RangeMask::Luminance {
            lo_outer: 0.5,
            lo: 0.5,
            hi: 0.8,
            hi_outer: 0.8
        })
    );
    match recipe.masks[1].range {
        Some(RangeMask::Color { amount, .. }) => assert_eq!(amount, 1.0),
        ref other => panic!("color range lost in clamp: {other:?}"),
    }
    let json = serde_json::to_string_pretty(&recipe).unwrap();
    let back: EditRecipe = serde_json::from_str(&json).unwrap();
    assert_eq!(recipe, back);
    assert!(!recipe.is_noop(), "masks present means not a no-op");
    // A v1 recipe JSON (no "masks" key) still deserializes.
    let v1 = r#"{ "exposure_ev": 0.5, "rationale": "x", "confidence": 0.9 }"#;
    assert!(serde_json::from_str::<EditRecipe>(v1).unwrap().masks.is_empty());
}

#[test]
fn a_colour_field_round_trips_and_its_absence_costs_no_bytes() {
    let bare = serde_json::to_string(&EditRecipe::default()).unwrap();
    assert!(
        !bare.contains("colour_field"),
        "a recipe with no field must not write the key at all"
    );
    assert_eq!(
        EditRecipe::default().schema_era,
        autoshade::recipe::SCHEMA_ERA,
        "the era stamp is unchanged: the field owns no crs: key"
    );

    let field = ColourField {
        x: 2,
        y: 2,
        b: 2,
        grid: (0..8)
            .map(|i| [i as f32 / 3.0, 0.0, 0.0, 0.0, 0.125])
            .collect(),
        amount: 0.5,
        enabled: true,
    };
    let mut solved = EditRecipe {
        colour_field: Some(field.clone()),
        ..EditRecipe::default()
    };
    let json = serde_json::to_string(&solved).unwrap();
    assert!(json.contains("colour_field"));
    let back: EditRecipe = serde_json::from_str(&json).unwrap();
    assert_eq!(back.colour_field.as_ref(), Some(&field));

    // Rounding is to 1e-4 and it is idempotent.
    solved.colour_field.as_mut().unwrap().round();
    let rounded = solved.colour_field.clone().unwrap();
    let mut again = rounded.clone();
    again.round();
    assert_eq!(again, rounded, "rounding twice is rounding once");
    for vertex in &rounded.grid {
        for p in vertex {
            assert_eq!(*p, (*p * 10_000.0).round() / 10_000.0);
        }
    }
    // `renderable` refuses every shape it cannot read.
    assert!(rounded.renderable());
    for broken in [
        ColourField {
            enabled: false,
            ..rounded.clone()
        },
        ColourField {
            amount: 0.0,
            ..rounded.clone()
        },
        ColourField {
            x: 3,
            ..rounded.clone()
        },
        ColourField {
            b: 0,
            ..rounded.clone()
        },
        ColourField {
            grid: Vec::new(),
            ..rounded.clone()
        },
    ] {
        assert!(!broken.renderable(), "{broken:?} must not render");
    }
}

#[test]
fn clamp_bounds_the_camera_profile_and_the_creative_look_like_everything_else() {
    let long = "p".repeat(10_000);
    let curve = |n: usize| -> Vec<CurvePoint> {
        (0..n)
            .map(|i| CurvePoint {
                input: (i % 256) as u8,
                output: 0,
            })
            .collect()
    };
    let mut recipe = EditRecipe {
        camera_profile: long.clone(),
        look: Some(CreativeLook {
            name: long.clone(),
            base_profile: long.clone(),
            table: long.clone(),
            amount: 4.0,
            clarity: f32::NAN,
            highlights: -1e30,
            shadows: 1e30,
            tone_curve: curve(5000),
            red_curve: curve(300),
            unrendered: (0..200).map(|i| format!("{long}{i}")).collect(),
            ..CreativeLook::default()
        }),
        ..EditRecipe::default()
    };
    let summary = recipe.clamp();
    assert!(recipe.camera_profile.len() <= 512, "{}", recipe.camera_profile.len());
    let look = recipe.look.as_ref().expect("a bounded Look is still a Look");
    assert!(look.name.len() <= 512 && look.base_profile.len() <= 512 && look.table.len() <= 512);
    assert!(look.unrendered.len() <= 64, "{}", look.unrendered.len());
    assert!(look.unrendered.iter().all(|k| k.len() <= 512));
    assert_eq!((look.tone_curve.len(), look.red_curve.len()), (256, 256));
    assert_eq!(
        (look.amount, look.clarity, look.highlights, look.shadows),
        (1.0, 0.0, -100.0, 100.0)
    );
    assert_eq!(
        summary.truncated_curve_points,
        (5000 - 256) + (300 - 256)
    );
    assert!(summary.truncated_string_bytes > 0);

    // …and a Look as Lightroom writes one rides through untouched.
    let adobe_color = CreativeLook {
        name: "Adobe Color".to_string(),
        amount: 1.0,
        base_profile: "Adobe Standard".to_string(),
        table: "0123456789abcdef0123456789abcdef".to_string(),
        tone_curve: vec![
            CurvePoint {
                input: 0,
                output: 0,
            },
            CurvePoint {
                input: 64,
                output: 60,
            },
            CurvePoint {
                input: 255,
                output: 255,
            },
        ],
        ..CreativeLook::default()
    };
    let mut clean = EditRecipe {
        camera_profile: "Adobe Standard".to_string(),
        look: Some(adobe_color.clone()),
        ..EditRecipe::default()
    };
    assert_eq!(clean.clamp(), autoshade::recipe::ClampSummary::default());
    assert_eq!(clean.look.as_ref(), Some(&adobe_color));
    assert_eq!(clean.camera_profile, "Adobe Standard");
}

#[test]
fn absent_schema_era_reads_as_the_legacy_control_set() {
    let legacy = r#"{"version":2,"contrast":7.0}"#;
    assert_eq!(
        serde_json::from_str::<EditRecipe>(legacy).unwrap().schema_era,
        0,
        "a file with no schema_era key predates the R25 keys"
    );
}

#[test]
fn absent_coord_era_reads_as_the_legacy_frame() {
    let legacy = r#"{"version":2,"contrast":7.0}"#;
    assert_eq!(
        serde_json::from_str::<EditRecipe>(legacy).unwrap().coord_era,
        0,
        "a file with no coord_era key predates the field: SENSOR frame"
    );
    assert_eq!(
        EditRecipe::default().coord_era,
        COORD_ERA,
        "a freshly built recipe is authored in the display frame"
    );
    // What we write, we read back unchanged.
    let json = serde_json::to_string(&EditRecipe::default()).unwrap();
    assert!(json.contains("\"coord_era\":2"), "{json}");
    assert_eq!(
        serde_json::from_str::<EditRecipe>(&json).unwrap().coord_era,
        COORD_ERA
    );
    // A legacy recipe whose only difference from neutral is the missing stamp
    // is still "no edits".
    assert!(serde_json::from_str::<EditRecipe>(r#"{"version":2}"#).unwrap().is_noop());
    // A mask without a "range" key (pre-range recipes) defaults to None.
    let old_mask = r#"{ "masks": [ { "name": "sky" } ] }"#;
    assert_eq!(
        serde_json::from_str::<EditRecipe>(old_mask).unwrap().masks[0].range,
        None
    );
}

#[test]
fn an_unrotated_recipe_serialises_exactly_as_the_previous_build_wrote_it() {
    let neutral = serde_json::to_string(&EditRecipe::default()).unwrap();
    assert!(
        !neutral.contains("quarter_turns"),
        "an un-rotated recipe must stay byte-identical: {neutral}"
    );
    let turned = serde_json::to_string(&EditRecipe {
        quarter_turns: 1,
        ..EditRecipe::default()
    })
    .unwrap();
    assert!(turned.contains("\"quarter_turns\":1"), "{turned}");
    assert_eq!(
        serde_json::from_str::<EditRecipe>(&turned).unwrap().quarter_turns,
        1
    );
    assert_eq!(
        serde_json::from_str::<EditRecipe>(r#"{"version":2}"#)
            .unwrap()
            .quarter_turns,
        0
    );
    // A turn is an EDIT, not bookkeeping.
    assert!(!EditRecipe {
        quarter_turns: 1,
        ..EditRecipe::default()
    }
    .is_noop());
}

#[test]
fn an_untouched_parametric_curve_serialises_as_v1_4_wrote_it() {
    let neutral = serde_json::to_string(&EditRecipe::default()).unwrap();
    assert!(!neutral.contains("param_"), "{neutral}");
    let moved = EditRecipe {
        param_darks: 30.0,
        param_midtone_split: 60.0,
        ..EditRecipe::default()
    };
    let json = serde_json::to_string(&moved).unwrap();
    assert!(json.contains("\"param_darks\":30.0"), "{json}");
    assert!(json.contains("\"param_midtone_split\":60.0"), "{json}");
    for at_rest in [
        "param_shadows",
        "param_lights",
        "param_highlights",
        "param_shadow_split",
        "param_highlight_split",
    ] {
        assert!(!json.contains(at_rest), "{at_rest} was written at rest: {json}");
    }
    let back: EditRecipe = serde_json::from_str(&json).unwrap();
    assert_eq!(back, moved, "the skip is lossless");
    assert_eq!(
        back.param_shadow_split, PARAMETRIC_SPLITS[0],
        "an absent split is Adobe's default, never 0"
    );
    assert!(!moved.is_noop());
    assert!(!EditRecipe {
        param_shadow_split: 30.0,
        ..EditRecipe::default()
    }
    .is_noop());
}

#[test]
fn crossed_parametric_splits_resolve_in_order_where_they_are_used() {
    let mut recipe = EditRecipe {
        param_shadow_split: 65.0,
        param_midtone_split: 22.0,
        param_highlight_split: 500.0,
        ..EditRecipe::default()
    };
    recipe.clamp();
    assert_eq!(
        [
            recipe.param_shadow_split,
            recipe.param_midtone_split,
            recipe.param_highlight_split
        ],
        [65.0, 22.0, 90.0],
        "clamp bands each field and reorders nothing"
    );
    assert_eq!(recipe.parametric_splits(), [65.0, 75.0, 90.0]);
    assert_eq!(
        EditRecipe::default().parametric_splits(),
        PARAMETRIC_SPLITS
    );
    let nan = EditRecipe {
        param_midtone_split: f32::NAN,
        ..EditRecipe::default()
    };
    assert_eq!(
        nan.parametric_splits(),
        PARAMETRIC_SPLITS,
        "a non-finite split is its default"
    );
    let mut clamped = nan.clone();
    clamped.clamp();
    assert_eq!(clamped.param_midtone_split, PARAMETRIC_SPLITS[1]);
    // The regions alone decide whether the curve exists at all.
    assert!(EditRecipe {
        param_highlight_split: 40.0,
        ..EditRecipe::default()
    }
    .parametric_regions()
    .is_none());
    assert_eq!(
        EditRecipe {
            param_lights: -20.0,
            ..EditRecipe::default()
        }
        .parametric_regions(),
        Some([0.0, 0.0, -20.0, 0.0])
    );
}

#[test]
fn untouched_colour_controls_serialise_as_v1_4_wrote_them() {
    let neutral = serde_json::to_string(&EditRecipe::default()).unwrap();
    for key in ["cal_", "gray_", "convert_to_grayscale", "point_colors"] {
        assert!(!neutral.contains(key), "{key} was written at rest: {neutral}");
    }
    let moved = EditRecipe {
        cal_blue_sat: 83.0,
        convert_to_grayscale: true,
        gray_blue: -44.0,
        point_colors: vec![PointColor::sampled(4.12705, 0.920754, 0.839618)],
        ..EditRecipe::default()
    };
    let json = serde_json::to_string(&moved).unwrap();
    for key in [
        "\"cal_blue_sat\":83.0",
        "\"convert_to_grayscale\":true",
        "\"gray_blue\":-44.0",
        "\"point_colors\":[",
    ] {
        assert!(json.contains(key), "{key}: {json}");
    }
    for at_rest in ["cal_red_hue", "cal_shadow_tint", "gray_red", "gray_magenta"] {
        assert!(!json.contains(at_rest), "{at_rest} was written at rest: {json}");
    }
    let back: EditRecipe = serde_json::from_str(&json).unwrap();
    assert_eq!(back, moved, "the skip is lossless");
    assert!(!moved.is_noop());
    assert_eq!(
        moved.calibration(),
        Some([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 83.0])
    );
    assert_eq!(EditRecipe::default().calibration(), None);
    assert_eq!(moved.gray_mixer()[5], -44.0, "the mixer is indexed in HSL_BANDS order");
    let mut r = EditRecipe::default();
    *r.gray_mixer_mut(7).expect("magenta") = 12.0;
    assert_eq!(r.gray_magenta, 12.0);
    assert!(r.gray_mixer_mut(8).is_none());
    let mut wild = EditRecipe {
        cal_red_hue: 400.0,
        gray_aqua: f32::NAN,
        ..EditRecipe::default()
    };
    wild.clamp();
    assert_eq!((wild.cal_red_hue, wild.gray_aqua), (100.0, 0.0));
}

#[test]
fn an_out_of_domain_quarter_turn_folds_rather_than_saturating() {
    for (raw, want) in [(0u8, 0u8), (3, 3), (4, 0), (7, 3), (255, 3)] {
        let mut recipe = EditRecipe {
            quarter_turns: raw,
            ..EditRecipe::default()
        };
        recipe.clamp();
        assert_eq!(recipe.quarter_turns, want, "clamp({raw})");
    }
}

#[test]
fn a_point_color_range_rebuilds_its_windows_about_the_sampled_colour() {
    let base = PointColor::sampled(2.0, 0.5, 0.4);
    let mut same = base.clone();
    same.set_range(0.5);
    for (a, b) in [
        (base.hue_range, same.hue_range),
        (base.sat_range, same.sat_range),
        (base.lum_range, same.lum_range),
    ] {
        for (x, y) in a.iter().zip(b) {
            assert!((x - y).abs() < 1e-6, "the default Range 0.5 lands on the sampled windows: {a:?} vs {b:?}");
        }
    }
    let (mut wide, mut narrow) = (base.clone(), base.clone());
    wide.set_range(1.0);
    narrow.set_range(0.0);
    let full = |w: [f32; 4]| w[2] - w[1];
    for (label, pick) in [
        ("hue", (|p: &PointColor| p.hue_range) as fn(&PointColor) -> [f32; 4]),
        ("sat", |p: &PointColor| p.sat_range),
        ("lum", |p: &PointColor| p.lum_range),
    ] {
        assert!(full(pick(&wide)) > full(pick(&base)) + 0.05, "{label}: {wide:?}");
        assert!(full(pick(&narrow)) < full(pick(&base)) - 0.05, "{label}: {narrow:?}");
        assert!(full(pick(&narrow)) > 0.0, "{label}: the narrowest Range still holds its colour");
    }
    for p in [&wide, &narrow] {
        assert!((p.sat_range[1]..=p.sat_range[2]).contains(&0.5), "centred on the sample: {p:?}");
        assert!((p.lum_range[1]..=p.lum_range[2]).contains(&0.4), "centred on the sample: {p:?}");
        assert!((p.hue_range[1]..=p.hue_range[2]).contains(&0.5), "centred on the sample: {p:?}");
    }
    assert_eq!((wide.range_amount, narrow.range_amount), (1.0, 0.0));
    let mut wild = base.clone();
    wild.set_range(7.0);
    assert_eq!(wild.range_amount, 1.0, "the slider saturates at its top");
}

#[test]
fn an_over_long_rationale_keeps_its_typed_notes_and_discloses_the_cut() {
    use autoshade::rationale::{keys, render_en, Note};
    let notes = vec![
        Note::new(keys::FIT_NOTE_STRENGTH, vec![("pct", "80".into())]),
        Note::plain(keys::FIT_NOTE_WB_WITHHELD_FOREIGN_HUE),
        Note::new(keys::PROPOSAL_LIMITS_DISCARDED, vec![("dropped", "exposure_ev".into())]),
    ];
    let tail = render_en(&notes);
    let prose = "The model explains itself at length.\n".repeat(30_000);
    let original = prose.len() + tail.len();
    let mut r = EditRecipe { rationale: format!("{prose}{tail}"), ..EditRecipe::default() };
    let summary = r.clamp();
    assert!(r.rationale.len() < original, "the ceiling still cuts");
    assert!(r.rationale.ends_with(&tail), "the typed disclosures were dropped");
    assert!(r.rationale.starts_with("[rationale truncated"), "the cut is not disclosed");
    assert!(
        r.rationale.contains(&format!("the original was {original} bytes")),
        "the original length is not recoverable from the string"
    );
    assert!(summary.truncated_string_bytes > 0, "the loss must be reported");
    let body = r.rationale.split("bytes] ").nth(1).expect("the marker and its survivor");
    assert!(body.starts_with("The model explains"), "cut mid-sentence: {:?}", &body[..40]);
    let again = r.clamp();
    assert_eq!(again.truncated_string_bytes, 0, "a clamped rationale is already inside the ceiling");
}

#[test]
fn a_rationale_that_fits_is_left_alone_and_reports_no_loss() {
    let mut r = EditRecipe { rationale: "x".repeat(4_096), ..EditRecipe::default() };
    let summary = r.clamp();
    assert_eq!(r.rationale, "x".repeat(4_096), "an in-budget rationale is untouched");
    assert_eq!(summary.truncated_string_bytes, 0);
}

#[test]
fn a_full_note_vector_survives_the_rationale_ceiling() {
    use autoshade::rationale::{keys, render_en, Note, MAX_NOTES};
    let notes: Vec<Note> = (0..MAX_NOTES)
        .map(|i| Note::new(keys::FIT_NOTE_STRENGTH, vec![("pct", i.to_string())]))
        .collect();
    let tail = render_en(&notes);
    let prose = "The model explains itself at length.\n".repeat(30_000);
    let mut r = EditRecipe { rationale: format!("{prose}{tail}"), ..EditRecipe::default() };
    r.clamp();
    assert!(r.rationale.ends_with(&tail), "a full note vector lost a disclosure to the ceiling");
}

#[test]
fn an_over_cap_dab_stream_is_cut_between_tokens_never_inside_one() {
    let dabs = std::iter::repeat_n("d 0 0", 65_536).collect::<Vec<_>>().join("\n");
    let original = dabs.len();
    assert_eq!(original, 393_215, "premise: the payload really is over the cap");
    let mut r = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Brush {
                name: "brush".into(),
                blend_mode: 0,
                value: 1.0,
                inverted: false,
                strokes: vec![BrushStroke { dabs, ..Default::default() }],
            },
            ..Default::default()
        }],
        ..Default::default()
    };
    let dropped = r.clamp();
    let MaskGeometry::Brush { strokes, .. } = &r.masks[0].mask else { panic!() };
    let kept = &strokes[0].dabs;
    assert!(kept.len() <= 256 * 1024, "the cap is still a bound: {}", kept.len());
    assert!(kept.len() + 7 > 256 * 1024, "the cut gave up more than one token: {}", kept.len());
    assert!(!kept.ends_with('\n'), "storage form joins, never terminates");
    for (i, tok) in kept.split('\n').enumerate() {
        assert_eq!(tok, "d 0 0", "token {i} was cut apart: {tok:?}");
    }
    assert_eq!(dropped.truncated_string_bytes, original - kept.len());
    assert_eq!(dropped.dropped_components, 0, "truncating a stream is not dropping a stroke");
}

#[test]
fn a_single_token_larger_than_the_cap_drops_the_stroke_and_counts_it() {
    let mut r = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Brush {
                name: "brush".into(),
                blend_mode: 0,
                value: 1.0,
                inverted: false,
                strokes: vec![
                    BrushStroke { dabs: format!("d 0 {}", "9".repeat(300_000)), ..Default::default() },
                    BrushStroke { dabs: "r 0.5\nd 0 0".into(), ..Default::default() },
                ],
            },
            ..Default::default()
        }],
        ..Default::default()
    };
    let dropped = r.clamp();
    let MaskGeometry::Brush { strokes, .. } = &r.masks[0].mask else { panic!() };
    assert_eq!(strokes.len(), 1, "the dab-less stroke is gone");
    assert_eq!(strokes[0].dabs, "r 0.5\nd 0 0", "the healthy stroke is untouched");
    assert_eq!(dropped.dropped_components, 1, "and it was disclosed, not swallowed");
}

#[test]
fn absorb_folds_every_count_and_describe_names_only_real_losses() {
    let mut acc = ClampSummary::default();
    acc.absorb(ClampSummary {
        dropped_masks: 1,
        dropped_components: 0,
        truncated_curve_points: 44,
        truncated_string_bytes: 0,
    });
    acc.absorb(ClampSummary {
        dropped_masks: 0,
        dropped_components: 2,
        truncated_curve_points: 1,
        truncated_string_bytes: 7,
    });
    assert_eq!(
        acc,
        ClampSummary {
            dropped_masks: 1,
            dropped_components: 2,
            truncated_curve_points: 45,
            truncated_string_bytes: 7,
        }
    );
    assert_eq!(
        acc.describe(),
        "1 mask(s), 2 mask component(s), 45 curve point(s), 7 string byte(s)"
    );
    let curve_only = ClampSummary { truncated_curve_points: 44, ..Default::default() };
    assert_eq!(
        curve_only.describe(),
        "44 curve point(s)",
        "zero categories stay out of the line"
    );
    assert!(ClampSummary::default().is_empty());
}
