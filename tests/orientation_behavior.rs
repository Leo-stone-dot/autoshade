use autoshade::recipe::EditRecipe;
use autoshade::render::{
    compose_orientation, orient_point, orient_vector, quarter_turn_orientation,
    quarter_turns_between,
};
use image::{Rgb, RgbImage};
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
