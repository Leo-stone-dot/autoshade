use std::path::Path;

use autoshade::recipe::EditRecipe;

fn washed_curve() -> Vec<[f32; 2]> {
    vec![
        [0.0, 0.0],
        [0.55, 0.10],
        [0.80, 0.55],
        [1.0, 1.0],
    ]
}

#[test]
fn a_curve_saved_under_an_earlier_era_is_re_estimated_and_an_empty_one_is_not() {
    use autoshade::recipe::CALIB_ERA;

    // Era 1's washed fingerprint and a curve the old shape rule left alone:
    // the ERA decides now, not the shape.
    let washed = washed_curve();
    let tuned = vec![
        [0.0, 0.0],
        [0.126, 0.29],
        [0.31, 0.55],
        [0.493, 0.78],
        [1.0, 1.0],
    ];
    assert!(autoshade::pipeline::base_curve_is_pre_era(1, &washed));
    assert!(
        autoshade::pipeline::base_curve_is_pre_era(1, &tuned),
        "the shape no longer decides; the era does"
    );
    assert!(
        autoshade::pipeline::base_curve_is_pre_era(2, &tuned),
        "an era-2 pixel-histogram estimate too"
    );
    // Era-stamped recipes are never second-guessed, whatever they hold.
    assert!(
        !autoshade::pipeline::base_curve_is_pre_era(CALIB_ERA, &washed),
        "an era stamp is trusted"
    );
    assert!(!autoshade::pipeline::base_curve_is_pre_era(CALIB_ERA + 1, &washed));
    // Nothing to judge: no curve, or endpoints only.
    assert!(!autoshade::pipeline::base_curve_is_pre_era(1, &[]));
    assert!(!autoshade::pipeline::base_curve_is_pre_era(
        2,
        &[[0.0, 0.0], [1.0, 1.0]]
    ));
}

#[test]
fn repair_leaves_curve_and_stamp_alone_when_no_estimate_can_be_produced() {
    // An unreadable RAW yields NO answer: the washed curve AND the era-1
    // stamp both survive, so the next reader retries instead of trusting a
    // laundered stamp.
    let raw = Path::new("no-such-file-ever.arw");
    let washed = washed_curve();
    let mut recipe = EditRecipe {
        version: 1,
        base_curve: washed.clone(),
        ..EditRecipe::default()
    };

    let note = autoshade::pipeline::repair_pre_era_base_curve(raw, &mut recipe);

    assert!(note.is_none(), "an inability is not a repair");
    assert_eq!(recipe.base_curve, washed, "an inability must not touch the curve");
    assert_eq!(recipe.version, 1, "nor launder the stamp");
}
