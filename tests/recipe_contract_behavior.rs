use autoshade::recipe::{Crop, CurvePoint, EditRecipe, LocalAdjustment, MaskGeometry};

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
