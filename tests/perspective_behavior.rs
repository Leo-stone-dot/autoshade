use autoshade::recipe::{Crop, EditRecipe, LensProfile};
use autoshade::render::{frame_and_finish, CropPolicy, FilmScale};
use image::{DynamicImage, ImageBuffer, Rgb};

fn render(img: &DynamicImage, recipe: &EditRecipe) -> DynamicImage {
    frame_and_finish(
        img.clone(),
        recipe,
        &LensProfile::default(),
        FilmScale::NATIVE,
        CropPolicy::Cut,
    )
}

fn flat(side: u32, value: u16) -> DynamicImage {
    DynamicImage::ImageRgb16(ImageBuffer::from_pixel(side, side, Rgb([value; 3])))
}

fn dot_at(side: u32, fx: f32, fy: f32) -> DynamicImage {
    dot_rect(side, side, fx, fy)
}

fn dot_rect(w: u32, h: u32, fx: f32, fy: f32) -> DynamicImage {
    let cx = fx * (w - 1) as f32;
    let cy = fy * (h - 1) as f32;
    DynamicImage::ImageRgb16(ImageBuffer::from_fn(w, h, |x, y| {
        let near = (x as f32 - cx).abs() <= 2.0 && (y as f32 - cy).abs() <= 2.0;
        Rgb(if near { [u16::MAX, 0, 0] } else { [20_000, 20_000, 20_000] })
    }))
}

fn centroid(img: &DynamicImage) -> (f32, f32) {
    let rgb = img.to_rgb16();
    let (mut sx, mut sy, mut sw) = (0.0f64, 0.0f64, 0.0f64);
    for (x, y, p) in rgb.enumerate_pixels() {
        // The red dot against a grey field; the white void and the grey field
        // both have r == g, so neither can pull the probe's centroid.
        let w = (p.0[0] as f64 - p.0[1] as f64).max(0.0);
        if w > 1_000.0 {
            sx += x as f64 * w;
            sy += y as f64 * w;
            sw += w;
        }
    }
    ((sx / sw) as f32, (sy / sw) as f32)
}

fn white_count(img: &DynamicImage) -> usize {
    img.to_rgb16()
        .pixels()
        .filter(|p| p.0 == [u16::MAX; 3])
        .count()
}

fn row_white(img: &DynamicImage, y: u32) -> usize {
    let rgb = img.to_rgb16();
    (0..rgb.width())
        .filter(|&x| rgb.get_pixel(x, y).0 == [u16::MAX; 3])
        .count()
}

fn column_white(img: &DynamicImage, x: u32) -> usize {
    let rgb = img.to_rgb16();
    (0..rgb.height())
        .filter(|&y| rgb.get_pixel(x, y).0 == [u16::MAX; 3])
        .count()
}

/// A bar chart seen through a keystone, built the way `apply` samples: for
/// every destination pixel, invert the known warp and read the bar at the
/// source point. `kv` varies the divisor along y, `kh` along x.
fn chart(w: u32, h: u32, kv: f32, kh: f32, vertical: bool) -> DynamicImage {
    const PERIOD: f32 = 0.0625;
    DynamicImage::ImageRgb8(ImageBuffer::from_fn(w, h, |x, y| {
        let xd = x as f32 / (w - 1) as f32 - 0.5;
        let yd = y as f32 / (h - 1) as f32 - 0.5;
        let (xs, ys) = if kv != 0.0 {
            let d = 1.0 - kv * yd;
            (xd / d, yd / d)
        } else {
            let d = 1.0 - kh * xd;
            (xd / d, yd / d)
        };
        let t = if vertical { xs } else { ys } + 0.5;
        let v = if (0.0..=1.0).contains(&t) {
            0.5 + 0.4 * (t / PERIOD * std::f32::consts::TAU).sin()
        } else {
            0.5
        };
        let g = (v * 255.0).round() as u8;
        Rgb([g; 3])
    }))
}

