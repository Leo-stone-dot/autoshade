use autoshade::recipe::{
    AdherenceTier, BrushStroke, ClampSummary, ColourField, CreativeLook, Crop, CurvePoint,
    DirectionAdherence, EditRecipe, MaskComponent,
    GradeStrength, LensProfile, LocalAdjustment, MaskGeometry, MaskWarpCenter, MaskWarpSource,
    MaskRole, PointColor, RangeMask, StrengthTier, CALIB_ERA, COORD_ERA, LR_COMPANION_DEFAULTS,
    LR_RAW_SHARPENING, PARAMETRIC_SPLITS,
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

#[test]
fn a_colour_field_whose_shape_overflows_neither_renders_nor_survives_clamp() {
    let wrapped = ColourField {
        x: usize::MAX / 2 + 1,
        y: 2,
        b: 1,
        grid: Vec::new(),
        amount: 1.0,
        enabled: true,
    };
    assert!(!wrapped.grid_fits_shape(), "an overflowing shape fits no grid");
    assert!(!wrapped.renderable(), "so it is not renderable");
    let mut r = EditRecipe { colour_field: Some(wrapped.clone()), ..EditRecipe::default() };
    r.clamp();
    assert!(r.colour_field.is_none(), "an overflowing field must not survive clamp");

    let sound = ColourField {
        x: 2,
        y: 2,
        b: 2,
        grid: vec![[0.1, 0.0, 0.05, -0.02, 0.0]; 8],
        amount: 0.9,
        enabled: true,
    };
    let mut r = EditRecipe { colour_field: Some(sound.clone()), ..EditRecipe::default() };
    assert_eq!(r.clamp(), ClampSummary::default(), "a sound field costs nothing");
    assert_eq!(r.colour_field.as_ref(), Some(&sound), "and rides through untouched");
    for parked in [
        ColourField { enabled: false, ..sound.clone() },
        ColourField { amount: 0.0, ..sound.clone() },
    ] {
        let mut r = EditRecipe { colour_field: Some(parked.clone()), ..EditRecipe::default() };
        r.clamp();
        assert_eq!(r.colour_field.as_ref(), Some(&parked), "a parked field keeps its shape");
    }
    let mut poisoned = sound.grid.clone();
    poisoned[3][2] = f32::NAN;
    for broken in [
        wrapped,
        ColourField { grid: vec![[0.0; 5]; 7], ..sound.clone() },
        ColourField { x: 0, ..sound.clone() },
        ColourField { grid: poisoned, ..sound.clone() },
    ] {
        let mut r = EditRecipe { colour_field: Some(broken.clone()), ..EditRecipe::default() };
        r.clamp();
        assert!(r.colour_field.is_none(), "{broken:?} must not survive clamp");
    }
    for (amount, want) in [(f32::NAN, 0.0), (7.0, 1.0), (-2.0, 0.0), (0.4, 0.4)] {
        let mut r = EditRecipe {
            colour_field: Some(ColourField { amount, ..sound.clone() }),
            ..EditRecipe::default()
        };
        r.clamp();
        assert_eq!(
            r.colour_field.as_ref().map(|f| f.amount),
            Some(want),
            "amount {amount} is held to the slider"
        );
    }
}

#[test]
fn a_mask_warp_source_covers_every_variant_and_a_legacy_recipe_reads_as_unwarped() {
    let mut seen = MaskWarpSource::ALL.to_vec();
    seen.sort_by_key(|s| format!("{s:?}"));
    seen.dedup();
    assert_eq!(seen.len(), MaskWarpSource::ALL.len(), "ALL repeats a variant");
    for s in MaskWarpSource::ALL {
        assert!(!s.en().is_empty(), "{s:?} has no prose");
    }
    assert_eq!(MaskWarpSource::default(), MaskWarpSource::Absent);
    let legacy: EditRecipe = serde_json::from_str(r#"{"exposure_ev":0.5}"#).unwrap();
    assert!(legacy.lens_profile.mask_warp.is_empty());
    assert_eq!(legacy.lens_profile.mask_warp_src, MaskWarpSource::Absent);
    assert_eq!(legacy.lens_profile.mask_warp_center, None);
}

#[test]
fn a_reader_that_predates_the_warp_frame_refuses_the_recipe_instead_of_dropping_it() {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct PreR29LensProfile {
        #[serde(default)]
        vignette: Vec<f32>,
        #[serde(default)]
        distortion: Vec<f32>,
        #[serde(default)]
        ca_r: Vec<f32>,
        #[serde(default)]
        ca_b: Vec<f32>,
        #[serde(default)]
        vignette_on: bool,
        #[serde(default)]
        distortion_on: bool,
        #[serde(default)]
        ca_on: bool,
    }
    let current = serde_json::to_string(&LensProfile {
        distortion: vec![1.0, 0.95],
        distortion_on: true,
        mask_warp: vec![0.98, 1.02],
        mask_warp_src: MaskWarpSource::CameraMetadata,
        mask_warp_center: Some(MaskWarpCenter {
            stored_px: [4768.0, 3168.0],
            stored_dims: [9504.0, 6336.0],
        }),
        ..LensProfile::default()
    })
    .unwrap();
    assert!(current.contains("\"mask_warp\""), "{current}");
    assert!(
        serde_json::from_str::<PreR29LensProfile>(&current).is_err(),
        "a pre-R29 reader must refuse this recipe, not silently drop the frame"
    );
    let back: LensProfile = serde_json::from_str(&current).unwrap();
    assert_eq!(back.mask_warp, vec![0.98, 1.02]);
    assert_eq!(back.mask_warp_src, MaskWarpSource::CameraMetadata);
    assert_eq!(
        back.mask_warp_center,
        Some(MaskWarpCenter {
            stored_px: [4768.0, 3168.0],
            stored_dims: [9504.0, 6336.0],
        })
    );
}

#[test]
fn a_hand_edited_warp_is_held_to_its_band_and_to_its_own_reason() {
    let mut wild = LensProfile {
        mask_warp: vec![4.0, f32::NAN, 0.1, 1.02],
        mask_warp_src: MaskWarpSource::Lcp,
        ..LensProfile::default()
    };
    wild.clamp();
    assert_eq!(wild.mask_warp, vec![1.3, 0.7, 1.02], "band and NaN drop");
    let mut lying = LensProfile {
        mask_warp: vec![1.02; 16],
        mask_warp_src: MaskWarpSource::FisheyeRefused,
        ..LensProfile::default()
    };
    lying.clamp();
    assert!(lying.mask_warp.is_empty(), "a refusal cannot carry a warp");
    assert_eq!(lying.mask_warp_src, MaskWarpSource::FisheyeRefused, "and keeps its reason");
    let mut stub = LensProfile {
        mask_warp: vec![1.02],
        mask_warp_src: MaskWarpSource::Lcp,
        ..LensProfile::default()
    };
    stub.clamp();
    assert!(stub.mask_warp.is_empty(), "one knot is not a spline");
    assert_eq!(stub.mask_warp_src, MaskWarpSource::Unparseable, "and the tag stops claiming a solve");
}

#[test]
fn a_radial_written_before_midpoint_and_version_existed_still_reads_whole() {
    let mine = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Radial {
                top: 0.3,
                left: 0.35,
                bottom: 0.7,
                right: 0.65,
                feather: 0.5,
                roundness: 0.25,
                flipped: true,
                angle: -12.0,
                midpoint: 37.0,
                mask_version: 3,
            },
            name: "subject".into(),
            exposure_ev: 0.5,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let json = serde_json::to_string(&mine).unwrap();
    let mut doc: serde_json::Value = serde_json::from_str(&json).unwrap();
    let geom = doc["masks"][0]["mask"].as_object_mut().expect("a radial object");
    assert!(geom.remove("midpoint").is_some(), "the writer emitted midpoint: {json}");
    assert!(geom.remove("mask_version").is_some(), "the writer emitted mask_version: {json}");
    let older: EditRecipe = serde_json::from_value(doc).expect("an older exe must still read");
    let MaskGeometry::Radial {
        top, left, bottom, right, feather, roundness, flipped, angle, midpoint, mask_version,
    } = older.masks[0].mask
    else {
        panic!("expected a radial, got {:?}", older.masks[0].mask);
    };
    assert_eq!(
        (top, left, bottom, right, feather, roundness, flipped, angle),
        (0.3, 0.35, 0.7, 0.65, 0.5, 0.25, true, -12.0),
        "the rest of the geometry is untouched"
    );
    assert_eq!(older.masks[0].exposure_ev, 0.5, "and so is the adjustment");
    assert_eq!(midpoint, 50.0, "an absent Midpoint is ACR's 50");
    assert_eq!(mask_version, 2, "an absent Version is Lightroom's 2");
}

#[test]
fn an_unknown_field_on_a_mask_geometry_is_a_refusal_that_names_it() {
    let radial = |extra: &str| {
        format!(
            r#"{{"masks":[{{"name":"subject","mask":{{"kind":"radial","top":0.3,"left":0.35,
               "bottom":0.7,"right":0.65,"feather":0.5,"roundness":0.0,"flipped":false,
               "angle":0.0,"midpoint":50.0,"mask_version":2{extra}}}}}]}}"#
        )
    };
    let ok: EditRecipe = serde_json::from_str(&radial("")).expect("the known shape parses");
    assert!(matches!(ok.masks[0].mask, MaskGeometry::Radial { .. }));
    let e = serde_json::from_str::<EditRecipe>(&radial(r#","quarter_turns":1"#))
        .expect_err("an unknown radial field must refuse the recipe, not be dropped");
    assert!(e.to_string().contains("quarter_turns"), "the refusal must name the field: {e}");
    let range = |extra: &str| {
        format!(
            r#"{{"masks":[{{"name":"sky","range":{{"kind":"luminance","lo_outer":0.0,
               "lo":0.2,"hi":0.8,"hi_outer":1.0{extra}}}}}]}}"#
        )
    };
    assert!(serde_json::from_str::<EditRecipe>(&range("")).is_ok(), "premise: it parses");
    let e = serde_json::from_str::<EditRecipe>(&range(r#","depth_lo":0.1"#))
        .expect_err("an unknown range-mask field must refuse too");
    assert!(e.to_string().contains("depth_lo"), "the refusal must name the field: {e}");
}

#[test]
fn a_clamped_recipe_survives_a_json_round_trip() {
    let mut recipe = EditRecipe {
        exposure_ev: 0.35,
        contrast: 12.0,
        highlights: -40.0,
        shadows: 25.0,
        temperature_k: Some(5600.0),
        vibrance: 18.0,
        crop: Some(Crop { left: 0.05, top: 0.0, right: 0.95, bottom: 1.0 }),
        tone_curve: vec![
            CurvePoint { input: 0, output: 8 },
            CurvePoint { input: 255, output: 247 },
        ],
        rationale: "Slightly underexposed; recovered sky, lifted shadows.".into(),
        confidence: 0.82,
        ..EditRecipe::default()
    };
    recipe.clamp();
    let json = serde_json::to_string_pretty(&recipe).unwrap();
    let back: EditRecipe = serde_json::from_str(&json).unwrap();
    assert_eq!(recipe, back);
}

#[test]
fn a_recipe_that_omits_controls_reads_them_as_neutral() {
    let json = r#"{ "exposure_ev": 0.5, "rationale": "brighten", "confidence": 0.9 }"#;
    let recipe: EditRecipe = serde_json::from_str(json).unwrap();
    assert_eq!(recipe.exposure_ev, 0.5);
    assert_eq!(recipe.contrast, 0.0);
    assert_eq!(recipe.temperature_k, None);
    assert_eq!(recipe.version, CALIB_ERA);
}

#[test]
fn clamp_pulls_out_of_range_sliders_back_into_their_bands() {
    let mut recipe = EditRecipe {
        contrast: 999.0,
        exposure_ev: -42.0,
        lens_distortion: -250.0,
        ..EditRecipe::default()
    };
    recipe.clamp();
    assert_eq!(recipe.contrast, 100.0);
    assert_eq!(recipe.exposure_ev, -5.0);
    assert_eq!(recipe.lens_distortion, -100.0);
}

#[test]
fn a_mask_tint_round_trips_and_clamps_to_its_bands() {
    let mut r = EditRecipe::default();
    r.masks.push(LocalAdjustment { toning_hue: 231.0, toning_amount: 73.0, ..LocalAdjustment::default() });
    let back: EditRecipe = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
    assert_eq!((back.masks[0].toning_hue, back.masks[0].toning_amount), (231.0, 73.0));
    let mut wild = back.clone();
    wild.masks[0].toning_hue = 370.0;
    wild.masks[0].toning_amount = 140.0;
    wild.clamp();
    assert_eq!((wild.masks[0].toning_hue, wild.masks[0].toning_amount), (360.0, 100.0));
    wild.masks[0].toning_hue = f32::NAN;
    wild.masks[0].toning_amount = -5.0;
    wild.clamp();
    assert_eq!((wild.masks[0].toning_hue, wild.masks[0].toning_amount), (0.0, 0.0));
}

#[test]
fn a_local_hue_and_sharpness_default_in_and_only_touch_mask_bearing_recipes() {
    let old = r#"{"version":2,"masks":[{"mask":{"kind":"linear","zero_x":0.5,
        "zero_y":0.0,"full_x":0.5,"full_y":0.4},"name":"sky","exposure_ev":-0.4}]}"#;
    let back: EditRecipe = serde_json::from_str(old).expect("an old recipe.json still loads");
    assert_eq!(back.masks[0].hue, 0.0);
    assert_eq!(back.masks[0].sharpness, 0.0);
    assert_eq!(back.masks[0].exposure_ev, -0.4, "with its own values intact");
    assert_eq!((back.masks[0].toning_hue, back.masks[0].toning_amount), (0.0, 0.0));
    let bare = serde_json::to_string(&EditRecipe::default()).unwrap();
    assert!(!bare.contains("\"hue\":0.0"), "no mask means no new key: {bare}");
    assert!(!bare.contains("\"sharpness\""), "no mask means no new key: {bare}");
    let with_mask = serde_json::to_string(&back).unwrap();
    assert!(with_mask.contains("\"hue\":0.0") && with_mask.contains("\"sharpness\":0.0"));
}

