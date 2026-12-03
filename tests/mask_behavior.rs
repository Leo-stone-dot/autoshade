use autoshade::recipe::{
    EditRecipe, LocalAdjustment, MaskCombine, MaskComponent, MaskGeometry,
};
use autoshade::render::{
    MaskFrame, dead_bitmap_rasters, feather_mask, mask_coverage, mask_from_memory_bounded,
    morph_mask, open_mask_bounded, refine_mask_guided,
};
use image::{DynamicImage, Luma, Rgb, RgbImage};

mod support;

fn radial(roundness: f32, flipped: bool, feather: f32) -> MaskGeometry {
    MaskGeometry::Radial {
        top: 0.2,
        left: 0.1,
        bottom: 0.8,
        right: 0.7,
        feather,
        roundness,
        flipped,
        angle: 0.0,
        midpoint: 50.0,
        mask_version: 2,
    }
}

fn reference(width: u32, height: u32) -> DynamicImage {
    DynamicImage::ImageRgb8(RgbImage::from_pixel(width, height, Rgb([128; 3])))
}

fn coverage(adj: &LocalAdjustment, width: u32, height: u32) -> image::GrayImage {
    mask_coverage(adj, &reference(width, height), MaskFrame::AsRendered)
}

#[test]
fn the_radial_polarity_truth_table_is_closed_on_all_four_cells() {
    let base = reference(40, 40);
    for (flipped, inverted, inside) in [
        (false, false, true),
        (false, true, false),
        (true, false, false),
        (true, true, true),
    ] {
        let adjustment = LocalAdjustment {
            mask: radial(0.0, flipped, 0.0),
            inverted,
            exposure_ev: -3.0,
            ..LocalAdjustment::default()
        };
        let out = autoshade::render::develop_preview(
            &base,
            &EditRecipe { masks: vec![adjustment], ..EditRecipe::default() },
        )
        .to_rgb8();
        let centre = out.get_pixel(20, 20)[0];
        let corner = out.get_pixel(1, 1)[0];
        assert!(
            if inside { centre < corner } else { corner < centre },
            "flipped={flipped} inverted={inverted}: expected the effect {}, centre {centre} corner {corner}",
            if inside { "inside" } else { "outside" }
        );
    }
}

#[test]
fn radial_roundness_does_not_change_a_single_weight() {
    let base = LocalAdjustment { mask: radial(0.0, false, 0.5), ..LocalAdjustment::default() };
    let plain = coverage(&base, 41, 41);
    for roundness in [-100.0f32, -35.0, -1.0, 1.0, 35.0, 100.0] {
        let turned =
            LocalAdjustment { mask: radial(roundness, false, 0.5), ..LocalAdjustment::default() };
        assert_eq!(
            coverage(&turned, 41, 41).as_raw(),
            plain.as_raw(),
            "roundness {roundness} changed the coverage"
        );
    }
}

fn linear(zero_x: f32, zero_y: f32, full_x: f32, full_y: f32) -> MaskGeometry {
    MaskGeometry::Linear { zero_x, zero_y, full_x, full_y }
}

fn with_component(mode: MaskCombine) -> LocalAdjustment {
    LocalAdjustment {
        mask: linear(0.0, 0.5, 1.0, 0.5),
        components: vec![MaskComponent {
            inverted: false,
            geometry: linear(0.5, 0.0, 0.5, 1.0),
            mode,
        }],
        ..LocalAdjustment::default()
    }
}

#[test]
fn mask_components_union_carve_and_intersect_the_base_coverage() {
    const N: u32 = 41;
    let base = coverage(&LocalAdjustment { mask: linear(0.0, 0.5, 1.0, 0.5), ..LocalAdjustment::default() }, N, N);
    let component =
        coverage(&LocalAdjustment { mask: linear(0.5, 0.0, 0.5, 1.0), ..LocalAdjustment::default() }, N, N);
    for mode in [MaskCombine::Add, MaskCombine::Subtract, MaskCombine::Intersect] {
        let got = coverage(&with_component(mode), N, N);
        for (x, y, pixel) in got.enumerate_pixels() {
            let b = f32::from(base.get_pixel(x, y)[0]) / 255.0;
            let c = f32::from(component.get_pixel(x, y)[0]) / 255.0;
            let expected = match mode {
                MaskCombine::Add => 1.0 - (1.0 - b) * (1.0 - c),
                MaskCombine::Subtract => b * (1.0 - c),
                MaskCombine::Intersect => b * c,
            };
            assert!(
                (f32::from(pixel[0]) / 255.0 - expected).abs() <= 2.0 / 255.0,
                "{mode:?} at ({x},{y}): got {}, want {expected}",
                pixel[0]
            );
        }
    }
}

