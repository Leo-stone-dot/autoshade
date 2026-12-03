use autoshade::recipe::{
    BrushStroke, ColourField, Crop, EditRecipe, LocalAdjustment, MaskComponent, MaskGeometry,
    RangeMask,
};
use autoshade::render::{
    MaskFrame, compose_orientation, inscribed_dims, mask_coverage, orient_point,
    orient_recipe_coords, orient_vector, quarter_turn_orientation, quarter_turns_between,
    recipe_has_frame_coords, shift_luma_raster, shift_recipe_coords,
};
use autoshade::retouch::{RetouchArea, RetouchShape};
use image::{DynamicImage, Rgb, RgbImage};
use rawler::decoders::Orientation;

mod support;

const SRGB_CAMERA_MATRIX: [f32; 9] = [
    3.2406, -1.5372, -0.4986, -0.9689, 1.8758, 0.0415, 0.0557, -0.2040, 1.0570,
];
const STATES: [Orientation; 8] = [
    Orientation::Normal,
    Orientation::HorizontalFlip,
    Orientation::Rotate180,
    Orientation::VerticalFlip,
    Orientation::Transpose,
    Orientation::Rotate90,
    Orientation::Transverse,
    Orientation::Rotate270,
];
const W: usize = 16;
const H: usize = 12;

fn unsharpened() -> EditRecipe {
    EditRecipe {
        sharpening: 0.0,
        explicit_zero: vec!["sharpening".to_string()],
        ..EditRecipe::default()
    }
}

