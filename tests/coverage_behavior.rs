use autoshade::recipe::{
    EditRecipe, LocalAdjustment, MaskGeometry, RangeMask,
};
use autoshade::render::{MaskFrame, mask_coverage};
use image::{DynamicImage, Rgb, RgbImage};

mod support;

const SAMPLE: f32 = 0.5;

fn grey(width: u32, height: u32, value: u8) -> DynamicImage {
    DynamicImage::ImageRgb8(RgbImage::from_pixel(width, height, Rgb([value; 3])))
}

/// The literal shipped ramp: Hermite smoothstep on t^1.124. Spelled out here
/// so a mutation of the shipped arm cannot rewrite its own oracle.
fn ramp(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0).powf(1.124);
    u * u * (3.0 - 2.0 * u)
}

fn vertical_linear() -> MaskGeometry {
    MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.0, full_x: 0.5, full_y: 1.0 }
}

#[test]
fn a_capped_render_keeps_the_frames_level() {
    // The working-resolution cap runs after orientation and must not shift
    // levels: every GUI preview, every retouch base and the camera-base-curve
    // estimate ride this path, so a per-pixel offset here washes the whole
    // application. (The averaging half of the old case has no public
    // executor: the u8 thumbnail is the image crate's own, and the f32
    // downscaler is internal.)
    let tree = support::TempTree::new("capped-level");
    let path = tree.path().join("flat.dng");
    let (w, h) = (64usize, 48usize);
    let mosaic: Vec<u16> = (0..w * h)
        .map(|i| {
            let (row, col) = (i / w, i % w);
            let v = (col * 30 + row * 20) as u16;
            if (row + col) % 2 == 0 { v } else { v / 2 }
        })
        .collect();
    std::fs::write(
        &path,
        support::synthetic_dng_with(
            w,
            h,
            rawler::decoders::Orientation::Normal,
            None,
            None,
            0,
            Some(mosaic),
            None,
            None,
        ),
    )
    .unwrap();
    let recipe = EditRecipe {
        sharpening: 0.0,
        explicit_zero: vec!["sharpening".to_string()],
        ..EditRecipe::default()
    };
    let full = autoshade::render::render_to_image(&path, &recipe, None, None).unwrap().to_rgb8();
    let capped = autoshade::render::render_to_image_in(
        &path,
        &recipe,
        None,
        Some(16),
        autoshade::render::ExportColorSpace::Srgb,
        autoshade::diag::silent(),
    )
    .unwrap()
    .to_rgb8();
    assert!(capped.width() <= 16 && capped.height() <= 16, "capped to {}x{}", capped.width(), capped.height());
    let mean = |img: &RgbImage| {
        img.pixels().map(|p| f64::from(p[1])).sum::<f64>() / f64::from(img.width() * img.height())
    };
    let (full_mean, capped_mean) = (mean(&full), mean(&capped));
    assert!(
        (full_mean - capped_mean).abs() <= 1.5,
        "the cap shifted the level: {full_mean:.2} full against {capped_mean:.2} capped"
    );
}

#[test]
fn the_coverage_overlay_reports_the_engine_weight() {
    let reference = grey(20, 20, 120);
    let gradient = LocalAdjustment {
        mask: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.0, full_x: 0.5, full_y: 1.0 },
        ..LocalAdjustment::default()
    };
    let cov = mask_coverage(&gradient, &reference, MaskFrame::AsRendered);
    assert_eq!(cov.get_pixel(10, 0)[0], 0, "the zero end is flat at the handle");
    assert_eq!(cov.get_pixel(10, 19)[0], 254, "the full end reaches its plateau");
    assert_eq!(cov.get_pixel(10, 10)[0], 122, "the midpoint sits off the linear centre");

    let half = LocalAdjustment { amount: 0.5, ..gradient.clone() };
    let halved = mask_coverage(&half, &reference, MaskFrame::AsRendered);
    assert!((i32::from(halved.get_pixel(10, 19)[0]) - 128).abs() < 15);

    let inverted = LocalAdjustment { inverted: true, ..gradient.clone() };
    let flipped = mask_coverage(&inverted, &reference, MaskFrame::AsRendered);
    assert!(flipped.get_pixel(10, 0)[0] > 235 && flipped.get_pixel(10, 19)[0] < 20);

    let split = DynamicImage::ImageRgb8(RgbImage::from_fn(20, 20, |x, _| {
        if x < 10 { Rgb([30, 30, 30]) } else { Rgb([220, 220, 220]) }
    }));
    let ranged = LocalAdjustment {
        mask: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.5, full_x: 0.5, full_y: 0.5 },
        range: Some(RangeMask::Luminance { lo_outer: 0.5, lo: 0.6, hi: 1.0, hi_outer: 1.0 }),
        ..LocalAdjustment::default()
    };
    let rcov = mask_coverage(&ranged, &split, MaskFrame::AsRendered);
    assert_eq!(rcov.get_pixel(3, 10)[0], 0, "the dark side is gated out");
    assert!(rcov.get_pixel(16, 10)[0] > 235, "the bright side is kept");
}

