//! Slow-gated behavior contracts for the reverse fit.
//!
//! Every case here runs one real solve on a synthetic 384x256 pair, which
//! costs 15-30 s. Run them explicitly:
//!
//!     cargo test --locked --release --test fit_contract_behavior -- --ignored
//!
//! The fixtures are generated, deterministic and carry no personal data.

use autoshade::fit::{fit_recipe, fit_recipe_with, FitMode, FitOptions};
use autoshade::recipe::GradeStrength;
use image::{DynamicImage, RgbImage};

/// Both frames carry the same pixel population while the sky's spatial
/// arrangement is scrambled, so Atmosphere mode has a reachable look target
/// even though structural correlation is broken.
fn structural_permutation_pair() -> (DynamicImage, DynamicImage) {
    let (w, h) = (384u32, 256u32);
    let source = RgbImage::from_fn(w, h, |x, y| {
        let xf = x as f32 / (w - 1) as f32;
        let yf = y as f32 / (h - 1) as f32;
        let l = if y < h / 2 {
            (0.55 + 0.22 * (xf * 19.0 + yf * 7.0).sin()
                + 0.10 * (xf * 53.0 - yf * 11.0).sin())
                .clamp(0.05, 0.95)
        } else {
            (0.25 + 0.45 * xf + 0.08 * (xf * 29.0).sin()).clamp(0.03, 0.90)
        };
        image::Rgb(
            if y < h / 2 { [l * 0.82, l * 0.92, l] } else { [l, l * 0.78, l * 0.55] }
                .map(|v| (v * 255.0).round() as u8),
        )
    });
    let mut target = source.clone();
    let sky_n = (w * h / 2) as usize;
    for i in 0..sky_n {
        let from = (i * 193) % sky_n;
        let (x, y) = ((i as u32) % w, (i as u32) / w);
        let (sx, sy) = ((from as u32) % w, (from as u32) / w);
        target.put_pixel(x, y, *source.get_pixel(sx, sy));
    }
    (DynamicImage::ImageRgb8(source), DynamicImage::ImageRgb8(target))
}

fn identity_field() -> autoshade::correspond::CorrespondenceField {
    let grid = autoshade::correspond::GRID;
    let cells = grid * grid;
    autoshade::correspond::CorrespondenceField {
        model: "test".into(),
        revision: "0000000000000000000000000000000000000000".into(),
        grid_w: grid,
        grid_h: grid,
        input_size: 768,
        map_x: (0..cells).map(|c| (c % grid) as f32).collect(),
        map_y: (0..cells).map(|c| (c / grid) as f32).collect(),
        confidence: vec![1.0; cells],
    }
}

fn has_note(report: &autoshade::fit::FitReport, key: autoshade::text::Key) -> bool {
    report.notes.iter().any(|n| n.key == key)
}

#[test]
#[ignore = "slow: one real reverse solve, about 20 s; run with -- --ignored"]
fn a_divergent_pair_promotes_atmosphere_inside_its_budgets() {
    let (src, tgt) = structural_permutation_pair();
    let report = fit_recipe(&src, &tgt);
    assert_eq!(report.mode, FitMode::Atmosphere, "a structural permutation is an atmosphere pair");
    assert!(
        report.recipe.is_noop() || report.err_after <= report.err_before,
        "the solve must not ship a look that fits worse than none"
    );
    let r = &report.recipe;
    assert!(r.exposure_ev.abs() <= 1.0, "atmosphere EV budget: {}", r.exposure_ev);
    assert!(r.saturation.abs() <= 30.0, "atmosphere saturation budget: {}", r.saturation);
    assert_eq!(r.tone_curve.len(), 5, "atmosphere tone stays a robust five-point map");
    for pair in r.tone_curve.windows(2) {
        let slope = (pair[1].output as f32 - pair[0].output as f32)
            / (pair[1].input as f32 - pair[0].input as f32);
        assert!(
            (0.5 - 1e-6..=1.5 + 1e-6).contains(&slope),
            "atmosphere slope {slope} escaped its budget: {:?}",
            r.tone_curve
        );
    }
    assert!(r.red_curve.is_empty() && r.green_curve.is_empty() && r.blue_curve.is_empty());
    assert!(r.confidence <= 0.5, "atmosphere confidence cap: {}", r.confidence);
}

#[test]
#[ignore = "slow: one real reverse solve, about 20 s; run with -- --ignored"]
fn an_identity_field_changes_no_dial_and_says_so() {
    use autoshade::rationale::keys;
    let ok = |_: &DynamicImage,
              _: &DynamicImage|
     -> anyhow::Result<autoshade::correspond::CorrespondenceField> { Ok(identity_field()) };
    let (src, tgt) = structural_permutation_pair();
    let plain = fit_recipe(&src, &tgt);
    let report = fit_recipe_with(
        &src,
        &tgt,
        FitOptions { strength: GradeStrength::default(), provider: Some(&ok) },
    );
    assert_eq!(report.mode, FitMode::Atmosphere, "mode selection never reads the field");
    assert!(
        has_note(&report, keys::FIT_CORRESPONDENCE),
        "the measured field must be disclosed: {}",
        report.recipe.rationale
    );
    assert_eq!(
        (report.recipe.exposure_ev, report.recipe.tint, report.recipe.saturation),
        (plain.recipe.exposure_ev, plain.recipe.tint, plain.recipe.saturation),
        "an identity field must change no dial"
    );
}

#[test]
#[ignore = "slow: one real reverse solve, about 20 s; run with -- --ignored"]
fn an_unavailable_field_reads_the_unpaired_share_as_unmeasured() {
    use autoshade::rationale::keys;
    let failing = |_: &DynamicImage,
                   _: &DynamicImage|
     -> anyhow::Result<autoshade::correspond::CorrespondenceField> {
        anyhow::bail!("no GPU on this machine")
    };
    let (src, tgt) = structural_permutation_pair();
    let bare = fit_recipe(&src, &tgt);
    assert!(
        has_note(&bare, keys::FIT_ATMOSPHERE_REFERENCE_UNMEASURED),
        "no provider: the share is unmeasured, not zero: {}",
        bare.recipe.rationale
    );
    assert!(!has_note(&bare, keys::FIT_ATMOSPHERE_REFERENCE_UNPAIRED));
    let failed = fit_recipe_with(
        &src,
        &tgt,
        FitOptions { strength: GradeStrength::default(), provider: Some(&failing) },
    );
    assert!(has_note(&failed, keys::FIT_ATMOSPHERE_REFERENCE_UNMEASURED));
    assert!(has_note(&failed, keys::FIT_CORRESPONDENCE_UNAVAILABLE));
}
