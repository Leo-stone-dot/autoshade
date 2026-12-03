use autoshade::recipe::{EditRecipe, LocalAdjustment, MaskGeometry};
use autoshade::render::{develop_preview, develop_preview_film, FilmScale, SourceFrame};
use image::{DynamicImage, ImageBuffer, Rgb};

fn frame(w: u32, h: u32, f: impl Fn(u32, u32) -> [f32; 3]) -> DynamicImage {
    DynamicImage::ImageRgb32F(ImageBuffer::from_fn(w, h, |x, y| Rgb(f(x, y))))
}

fn hashed(seed: u32, x: u32, y: u32) -> f32 {
    let mut v = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    for shift in [15u32, 12, 15] {
        v ^= v >> shift;
        v = v.wrapping_mul(0x2C1B_3C6D);
    }
    v as f32 / u32::MAX as f32 * 2.0 - 1.0
}

fn dev(img: &DynamicImage, r: &EditRecipe) -> Vec<[f32; 3]> {
    develop_preview(img, r).to_rgb32f().pixels().map(|p| p.0).collect()
}

fn luma(p: [f32; 3]) -> f32 {
    0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]
}

fn spread(d: &[[f32; 3]], pick: impl Fn(usize) -> bool) -> f32 {
    let values: Vec<f32> = d.iter().enumerate().filter(|(i, _)| pick(*i)).map(|(_, p)| luma(*p)).collect();
    let mean = values.iter().sum::<f32>() / values.len() as f32;
    values.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / values.len() as f32
}

fn step(w: u32, h: u32) -> DynamicImage {
    frame(w, h, |x, _| if x < w / 2 { [0.3; 3] } else { [0.6; 3] })
}

#[test]
fn film_scale_is_the_short_edge_ratio_and_never_below_one() {
    assert_eq!(FilmScale::of(Some(6336), 1280, 853).factor(), 6336.0 / 853.0);
    assert_eq!(FilmScale::of(Some(4000), 6000, 4000), FilmScale::NATIVE);
    assert_eq!(FilmScale::of(Some(100), 6000, 4000), FilmScale::NATIVE);
    assert_eq!(FilmScale::of(None, 1280, 853), FilmScale::NATIVE);
    assert_eq!(FilmScale::of(Some(6336), 0, 0), FilmScale::NATIVE);
    assert_eq!(FilmScale::of(Some(4000), 2000, 1000).raster_px(3.0), 0.75);
}

#[test]
fn sharpening_overshoots_a_step_and_leaves_a_flat_field_alone() {
    let flat = frame(32, 4, |_, _| [0.4, 0.5, 0.6]);
    let base = dev(&flat, &EditRecipe::default());
    let sharp = dev(&flat, &EditRecipe { sharpening: 100.0, ..Default::default() });
    let drift = base.iter().zip(&sharp).flat_map(|(a, b)| (0..3).map(move |c| (a[c] - b[c]).abs())).fold(0.0f32, f32::max);
    assert!(drift < 1e-3, "no detail signal, no change: {drift}");

    let base = dev(&step(32, 4), &EditRecipe::default());
    let sharp = dev(&step(32, 4), &EditRecipe { sharpening: 100.0, ..Default::default() });
    assert!(sharp[16][0] > base[16][0] + 0.002, "the light side must overshoot: {} vs {}", sharp[16][0], base[16][0]);
    assert!(sharp[15][0] < base[15][0] - 0.002, "the dark side must undershoot: {} vs {}", sharp[15][0], base[15][0]);
}

#[test]
fn a_higher_sharpen_detail_lets_more_halo_through() {
    let src = frame(32, 4, |x, _| if x < 16 { [0.15; 3] } else { [0.45; 3] });
    let base = dev(&src, &EditRecipe::default());
    let run = |detail: f32| {
        let mut r = EditRecipe { sharpening: 150.0, ..Default::default() };
        r.set_resolved("sharpen_detail", detail);
        dev(&src, &r)[16][0] - base[16][0]
    };
    let (low, high) = (run(0.0), run(100.0));
    assert!(low > 0.0 && high > 2.0 * low, "Detail 100 must let more halo through: {low} vs {high}");
}