fn mean_period(img: &DynamicImage, y: u32) -> f32 {
    let luma = img.to_luma8();
    let edges = rising_edges(&luma, y);
    assert!(edges.len() >= 4, "row {y} must show at least four bars: {}", edges.len());
    (edges.last().unwrap() - edges.first().unwrap()) / (edges.len() - 1) as f32
}

fn convergence(img: &DynamicImage) -> f32 {
    (mean_period(img, 40) / mean_period(img, 216) - 1.0).abs()
}

fn rising_edges(luma: &image::GrayImage, y: u32) -> Vec<f32> {
    let mut edges = Vec::new();
    for x in 1..luma.width() {
        if luma.get_pixel(x - 1, y)[0] < 128 && luma.get_pixel(x, y)[0] >= 128 {
            edges.push(x as f32);
        }
    }
    edges
}

/// A bar chart with a pixel-rigid turn and, optionally, a vertical keystone.
fn chart_turned(w: u32, h: u32, kv: f32, turn_deg: f32, period: f32) -> DynamicImage {
    let (s, c) = turn_deg.to_radians().sin_cos();
    let aspect = (w - 1) as f32 / (h - 1) as f32;
    DynamicImage::ImageRgb8(ImageBuffer::from_fn(w, h, |x, y| {
        let xd = x as f32 / (w - 1) as f32 - 0.5;
        let yd = y as f32 / (h - 1) as f32 - 0.5;
        // Inverse of turn ∘ keystone: undo the turn, then the keystone.
        let x1 = c * xd + (s / aspect) * yd;
        let y1 = -s * aspect * xd + c * yd;
        let (xs, _ys) = if kv != 0.0 {
            let d = 1.0 - kv * y1;
            (x1 / d, y1 / d)
        } else {
            (x1, y1)
        };
        let t = xs + 0.5;
        let v = if (0.0..=1.0).contains(&t) {
            0.5 + 0.4 * (t / period * std::f32::consts::TAU).sin()
        } else {
            0.5
        };
        Rgb([(v * 255.0).round() as u8; 3])
    }))
}

/// dx/dy of one tracked bar edge, the pixel-space tilt. Tracking the same edge
/// row by row keeps this independent of the bar period, which a keystone
/// changes from top to bottom.
fn bar_slope(img: &DynamicImage) -> f32 {
    let luma = img.to_luma8();
    let mid = luma.height() / 2;
    let target = luma.width() as f32 / 2.0;
    let edges = rising_edges(&luma, mid);
    assert!(!edges.is_empty(), "the mid row must show a bar edge");
    let start = *edges
        .iter()
        .min_by(|a, b| (**a - target).abs().partial_cmp(&(**b - target).abs()).unwrap())
        .unwrap();
    let mut points = vec![(mid as f64, start as f64)];
    for direction in [-1i32, 1] {
        let mut previous = start;
        let mut y = mid as i32 + direction;
        while (0..luma.height() as i32).contains(&y) {
            let edges = rising_edges(&luma, y as u32);
            if edges.is_empty() {
                break;
            }
            let next = *edges
                .iter()
                .min_by(|a, b| (**a - previous).abs().partial_cmp(&(**b - previous).abs()).unwrap())
                .unwrap();
            if (next - previous).abs() > 8.0 {
                break;
            }
            points.push((y as f64, next as f64));
            previous = next;
            y += direction;
        }
    }
    assert!(points.len() > 20, "the bar must be trackable across rows");
    let n = points.len() as f64;
    let mean_y = points.iter().map(|p| p.0).sum::<f64>() / n;
    let mean_x = points.iter().map(|p| p.1).sum::<f64>() / n;
    let numerator: f64 = points.iter().map(|p| (p.1 - mean_x) * (p.0 - mean_y)).sum();
    let denominator: f64 = points.iter().map(|p| (p.0 - mean_y).powi(2)).sum();
    (numerator / denominator) as f32
}