#[test]
fn an_angled_linear_mask_measures_in_pixels_not_in_normalised_units() {
    let (w, h) = (300u32, 200u32);
    let (zx, zy, fx, fy) = (0.15f32, 0.20, 0.85, 0.80);
    let mask = MaskGeometry::Linear { zero_x: zx, zero_y: zy, full_x: fx, full_y: fy };
    let adjustment = LocalAdjustment { mask, ..LocalAdjustment::default() };
    let coverage = mask_coverage(&adjustment, &grey(w, h, 128), MaskFrame::AsRendered);
    let (vx, vy) = ((fx - zx) * w as f32, (fy - zy) * h as f32);
    let den = vx * vx + vy * vy;
    for (px, py) in [(90u32, 50u32), (165, 100), (225, 130)] {
        let nx = (px as f32 + SAMPLE) / w as f32;
        let ny = (py as f32 + SAMPLE) / h as f32;
        let t = ((nx - zx) * w as f32 * vx + (ny - zy) * h as f32 * vy) / den;
        let want = ramp(t);
        let got = f32::from(coverage.get_pixel(px, py)[0]) / 255.0;
        assert!(
            (got - want).abs() <= 2.0 / 255.0,
            "({px},{py}): overlay {got}, pixel-metric closed form {want}"
        );
    }
    // Premise: on a 3:2 frame the pixel metric and the normalised metric really
    // do disagree somewhere, which is what this case exists to expose.
    let mut widest = 0.0f32;
    for py in (0..h).step_by(7) {
        for px in (0..w).step_by(11) {
            let nx = (px as f32 + SAMPLE) / w as f32;
            let ny = (py as f32 + SAMPLE) / h as f32;
            let pixels = ((nx - zx) * w as f32 * vx + (ny - zy) * h as f32 * vy) / den;
            let normalised = ((nx - zx) * (fx - zx) + (ny - zy) * (fy - zy))
                / ((fx - zx).powi(2) + (fy - zy).powi(2));
            widest = widest.max((pixels - normalised).abs());
        }
    }
    assert!(widest > 0.05, "the two metrics never disagree: {widest}");
}

#[test]
fn a_linear_mask_is_eased_and_monotone_from_end_to_end() {
    let (w, h) = (4u32, 1000u32);
    let coverage = mask_coverage(
        &LocalAdjustment { mask: vertical_linear(), ..LocalAdjustment::default() },
        &grey(w, h, 128),
        MaskFrame::AsRendered,
    );
    let rows: Vec<f32> = (0..h).map(|y| f32::from(coverage.get_pixel(1, y)[0]) / 255.0).collect();
    for pair in rows.windows(2) {
        assert!(
            pair[1] + 1.0 / 255.0 >= pair[0],
            "the ramp falls by more than one code: {} then {}",
            pair[0],
            pair[1]
        );
    }
    assert!(rows[0] < 0.01, "the zero handle starts at {}", rows[0]);
    assert!(rows[999] > 0.99, "the full handle ends at {}", rows[999]);
    let slope = |a: usize, b: usize| (rows[b] - rows[a]) / (b - a) as f32;
    let mid = slope(495, 505);
    let zero_end = slope(2, 12);
    let full_end = slope(988, 998);
    assert!(zero_end < 0.2 * mid, "the zero handle is not eased: {zero_end} vs mid {mid}");
    assert!(full_end < 0.2 * mid, "the full handle is not eased: {full_end} vs mid {mid}");
}