#[test]
fn components_fold_in_list_order() {
    let base = linear(0.0, 0.5, 1.0, 0.5);
    let vertical = linear(0.5, 0.0, 0.5, 1.0);
    let build = |order: [MaskCombine; 2]| LocalAdjustment {
        mask: base.clone(),
        components: order
            .into_iter()
            .map(|mode| MaskComponent { inverted: false, geometry: vertical.clone(), mode })
            .collect(),
        ..LocalAdjustment::default()
    };
    let subtract_first = coverage(&build([MaskCombine::Subtract, MaskCombine::Add]), 41, 41);
    let add_first = coverage(&build([MaskCombine::Add, MaskCombine::Subtract]), 41, 41);
    assert_ne!(
        subtract_first.as_raw(),
        add_first.as_raw(),
        "the component list order is a semantic, not a set"
    );
}

#[test]
fn a_lost_component_raster_refuses_the_frame_and_shows_no_coverage() {
    let tree = support::TempTree::new("dead-component");
    let source = tree.path().join("source.dng");
    std::fs::write(
        &source,
        support::synthetic_dng_with(
            16,
            12,
            rawler::decoders::Orientation::Normal,
            None,
            None,
            0,
            None,
            None,
            None,
        ),
    )
    .unwrap();
    let missing = tree.path().join("missing").join("raster.png").to_string_lossy().into_owned();
    for (inverted, mode) in [
        (false, MaskCombine::Subtract),
        (true, MaskCombine::Add),
        (true, MaskCombine::Subtract),
        (true, MaskCombine::Intersect),
    ] {
        let adjustment = LocalAdjustment {
            mask: linear(0.0, 0.5, 1.0, 0.5),
            components: vec![MaskComponent {
                inverted,
                geometry: MaskGeometry::Bitmap { path: missing.clone() },
                mode,
            }],
            exposure_ev: 1.0,
            name: "carved".into(),
            ..LocalAdjustment::default()
        };
        let recipe = EditRecipe { masks: vec![adjustment.clone()], ..EditRecipe::default() };
        let error = autoshade::render::render_to_image(&source, &recipe, None, None)
            .expect_err("a lost component raster must refuse the frame")
            .to_string();
        assert!(error.contains("carved"), "inverted={inverted} {mode:?}: {error}");
        let overlay = mask_coverage(&adjustment, &reference(41, 41), MaskFrame::AsRendered);
        assert!(
            overlay.pixels().all(|p| p[0] == 0),
            "inverted={inverted} {mode:?}: the overlay must not advertise coverage the render will not apply"
        );
        let output = tree.path().join(format!("out-{inverted}-{mode:?}.png"));
        let error = autoshade::render::render_to_file(
            &source,
            &recipe,
            &output,
            None,
            None,
            autoshade::diag::silent(),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("carved"), "the refusal names the mask: {error}");
        assert!(!output.exists(), "a refused export wrote {}", output.display());
    }
}

#[test]
fn morph_mask_grows_and_shrinks_by_the_given_radius() {
    let mut dot = image::GrayImage::new(9, 9);
    dot.put_pixel(4, 4, Luma([255]));
    let white = |img: &image::GrayImage| img.pixels().filter(|p| p[0] == 255).count();
    let grown = morph_mask(&dot, 2);
    assert_eq!(white(&grown), 25, "dilate r=2 is a 5x5 block");
    assert_eq!(white(&morph_mask(&grown, -1)), 9, "erode r=1 shrinks it to 3x3");
    assert_eq!(morph_mask(&dot, 0), dot, "radius 0 is the identity");
    assert_eq!(white(&morph_mask(&dot, -1)), 0, "erode kills a 1px dot");
}