fn picture_width_at(img: &DynamicImage, y: u32) -> u32 {
    let rgb = img.to_rgb16();
    let mut first = None;
    let mut last = 0;
    for x in 0..rgb.width() {
        if rgb.get_pixel(x, y).0 != [u16::MAX; 3] {
            first.get_or_insert(x);
            last = x;
        }
    }
    last.saturating_sub(first.unwrap_or(0))
}

#[test]
fn a_neutral_recipe_returns_the_frame_byte_identical() {
    let src = dot_at(256, 0.25, 0.25);
    let out = render(&src, &EditRecipe::default());
    assert_eq!(out.to_rgb16().into_raw(), src.to_rgb16().into_raw());
}

#[test]
fn a_full_vertical_keystone_gathers_the_top_and_opens_the_bottom() {
    let out = render(
        &flat(96, 40_000),
        &EditRecipe { perspective_vertical: 100.0, ..Default::default() },
    );
    assert!(row_white(&out, 2) > 0, "gathering the top must leave void there");
    assert_eq!(row_white(&out, 93), 0, "opening the bottom must fill it");
    let (top, bottom) = (picture_width_at(&out, 2), picture_width_at(&out, 93));
    assert!(bottom > top * 2, "the bottom must be wider: {bottom} vs {top}");
}

#[test]
fn a_full_horizontal_keystone_gathers_one_side_and_opens_the_other() {
    let out = render(
        &flat(96, 40_000),
        &EditRecipe { perspective_horizontal: 100.0, ..Default::default() },
    );
    assert!(column_white(&out, 2) > 0, "gathering one side must leave void there");
    assert_eq!(column_white(&out, 93), 0, "opening the other side must fill it");
}

#[test]
fn an_offset_slides_the_picture_and_writes_a_white_void() {
    let out = render(
        &flat(64, 40_000),
        &EditRecipe { perspective_x: 30.0, ..Default::default() },
    );
    let rgb = out.to_rgb16();
    let void = rgb.pixels().filter(|p| p.0 == [u16::MAX; 3]).count();
    let black = rgb.pixels().filter(|p| p.0 == [0; 3]).count();
    let lit = rgb.pixels().filter(|p| p.0[0] == 40_000).count();
    assert!(void > 64 * 8, "a quarter-frame slide must leave a void: {void}");
    assert_eq!(black, 0, "the void is white, not black");
    assert!(lit > 64 * 32, "most of the frame is still the picture: {lit}");
}

#[test]
fn a_zero_scale_returns_the_frame_untouched() {
    let src = dot_at(64, 0.25, 0.25);
    let out = render(&src, &EditRecipe { perspective_scale: 0.0, ..Default::default() });
    assert_eq!(out.to_rgb16().into_raw(), src.to_rgb16().into_raw());
}

