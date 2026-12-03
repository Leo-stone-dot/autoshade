use std::collections::BTreeSet;

use autoshade::advisor::PixelTool;
use autoshade::advisor::catalogue::{
    COLOR_GRADE_CRS, CONTROL_FAMILIES, DOT_EXEMPT, HSL_AXES, HSL_AXIS_HUE, LOCAL_CONTROLS,
    NOT_A_TOOL, RECIPE_CONTROLS, color_grade_value, color_grade_value_mut, edit_recipe_schema,
    family_is_active, form_controls, global_control, global_value, hsl_value, hsl_value_mut,
    local_value, prompt_catalogue, think_envelope_schema, wheel_saturation_of,
};
use autoshade::recipe::{ColorGrade, EditRecipe, Hsl};

fn names(controls: &[autoshade::advisor::catalogue::Control], engine_only: Option<bool>) -> BTreeSet<String> {
    controls
        .iter()
        .filter(|c| engine_only.is_none_or(|e| c.engine_only == e))
        .map(|c| c.name.to_string())
        .collect()
}

fn assert_same(what: &str, left: (&str, &BTreeSet<String>), right: (&str, &BTreeSet<String>)) {
    let missing: Vec<&str> = left.1.difference(right.1).map(String::as_str).collect();
    let extra: Vec<&str> = right.1.difference(left.1).map(String::as_str).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "{what}: in {} but not in {}: {missing:?}; in {} but not in {}: {extra:?}",
        left.0,
        right.0,
        right.0,
        left.0,
    );
}

#[test]
fn hsl_axis_hue_is_the_first_axis() {
    assert_eq!(HSL_AXES[HSL_AXIS_HUE].0, "hue");
    assert_eq!(HSL_AXES[HSL_AXIS_HUE].1, "HueAdjustment");
}

#[test]
fn every_wheel_hue_is_paired_with_its_saturation() {
    let mut paired = 0;
    for (field, _) in COLOR_GRADE_CRS {
        match wheel_saturation_of(field) {
            Some(sat) => {
                paired += 1;
                assert!(field.ends_with("_hue"), "{field} is not a hue field");
                assert_eq!(sat.strip_suffix("_sat"), field.strip_suffix("_hue"));
                assert!(COLOR_GRADE_CRS.iter().any(|(f, _)| *f == sat), "{sat} is not a colour-grade field");
            }
            None => assert!(!field.ends_with("_hue"), "{field} has no saturation"),
        }
    }
    assert_eq!(paired, 4, "four wheels, four hue/saturation pairs");
}

#[test]
fn the_mutable_accessors_mirror_their_readers() {
    let mut hsl = Hsl::default();
    for (axis, _) in HSL_AXES.iter().enumerate() {
        for band in 0..autoshade::recipe::HSL_BANDS.len() {
            assert_eq!(
                hsl_value(&hsl, axis, band).is_some(),
                hsl_value_mut(&mut hsl, axis, band).is_some(),
                "hsl ({axis}, {band})"
            );
        }
    }
    assert!(hsl_value_mut(&mut hsl, HSL_AXES.len(), 0).is_none(), "no fourth axis");
    assert!(hsl_value_mut(&mut hsl, 0, autoshade::recipe::HSL_BANDS.len()).is_none(), "no ninth band");
    let mut cg = ColorGrade::default();
    for (field, _) in COLOR_GRADE_CRS {
        assert_eq!(
            color_grade_value(&cg, field).is_some(),
            color_grade_value_mut(&mut cg, field).is_some(),
            "colour grade {field}"
        );
    }
    assert!(color_grade_value_mut(&mut cg, "not-a-wheel").is_none());
    *hsl_value_mut(&mut hsl, 1, 5).unwrap() = 12.0;
    assert_eq!(hsl_value(&hsl, 1, 5), Some(12.0));
    *color_grade_value_mut(&mut cg, "shadow_sat").unwrap() = 7.0;
    assert_eq!(color_grade_value(&cg, "shadow_sat"), Some(7.0));
}

