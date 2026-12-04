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

/// Four flat colour bands: the base landscape the cast fixtures share.
fn synth() -> DynamicImage {
    let (w, h) = (192u32, 128u32);
    let mut img = RgbImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let l = x as f32 / (w - 1) as f32;
            let p = match y * 4 / h {
                0 => [l, l, l],
                1 => [l, l * 0.6, l * 0.2],
                2 => [l * 0.2, l * 0.7, l],
                _ => [l * 0.3, l, l * 0.4],
            };
            img.put_pixel(x, y, image::Rgb(p.map(|c| (c * 255.0).round() as u8)));
        }
    }
    DynamicImage::ImageRgb8(img)
}

/// A blue sky over a warm ground ramp. `warm` red-lifts the ground, which is
/// the demand the channel CDF answers with a global cast.
fn coast(warm: bool) -> DynamicImage {
    let (w, h) = (192u32, 128u32);
    let mut img = RgbImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let p = if y < 64 {
                let level = 0.22 + 0.68 * y as f32 / 63.0;
                if warm {
                    [0.62 * level, 0.78 * level, 1.00 * level]
                } else {
                    [0.74 * level, 0.85 * level, 1.00 * level]
                }
            } else {
                let level = 0.15 + 0.70 * x as f32 / (w - 1) as f32;
                if warm {
                    [(0.85 * level + 0.12).min(1.0), 0.52 * level, 0.30 * level]
                } else {
                    [0.85 * level, 0.52 * level, 0.30 * level]
                }
            };
            img.put_pixel(
                x,
                y,
                image::Rgb(p.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)),
            );
        }
    }
    DynamicImage::ImageRgb8(img)
}

/// The same coast whose sky carries a 50-degree hue fan across luminance.
fn two_temperature_coast() -> DynamicImage {
    let (w, h) = (192u32, 128u32);
    let mut img = RgbImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let p = if y < 64 {
                let level = 0.22 + 0.68 * y as f32 / 63.0;
                let green = 0.9584 - 0.2167 * (y as f32 / 63.0);
                [0.74 * level, green * level, 1.00 * level]
            } else {
                let level = 0.15 + 0.70 * x as f32 / (w - 1) as f32;
                [0.85 * level, 0.52 * level, 0.30 * level]
            };
            img.put_pixel(
                x,
                y,
                image::Rgb(p.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)),
            );
        }
    }
    DynamicImage::ImageRgb8(img)
}

/// A clean landscape and its hazed rendition, made by developing `synth()`
/// with a known recipe.
fn haze_pair() -> (DynamicImage, DynamicImage) {
    use autoshade::recipe::{CurvePoint, EditRecipe};
    let clean = synth();
    let mut haze = EditRecipe {
        exposure_ev: -0.3,
        contrast: -45.0,
        blacks: 40.0,
        saturation: -40.0,
        blue_curve: vec![
            CurvePoint { input: 0, output: 25 },
            CurvePoint { input: 128, output: 132 },
            CurvePoint { input: 255, output: 255 },
        ],
        ..EditRecipe::default()
    };
    haze.clamp();
    let base = autoshade::render::develop_preview(&clean, &haze);
    (base, clean)
}

fn note_arg(report: &autoshade::fit::FitReport, key: autoshade::text::Key, arg: &str) -> Option<f32> {
    report
        .notes
        .iter()
        .find(|n| n.key == key)
        .and_then(|n| n.args.iter().find(|(k, _)| *k == arg))
        .and_then(|(_, v)| v.parse::<f32>().ok())
}

#[test]
#[ignore = "slow: three real reverse solves, about 10 s; run with -- --ignored"]
fn a_projected_cast_is_never_also_disclosed_as_an_admitted_one() {
    use autoshade::rationale::keys;
    for (name, src, tgt) in [
        ("projected", coast(false), coast(true)),
        ("refused", coast(false), two_temperature_coast()),
        ("admitted", haze_pair().0, haze_pair().1),
    ] {
        let rep = fit_recipe(&src, &tgt);
        let has = |key: autoshade::text::Key| rep.notes.iter().any(|n| n.key == key);
        assert!(
            !(has(keys::FIT_NOTE_CAST_PROJECTED) && has(keys::FIT_NOTE_CAST_ADMITTED)),
            "{name}: one cast, two accounts of itself: {}",
            rep.recipe.rationale
        );
        assert!(
            !(has(keys::FIT_NOTE_CAST_PROJECTED) && has(keys::FIT_NOTE_CAST_HUE_FANNED)),
            "{name}: projected and refused at once: {}",
            rep.recipe.rationale
        );
        assert_eq!(
            has(keys::FIT_NOTE_CAST_PROJECTED),
            has(keys::FIT_NOTE_CAST_PROJECTED_FAN) || has(keys::FIT_NOTE_CAST_PROJECTED_FAN_NA),
            "{name}: the projection's fan clause went missing: {}",
            rep.recipe.rationale
        );
        assert!(
            !(has(keys::FIT_NOTE_CAST_PROJECTED) && has(keys::FIT_NOTE_CAST_ADMITTED_BY_STRENGTH)),
            "{name}: a projected cast also claimed admission by strength: {}",
            rep.recipe.rationale
        );
        if has(keys::FIT_NOTE_CAST_PROJECTED) {
            assert!(
                has(keys::FIT_NOTE_CAST_ADMITTED_FOREIGN)
                    || has(keys::FIT_NOTE_CAST_ADMITTED_FOREIGN_NA),
                "{name}: the projection dropped the foreign-hue clause: {}",
                rep.recipe.rationale
            );
            assert!(
                !has(keys::FIT_NOTE_CAST_ADMITTED),
                "{name}: the admission head must still be absent: {}",
                rep.recipe.rationale
            );
        }
    }
}