#[test]
fn guided_refine_snaps_a_soft_boundary_onto_the_guide_edge() {
    let (w, h) = (64u32, 32u32);
    let guide = DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, _| {
        if x < w / 2 { Rgb([10, 10, 10]) } else { Rgb([245, 245, 245]) }
    }));
    let small = image::GrayImage::from_fn(w / 8, h / 8, |x, _| {
        if x < w / 16 { Luma([0]) } else { Luma([255]) }
    });
    let refined = refine_mask_guided(&small, &guide, 4, 1e-4);
    assert_eq!(refined.dimensions(), (w, h), "output at guide resolution");
    let y = h / 2;
    let left = refined.get_pixel(w / 2 - 4, y)[0];
    let right = refined.get_pixel(w / 2 + 4, y)[0];
    assert!(left < 40, "left of the guide edge must read as deselected, got {left}");
    assert!(right > 215, "right of the guide edge must read as selected, got {right}");
    let feathered = feather_mask(&refined, 2.0);
    assert_eq!(feathered.dimensions(), (w, h));
    assert!(feathered.get_pixel(2, y)[0] < 40 && feathered.get_pixel(w - 3, y)[0] > 215);
}

#[test]
fn dead_bitmap_rasters_reports_only_unloadable_geometries() {
    let tree = support::TempTree::new("dead-rasters");
    let good = tree.path().join("good.png");
    image::GrayImage::from_pixel(4, 4, Luma([200])).save(&good).unwrap();
    let missing = tree.path().join("missing").join("raster.png").to_string_lossy().into_owned();
    let mixed = LocalAdjustment {
        exposure_ev: 1.0,
        mask: MaskGeometry::Bitmap { path: good.to_string_lossy().into_owned() },
        components: vec![MaskComponent {
            inverted: false,
            geometry: MaskGeometry::Bitmap { path: missing.clone() },
            mode: MaskCombine::Subtract,
        }],
        name: "badge".into(),
        ..LocalAdjustment::default()
    };
    assert_eq!(dead_bitmap_rasters(&mixed), vec![missing]);
    let clean = LocalAdjustment {
        exposure_ev: 1.0,
        mask: MaskGeometry::Bitmap { path: good.to_string_lossy().into_owned() },
        name: "clean".into(),
        ..LocalAdjustment::default()
    };
    assert!(dead_bitmap_rasters(&clean).is_empty());
}

#[test]
fn a_mask_raster_whose_header_claims_a_huge_frame_is_refused_by_the_budget() {
    let tree = support::TempTree::new("mask-budget");
    let good = tree.path().join("small.png");
    image::GrayImage::from_pixel(4, 4, Luma([1])).save(&good).unwrap();
    assert!(open_mask_bounded(&good).is_ok());
    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 != 0 { 0xEDB8_8320 ^ (crc >> 1) } else { crc >> 1 };
            }
        }
        crc ^ 0xFFFF_FFFF
    }
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(b"IHDR");
    ihdr.extend_from_slice(&100_000u32.to_be_bytes());
    ihdr.extend_from_slice(&100_000u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 0, 0, 0, 0]);
    let mut png: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    png.extend_from_slice(&13u32.to_be_bytes());
    png.extend_from_slice(&ihdr);
    png.extend_from_slice(&crc32(&ihdr).to_be_bytes());
    png.extend_from_slice(&0u32.to_be_bytes());
    png.extend_from_slice(b"IDAT");
    png.extend_from_slice(&crc32(b"IDAT").to_be_bytes());
    png.extend_from_slice(&0u32.to_be_bytes());
    png.extend_from_slice(b"IEND");
    png.extend_from_slice(&crc32(b"IEND").to_be_bytes());
    let huge = tree.path().join("huge.png");
    std::fs::write(&huge, &png).unwrap();
    let error = open_mask_bounded(&huge).unwrap_err().to_string();
    assert!(error.contains("budget"), "{error}");
    let error = mask_from_memory_bounded(&png).unwrap_err().to_string();
    assert!(error.contains("budget"), "{error}");
}