#[test]
fn the_form_controls_state_bands_and_resets() {
    let rows = form_controls();
    assert!(rows.len() > 20, "the form list is not the empty set");
    let exposure = rows.iter().find(|(n, _, _)| *n == "exposure_ev").expect("exposure_ev listed");
    assert_eq!(exposure.1, (-5.0, 5.0), "the band is the clamp band");
    assert_eq!(exposure.2, Some(0.0), "the reset is the default recipe's scalar");
    let grain = rows.iter().find(|(n, _, _)| *n == "grain_size").expect("grain_size listed");
    assert_eq!(grain.2, Some(25.0), "a companion resets to Lightroom's default");
    let mut names: Vec<&str> = rows.iter().map(|(n, _, _)| *n).collect();
    let before = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), before, "a control is listed once");
    for (_, (lo, hi), _) in &rows {
        assert!(lo < hi, "bands are ordered");
    }
}

#[test]
fn stated_ranges_are_the_ranges_clamp_enforces() {
    for c in RECIPE_CONTROLS.iter().filter(|c| c.shape.is_scalar()) {
        let (lo, hi) = c.range.unwrap_or_else(|| panic!("{} has no stated range", c.name));
        let span = hi - lo;
        for (probe, want) in [(hi + span + 1.0, hi), (lo - span - 1.0, lo)] {
            let json = format!("{{\"{}\": {probe}}}", c.name);
            let mut r: EditRecipe = serde_json::from_str(&json)
                .unwrap_or_else(|e| panic!("{} probe {probe} did not deserialize: {e}", c.name));
            r.clamp();
            let got = global_value(&r, c.name).and_then(|v| v.scalar());
            assert_eq!(got, Some(want), "{}: registry {lo}..{hi}, clamp maps {probe} to {got:?}", c.name);
        }
    }
    for c in LOCAL_CONTROLS.iter().filter(|c| c.shape.is_scalar()) {
        let (lo, hi) = c.range.unwrap_or_else(|| panic!("{} has no stated range", c.name));
        let span = hi - lo;
        for (probe, want) in [(hi + span + 1.0, hi), (lo - span - 1.0, lo)] {
            let json = format!("{{\"masks\": [{{\"{}\": {probe}}}]}}", c.name);
            let mut r: EditRecipe = serde_json::from_str(&json)
                .unwrap_or_else(|e| panic!("{} probe {probe} did not deserialize: {e}", c.name));
            r.clamp();
            let got = r.masks.first().and_then(|m| local_value(m, c.name)).and_then(|v| v.scalar());
            assert_eq!(got, Some(want), "mask {}: registry {lo}..{hi}, clamp maps {probe} to {got:?}", c.name);
        }
    }
}

#[test]
fn prompt_catalogue_lists_every_ai_visible_control() {
    let text = prompt_catalogue();
    for c in RECIPE_CONTROLS.iter().chain(LOCAL_CONTROLS.iter()) {
        let bullet = format!("• {} (", c.name);
        if c.engine_only {
            let shared = LOCAL_CONTROLS.iter().chain(RECIPE_CONTROLS.iter()).any(|o| o.name == c.name && !o.engine_only);
            assert!(shared || !text.contains(&bullet), "{} is engine-only but the prompt advertises it", c.name);
        } else {
            assert!(text.contains(&bullet), "{} is missing from the prompt catalogue", c.name);
            assert!(text.contains(c.purpose), "{}'s purpose line is missing", c.name);
        }
    }
    assert!(text.contains("ABSOLUTE colour temperature in Kelvin"), "{text}");
    assert!(text.contains("RELATIVE to the as-shot white balance"), "{text}");
}