#[test]
fn a_linear_mask_follows_the_measured_ramp_code_for_code() {
    let (w, h) = (3u32, 200u32);
    let coverage = mask_coverage(
        &LocalAdjustment { mask: vertical_linear(), ..LocalAdjustment::default() },
        &grey(w, h, 128),
        MaskFrame::AsRendered,
    );
    let mut worst = 0i32;
    for y in 0..h {
        let ny = (y as f32 + SAMPLE) / h as f32;
        let t = ny.clamp(0.0, 1.0);
        let want = (ramp(t) * 255.0).round() as i32;
        let got = i32::from(coverage.get_pixel(1, y)[0]);
        worst = worst.max((got - want).abs());
    }
    assert!(worst <= 1, "the overlay departs from the measured ramp by {worst} codes");
}

#[test]
fn a_shaped_gradient_reads_its_own_falloff_along_the_handles() {
    let falloff = vec![0.0f32, 0.1, 0.5, 1.0];
    let shaped = MaskGeometry::Shaped {
        zero_x: 0.5,
        zero_y: 0.0,
        full_x: 0.5,
        full_y: 1.0,
        falloff: falloff.clone(),
    };
    let coverage = mask_coverage(
        &LocalAdjustment { mask: shaped.clone(), ..LocalAdjustment::default() },
        &grey(3, 201, 128),
        MaskFrame::AsRendered,
    );
    let at = |y: u32| f32::from(coverage.get_pixel(1, y)[0]) / 255.0;
    assert!(at(0) < 0.01, "the Zero handle starts at 0");
    assert!(at(200) > 0.99, "the Full handle ends at 1");
    // The table is read at its samples and interpolated between them.
    let mid = at(100);
    assert!((mid - 0.3).abs() < 0.01, "the midpoint of the table is 0.3, got {mid}");

    // The geometry survives the sidecar, and an out-of-range entry is clamped.
    let recipe = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Shaped {
                zero_x: 0.5,
                zero_y: 0.0,
                full_x: 0.5,
                full_y: 1.0,
                falloff: vec![-1.0, 0.5, 2.0],
            },
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let back = autoshade::xmp::xmp_to_recipe(&autoshade::xmp::recipe_to_xmp(&recipe));
    let MaskGeometry::Shaped { falloff, .. } = &back.masks[0].mask else {
        panic!("the shaped geometry survives the sidecar")
    };
    assert_eq!(falloff, &vec![0.0, 0.5, 1.0]);
}

#[test]
fn the_coverage_overlay_agrees_with_the_rendered_angled_weight() {
    let (w, h) = (96u32, 64u32);
    let base = grey(w, h, 255);
    let adjustment = LocalAdjustment {
        mask: MaskGeometry::Linear { zero_x: 0.08, zero_y: 0.15, full_x: 0.92, full_y: 0.85 },
        exposure_ev: -4.0,
        ..LocalAdjustment::default()
    };
    let recipe = EditRecipe { masks: vec![adjustment.clone()], ..EditRecipe::default() };
    let coverage = mask_coverage(&adjustment, &base, MaskFrame::AsRendered);
    let rendered = autoshade::render::develop_preview(&base, &recipe).to_rgb8();
    let (mut claimed, mut agreed, mut clear, mut clean) = (0u32, 0u32, 0u32, 0u32);
    for (x, y, p) in coverage.enumerate_pixels() {
        let lit = rendered.get_pixel(x, y).0[1];
        if p[0] > 200 {
            claimed += 1;
            if lit < 160 {
                agreed += 1;
            }
        } else if p[0] < 20 {
            clear += 1;
            if lit > 200 {
                clean += 1;
            }
        }
    }
    assert!(claimed > 500 && clear > 200, "premise: {claimed} covered / {clear} clear px");
    assert!(agreed * 100 >= claimed * 97, "the overlay claims coverage the render did not apply");
    assert!(clean * 100 >= clear * 97, "the overlay calls a rendered pixel clear");
}