/// A DNG whose four corners carry four far-apart colours and whose interior
/// blends between them, rendered through the public path under `o`.
fn render_state(tree: &support::TempTree, o: Orientation) -> RgbImage {
    let cfa = rawler::cfa::CFA::new("RGGB");
    let mosaic: Vec<u16> = (0..W * H)
        .map(|i| {
            let (row, col) = (i / W, i % W);
            let fx = col as f32 / (W - 1) as f32;
            let fy = row as f32 / (H - 1) as f32;
            let top = mix([0.04, 0.04, 0.04], [0.90, 0.06, 0.06], fx);
            let bottom = mix([0.06, 0.90, 0.06], [0.06, 0.06, 0.90], fx);
            let colour = mix(top, bottom, fy);
            (colour[cfa.color_at(row, col)] * 4095.0).round() as u16
        })
        .collect();
    let path = tree.path().join(format!("{o:?}.dng"));
    std::fs::write(
        &path,
        support::synthetic_dng_with(
            W,
            H,
            o,
            None,
            Some(SRGB_CAMERA_MATRIX),
            0,
            Some(mosaic),
            Some("RGGB"),
            None,
        ),
    )
    .unwrap();
    autoshade::render::render_to_image(&path, &unsharpened(), None, None)
        .unwrap()
        .to_rgb8()
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Corner indices: 0 = top-left, 1 = top-right, 2 = bottom-left, 3 = bottom-right.
fn corners(img: &RgbImage) -> [Rgb<u8>; 4] {
    let (w, h) = (img.width() - 1, img.height() - 1);
    [
        *img.get_pixel(0, 0),
        *img.get_pixel(w, 0),
        *img.get_pixel(0, h),
        *img.get_pixel(w, h),
    ]
}

fn distance(a: &Rgb<u8>, b: &Rgb<u8>) -> u32 {
    (0..3)
        .map(|i| u32::from(a[i].abs_diff(b[i])).pow(2))
        .sum()
}

fn nearest(reference: &[Rgb<u8>; 4], pixel: &Rgb<u8>) -> usize {
    (0..4)
        .min_by_key(|&i| distance(&reference[i], pixel))
        .unwrap()
}

/// Where each source corner lands, hand-derived from the EXIF definitions
/// (Rotate90 is CLOCKWISE, Transpose mirrors on the main diagonal).
fn corner_landing(o: Orientation) -> [usize; 4] {
    match o {
        Orientation::Normal | Orientation::Unknown => [0, 1, 2, 3],
        Orientation::HorizontalFlip => [1, 0, 3, 2],
        Orientation::Rotate180 => [3, 2, 1, 0],
        Orientation::VerticalFlip => [2, 3, 0, 1],
        Orientation::Transpose => [0, 2, 1, 3],
        Orientation::Rotate90 => [1, 3, 0, 2],
        Orientation::Transverse => [3, 1, 2, 0],
        Orientation::Rotate270 => [2, 0, 3, 1],
    }
}

#[test]
fn every_exif_orientation_lands_each_corner_where_its_definition_says() {
    let tree = support::TempTree::new("orientation-corners");
    let normal = corners(&render_state(&tree, Orientation::Normal));
    for o in STATES {
        let landed = corners(&render_state(&tree, o));
        let want = corner_landing(o);
        for source in 0..4 {
            assert_eq!(
                nearest(&normal, &landed[want[source]]),
                source,
                "{o:?}: source corner {source} should land at {}",
                want[source]
            );
        }
    }
}

#[test]
fn a_transposing_exif_state_swaps_the_rendered_dimensions() {
    let tree = support::TempTree::new("orientation-dims");
    for o in STATES {
        let img = render_state(&tree, o);
        let transposes = matches!(
            o,
            Orientation::Transpose
                | Orientation::Rotate90
                | Orientation::Transverse
                | Orientation::Rotate270
        );
        let want = if transposes { (H as u32, W as u32) } else { (W as u32, H as u32) };
        assert_eq!((img.width(), img.height()), want, "{o:?}");
    }
}

#[test]
fn a_saved_point_lands_on_the_pixel_the_render_put_it_on() {
    let tree = support::TempTree::new("orientation-point");
    let normal = render_state(&tree, Orientation::Normal);
    for o in STATES {
        let turned = render_state(&tree, o);
        let (dw, dh) = turned.dimensions();
        for y in 0..H as u32 {
            for x in 0..W as u32 {
                let (u, v) = orient_point(
                    o,
                    (x as f32 + 0.5) / W as f32,
                    (y as f32 + 0.5) / H as f32,
                );
                let dx = ((u * dw as f32) as u32).min(dw - 1);
                let dy = ((v * dh as f32) as u32).min(dh - 1);
                assert_eq!(
                    turned.get_pixel(dx, dy),
                    normal.get_pixel(x, y),
                    "{o:?}: source ({x},{y}) should land at ({dx},{dy})"
                );
            }
        }
    }
}

#[test]
fn a_user_turn_composes_after_the_exif_state_on_the_same_points() {
    for exif in STATES.iter().copied().chain([Orientation::Unknown]) {
        for turns in 0u8..4 {
            let composed = compose_orientation(exif, turns);
            assert_ne!(composed, Orientation::Unknown, "{exif:?} + {turns}");
            for (u, v) in [(0.0f32, 0.0f32), (0.13, 0.87), (1.0, 0.25), (-0.4, 1.6)] {
                let (a, b) = orient_point(exif, u, v);
                let want = orient_point(quarter_turn_orientation(turns), a, b);
                let got = orient_point(composed, u, v);
                assert!(
                    (got.0 - want.0).abs() < 1e-6 && (got.1 - want.1).abs() < 1e-6,
                    "{exif:?} then {turns} turns = {composed:?}: ({u},{v}) -> {got:?}, \
                     but applying them in order gives {want:?}"
                );
            }
        }
    }
}

#[test]
fn quarter_turns_between_answers_exactly_when_a_turn_can_reach_the_target() {
    let mut reachable = 0;
    for exif in STATES {
        for want in STATES {
            match quarter_turns_between(exif, want) {
                Some(turns) => {
                    assert!(turns < 4, "{exif:?} -> {want:?}: {turns} is not a quarter turn");
                    assert_eq!(compose_orientation(exif, turns), want, "{exif:?} -> {want:?}");
                    reachable += 1;
                }
                None => assert!(
                    compose_orientation(exif, 0) != want
                        && compose_orientation(exif, 1) != want
                        && compose_orientation(exif, 2) != want
                        && compose_orientation(exif, 3) != want,
                    "{exif:?} -> {want:?} refused, but a turn reaches it"
                ),
            }
        }
    }
    assert_eq!(reachable, 32, "the rotation subgroup has index two");
    assert_eq!(
        quarter_turns_between(Orientation::Rotate270, Orientation::Normal),
        Some(1),
        "a portrait capture under a sidecar declaring 1 is one clockwise turn"
    );
    assert_eq!(quarter_turns_between(Orientation::Unknown, Orientation::Normal), Some(0));
}

#[test]
fn every_orientation_is_undone_by_its_inverse_point_map() {
    for (o, inverse) in [
        (Orientation::Normal, Orientation::Normal),
        (Orientation::Unknown, Orientation::Unknown),
        (Orientation::HorizontalFlip, Orientation::HorizontalFlip),
        (Orientation::VerticalFlip, Orientation::VerticalFlip),
        (Orientation::Rotate180, Orientation::Rotate180),
        (Orientation::Transpose, Orientation::Transpose),
        (Orientation::Transverse, Orientation::Transverse),
        (Orientation::Rotate90, Orientation::Rotate270),
        (Orientation::Rotate270, Orientation::Rotate90),
    ] {
        for (u, v) in [(0.0f32, 0.0f32), (0.13, 0.87), (1.0, 0.0), (-0.4, 1.6)] {
            let (a, b) = orient_point(o, u, v);
            let (back_u, back_v) = orient_point(inverse, a, b);
            assert!(
                (back_u - u).abs() < 1e-6 && (back_v - v).abs() < 1e-6,
                "{o:?} then {inverse:?} moved ({u},{v}) to ({back_u},{back_v})"
            );
        }
    }
}

#[test]
fn orient_vector_is_the_displacement_orient_point_produces() {
    let (dx, dy) = (-0.003_367f32, 0.003_157f32);
    for o in STATES.iter().copied().chain([Orientation::Unknown]) {
        for (px, py) in [(0.0f32, 0.0f32), (0.3, 0.7), (1.0, 0.25)] {
            let (ax, ay) = orient_point(o, px + dx, py + dy);
            let (bx, by) = orient_point(o, px, py);
            let (vx, vy) = orient_vector(o, dx, dy);
            assert!(
                (ax - bx - vx).abs() < 1e-6 && (ay - by - vy).abs() < 1e-6,
                "{o:?} at ({px},{py}): ({},{}) but orient_vector gives ({vx},{vy})",
                ax - bx,
                ay - by
            );
        }
    }
}

fn radial() -> MaskGeometry {
    MaskGeometry::Radial {
        top: 0.15,
        left: 0.30,
        bottom: 0.55,
        right: 0.90,
        feather: 0.4,
        roundness: 0.0,
        flipped: false,
        angle: 37.0,
        midpoint: 50.0,
        mask_version: 2,
    }
}

fn brush() -> BrushStroke {
    BrushStroke {
        radius: 0.05,
        dabs: "r 0.050000\nd 0.500000 0.500000\nf 1.000000\nd 0.600000 0.400000".into(),
        ..BrushStroke::default()
    }
}

#[test]
fn a_turned_radial_mask_covers_exactly_the_turned_pixels() {
    const N: u32 = 201;
    let reference = DynamicImage::ImageRgb8(RgbImage::from_pixel(N, N, Rgb([128; 3])));
    let base = LocalAdjustment { mask: radial(), ..LocalAdjustment::default() };
    let before = mask_coverage(&base, &reference, MaskFrame::AsRendered);
    for o in STATES.iter().copied().filter(|o| !matches!(o, Orientation::Normal)) {
        let mut recipe =
            EditRecipe { masks: vec![base.clone()], ..EditRecipe::default() };
        assert!(orient_recipe_coords(&mut recipe, o, None));
        let after = mask_coverage(&recipe.masks[0], &reference, MaskFrame::AsRendered);
        for y in 0..N {
            for x in 0..N {
                let (u, v) = ((x as f32 + 0.5) / N as f32, (y as f32 + 0.5) / N as f32);
                let (u2, v2) = orient_point(o, u, v);
                let x2 = ((u2 * N as f32) as u32).min(N - 1);
                let y2 = ((v2 * N as f32) as u32).min(N - 1);
                let want = i32::from(before.get_pixel(x, y)[0]);
                let got = i32::from(after.get_pixel(x2, y2)[0]);
                assert!(
                    (want - got).abs() <= 3,
                    "{o:?}: coverage at ({u:.3},{v:.3}) was {want}, at the turned point ({u2:.3},{v2:.3}) it is {got}"
                );
            }
        }
    }
}

#[test]
fn a_turned_colour_field_transposes_its_cells_and_comes_back() {
    let (fx, fy, fb) = (4usize, 3usize, 2usize);
    let field = ColourField {
        x: fx,
        y: fy,
        b: fb,
        grid: (0..fx * fy * fb).map(|i| [i as f32, 0.0, 0.0, 0.0, 0.0]).collect(),
        amount: 1.0,
        enabled: true,
    };
    for (there, back) in [
        (Orientation::Rotate90, Orientation::Rotate270),
        (Orientation::Rotate270, Orientation::Rotate90),
        (Orientation::Transpose, Orientation::Transpose),
        (Orientation::Rotate180, Orientation::Rotate180),
    ] {
        let mut recipe = EditRecipe { colour_field: Some(field.clone()), ..EditRecipe::default() };
        assert!(orient_recipe_coords(&mut recipe, there, None));
        let turned = recipe.colour_field.clone().expect("the field survives the turn");
        let swaps = matches!(
            there,
            Orientation::Transpose | Orientation::Rotate90 | Orientation::Transverse | Orientation::Rotate270
        );
        assert_eq!(
            (turned.x, turned.y),
            if swaps { (fy, fx) } else { (fx, fy) },
            "{there:?}: the axis lengths follow the frame"
        );
        assert_eq!(turned.grid.len(), fx * fy * fb, "no vertex was lost or invented");
        assert!(orient_recipe_coords(&mut recipe, back, None));
        assert_eq!(
            recipe.colour_field.as_ref().expect("still there"),
            &field,
            "{there:?} then {back:?} must be the identity on the grid"
        );
    }
}

fn coordinate_recipe() -> EditRecipe {
    EditRecipe {
        crop: Some(Crop { left: 0.1, top: 0.2, right: 0.8, bottom: 0.9 }),
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.0, full_x: 0.5, full_y: 0.45 },
            components: vec![MaskComponent { geometry: radial(), ..MaskComponent::default() }],
            range: Some(RangeMask::Color { r: 0.2, g: 0.4, b: 0.9, amount: 0.5, px: 0.25, py: 0.75 }),
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    }
}