#[test]
#[ignore = "slow: one real reverse solve, about 4 s; run with -- --ignored"]
fn a_projected_cast_quotes_the_strength_budgets_bound() {
    use autoshade::fit::FitBudget;
    use autoshade::rationale::keys;
    let rep = fit_recipe(&coast(false), &coast(true));
    let bound = note_arg(&rep, keys::FIT_NOTE_CAST_PROJECTED, "bound")
        .unwrap_or_else(|| panic!("premise broken: no projection here: {}", rep.recipe.rationale));
    assert_eq!(
        bound,
        FitBudget::for_strength(GradeStrength::default()).cast_ratio,
        "the projection must quote the bound the strength budget set"
    );
}

#[test]
#[ignore = "slow: one real reverse solve, about 4 s; run with -- --ignored"]
fn a_refused_cast_that_the_projection_cannot_clear_ships_no_curves_and_says_it_tried() {
    use autoshade::rationale::keys;
    let rep = fit_recipe(&coast(false), &two_temperature_coast());
    assert!(
        rep.recipe.red_curve.is_empty()
            && rep.recipe.green_curve.is_empty()
            && rep.recipe.blue_curve.is_empty(),
        "the cast must be withheld when the projection cannot clear: {}",
        rep.recipe.rationale
    );
    assert!(
        rep.notes.iter().any(|n| n.key == keys::FIT_NOTE_CAST_HUE_FANNED),
        "the refusal must still disclose: {}",
        rep.recipe.rationale
    );
    assert!(
        !rep.notes.iter().any(|n| n.key == keys::FIT_NOTE_CAST_PROJECTED),
        "a refused cast must not also claim a projection: {}",
        rep.recipe.rationale
    );
    let rendered = autoshade::rationale::render_one(
        rep.notes.iter().find(|n| n.key == keys::FIT_NOTE_CAST_HUE_FANNED).unwrap(),
    );
    assert!(
        rendered.contains("Shrinking them"),
        "the refusal must say the projection was tried: {rendered}"
    );
}

#[test]
#[ignore = "slow: one real reverse solve, about 4 s; run with -- --ignored"]
fn a_legitimate_haze_cast_is_admitted_and_ships_its_curves() {
    use autoshade::rationale::keys;
    let (hazed, clean) = haze_pair();
    let report = fit_recipe(&hazed, &clean);
    assert!(
        !report.recipe.blue_curve.is_empty(),
        "premise broken: the haze un-cast is no longer admitted: {}",
        report.recipe.rationale
    );
    assert!(
        report.notes.iter().any(|n| n.key == keys::FIT_NOTE_CAST_ADMITTED),
        "an admitted cast must disclose its admission: {}",
        report.recipe.rationale
    );
    assert!(
        !report.notes.iter().any(|n| n.key == keys::FIT_NOTE_CAST_PROJECTED),
        "an admitted cast is not a projection: {}",
        report.recipe.rationale
    );
}

fn one_sided_colour_pair() -> (DynamicImage, DynamicImage) {
    let (w, h) = (64u32, 64u32);
    let source = RgbImage::from_fn(w, h, |x, _| {
        let p: [f32; 3] = if x % 2 == 0 { [0.10, 0.25, 0.70] } else { [0.18, 0.35, 0.82] };
        image::Rgb(p.map(|c| (c * 255.0).round() as u8))
    });
    let target = RgbImage::from_fn(w, h, |x, _| {
        let p: [f32; 3] = if x % 2 == 0 { [0.70, 0.25, 0.10] } else { [0.82, 0.35, 0.18] };
        image::Rgb(p.map(|c| (c * 255.0).round() as u8))
    });
    (DynamicImage::ImageRgb8(source), DynamicImage::ImageRgb8(target))
}

#[test]
#[ignore = "slow: one real reverse solve, about 2 s; run with -- --ignored"]
fn a_colour_range_only_the_source_populates_is_withheld_and_named() {
    use autoshade::rationale::keys;
    let (src, tgt) = one_sided_colour_pair();
    let rep = fit_recipe(&src, &tgt);
    let withheld = rep
        .notes
        .iter()
        .find(|n| n.key == keys::FIT_NOTE_EVIDENCE_WITHHELD)
        .unwrap_or_else(|| panic!("a one-sided colour range must be disclosed: {}", rep.recipe.rationale));
    let one_sided = withheld
        .args
        .iter()
        .find(|(k, _)| *k == "one_sided")
        .map(|(_, v)| v.as_str())
        .expect("the disclosure names the one-sided ranges");
    assert!(
        one_sided.contains("Blue"),
        "the band only the source populates must be named: {one_sided}"
    );
    let blue = autoshade::recipe::HSL_BANDS
        .iter()
        .position(|b| *b == "Blue")
        .expect("Blue is one of the eight bands");
    let h = &rep.recipe.hsl;
    assert_eq!(
        (h.hue[blue], h.saturation[blue], h.luminance[blue]),
        (0.0, 0.0, 0.0),
        "a band the target never populates ships no mixer move"
    );
}