#[test]
fn a_bitmap_mask_gates_by_its_raster_and_the_preview_goes_inert_without_it() {
    let tree = support::TempTree::new("bitmap-gate");
    let mask = tree.path().join("mask.png");
    image::GrayImage::from_fn(40, 20, |x, _| Luma([if x < 20 { 255u8 } else { 0 }]))
        .save(&mask)
        .unwrap();
    let base = reference(40, 20);
    let control = autoshade::render::develop_preview(&base, &EditRecipe::default()).to_rgb8();
    let masked = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap { path: mask.to_string_lossy().into_owned() },
            exposure_ev: 1.5,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let out = autoshade::render::develop_preview(&base, &masked).to_rgb8();
    let (white, control_white) = (out.get_pixel(5, 10)[0], control.get_pixel(5, 10)[0]);
    let (black, control_black) = (out.get_pixel(35, 10)[0], control.get_pixel(35, 10)[0]);
    assert!(
        i32::from(white) > i32::from(control_white) + 25,
        "the white half must brighten: {white} against {control_white}"
    );
    assert_eq!(black, control_black, "the black half is outside the mask");

    // The preview arm has no photograph to refuse, so a lost raster is INERT
    // there; the export path refuses instead (pinned above).
    let missing = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap {
                path: tree.path().join("missing.png").to_string_lossy().into_owned(),
            },
            exposure_ev: 1.5,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    assert_eq!(
        autoshade::render::develop_preview(&base, &missing).to_rgb8().as_raw(),
        control.as_raw(),
        "a lost raster must leave the preview exactly as it was"
    );
}

#[test]
fn the_pure_pixel_preview_says_it_has_no_photograph() {
    use autoshade::diag::{Collector, Diag, Subject};
    let tree = support::TempTree::new("pixel-only");
    let dead = EditRecipe {
        masks: vec![LocalAdjustment {
            mask: MaskGeometry::Bitmap {
                path: tree.path().join("no_such_mask.png").to_string_lossy().into_owned(),
            },
            exposure_ev: 1.5,
            ..LocalAdjustment::default()
        }],
        ..EditRecipe::default()
    };
    let sink = Collector::new();
    let _ = autoshade::render::develop_preview_with(
        &reference(8, 8),
        &dead,
        &Diag::pixels_only(&sink),
    );
    let lines = sink.take();
    assert_eq!(lines.len(), 1, "the dead raster must disclose exactly once: {lines:?}");
    assert_eq!(
        lines[0].subject,
        Subject::PixelOnly,
        "the preview arm must state that it has no photograph"
    );
    assert!(lines[0].text.contains("could not be loaded"), "unexpected line: {}", lines[0].text);
    assert!(
        lines[0].shipped().starts_with("⚠ bitmap mask '"),
        "a PixelOnly line carries no attribution: {}",
        lines[0].shipped()
    );
}

/// A centred ellipse whose right edge lands exactly on pixel 70's centre in a
/// 101-wide frame, so rho = 1 is sampled exactly rather than approached.
fn full_frame_radial(feather: f32) -> MaskGeometry {
    MaskGeometry::Radial {
        top: 0.25,
        left: 0.25,
        bottom: 0.75,
        right: 70.5 / 101.0,
        feather,
        roundness: 0.0,
        flipped: false,
        angle: 0.0,
        midpoint: 50.0,
        mask_version: 2,
    }
}

#[test]
fn feather_zero_is_an_exact_hard_edge() {
    let hard = LocalAdjustment { mask: full_frame_radial(0.0), ..LocalAdjustment::default() };
    let hard_edge = coverage(&hard, 101, 101);
    assert_eq!(hard_edge.get_pixel(50, 50)[0], 255, "the centre is inside");
    assert_eq!(hard_edge.get_pixel(70, 50)[0], 0, "the boundary is outside");
    assert_eq!(hard_edge.get_pixel(100, 50)[0], 0, "the far edge is outside");
    // The family stays continuous across the analytic/measured seam: two
    // adjacent tiny feathers must not jump away from each other.
    let tiny = |feather: f32| {
        let adjustment =
            LocalAdjustment { mask: full_frame_radial(feather), ..LocalAdjustment::default() };
        coverage(&adjustment, 101, 101)
    };
    let (a, b) = (tiny(0.0001), tiny(0.0002));
    for (x, y, pixel) in a.enumerate_pixels() {
        let other = b.get_pixel(x, y)[0];
        assert!(
            pixel[0].abs_diff(other) <= 5,
            "feather 0.0001 against 0.0002 jumped at ({x},{y}): {} against {other}",
            pixel[0]
        );
    }
}