#[test]
fn a_normal_photo_keeps_every_recipe_coordinate() {
    for o in [Orientation::Normal, Orientation::Unknown] {
        let mut recipe = coordinate_recipe();
        assert!(!orient_recipe_coords(&mut recipe, o, None), "{o:?} must report no move");
        assert_eq!(recipe, coordinate_recipe(), "{o:?} must not touch a coordinate");
    }
}

#[test]
fn a_quarter_turn_moves_the_crop_to_the_hand_derived_rectangle() {
    let mut recipe = coordinate_recipe();
    assert!(orient_recipe_coords(&mut recipe, Orientation::Rotate270, None));
    assert_ne!(recipe, coordinate_recipe(), "a quarter turn must move the geometry");
    let crop = recipe.crop.expect("crop survives");
    for (got, want, what) in [
        (crop.left, 0.2, "left"),
        (crop.right, 0.9, "right"),
        (crop.top, 0.2, "top"),
        (crop.bottom, 0.9, "bottom"),
    ] {
        assert!((got - want).abs() < 1e-6, "crop {what}: {got} != {want} ({crop:?})");
    }
}

#[test]
fn a_quarter_turn_and_its_inverse_restore_the_recipe() {
    let mut recipe = coordinate_recipe();
    assert!(orient_recipe_coords(&mut recipe, Orientation::Rotate270, None));
    assert!(orient_recipe_coords(&mut recipe, Orientation::Rotate90, None));
    let (got, want) = (recipe.crop.unwrap(), coordinate_recipe().crop.unwrap());
    assert!(
        (got.left - want.left).abs() < 1e-6
            && (got.top - want.top).abs() < 1e-6
            && (got.right - want.right).abs() < 1e-6
            && (got.bottom - want.bottom).abs() < 1e-6,
        "crop round trip: {got:?} vs {want:?}"
    );
    let (MaskGeometry::Linear { zero_x, zero_y, full_x, full_y }, MaskGeometry::Linear { zero_x: a, zero_y: b, full_x: c, full_y: d }) =
        (&recipe.masks[0].mask, &coordinate_recipe().masks[0].mask)
    else {
        panic!("linear geometry survives")
    };
    assert!(
        (zero_x - a).abs() < 1e-6
            && (zero_y - b).abs() < 1e-6
            && (full_x - c).abs() < 1e-6
            && (full_y - d).abs() < 1e-6,
        "linear round trip"
    );
    let Some(RangeMask::Color { px, py, .. }) = recipe.masks[0].range else {
        panic!("range survives")
    };
    assert!((px - 0.25).abs() < 1e-6 && (py - 0.75).abs() < 1e-6, "range point round trip");
}

