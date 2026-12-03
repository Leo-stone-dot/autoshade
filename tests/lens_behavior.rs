use autoshade::recipe::EditRecipe;
use autoshade::render::{apply_lens_geometry, develop_preview, geometry_profile, MANUAL_CA_PER_UNIT};
use image::{DynamicImage, ImageBuffer, Rgb};

const PURPLE: [f32; 3] = [0.62, 0.30, 0.86];
const GREEN: [f32; 3] = [0.30, 0.80, 0.36];

fn dev(img: &DynamicImage, r: &EditRecipe) -> Vec<[f32; 3]> {
    develop_preview(img, r).to_rgb32f().pixels().map(|p| p.0).collect()
}

fn fringed(w: u32, fringe: [f32; 3]) -> DynamicImage {
    DynamicImage::ImageRgb32F(ImageBuffer::from_fn(w, 8, |x, _| {
        let mid = w / 2;
        Rgb(if x + 1 >= mid && x <= mid {
            fringe
        } else if x < mid {
            [0.12, 0.12, 0.12]
        } else {
            [0.86, 0.86, 0.86]
        })
    }))
}

fn purple(amount: f32) -> EditRecipe {
    EditRecipe {
        defringe_purple: amount,
        defringe_purple_lo: 30.0,
        defringe_purple_hi: 70.0,
        ..Default::default()
    }
}

fn green(amount: f32) -> EditRecipe {
    EditRecipe {
        defringe_green: amount,
        defringe_green_lo: 40.0,
        defringe_green_hi: 60.0,
        ..Default::default()
    }
}

fn chroma(p: [f32; 3]) -> f32 {
    p.iter().copied().fold(f32::MIN, f32::max) - p.iter().copied().fold(f32::MAX, f32::min)
}

fn luma(p: [f32; 3]) -> f32 {
    0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]
}

#[test]
fn a_fringe_on_an_edge_loses_its_colour_and_keeps_its_brightness() {
    let src = fringed(16, PURPLE);
    let before = dev(&src, &EditRecipe::default());
    let after = dev(&src, &purple(20.0));
    let (i, j) = (4 * 16 + 7, 4 * 16 + 8);
    for k in [i, j] {
        assert!(chroma(after[k]) < chroma(before[k]) * 0.1, "the fringe kept its colour: {:?}", after[k]);
        assert!((luma(after[k]) - luma(before[k])).abs() < 1e-3, "a de-fringe must not change brightness");
    }
    for k in [4 * 16, 4 * 16 + 15] {
        assert_eq!(after[k], before[k], "the picture either side of the edge is not the fringe");
    }
}

#[test]
fn a_saturated_subject_away_from_an_edge_is_never_touched() {
    let flat = DynamicImage::ImageRgb32F(ImageBuffer::from_pixel(16, 8, Rgb(PURPLE)));
    assert_eq!(dev(&flat, &purple(20.0)), dev(&flat, &EditRecipe::default()));
}

#[test]
fn each_window_only_answers_for_its_own_hue() {
    let green_fringe = fringed(16, GREEN);
    let before = dev(&green_fringe, &EditRecipe::default());
    assert_eq!(dev(&green_fringe, &purple(20.0)), before, "purple sliders must not touch a green fringe");
    let after = dev(&green_fringe, &green(20.0));
    assert!(chroma(after[4 * 16 + 8]) < chroma(before[4 * 16 + 8]) * 0.2, "green sliders must answer for it");
}

#[test]
fn the_window_sliders_move_the_window() {
    let src = fringed(16, PURPLE);
    let before = dev(&src, &EditRecipe::default());
    let moved_off = EditRecipe { defringe_purple_lo: 85.0, ..purple(20.0) };
    assert_eq!(dev(&src, &moved_off), before, "a window that no longer covers the hue corrects nothing");
    let wide = EditRecipe { defringe_purple_hi: 100.0, ..purple(20.0) };
    assert!(chroma(dev(&src, &wide)[4 * 16 + 8]) < chroma(before[4 * 16 + 8]) * 0.2);
}

#[test]
fn the_amount_is_proportional_and_zero_is_a_no_op() {
    let src = fringed(16, PURPLE);
    let run = |amount: f32| chroma(dev(&src, &purple(amount))[4 * 16 + 8]);
    let (full, half, none) = (run(20.0), run(10.0), run(0.0));
    assert!(full < half && half < none, "amount must be a dial: {full} {half} {none}");
    assert_eq!(none, chroma(dev(&src, &EditRecipe::default())[4 * 16 + 8]));
}

fn rings(w: u32, h: u32, scale_r: f32, scale_b: f32) -> DynamicImage {
    let (cx, cy) = ((w as f32 - 1.0) * 0.5, (h as f32 - 1.0) * 0.5);
    let rmax = (cx * cx + cy * cy).sqrt();
    let ring = |rn: f32| 0.5 + 0.34 * (rn * 28.0).sin();
    DynamicImage::ImageRgb32F(ImageBuffer::from_fn(w, h, |x, y| {
        let rn = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt() / rmax;
        Rgb([ring(rn / scale_r), ring(rn), ring(rn / scale_b)])
    }))
}

fn misalignment(data: &[[f32; 3]], w: u32, h: u32) -> (f32, f32) {
    let (mut sr, mut sb, mut n) = (0.0f32, 0.0f32, 0u32);
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            let i = (y * w + x) as usize;
            if (data[i + 1][1] - data[i - 1][1]).abs() < 0.02 {
                continue;
            }
            sr += (data[i][0] - data[i][1]).abs();
            sb += (data[i][2] - data[i][1]).abs();
            n += 1;
        }
    }
    let n = n.max(1) as f32;
    (sr / n, sb / n)
}

fn as_f32(img: &DynamicImage) -> Vec<[f32; 3]> {
    img.to_rgb16()
        .pixels()
        .map(|p| [p.0[0] as f32 / 65535.0, p.0[1] as f32 / 65535.0, p.0[2] as f32 / 65535.0])
        .collect()
}

#[test]
fn manual_ca_units_undo_a_measured_red_magnification() {
    let (w, h) = (129u32, 129u32);
    let src = rings(w, h, 1.0 + 12.0 * MANUAL_CA_PER_UNIT, 1.0);
    let before = as_f32(&src);
    let (br, bb) = misalignment(&before, w, h);
    assert!(br > bb * 2.0, "premise: the red channel is the misaligned one");
    let recipe = EditRecipe { ca_r: 12.0, ..Default::default() };
    let fixed = apply_lens_geometry(&src, &geometry_profile(&recipe), 0.0);
    let after = as_f32(&fixed);
    let (ar, ab) = misalignment(&after, w, h);
    assert!(ar < br * 0.6, "manual +12 must undo most of the red fringe: {br} -> {ar}");
    assert!((ab - bb).abs() < bb * 0.5 + 0.01, "the aligned blue must stay aligned: {bb} -> {ab}");
}