#[test]
fn edge_masking_spares_flat_noise_but_still_sharpens_the_edge() {
    let (w, h) = (48u32, 24u32);
    let src = frame(w, h, |x, y| {
        let level = if x < w / 2 { 0.2 } else { 0.7 };
        [level + 0.004 * hashed(7, x, y); 3]
    });
    let flat_left = |i: usize| (4..20).contains(&(i as u32 / w)) && (4..16).contains(&(i as u32 % w));
    let run = |mask: f32| {
        let r = EditRecipe { sharpening: 100.0, sharpen_mask: mask, ..Default::default() };
        let d = dev(&src, &r);
        (spread(&d, flat_left), d[12 * w as usize + w as usize / 2][0])
    };
    let original = spread(&dev(&src, &EditRecipe::default()), flat_left);
    let (open, _) = run(0.0);
    let (masked, edge) = run(100.0);
    assert!(open > 1.5 * original, "Masking 0 sharpens the noise too: {open} vs {original}");
    assert!(masked < 1.05 * original, "Masking 100 leaves flat noise alone: {masked} vs {original}");
    assert!(edge > 0.7, "the edge is still sharpened: {edge}");
}

#[test]
fn negative_local_sharpening_softens_a_step() {
    let base = dev(&step(32, 4), &EditRecipe::default());
    let whole = LocalAdjustment {
        mask: MaskGeometry::Linear { zero_x: 0.0, zero_y: 0.0, full_x: 0.0, full_y: 0.0 },
        amount: 1.0,
        sharpness: -100.0,
        ..Default::default()
    };
    let soft = dev(&step(32, 4), &EditRecipe { masks: vec![whole], ..Default::default() });
    assert!(soft[16][0] < base[16][0] && soft[15][0] > base[15][0], "{:?} {:?}", &soft[15..17], &base[15..17]);
}

#[test]
fn the_dark_halo_digs_with_the_pixels_own_luminance() {
    let edge = |lo: f32, hi: f32| {
        let src = frame(32, 4, |x, _| if x < 16 { [lo; 3] } else { [hi; 3] });
        let base = dev(&src, &EditRecipe::default());
        let sharp = dev(&src, &EditRecipe { sharpening: 40.0, ..Default::default() });
        (base[15][0] - sharp[15][0], sharp[16][0] - base[16][0])
    };
    let (dim_dip, dim_lift) = edge(0.10, 0.40);
    let (bright_dip, bright_lift) = edge(0.40, 0.70);
    assert!((-1e-4..0.02).contains(&dim_dip), "a dim edge's dark side is held: {dim_dip}");
    assert!(bright_dip > 0.01 && bright_dip > 5.0 * dim_dip.max(0.0), "a bright edge digs: {bright_dip} vs {dim_dip}");
    assert!(dim_lift > 0.005 && (bright_lift - dim_lift).abs() < 0.05, "both light sides lift alike: {dim_lift} {bright_lift}");
}

#[test]
fn luminance_nr_flattens_noise_and_keeps_a_strong_edge() {
    let noisy = frame(40, 40, |x, y| [0.5 + 0.02 * hashed(3, x, y); 3]);
    let before = spread(&dev(&noisy, &EditRecipe::default()), |_| true);
    let after = spread(&dev(&noisy, &EditRecipe { noise_reduction: 50.0, ..Default::default() }), |_| true);
    assert!(after < 0.5 * before, "Luminance NR must flatten noise: {after} vs {before}");

    let base = dev(&step(40, 40), &EditRecipe::default());
    let nr = dev(&step(40, 40), &EditRecipe { noise_reduction: 100.0, ..Default::default() });
    let row = 5 * 40;
    let kept = (nr[row + 20][0] - nr[row + 19][0]) / (base[row + 20][0] - base[row + 19][0]);
    assert!(kept > 0.6, "the boundary keeps {kept} of the step");
}