#[test]
fn the_straightened_frame_is_symmetric_under_a_dimension_swap() {
    for (w, h) in [(9504.0f32, 6336.0f32), (6336.0, 9504.0), (4000.0, 4000.0), (100.0, 3000.0)] {
        for deg in [0.5f32, 2.5, -2.5, 30.0, -44.0, 44.0, 45.0, -45.0] {
            let (a, b) = inscribed_dims(w, h, deg);
            let (c, d) = inscribed_dims(h, w, deg);
            let close = |x: f32, y: f32| (x - y).abs() <= 1e-3 * x.abs().max(1.0);
            assert!(
                close(a, d) && close(b, c),
                "inscribed_dims({w},{h},{deg}) = ({a},{b}) but ({h},{w}) = ({c},{d})"
            );
        }
    }
}

#[test]
fn only_a_mirror_reverses_the_straighten_angle() {
    let seed = |deg: f32| EditRecipe {
        straighten_deg: deg,
        crop: Some(Crop { left: 0.1, top: 0.2, right: 0.8, bottom: 0.9 }),
        ..EditRecipe::default()
    };
    for deg in [2.5f32, -44.0] {
        for o in [Orientation::Rotate90, Orientation::Rotate180, Orientation::Rotate270] {
            let mut recipe = seed(deg);
            assert!(orient_recipe_coords(&mut recipe, o, None));
            assert_eq!(recipe.straighten_deg, deg, "{o:?} must not touch the tilt");
        }
        for o in [
            Orientation::HorizontalFlip,
            Orientation::VerticalFlip,
            Orientation::Transpose,
            Orientation::Transverse,
        ] {
            let mut recipe = seed(deg);
            assert!(orient_recipe_coords(&mut recipe, o, None));
            assert_eq!(recipe.straighten_deg, -deg, "{o:?} must reverse the tilt");
            assert!(orient_recipe_coords(&mut recipe, o, None));
            assert_eq!(recipe.straighten_deg, deg, "{o:?} twice is the identity");
        }
    }
}