#[test]
fn the_radial_falloff_holds_its_structural_invariants() {
    for step in 0..=20 {
        let feather = step as f32 / 20.0;
        let adjustment =
            LocalAdjustment { mask: full_frame_radial(feather), ..LocalAdjustment::default() };
        let alpha = coverage(&adjustment, 101, 101);
        assert!(
            alpha.get_pixel(47, 50)[0] >= 250,
            "the centre must stay essentially full at feather {feather}: {}",
            alpha.get_pixel(47, 50)[0]
        );
        assert_eq!(alpha.get_pixel(95, 50)[0], 0, "feather {feather} must be spent by d ~ 1.9");
        assert_eq!(alpha.get_pixel(100, 50)[0], 0, "and by the frame edge");
        let mut previous = 255i32;
        for x in 47..=100 {
            let value = i32::from(alpha.get_pixel(x, 50)[0]);
            assert!(
                value <= previous,
                "feather {feather} rises at x={x}: {previous} then {value}"
            );
            previous = value;
        }
    }
    // Inside the ellipse, more feather never reaches further.
    // Strictly inside the ellipse: ON the boundary the measured columns rise
    // with feather (the tail reaches further), so the sweep stops short of it.
    for x in [55u32, 60, 65, 69] {
        let mut previous = 256i32;
        for step in 0..=20 {
            let feather = step as f32 / 20.0;
            let adjustment =
                LocalAdjustment { mask: full_frame_radial(feather), ..LocalAdjustment::default() };
            let value = i32::from(coverage(&adjustment, 101, 101).get_pixel(x, 50)[0]);
            assert!(
                value <= previous,
                "at x={x} the coverage rises from {previous} to {value} at feather {feather}"
            );
            previous = value;
        }
    }
}

/// The published alpha(rho) profile, read through the public overlay.
///
/// The frame is sized so every published rho lands EXACTLY on a pixel centre:
/// with 501 pixels and a half-axis of 160/501, one 0.05 rho step is 8 pixels,
/// so the measurement is not blurred by sampling. Measured worst
/// deviation over all 187 values: 0.0023, which is the 8-bit overlay's half
/// code plus the table's own conditioning cost. A one-column shift moves
/// these rows by 0.05 or more.
#[test]
fn the_radial_overlay_reproduces_the_measured_alpha_profile() {
    const N: u32 = 501;
    let half = 160.0 / N as f32;
    let (lo, hi) = (0.5 - half, 0.5 + half);
    let reference = reference(N, N);
    let mut worst = 0.0f32;
    for (col, feather) in FEATHERS.iter().enumerate() {
        let mask = MaskGeometry::Radial {
            top: lo, left: lo, bottom: hi, right: hi,
            feather: feather / 100.0,
            roundness: 0.0, flipped: false, angle: 0.0, midpoint: 50.0, mask_version: 2,
        };
        let alpha = mask_coverage(
            &LocalAdjustment { mask, ..LocalAdjustment::default() },
            &reference,
            MaskFrame::AsRendered,
        );
        for (rho, row) in PUBLISHED_ALPHA {
            let x = (((0.5 + rho * half) * N as f32) - 0.5).round().clamp(0.0, (N - 1) as f32) as u32;
            let got = f32::from(alpha.get_pixel(x, N / 2)[0]) / 255.0;
            let want = row[col];
            worst = worst.max((got - want).abs());
            assert!(
                (got - want).abs() <= 0.003,
                "feather {feather} at rho = {rho}: overlay {got}, measured profile {want}"
            );
        }
    }
    assert!(worst > 0.0005, "the 8-bit overlay should carry some quantisation, saw {worst}");
}

const FEATHERS: [f32; 11] = [1.0, 5.0, 10.0, 15.0, 25.0, 35.0, 50.0, 65.0, 75.0, 90.0, 100.0];