#[test]
fn higher_nr_detail_keeps_more_texture() {
    let noisy = frame(40, 40, |x, y| [0.5 + 0.02 * hashed(11, x, y); 3]);
    let run = |detail: f32| {
        let mut r = EditRecipe { noise_reduction: 50.0, ..Default::default() };
        r.set_resolved("nr_detail", detail);
        spread(&dev(&noisy, &r), |_| true)
    };
    let (low, high) = (run(0.0), run(100.0));
    assert!(high > low, "{low} vs {high}");
}

#[test]
fn nr_contrast_restores_low_frequency_structure() {
    let ripple = frame(64, 16, |x, y| [0.4 + 0.06 * (x as f32 / 8.0).sin() + 0.02 * hashed(5, x, y); 3]);
    let run = |contrast: f32| {
        let mut r = EditRecipe { noise_reduction: 100.0, ..Default::default() };
        r.set_resolved("nr_detail", 0.0);
        r.nr_contrast = contrast;
        let d = dev(&ripple, &r);
        let columns: Vec<f32> = (0..64)
            .map(|x| (0..16).map(|y| luma(d[y * 64 + x])).sum::<f32>() / 16.0)
            .collect();
        let mean = columns.iter().sum::<f32>() / columns.len() as f32;
        columns.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>()
    };
    let (low, high) = (run(0.0), run(100.0));
    assert!(high > low, "{low} vs {high}");
}

#[test]
fn colour_nr_removes_colour_noise_and_leaves_luma() {
    let noisy = frame(64, 64, |x, y| [0.5 + 0.05 * hashed(21, x, y), 0.5, 0.5 + 0.05 * hashed(22, x, y)]);
    let base = dev(&noisy, &EditRecipe::default());
    let nr = dev(&noisy, &EditRecipe { color_nr: 50.0, ..Default::default() });
    let chroma_spread = |d: &[[f32; 3]]| {
        let c: Vec<[f32; 3]> = d.iter().map(|p| [p[0] - luma(*p); 3]).collect();
        spread(&c, |_| true)
    };
    assert!(chroma_spread(&nr) < 0.5 * chroma_spread(&base), "Color NR must remove chroma noise");
    let drift = base.iter().zip(&nr).map(|(a, b)| (luma(*a) - luma(*b)).abs()).fold(0.0f32, f32::max);
    assert!(drift < 0.01, "luma is not colour noise: {drift}");
}

#[test]
fn colour_nr_detail_keeps_a_colour_edge() {
    let src = frame(64, 16, |x, _| if x < 32 { [0.35, 0.1, 0.1] } else { [0.5, 0.7, 0.9] });
    let run = |detail: f32| {
        let mut r = EditRecipe { color_nr: 100.0, ..Default::default() };
        r.set_resolved("color_nr_detail", detail);
        let d = dev(&src, &r);
        let p = d[8 * 64 + 30];
        (p[0] - 0.35).abs() + (p[2] - 0.1).abs()
    };
    assert!(run(100.0) < run(0.0), "{} vs {}", run(100.0), run(0.0));
}

#[test]
fn colour_nr_keeps_pure_black_and_luma() {
    let src = frame(64, 64, |x, y| {
        if y >= 48 {
            [0.98, 0.9 + 0.05 * hashed(41, x, y), 0.2]
        } else if hashed(31, x, y) > 0.0 {
            [0.0; 3]
        } else {
            [0.06 + 0.03 * hashed(32, x, y), 0.004, 0.08]
        }
    });
    let source = src.to_rgb32f();
    let base = dev(&src, &EditRecipe::default());
    for amount in [25.0, 100.0] {
        let nr = dev(&src, &EditRecipe { color_nr: amount, ..Default::default() });
        for (i, (b, n)) in base.iter().zip(&nr).enumerate() {
            if source.as_raw()[i * 3..i * 3 + 3] == [0.0, 0.0, 0.0] {
                assert_eq!(n, b, "Color {amount}: a pure black was lifted");
            }
        }
        let drift = base.iter().zip(&nr).map(|(b, n)| (luma(*b) - luma(*n)).abs()).fold(0.0f32, f32::max);
        // One 8-bit code is the delivered tolerance; the operator itself is
        // luma-exact before the tone curve.
        assert!(drift < 0.004, "Color {amount}: luma moved {drift}");
    }
}