#[test]
fn a_raster_mask_path_survives_turns_and_translations() {
    let recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap { path: "sky.png".into() },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    assert!(!recipe_has_frame_coords(&recipe), "a raster-only recipe has no turnable coordinate");
    let mut turned = recipe.clone();
    orient_recipe_coords(&mut turned, Orientation::Rotate270, None);
    assert_eq!(turned, recipe, "the raster path must survive byte-for-byte under a turn");
    let mut moved = recipe.clone();
    assert!(shift_recipe_coords(&mut moved, 0.01, 0.02));
    assert_eq!(moved, recipe, "and under a translation");
}

fn translation_recipe() -> EditRecipe {
    EditRecipe {
        crop: Some(Crop { left: 0.0, top: 0.2, right: 0.8, bottom: 1.0 }),
        straighten_deg: 3.0,
        masks: vec![LocalAdjustment {
            mask: radial(),
            components: vec![
                MaskComponent {
                    geometry: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.0, full_x: 0.5, full_y: 0.45 },
                    ..MaskComponent::default()
                },
                MaskComponent {
                    geometry: MaskGeometry::Brush {
                        name: "Brush 1".into(),
                        blend_mode: 0,
                        value: 1.0,
                        inverted: false,
                        strokes: vec![brush()],
                    },
                    ..MaskComponent::default()
                },
                MaskComponent {
                    geometry: MaskGeometry::AiMask {
                        name: "Sky 1".into(),
                        subtype: 2,
                        ref_x: 0.25,
                        ref_y: 0.10,
                        blend_mode: 0,
                        value: 1.0,
                        inverted: false,
                        mask_version: 1,
                        provenance: Vec::new(),
                        gesture: vec![brush()],
                        raster: Some("alpha.png".into()),
                    },
                    ..MaskComponent::default()
                },
            ],
            range: Some(RangeMask::Color { r: 0.2, g: 0.4, b: 0.9, amount: 0.5, px: 0.25, py: 0.75 }),
            ..LocalAdjustment::default()
        }],
        retouch: vec![
            RetouchArea {
                donor: Some([0.3, 0.3]),
                shape: RetouchShape::Ellipse { cx: 0.5, cy: 0.5, size_x: 0.02, size_y: 0.02 },
                ..RetouchArea::default()
            },
            RetouchArea {
                donor: None,
                shape: RetouchShape::Brush(vec![brush()]),
                ..RetouchArea::default()
            },
        ],
        colour_field: Some(ColourField {
            x: 2,
            y: 1,
            b: 1,
            grid: vec![[0.0; 5], [1.0; 5]],
            amount: 1.0,
            enabled: true,
        }),
        ..EditRecipe::default()
    }
}