#[test]
fn upright_mode_zero_is_off_and_mode_three_uses_the_third_matrix() {
    let identity = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let right = [1.0, 0.0, 0.2, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let down = [1.0, 0.0, 0.0, 0.0, 1.0, 0.2, 0.0, 0.0, 1.0];
    let matrices = vec![identity, right, identity, down, identity, identity];
    let src = dot_at(256, 0.25, 0.25);

    let off = render(
        &src,
        &EditRecipe {
            perspective_upright: 0.0,
            upright_transform: matrices.clone(),
            ..Default::default()
        },
    );
    assert_eq!(off.to_rgb16().into_raw(), src.to_rgb16().into_raw());

    let (x, y) = centroid(&render(
        &src,
        &EditRecipe {
            perspective_upright: 3.0,
            upright_transform: matrices,
            ..Default::default()
        },
    ));
    assert!((x - 63.75).abs() < 3.0, "mode 3 must not use index 1: x={x}");
    assert!((y - 114.75).abs() < 4.0, "mode 3 must apply index 3: y={y}");
}

#[test]
fn a_flat_frame_with_upright_vertical_is_left_untouched() {
    let src = flat(64, 30_000);
    let out = render(
        &src,
        &EditRecipe { perspective_upright: 3.0, ..Default::default() },
    );
    assert_eq!(out.to_rgb16().into_raw(), src.to_rgb16().into_raw());
}

#[test]
fn guided_upright_without_a_matrix_is_left_untouched() {
    let src = flat(64, 30_000);
    let out = render(
        &src,
        &EditRecipe { perspective_upright: 5.0, ..Default::default() },
    );
    assert_eq!(out.to_rgb16().into_raw(), src.to_rgb16().into_raw());

    // `_5` is the identity Lightroom writes for a Guided correction with no
    // guides; an identity is not an answer either.
    let identity = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let out = render(
        &src,
        &EditRecipe {
            perspective_upright: 5.0,
            upright_transform: vec![identity; 6],
            ..Default::default()
        },
    );
    assert_eq!(out.to_rgb16().into_raw(), src.to_rgb16().into_raw());
}

#[test]
fn constrain_crop_shrinks_the_delivered_frame_until_it_fits() {
    let src = flat(96, 40_000);
    let slide = EditRecipe { perspective_x: 18.0, ..Default::default() };
    let unconstrained = render(&src, &slide);
    assert_eq!((unconstrained.width(), unconstrained.height()), (96, 96));
    assert!(white_count(&unconstrained) > 0, "premise: the slide leaves a void");

    let constrained = render(
        &src,
        &EditRecipe { crop_constrain_to_warp: true, ..slide },
    );
    assert!(constrained.width() < 96 && constrained.height() < 96, "it must shrink");
    assert_eq!(white_count(&constrained), 0, "the delivered crop must contain no void");
}

#[test]
fn each_manual_slider_moves_the_probe_in_its_documented_direction() {
    let centre = 127.5;
    let neutral = |fx, fy| centroid(&dot_at(256, fx, fy));

    let (x, y) = centroid(&render(
        &dot_at(256, 0.5, 0.25),
        &EditRecipe { perspective_vertical: 100.0, ..Default::default() },
    ));
    assert!((x - centre).abs() < 1.5, "a vertical keystone must not move x: {x}");
    assert!(y > neutral(0.5, 0.25).1 + 5.0, "V+100 must gather the top: {y}");

    let (x, y) = centroid(&render(
        &dot_at(256, 0.25, 0.5),
        &EditRecipe { perspective_horizontal: 100.0, ..Default::default() },
    ));
    assert!((y - centre).abs() < 1.5, "a horizontal keystone must not move y: {y}");
    assert!(x > neutral(0.25, 0.5).0 + 5.0, "H+100 must gather one side: {x}");

    let (x0, y0) = neutral(0.25, 0.25);
    let (x, y) = centroid(&render(
        &dot_at(256, 0.25, 0.25),
        &EditRecipe { perspective_rotate: 5.0, ..Default::default() },
    ));
    let before = (y0 - centre).atan2(x0 - centre).to_degrees();
    let after = (y - centre).atan2(x - centre).to_degrees();
    let turned = ((after - before + 540.0) % 360.0) - 180.0;
    assert!((turned - 5.0).abs() < 1.0, "Rotate +5 must turn the probe 5°: {turned}");

    let (x, y) = centroid(&render(
        &dot_at(256, 0.25, 0.25),
        &EditRecipe { perspective_scale: 120.0, ..Default::default() },
    ));
    let before = ((x0 - centre).powi(2) + (y0 - centre).powi(2)).sqrt();
    let after = ((x - centre).powi(2) + (y - centre).powi(2)).sqrt();
    assert!((after / before - 1.2).abs() < 0.02, "Scale 120 must be 1.2×: {}", after / before);

    let (x, y) = centroid(&render(
        &dot_at(256, 0.25, 0.25),
        &EditRecipe { perspective_aspect: 50.0, ..Default::default() },
    ));
    let dx = (x - centre).abs() / (x0 - centre).abs();
    let dy = (y - centre).abs() / (y0 - centre).abs();
    assert!((dx - 0.9535).abs() < 0.02 && (dy - 1.0488).abs() < 0.02, "Aspect 50: {dx} × {dy}");

    let (x, y) = centroid(&render(
        &dot_at(256, 0.5, 0.5),
        &EditRecipe { perspective_x: 30.0, ..Default::default() },
    ));
    assert!((x - (centre + 62.1)).abs() < 2.0, "X+30 must slide 0.244 of the width: {x}");
    assert!((y - centre).abs() < 1.5, "X must not move y: {y}");

    let (x, y) = centroid(&render(
        &dot_at(256, 0.5, 0.5),
        &EditRecipe { perspective_y: -30.0, ..Default::default() },
    ));
    assert!((y - (centre + 62.1)).abs() < 2.0, "Y−30 must slide positive: {y}");
    assert!((x - centre).abs() < 1.5, "Y must not move x: {x}");
}

#[test]
fn a_supplied_upright_matrix_is_the_warp_and_pivots_on_the_frame_centre() {
    #[allow(clippy::excessive_precision)]
    const ADOBE: [f32; 9] = [
        1.016961743,
        0.007720874,
        -0.012341308,
        -0.017371966,
        1.016961743,
        0.000205112,
        0.0,
        0.0,
        1.0,
    ];
    let identity = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let recipe = EditRecipe {
        perspective_upright: 1.0,
        upright_transform: vec![identity, ADOBE],
        ..Default::default()
    };

    let centred = centroid(&render(&dot_at(256, 0.5, 0.5), &recipe));
    assert!(
        (centred.0 - 127.5).abs() < 1.0 && (centred.1 - 127.5).abs() < 1.0,
        "the supplied matrix must pivot on the frame centre: {centred:?}"
    );
    let before = centroid(&dot_at(256, 0.25, 0.25));
    let after = centroid(&render(&dot_at(256, 0.25, 0.25), &recipe));
    assert!(
        (after.0 - before.0).abs() > 1.0 || (after.1 - before.1).abs() > 1.0,
        "the supplied matrix must be the warp: {before:?} -> {after:?}"
    );
}

#[test]
fn rotate_is_rigid_in_pixels_on_a_three_by_two_frame() {
    let (w, h) = (384u32, 256u32);
    // On the horizontal axis the per-axis box would turn this point by
    // atan(tan 5° / aspect), not 5°, so the probe can tell the two apart.
    let src = dot_rect(w, h, 0.75, 0.5);
    let (x0, y0) = centroid(&src);
    let (x1, y1) = centroid(&render(
        &src,
        &EditRecipe { perspective_rotate: 5.0, ..Default::default() },
    ));
    let (cx, cy) = ((w - 1) as f32 / 2.0, (h - 1) as f32 / 2.0);
    let before = (y0 - cy).atan2(x0 - cx).to_degrees();
    let after = (y1 - cy).atan2(x1 - cx).to_degrees();
    let turned = ((after - before + 540.0) % 360.0) - 180.0;
    assert!(
        (turned - 5.0).abs() < 1.0,
        "Rotate +5 must be 5° in PIXELS on a 3:2 frame: {turned}"
    );
}

#[test]
fn the_keystone_uses_the_short_edge_on_both_orientations() {
    let land = dot_rect(384, 256, 0.25, 0.5);
    let (lx0, _) = centroid(&land);
    let (lx1, _) = centroid(&render(
        &land,
        &EditRecipe { perspective_horizontal: 50.0, ..Default::default() },
    ));
    let port = dot_rect(256, 384, 0.5, 0.25);
    let (_, py0) = centroid(&port);
    let (_, py1) = centroid(&render(
        &port,
        &EditRecipe { perspective_vertical: 50.0, ..Default::default() },
    ));
    let dx = (lx1 - lx0).abs() / 383.0;
    let dy = (py1 - py0).abs() / 383.0;
    assert!(
        (dx - dy).abs() < 0.01,
        "the same slider on the short edge must move both orientations alike: {dx} vs {dy}"
    );
}

#[test]
fn the_five_centred_sliders_keep_the_frame_centre_fixed() {
    let src = dot_at(256, 0.5, 0.5);
    for (name, recipe) in [
        ("vertical", EditRecipe { perspective_vertical: 60.0, ..Default::default() }),
        ("horizontal", EditRecipe { perspective_horizontal: 60.0, ..Default::default() }),
        ("rotate", EditRecipe { perspective_rotate: 7.0, ..Default::default() }),
        ("aspect", EditRecipe { perspective_aspect: 50.0, ..Default::default() }),
        ("scale", EditRecipe { perspective_scale: 150.0, ..Default::default() }),
    ] {
        let (x, y) = centroid(&render(&src, &recipe));
        assert!(
            (x - 127.5).abs() < 1.0 && (y - 127.5).abs() < 1.0,
            "{name} must pivot on the frame centre: ({x}, {y})"
        );
    }
    // The two offsets are the exception by definition.
    let (x, _) = centroid(&render(
        &src,
        &EditRecipe { perspective_x: 30.0, ..Default::default() },
    ));
    assert!((x - 127.5).abs() > 10.0, "an offset must move the centre");
}

#[test]
fn constrain_crop_leaves_a_crop_that_already_fits_alone() {
    let src = flat(96, 40_000);
    let crop = Some(Crop { left: 0.45, top: 0.45, right: 0.55, bottom: 0.55 });
    let plain = render(&src, &EditRecipe { crop, ..Default::default() });
    let constrained = render(
        &src,
        &EditRecipe { crop, crop_constrain_to_warp: true, ..Default::default() },
    );
    assert_eq!(
        (constrained.width(), constrained.height()),
        (plain.width(), plain.height()),
        "a crop that already fits must not be shrunk again"
    );
    assert_eq!(white_count(&constrained), 0);
}

#[test]
fn upright_runs_before_the_manual_sliders() {
    let identity = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let right = [1.0, 0.0, 0.2, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let (x, _) = centroid(&render(
        &dot_at(256, 0.5, 0.5),
        &EditRecipe {
            perspective_upright: 1.0,
            upright_transform: vec![identity, right],
            perspective_scale: 150.0,
            ..Default::default()
        },
    ));
    // Upright first: +0.2 of the width, then Scale 1.5 about the centre -> +0.3.
    assert!(
        (x - (127.5 + 0.3 * 255.0)).abs() < 3.0,
        "Upright must run before the manual sliders: x={x}"
    );
}

#[test]
fn vertical_upright_squares_a_converging_chart() {
    let src = chart(256, 256, 0.45, 0.0, true);
    let before = convergence(&src);
    assert!(before > 0.15, "premise: the chart converges ({before})");
    let out = render(
        &src,
        &EditRecipe { perspective_upright: 3.0, ..Default::default() },
    );
    assert_ne!(out.to_rgb8().into_raw(), src.to_rgb8().into_raw(), "the solver must act");
    let after = convergence(&out);
    assert!(
        after < before * 0.25,
        "Vertical must remove the convergence: {before} -> {after}"
    );
}

#[test]
fn full_removes_more_convergence_than_auto_but_auto_still_moves() {
    let src = chart(256, 256, 0.45, 0.0, true);
    let before = convergence(&src);
    assert!(before > 0.15, "premise: the chart converges ({before})");
    let auto = convergence(&render(
        &src,
        &EditRecipe { perspective_upright: 1.0, ..Default::default() },
    ));
    let full = convergence(&render(
        &src,
        &EditRecipe { perspective_upright: 4.0, ..Default::default() },
    ));
    assert!(auto < before * 0.9, "Auto must be damped, not switched off: {before} -> {auto}");
    assert!(full < auto, "Full must remove more than Auto: {full} vs {auto}");
}

#[test]
fn vertical_with_no_vertical_point_is_left_untouched_while_full_degrades() {
    // Horizontal bars converge; the vertical family states no finite point.
    let src = chart(256, 256, 0.0, 0.45, false);
    let vertical = render(
        &src,
        &EditRecipe { perspective_upright: 3.0, ..Default::default() },
    );
    assert_eq!(
        vertical.to_rgb8().into_raw(),
        src.to_rgb8().into_raw(),
        "Vertical must refuse rather than answer with the horizontal point"
    );
    let full = render(
        &src,
        &EditRecipe { perspective_upright: 4.0, ..Default::default() },
    );
    assert_ne!(
        full.to_rgb8().into_raw(),
        src.to_rgb8().into_raw(),
        "premise: Full degrades to the one point it has"
    );
}

#[test]
fn a_chart_of_parallel_bars_is_not_warped() {
    let src = chart(256, 256, 0.0, 0.0, true);
    let out = render(
        &src,
        &EditRecipe { perspective_upright: 3.0, ..Default::default() },
    );
    assert_eq!(
        out.to_rgb8().into_raw(),
        src.to_rgb8().into_raw(),
        "parallel lines need no correction"
    );
}

#[test]
fn an_identity_matrix_at_mode_four_falls_through_to_the_solver() {
    let src = chart(256, 256, 0.45, 0.0, true);
    let identity = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let out = render(
        &src,
        &EditRecipe {
            perspective_upright: 4.0,
            upright_transform: vec![identity; 5],
            ..Default::default()
        },
    );
    assert_ne!(
        out.to_rgb8().into_raw(),
        src.to_rgb8().into_raw(),
        "an identity matrix is not an answer; the solver must run"
    );
    assert!(
        convergence(&out) < convergence(&src) * 0.5,
        "the fall-through must actually correct the chart"
    );
}

#[test]
fn level_turns_a_turned_chart_without_removing_its_keystone() {
    let src = chart_turned(256, 256, 0.45, 4.0, 0.125);
    let before_tilt = bar_slope(&src);
    let before_convergence = convergence(&src);
    assert!(before_tilt.abs() > 0.04, "premise: the chart is turned ({before_tilt})");
    assert!(before_convergence > 0.15, "premise: the chart is keystoned ({before_convergence})");
    let out = render(
        &src,
        &EditRecipe { perspective_upright: 2.0, ..Default::default() },
    );
    let after_tilt = bar_slope(&out);
    assert!(after_tilt.abs() < 0.01, "Level must level the frame: {after_tilt}");
    assert!(
        convergence(&out) > before_convergence * 0.5,
        "Level must leave the photograph's keystone alone: {} vs {before_convergence}",
        convergence(&out)
    );
}

#[test]
fn level_on_a_three_by_two_frame_keeps_right_angles_right() {
    let src = chart_turned(384, 256, 0.0, 4.0, 0.125);
    let before = bar_slope(&src);
    assert!(before.abs() > 0.04, "premise: the 3:2 chart is turned ({before})");
    let out = render(
        &src,
        &EditRecipe { perspective_upright: 2.0, ..Default::default() },
    );
    let after = bar_slope(&out);
    assert!(after.abs() < 0.01, "Level must be rigid in pixels on a 3:2 frame: {after}");
}

#[test]
fn full_squares_a_turned_keystone_with_no_residual_convergence() {
    let src = chart_turned(384, 256, 0.35, 6.0, 0.125);
    let before_convergence = convergence(&src);
    let before_tilt = bar_slope(&src);
    assert!(before_convergence > 0.1, "premise: the chart converges ({before_convergence})");
    assert!(before_tilt.abs() > 0.04, "premise: the chart is turned ({before_tilt})");
    let out = render(
        &src,
        &EditRecipe { perspective_upright: 4.0, ..Default::default() },
    );
    assert!(
        convergence(&out) < before_convergence * 0.05,
        "Full must remove the convergence: {before_convergence} -> {}",
        convergence(&out)
    );
    assert!(bar_slope(&out).abs() < 0.015, "Full must level the turn: {}", bar_slope(&out));
}