#[rustfmt::skip]
const PUBLISHED_ALPHA: [(f32, [f32; 11]); 17] = [
	(0.1, [1.0022, 1.0022, 1.0022, 1.0022, 1.0022, 1.0023, 1.0015, 0.9816, 0.9685, 0.9491, 0.9361]),
	(0.2, [0.9987, 0.9986, 0.9987, 0.9987, 0.9986, 0.9977, 0.9920, 0.9430, 0.9107, 0.8626, 0.8307]),
	(0.3, [0.9987, 0.9986, 0.9986, 0.9986, 0.9977, 0.9917, 0.9770, 0.9004, 0.8499, 0.7749, 0.7254]),
	(0.4, [0.9992, 0.9991, 0.9989, 0.9985, 0.9941, 0.9750, 0.9477, 0.8481, 0.7825, 0.6855, 0.6214]),
	(0.5, [0.9990, 0.9987, 0.9979, 0.9962, 0.9788, 0.9338, 0.8899, 0.7771, 0.7027, 0.5927, 0.5201]),
	(0.6, [0.9998, 0.9989, 0.9965, 0.9905, 0.9390, 0.8545, 0.7893, 0.6782, 0.6051, 0.4963, 0.4242]),
	(0.7, [1.0003, 0.9984, 0.9931, 0.9714, 0.8540, 0.7279, 0.6419, 0.5490, 0.4874, 0.3958, 0.3357]),
	(0.8, [1.0010, 0.9979, 0.9827, 0.9061, 0.7041, 0.5624, 0.4719, 0.4063, 0.3629, 0.2987, 0.2560]),
	(0.9, [1.0012, 0.9947, 0.8842, 0.6923, 0.4789, 0.3784, 0.3156, 0.2764, 0.2504, 0.2110, 0.1847]),
	(0.95, [1.0008, 0.9429, 0.6680, 0.4816, 0.3443, 0.2882, 0.2494, 0.2204, 0.2010, 0.1719, 0.1523]),
	(1.0, [0.3718, 0.2448, 0.2226, 0.2159, 0.2096, 0.2037, 0.1919, 0.1713, 0.1575, 0.1368, 0.1229]),
	(1.05, [0.0002, 0.0027, 0.0226, 0.0591, 0.1083, 0.1336, 0.1433, 0.1292, 0.1198, 0.1056, 0.0962]),
	(1.1, [0.0001, 0.0007, 0.0048, 0.0173, 0.0535, 0.0838, 0.1040, 0.0946, 0.0884, 0.0790, 0.0728]),
	(1.2, [0.0001, 0.0004, 0.0011, 0.0034, 0.0129, 0.0285, 0.0482, 0.0441, 0.0415, 0.0374, 0.0347]),
	(1.3, [0.0000, 0.0002, 0.0004, 0.0009, 0.0035, 0.0080, 0.0167, 0.0148, 0.0134, 0.0115, 0.0101]),
	(1.4, [0.0000, 0.0000, 0.0001, 0.0001, 0.0003, 0.0007, 0.0016, 0.0012, 0.0009, 0.0005, 0.0002]),
	(1.45, [0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000]),
];

#[test]
fn a_linear_mask_reaches_half_coverage_at_the_measured_falloff_point() {
    let w = 101u32;
    let reference = DynamicImage::ImageRgb8(RgbImage::from_pixel(w, 1, Rgb([128; 3])));
    let mask = LocalAdjustment {
        mask: MaskGeometry::Linear { zero_x: 0.0, zero_y: 0.0, full_x: 1.0, full_y: 0.0 },
        enabled: true,
        amount: 1.0,
        ..Default::default()
    };
    let coverage = mask_coverage(&mask, &reference, MaskFrame::AsRendered);
    let mut crossing = None;
    for x in 1..w {
        let a = coverage.get_pixel(x - 1, 0)[0];
        let b = coverage.get_pixel(x, 0)[0];
        if a < 128 && b >= 128 {
            let frac = (128.0 - a as f32) / (b as f32 - a as f32);
            crossing = Some((x as f32 - 1.0 + frac) / (w - 1) as f32);
            break;
        }
    }
    let t50 = crossing.expect("the linear mask must cross half coverage");
    assert!(
        (t50 - 0.5411).abs() < 0.02 && (t50 - 0.5459).abs() < 0.02,
        "the shipped falloff must land inside the pack's measured instrument: t50={t50}"
    );
    assert!((t50 - 0.5).abs() > 0.01, "an unwarped smoothstep would already be inside it");
}