#[test]
fn a_translation_moves_every_coordinate_carrier_and_keeps_every_length() {
    let mut recipe = translation_recipe();
    assert!(!shift_recipe_coords(&mut recipe, 0.0, 0.0), "the zero vector is no move");
    assert_eq!(recipe, translation_recipe());
    assert!(shift_recipe_coords(&mut recipe, 0.01, -0.02));
    let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
    let crop = recipe.crop.unwrap();
    assert!(near(crop.left, 0.01) && near(crop.top, 0.18) && near(crop.right, 0.81) && near(crop.bottom, 0.98));
    assert_eq!(recipe.straighten_deg, 3.0, "a translation turns nothing");
    let MaskGeometry::Radial { top, left, bottom, right, angle, feather, .. } = recipe.masks[0].mask else {
        panic!("radial")
    };
    assert!(near(left, 0.31) && near(right, 0.91) && near(top, 0.13) && near(bottom, 0.53));
    assert!(near(right - left, 0.6) && near(bottom - top, 0.4), "the radii are lengths");
    assert_eq!((angle, feather), (37.0, 0.4), "the angle and the feather are not positions");
    let MaskGeometry::AiMask { ref_x, ref_y, raster, .. } = &recipe.masks[0].components[2].geometry else {
        panic!("ai mask")
    };
    assert!(near(*ref_x, 0.26) && near(*ref_y, 0.08));
    assert_eq!(raster.as_deref(), Some("alpha.png"), "the cache is kept for the file rewrite");
    let Some(RangeMask::Color { px, py, .. }) = recipe.masks[0].range else {
        panic!("range")
    };
    assert!(near(px, 0.26) && near(py, 0.73));
    let RetouchShape::Ellipse { cx, cy, size_x, size_y } = recipe.retouch[0].shape else {
        panic!("ellipse")
    };
    assert!(near(cx, 0.51) && near(cy, 0.48) && size_x == 0.02 && size_y == 0.02);
    let donor = recipe.retouch[0].donor.unwrap();
    assert!(near(donor[0], 0.31) && near(donor[1], 0.28));
}

#[test]
fn a_translation_round_trips_on_lightrooms_decimal_grid() {
    let mut recipe = translation_recipe();
    assert!(shift_recipe_coords(&mut recipe, 0.01, -0.02));
    assert!(shift_recipe_coords(&mut recipe, -0.01, 0.02));
    let back = translation_recipe();
    let (MaskGeometry::Brush { strokes: a, .. }, MaskGeometry::Brush { strokes: b, .. }) =
        (&recipe.masks[0].components[1].geometry, &back.masks[0].components[1].geometry)
    else {
        panic!("brush")
    };
    assert_eq!(a[0].dabs, b[0].dabs, "the dab stream round-trips on the six-decimal grid");
    let (MaskGeometry::Radial { top, left, bottom, right, .. }, MaskGeometry::Radial { top: t0, left: l0, bottom: b0, right: r0, .. }) =
        (&recipe.masks[0].mask, &back.masks[0].mask)
    else {
        panic!("radial")
    };
    let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
    assert!(near(*top, *t0) && near(*left, *l0) && near(*bottom, *b0) && near(*right, *r0));
    let Some(RangeMask::Color { px, py, .. }) = recipe.masks[0].range else {
        panic!("range survives")
    };
    assert!(near(px, 0.25) && near(py, 0.75), "the range point comes home: ({px},{py})");
    let MaskGeometry::AiMask { ref_x, ref_y, .. } = &recipe.masks[0].components[2].geometry else {
        panic!("ai mask")
    };
    assert!(near(*ref_x, 0.25) && near(*ref_y, 0.10), "the AI click comes home");
    let donor = recipe.retouch[0].donor.expect("donor survives");
    assert!(near(donor[0], 0.3) && near(donor[1], 0.3), "the donor comes home");
    let crop = recipe.crop.unwrap();
    assert!(near(crop.left, 0.0) && near(crop.top, 0.2) && near(crop.right, 0.8) && near(crop.bottom, 1.0));
}