#[test]
fn a_bitmap_mask_round_trips_under_its_own_tag_and_clamps_untouched() {
    let mut r = EditRecipe::default();
    r.masks.push(LocalAdjustment {
        mask: MaskGeometry::Bitmap { path: "out/photo.mask1.png".into() },
        exposure_ev: -0.8,
        ..LocalAdjustment::default()
    });
    let j = serde_json::to_string(&r).unwrap();
    assert!(j.contains(r#""kind":"bitmap""#), "tagged form: {j}");
    assert!(j.contains("out/photo.mask1.png"));
    let back: EditRecipe = serde_json::from_str(&j).unwrap();
    assert_eq!(r, back);
    let mut c = back.clone();
    c.clamp();
    assert_eq!(c.masks[0].mask, r.masks[0].mask);
}

#[test]
fn clamp_reports_discarded_components_and_zeroes_for_a_clean_recipe() {
    let mut crowded = EditRecipe {
        masks: vec![LocalAdjustment {
            components: vec![MaskComponent::default(); 17],
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let dropped = crowded.clamp();
    assert_eq!(dropped.dropped_masks, 0);
    assert_eq!(dropped.dropped_components, 1);
    assert_eq!(crowded.masks[0].components.len(), 16);
    let mut clean = EditRecipe::default();
    assert_eq!(clean.clamp(), ClampSummary::default());
}

#[test]
fn clamp_counts_curve_points_and_the_rationale_marker_inside_its_ceiling() {
    let original = 700_000;
    let mut r = EditRecipe {
        tone_curve: (0..300u32)
            .map(|i| CurvePoint { input: (i % 256) as u8, output: 0 })
            .collect(),
        rationale: "x".repeat(original),
        ..EditRecipe::default()
    };
    let d = r.clamp();
    assert_eq!(d.truncated_curve_points, 44, "300 points over the 256 cap");
    let ceiling = r.rationale.len();
    let marker = format!(
        "[rationale truncated at the {ceiling}-byte ceiling; the original was {original} bytes] "
    );
    assert!(r.rationale.starts_with(&marker), "the marker names its own ceiling: {marker}");
    assert_eq!(d.truncated_string_bytes, original - (ceiling - marker.len()));
    assert!(!d.is_empty(), "curve/string loss alone must flip is_empty");
}

#[test]
fn the_default_recipe_serialises_byte_for_byte_as_its_fixture() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/fixtures/default-recipe.json");
    let golden = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let now = format!(
        "{}\n",
        serde_json::to_string_pretty(&EditRecipe::default()).expect("the default serializes")
    );
    if now != golden {
        let at = now
            .lines()
            .zip(golden.lines())
            .position(|(a, b)| a != b)
            .map(|i| {
                format!(
                    "line {}: now {:?}, fixture {:?}",
                    i + 1,
                    now.lines().nth(i).unwrap_or(""),
                    golden.lines().nth(i).unwrap_or("")
                )
            })
            .unwrap_or_else(|| {
                format!(
                    "same prefix, different length: now {} lines, fixture {} lines",
                    now.lines().count(),
                    golden.lines().count()
                )
            });
        panic!(
            "the default recipe's serialization changed - {at}
             If the change is intended, re-bless src/fixtures/default-recipe.json in the same commit."
        );
    }
}

#[test]
fn sharpening_renders_lightrooms_raw_forty_and_nothing_on_a_baked_raster() {
    let mut r = EditRecipe::default();
    assert_eq!(LR_RAW_SHARPENING, 40.0);
    assert_eq!(r.capture_sharpening(true), 40.0, "a RAW holding no value renders at Lightroom's 40");
    assert_eq!(r.capture_sharpening(false), 0.0, "a baked raster renders unsharpened");
    r.set_resolved("sharpening", 0.0);
    assert_eq!(r.capture_sharpening(true), 0.0, "a real 0 on a RAW");
    assert_eq!(r.explicit_zero, vec!["sharpening".to_string()]);
    r.set_resolved("sharpening", 70.0);
    assert_eq!((r.capture_sharpening(true), r.capture_sharpening(false)), (70.0, 70.0));
    assert!(r.explicit_zero.is_empty());
    r.clear_resolved("sharpening");
    assert_eq!((r.sharpening, r.capture_sharpening(true)), (0.0, 40.0), "cleared: absent again");
}

#[test]
fn a_companion_reads_lightrooms_default_until_a_zero_is_made_explicit() {
    let mut r = EditRecipe::default();
    for (name, default) in LR_COMPANION_DEFAULTS {
        assert_eq!(r.resolved(name), default, "{name}: absent renders at Lightroom's default");
    }
    assert_eq!(r.resolved("sharpen_mask"), 0.0, "a non-companion has no default");
    let bare = serde_json::to_string(&r).unwrap();
    assert!(!bare.contains("explicit_zero"), "no explicit zero, no key: {bare}");
    r.set_resolved("sharpen_detail", 0.0);
    r.set_resolved("nr_detail", 30.0);
    assert_eq!(r.resolved("sharpen_detail"), 0.0, "a real 0");
    assert_eq!(r.resolved("nr_detail"), 30.0);
    assert_eq!(r.explicit_zero, vec!["sharpen_detail".to_string()]);
    let json = serde_json::to_string(&r).unwrap();
    let back: EditRecipe = serde_json::from_str(&json).unwrap();
    assert_eq!(back.resolved("sharpen_detail"), 0.0, "the zero survives recipe.json: {json}");
    r.set_resolved("sharpen_detail", 10.0);
    assert!(r.explicit_zero.is_empty());
    r.clear_resolved("sharpen_detail");
    assert_eq!(r.resolved("sharpen_detail"), 25.0);
    let mut hand = EditRecipe {
        grain_size: 40.0,
        explicit_zero: ["nr_detail", "grain_size", "not_a_control", "color_nr_smooth", "nr_detail"]
            .map(String::from)
            .to_vec(),
        ..EditRecipe::default()
    };
    hand.clamp();
    assert_eq!(
        hand.explicit_zero,
        ["color_nr_smooth", "nr_detail"].map(String::from).to_vec(),
        "clamp keeps only real companions that are zero, sorted and once each"
    );
}

#[test]
fn a_non_finite_range_drops_the_whole_mask_on_clamp() {
    let mut recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            range: Some(RangeMask::Luminance {
                lo_outer: 0.0,
                lo: f32::NAN,
                hi: 0.8,
                hi_outer: 1.0,
            }),
            exposure_ev: 1.0,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    recipe.clamp();
    assert!(recipe.masks.is_empty(), "a mask whose range cannot be read is not kept");
}

#[test]
fn every_mask_role_has_a_tag_and_round_trips() {
    let all = [
        (MaskRole::Custom, "custom", "custom"),
        (MaskRole::ZoneSky, "sky", "zone_sky"),
        (MaskRole::ZoneLand, "land", "zone_land"),
        (MaskRole::Face, "face", "face"),
        (MaskRole::Eyes, "eyes", "eyes"),
        (MaskRole::Skin, "skin", "skin"),
        (MaskRole::Background, "background", "background"),
    ];
    let tags: std::collections::HashSet<&str> = all.iter().map(|(r, _, _)| r.tag()).collect();
    assert_eq!(tags.len(), all.len(), "tags are distinct");
    for (role, tag, json) in all {
        assert_eq!(role.tag(), tag);
        assert_eq!(MaskRole::from_tag(tag), Some(role));
        assert_eq!(serde_json::to_string(&role).unwrap(), format!("\"{json}\""));
        let m = LocalAdjustment { role, ..LocalAdjustment::default() };
        let back: LocalAdjustment =
            serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
        assert_eq!(back.role, role);
        assert_eq!(role.en_name().is_none(), role == MaskRole::Custom, "{role:?}");
    }
    assert_eq!(MaskRole::from_tag("hair"), None);
    assert!(
        [MaskRole::Face, MaskRole::Eyes, MaskRole::Skin, MaskRole::Background]
            .iter()
            .all(|r| !r.is_zone())
    );
}

#[test]
fn a_reader_that_predates_the_portrait_roles_refuses_one_by_name() {
    #[derive(Debug, serde::Deserialize)]
    #[serde(rename_all = "snake_case")]
    #[allow(dead_code)]
    enum OldMaskRole {
        Custom,
        ZoneSky,
        ZoneLand,
    }
    for role in [MaskRole::Face, MaskRole::Eyes, MaskRole::Skin, MaskRole::Background] {
        let json = serde_json::to_string(&role).unwrap();
        let why = serde_json::from_str::<OldMaskRole>(&json).unwrap_err().to_string();
        assert!(why.contains("unknown variant") && why.contains(role.tag()), "{why}");
    }
    for role in [MaskRole::Custom, MaskRole::ZoneSky, MaskRole::ZoneLand] {
        assert!(serde_json::from_str::<OldMaskRole>(&serde_json::to_string(&role).unwrap()).is_ok());
    }
}

#[test]
fn warmth_is_an_octave_either_side_of_the_as_shot_temperature() {
    let shot = EditRecipe { as_shot_k: Some(5000.0), ..EditRecipe::default() };
    assert_eq!(shot.warmth(), 0.0, "no custom white balance reads 0");
    assert_eq!(shot.kelvin_at_warmth(0.0), 5000.0);
    assert_eq!(shot.kelvin_at_warmth(100.0), 10000.0);
    assert_eq!(shot.kelvin_at_warmth(-100.0), 2500.0);
    for w in [-80.0, -33.0, 0.0, 12.0, 64.0] {
        let r = EditRecipe { temperature_k: Some(shot.kelvin_at_warmth(w)), ..shot.clone() };
        assert!((r.warmth() - w).abs() < 1e-3, "{w}: {}", r.warmth());
    }
    assert_eq!(EditRecipe::default().kelvin_at_warmth(0.0), 5500.0);
    let cold = EditRecipe { as_shot_k: Some(3000.0), ..EditRecipe::default() };
    assert_eq!(cold.kelvin_at_warmth(-100.0), 2000.0);
    assert_eq!(EditRecipe { temperature_k: Some(40000.0), ..shot }.warmth(), 100.0);
}