#[test]
fn every_detail_amount_zero_is_a_no_op() {
    let src = frame(16, 16, |x, y| [0.5 + 0.05 * hashed(9, x, y); 3]);
    let mut r = EditRecipe::default();
    for name in ["sharpening", "noise_reduction", "color_nr"] {
        r.set_resolved(name, 0.0);
    }
    assert_eq!(dev(&src, &r), dev(&src, &EditRecipe::default()));
}

#[test]
fn every_detail_axis_moves_the_develop_under_its_amount() {
    use autoshade::advisor::catalogue::{global_control, CONTROL_FAMILIES};
    let img = frame(96, 64, |x, y| {
        let level = if x < 48 { 70.0 } else { 170.0 };
        let c = |seed| (level + 18.0 * hashed(seed, x, y)).clamp(0.0, 255.0) / 255.0;
        [c(1), c(2), c(3)]
    });
    let amounts = EditRecipe { sharpening: 80.0, noise_reduction: 60.0, color_nr: 60.0, ..Default::default() };
    let base = dev(&img, &amounts);
    let family = CONTROL_FAMILIES.iter().find(|f| f.name == "detail_effects").expect("the family");
    assert_eq!(family.members.len(), 8, "premise: the eight Detail axes");
    for name in family.members {
        let band = global_control(name).and_then(|c| c.range).expect("a banded registry row");
        let companion = autoshade::recipe::LR_COMPANION_DEFAULTS.iter().any(|(n, _)| n == name);
        let value = if companion { 0.0 } else { band.1 };
        let mut json = serde_json::to_value(&amounts).expect("recipe serialises");
        json[*name] = serde_json::json!(value);
        let mut r: EditRecipe = serde_json::from_value(json).expect("an in-range probe");
        r.set_resolved(name, value);
        assert_ne!(dev(&img, &r), base, "{name} = {value} moved no pixel");
    }
}

#[test]
fn the_film_scale_reaches_the_develop() {
    let img = frame(96, 64, |x, y| {
        let level = if x < 48 { 70.0 } else { 170.0 };
        let c = |seed| (level + 18.0 * hashed(seed, x, y)).clamp(0.0, 255.0) / 255.0;
        [c(1), c(2), c(3)]
    });
    let neutral = dev(&img, &EditRecipe::default());
    let r = EditRecipe { sharpening: 150.0, ..Default::default() };
    let moved = |d: &[[f32; 3]]| -> f32 {
        d.iter().zip(&neutral).flat_map(|(a, b)| (0..3).map(move |c| (a[c] - b[c]).abs())).sum()
    };
    let native = moved(&dev(&img, &r));
    let diag = autoshade::diag::pixels();
    let preview = develop_preview_film(&img, &r, &diag, Some(64 * 8), &SourceFrame::Baked(None));
    let as_preview = moved(&preview.to_rgb32f().pixels().map(|p| p.0).collect::<Vec<_>>());
    assert!(native > 0.0, "premise: sharpening 150 moves the native develop");
    assert!(as_preview < native / 2.0, "{as_preview} vs {native}");
}

#[test]
fn a_downscaled_raster_sharpens_by_what_survives_the_downscale() {
    let film = FilmScale::of(Some(6336), 1280, 853);
    let native = dev(&step(32, 4), &EditRecipe { sharpening: 100.0, ..Default::default() });
    let diag = autoshade::diag::pixels();
    let r = EditRecipe { sharpening: 100.0, ..Default::default() };
    let preview = develop_preview_film(&step(32, 4), &r, &diag, Some(853 * 8), &SourceFrame::Baked(None));
    let preview = preview.to_rgb32f().pixels().map(|p| p.0).collect::<Vec<_>>();
    let base = dev(&step(32, 4), &EditRecipe::default());
    assert!(native[16][0] - base[16][0] > preview[16][0] - base[16][0]);
    assert!(film.factor() > 1.0);
}