#[test]
fn a_translation_moves_brush_dabs_and_resamples_the_colour_field() {
    let mut recipe = translation_recipe();
    assert!(shift_recipe_coords(&mut recipe, 0.01, -0.02));
    let MaskGeometry::Brush { strokes, .. } = &recipe.masks[0].components[1].geometry else {
        panic!("brush")
    };
    assert_eq!(
        strokes[0].dabs,
        "r 0.050000\nd 0.510000 0.480000\nf 1.000000\nd 0.610000 0.380000"
    );
    assert_eq!(strokes[0].radius, 0.05, "a radius is a length");
    let MaskGeometry::AiMask { gesture, .. } = &recipe.masks[0].components[2].geometry else {
        panic!("ai mask")
    };
    assert_eq!(
        gesture[0].dabs,
        "r 0.050000\nd 0.510000 0.480000\nf 1.000000\nd 0.610000 0.380000"
    );
    let RetouchShape::Brush(strokes) = &recipe.retouch[1].shape else {
        panic!("retouch brush")
    };
    assert_eq!(
        strokes[0].dabs,
        "r 0.050000\nd 0.510000 0.480000\nf 1.000000\nd 0.610000 0.380000"
    );
    let field = recipe.colour_field.as_ref().expect("the field survives");
    assert!((field.grid[0][0] - 0.0).abs() < 1e-6, "the left cell clamps at the edge");
    assert!((field.grid[1][0] - 0.98).abs() < 1e-6, "the right cell reads 0.98 of the way");
}

#[test]
fn a_colour_field_reads_the_luma_the_masks_produced() {
    let source = DynamicImage::ImageRgb8(RgbImage::from_pixel(64, 32, Rgb([128; 3])));
    let mask = LocalAdjustment {
        mask: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.0, full_x: 0.5, full_y: 1.0 },
        exposure_ev: -2.0,
        ..LocalAdjustment::default()
    };
    let field = ColourField {
        x: 1,
        y: 1,
        b: 2,
        grid: vec![[1.0, 0.0, 0.0, 0.0, 0.0], [-1.0, 0.0, 0.0, 0.0, 0.0]],
        amount: 1.0,
        enabled: true,
    };
    let masked_only = autoshade::render::develop_preview(
        &source,
        &EditRecipe { masks: vec![mask.clone()], ..EditRecipe::default() },
    )
    .to_rgb8();
    let with_field = autoshade::render::develop_preview(
        &source,
        &EditRecipe {
            masks: vec![mask],
            colour_field: Some(field),
            ..EditRecipe::default()
        },
    )
    .to_rgb8();
    let right = |img: &RgbImage| i32::from(img.get_pixel(60, 16)[0]);
    assert!(
        right(&with_field) > right(&masked_only) + 8,
        "the field must read the MASKED luma: the darkened right half sits in the +1 EV bin, \
         but it came out at {} against {} for the mask alone",
        right(&with_field),
        right(&masked_only)
    );
}

#[test]
fn a_raster_shift_reads_the_picture_where_it_came_from() {
    let img = image::GrayImage::from_fn(6, 4, |x, y| image::Luma([(x * 10 + y) as u8]));
    let moved = shift_luma_raster(&img, -2.0, -1.0);
    for y in 0..4u32 {
        for x in 0..6u32 {
            let (sx, sy) = ((x + 2).min(5), (y + 1).min(3));
            assert_eq!(moved.get_pixel(x, y).0[0], (sx * 10 + sy) as u8, "({x}, {y})");
        }
    }
    let half = shift_luma_raster(&img, -0.5, 0.0);
    assert_eq!(half.get_pixel(0, 0).0[0], 5, "half way between 0 and 10");
    assert_eq!(half.get_pixel(5, 0).0[0], 50, "past the right edge the edge continues");
    assert_eq!(shift_luma_raster(&img, 0.0, 0.0).as_raw(), img.as_raw(), "the zero move is the identity");
}