#[test]
fn every_ai_visible_control_belongs_to_exactly_one_family() {
    let mut owned: Vec<&str> = Vec::new();
    for f in &CONTROL_FAMILIES {
        for m in f.members {
            assert!(!owned.contains(m), "{m} is claimed by two families");
            let c = global_control(m).unwrap_or_else(|| panic!("family {} names unknown control {m}", f.name));
            assert_eq!(!c.engine_only, f.ai_visible(), "family {} mixes AI-visible and engine-only members ({m})", f.name);
            owned.push(m);
        }
    }
    let owned: BTreeSet<String> = owned
        .into_iter()
        .filter(|m| global_control(m).is_some_and(|c| !c.engine_only))
        .map(str::to_string)
        .collect();
    let tools: BTreeSet<String> = names(&RECIPE_CONTROLS, Some(false))
        .into_iter()
        .filter(|n| !NOT_A_TOOL.contains(&n.as_str()))
        .collect();
    assert_same("the tool families", ("the registry's AI-visible develop tools", &tools), ("the families' members", &owned));
    for n in NOT_A_TOOL {
        assert!(global_control(n).is_some_and(|c| !c.engine_only), "{n} is excluded from the plan but is not an AI-visible control");
    }
}

#[test]
fn dot_exempt_names_exist_and_state_a_reason() {
    for (name, why) in DOT_EXEMPT {
        let c = global_control(name).unwrap_or_else(|| panic!("DOT_EXEMPT names unknown control {name}"));
        assert!(!why.trim().is_empty(), "{name} is exempt with no stated reason");
        assert!(CONTROL_FAMILIES.iter().any(|f| f.members.contains(&c.name)), "{name} belongs to no family");
        let f = CONTROL_FAMILIES.iter().find(|f| f.members.contains(&c.name)).expect("checked above");
        let mut moved = EditRecipe::default();
        let neutral = EditRecipe::default();
        match name {
            &"lens_vignette_mid" => moved.lens_vignette_mid = 12.0,
            &"param_shadow_split" => moved.param_shadow_split = 40.0,
            &"param_midtone_split" => moved.param_midtone_split = 60.0,
            &"param_highlight_split" => moved.param_highlight_split = 85.0,
            &"post_crop_vignette_mid" => moved.post_crop_vignette_mid = 80.0,
            &"post_crop_vignette_feather" => moved.post_crop_vignette_feather = 20.0,
            &"post_crop_vignette_round" => moved.post_crop_vignette_round = -70.0,
            &"post_crop_vignette_style" => moved.post_crop_vignette_style = 3.0,
            &"post_crop_vignette_hl" => moved.post_crop_vignette_hl = 100.0,
            &"grain_size" => moved.grain_size = 90.0,
            &"grain_rough" => moved.grain_rough = 10.0,
            &"defringe_purple_lo" => moved.defringe_purple_lo = 5.0,
            &"defringe_purple_hi" => moved.defringe_purple_hi = 95.0,
            &"defringe_green_lo" => moved.defringe_green_lo = 5.0,
            &"defringe_green_hi" => moved.defringe_green_hi = 95.0,
            band if band.starts_with("gray_") => {
                let i = autoshade::recipe::HSL_BANDS
                    .iter()
                    .position(|b| band.strip_prefix("gray_") == Some(b.to_lowercase().as_str()))
                    .unwrap_or_else(|| panic!("{band} names no B&W band"));
                *moved.gray_mixer_mut(i).expect("eight bands") = 40.0;
            }
            other => panic!("{other} has no exemption probe — add one with the entry"),
        }
        assert_ne!(global_value(&moved, name), global_value(&neutral, name), "{name}: the probe must move");
        assert!(!family_is_active(f, &moved), "{name} must not light the {} dot", f.name);
    }
}

#[test]
fn the_think_envelope_nests_the_recipe_schema_unchanged() {
    let env = think_envelope_schema();
    assert_eq!(env["properties"]["recipe"], edit_recipe_schema(), "the nested recipe must be the same schema");
    assert_eq!(
        env["required"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect::<Vec<_>>(),
        vec!["scene", "tool_plan", "intended_look", "recipe", "self_critique", "pixel_tool_suggestions"],
        "the required array is the declared thinking order"
    );
    assert_eq!(env["additionalProperties"], false, "strict mode");
    assert_eq!(
        env["properties"]["pixel_tool_suggestions"]["items"]["properties"]["tool"]["enum"]
            .as_array()
            .expect("the tool field is an enum")
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect::<Vec<_>>(),
        PixelTool::ALL.iter().map(|(n, _)| *n).collect::<Vec<_>>()
    );
}
