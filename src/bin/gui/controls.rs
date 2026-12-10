//! Scalar develop controls: a field binding and its presentation.
//! Bands and reset values belong to the engine catalogue. The form draws all
//! rows before applying edits, so each row sees the same recipe snapshot.

use autoshade::advisor::catalogue::form_control;
use autoshade::recipe::EditRecipe;
use autoshade::text::Key;
use crate::*;

type Field = fn(&mut EditRecipe) -> &mut f32;

#[derive(Clone, Copy)]
enum Kind {
    Plain(Field),
    Fine(Field),
    Hinted(Field, Key),
    Companion(SliderFeel),
}

pub(crate) struct ControlRow {
    id: &'static str,
    label: Key,
    kind: Kind,
}

impl ControlRow {
    fn draw(&self, ui: &mut egui::Ui, lang: Lang, recipe: &mut EditRecipe) -> Option<f32> {
        let ((min, max), reset) = form_control(self.id)?;
        let label = tr(lang, self.label);
        let field = match self.kind {
            Kind::Companion(feel) => return companion_slider_edit(ui, lang, label, recipe, self.id, min, max, feel),
            Kind::Plain(field) | Kind::Fine(field) | Kind::Hinted(field, _) => field,
        };
        let mut value = *field(recipe);
        let reset = reset.unwrap_or(0.0);
        let changed = match self.kind {
            Kind::Fine(_) => slider_fine(ui, lang, label, &mut value, min, max, reset),
            Kind::Hinted(_, hint) => slider_hinted(ui, lang, label, &mut value, min, max, reset, tr(lang, hint)),
            _ => slider(ui, lang, label, &mut value, min, max, reset),
        };
        changed.then_some(value)
    }

    fn apply(&self, recipe: &mut EditRecipe, value: f32) {
        match self.kind {
            Kind::Plain(field) | Kind::Fine(field) | Kind::Hinted(field, _) => *field(recipe) = value,
            Kind::Companion(_) => {
                let default = autoshade::recipe::LR_COMPANION_DEFAULTS.iter()
                    .find(|(name, _)| *name == self.id).map_or(0.0, |(_, value)| *value);
                if value == default {
                    recipe.clear_resolved(self.id);
                } else {
                    recipe.set_resolved(self.id, value);
                }
            }
        }
    }
}

pub(crate) fn render_rows(ui: &mut egui::Ui, lang: Lang, recipe: &mut EditRecipe, rows: &[ControlRow]) -> bool {
    let changes: Vec<_> = rows.iter().filter_map(|row| row.draw(ui, lang, recipe).map(|value| (row, value))).collect();
    let changed = !changes.is_empty();
    for (row, value) in changes {
        row.apply(recipe, value);
    }
    changed
}

const fn plain(id: &'static str, label: Key, field: Field) -> ControlRow {
    ControlRow { id, label, kind: Kind::Plain(field) }
}

const fn fine(id: &'static str, label: Key, field: Field) -> ControlRow {
    ControlRow { id, label, kind: Kind::Fine(field) }
}

const fn hinted(id: &'static str, label: Key, hint: Key, field: Field) -> ControlRow {
    ControlRow { id, label, kind: Kind::Hinted(field, hint) }
}

const fn companion(id: &'static str, label: Key, feel: SliderFeel) -> ControlRow {
    ControlRow { id, label, kind: Kind::Companion(feel) }
}

/// TONE.
pub(crate) static TONE: &[ControlRow] = &[
    plain("exposure_ev", K_DEVELOP_EXPOSURE, |r| &mut r.exposure_ev),
    plain("contrast", K_DEVELOP_CONTRAST, |r| &mut r.contrast),
    plain("highlights", K_DEVELOP_HIGHLIGHTS, |r| &mut r.highlights),
    plain("shadows", K_DEVELOP_SHADOWS, |r| &mut r.shadows),
    plain("whites", K_DEVELOP_WHITES, |r| &mut r.whites),
    plain("blacks", K_DEVELOP_BLACKS, |r| &mut r.blacks),
];

/// PRESENCE.
pub(crate) static PRESENCE: &[ControlRow] = &[
    plain("texture", K_DEVELOP_TEXTURE, |r| &mut r.texture),
    plain("clarity", K_DEVELOP_CLARITY, |r| &mut r.clarity),
    plain("dehaze", K_DEVELOP_DEHAZE, |r| &mut r.dehaze),
    plain("vibrance", K_DEVELOP_VIBRANCE, |r| &mut r.vibrance),
    plain("saturation", K_DEVELOP_SATURATION, |r| &mut r.saturation),
];

/// VIGNETTE.
pub(crate) static VIGNETTE: &[ControlRow] = &[
    plain("post_crop_vignette", K_DEVELOP_VIGNETTE_AMOUNT, |r| &mut r.post_crop_vignette),
    companion("post_crop_vignette_mid", K_DEVELOP_MIDPOINT, SliderFeel::Int),
    companion("post_crop_vignette_feather", K_DEVELOP_VIGNETTE_FEATHER, SliderFeel::Int),
    plain("post_crop_vignette_round", K_DEVELOP_VIGNETTE_ROUNDNESS, |r| &mut r.post_crop_vignette_round),
    companion("post_crop_vignette_style", K_DEVELOP_VIGNETTE_STYLE, SliderFeel::Int),
    plain("post_crop_vignette_hl", K_DEVELOP_VIGNETTE_HIGHLIGHTS, |r| &mut r.post_crop_vignette_hl),
];

/// GRAIN.
pub(crate) static GRAIN: &[ControlRow] = &[
    plain("grain", K_DEVELOP_GRAIN_AMOUNT, |r| &mut r.grain),
    companion("grain_size", K_DEVELOP_GRAIN_SIZE, SliderFeel::Int),
    companion("grain_rough", K_DEVELOP_GRAIN_ROUGHNESS, SliderFeel::Int),
];

/// HDR_HEADROOM.
pub(crate) static HDR_HEADROOM: &[ControlRow] = &[
    fine("hdr_max_ev", K_DEVELOP_HEADROOM_STOPS, |r| &mut r.hdr_max_ev),
];

/// HDR_SDR.
pub(crate) static HDR_SDR: &[ControlRow] = &[
    plain("sdr_blend", K_DEVELOP_BLEND, |r| &mut r.sdr_blend),
    plain("sdr_brightness", K_DEVELOP_BRIGHTNESS, |r| &mut r.sdr_brightness),
    plain("sdr_contrast", K_DEVELOP_CONTRAST, |r| &mut r.sdr_contrast),
    plain("sdr_highlights", K_DEVELOP_HIGHLIGHTS, |r| &mut r.sdr_highlights),
    plain("sdr_shadows", K_DEVELOP_SHADOWS, |r| &mut r.sdr_shadows),
    plain("sdr_whites", K_DEVELOP_WHITES, |r| &mut r.sdr_whites),
    plain("sdr_clarity", K_DEVELOP_CLARITY, |r| &mut r.sdr_clarity),
];

/// LENS_MANUAL.
pub(crate) static LENS_MANUAL: &[ControlRow] = &[
    plain("lens_vignette", K_DEVELOP_LENS_VIGNETTING, |r| &mut r.lens_vignette),
    plain("lens_vignette_mid", K_DEVELOP_MIDPOINT, |r| &mut r.lens_vignette_mid),
    plain("lens_distortion", K_DEVELOP_DISTORTION, |r| &mut r.lens_distortion),
];

/// LENS_PROFILE.
pub(crate) static LENS_PROFILE: &[ControlRow] = &[
    hinted("lens_profile_distortion_scale", K_DEVELOP_DISTORTION_AMOUNT, K_DEVELOP_100_EXACTLY_WHAT_THE_PROFILE_SAYS_0_SWITCHES_THA, |r| &mut r.lens_profile_distortion_scale),
    hinted("lens_profile_vignetting_scale", K_DEVELOP_VIGNETTING_AMOUNT, K_DEVELOP_100_EXACTLY_WHAT_THE_PROFILE_SAYS_0_SWITCHES_THA, |r| &mut r.lens_profile_vignetting_scale),
];

/// LENS_CA.
pub(crate) static LENS_CA: &[ControlRow] = &[
    plain("ca_r", K_DEVELOP_RED_CYAN, |r| &mut r.ca_r),
    plain("ca_b", K_DEVELOP_BLUE_YELLOW, |r| &mut r.ca_b),
];

/// LENS_DEFRINGE.
pub(crate) static LENS_DEFRINGE: &[ControlRow] = &[
    plain("defringe_purple", K_DEVELOP_PURPLE_AMOUNT, |r| &mut r.defringe_purple),
    hinted("defringe_purple_lo", K_DEVELOP_PURPLE_HUE_LOW, K_DEVELOP_A_HUE_WINDOW_CORRECTS_NOTHING_UNTIL_ITS_AMOUNT_I, |r| &mut r.defringe_purple_lo),
    hinted("defringe_purple_hi", K_DEVELOP_PURPLE_HUE_HIGH, K_DEVELOP_A_HUE_WINDOW_CORRECTS_NOTHING_UNTIL_ITS_AMOUNT_I, |r| &mut r.defringe_purple_hi),
    plain("defringe_green", K_DEVELOP_GREEN_AMOUNT, |r| &mut r.defringe_green),
    hinted("defringe_green_lo", K_DEVELOP_GREEN_HUE_LOW, K_DEVELOP_A_HUE_WINDOW_CORRECTS_NOTHING_UNTIL_ITS_AMOUNT_I, |r| &mut r.defringe_green_lo),
    hinted("defringe_green_hi", K_DEVELOP_GREEN_HUE_HIGH, K_DEVELOP_A_HUE_WINDOW_CORRECTS_NOTHING_UNTIL_ITS_AMOUNT_I, |r| &mut r.defringe_green_hi),
];

/// CAL_TINT.
pub(crate) static CAL_TINT: &[ControlRow] = &[
    plain("cal_shadow_tint", K_DEVELOP_TINT, |r| &mut r.cal_shadow_tint),
];

/// CAL_RED.
pub(crate) static CAL_RED: &[ControlRow] = &[
    plain("cal_red_hue", K_DEVELOP_HUE, |r| &mut r.cal_red_hue),
    plain("cal_red_sat", K_DEVELOP_SATURATION, |r| &mut r.cal_red_sat),
];

/// CAL_GREEN.
pub(crate) static CAL_GREEN: &[ControlRow] = &[
    plain("cal_green_hue", K_DEVELOP_HUE, |r| &mut r.cal_green_hue),
    plain("cal_green_sat", K_DEVELOP_SATURATION, |r| &mut r.cal_green_sat),
];

/// CAL_BLUE.
pub(crate) static CAL_BLUE: &[ControlRow] = &[
    plain("cal_blue_hue", K_DEVELOP_HUE, |r| &mut r.cal_blue_hue),
    plain("cal_blue_sat", K_DEVELOP_SATURATION, |r| &mut r.cal_blue_sat),
];

/// WB_TINT.
pub(crate) static WB_TINT: &[ControlRow] = &[
    plain("tint", K_DEVELOP_TINT, |r| &mut r.tint),
];

/// GRADE_GLOBALS.
pub(crate) static GRADE_GLOBALS: &[ControlRow] = &[
    plain("color_grade.blending", K_DEVELOP_BLENDING, |r| &mut r.color_grade.blending),
    plain("color_grade.balance", K_DEVELOP_BALANCE, |r| &mut r.color_grade.balance),
];

/// CROP.
pub(crate) static CROP: &[ControlRow] = &[
    fine("straighten_deg", K_DEVELOP_STRAIGHTEN, |r| &mut r.straighten_deg),
];

/// SHARPEN.
pub(crate) static SHARPEN: &[ControlRow] = &[
    companion("sharpen_radius", K_DEVELOP_SHARPEN_RADIUS, SliderFeel::Fine),
    companion("sharpen_detail", K_DEVELOP_SHARPEN_DETAIL, SliderFeel::Int),
    plain("sharpen_mask", K_DEVELOP_SHARPEN_MASKING, |r| &mut r.sharpen_mask),
];

/// NOISE_LUMA.
pub(crate) static NOISE_LUMA: &[ControlRow] = &[
    plain("noise_reduction", K_DEVELOP_NOISE_REDUCTION, |r| &mut r.noise_reduction),
    companion("nr_detail", K_DEVELOP_NOISE_DETAIL, SliderFeel::Int),
    plain("nr_contrast", K_DEVELOP_NOISE_CONTRAST, |r| &mut r.nr_contrast),
];

/// NOISE_COLOR.
pub(crate) static NOISE_COLOR: &[ControlRow] = &[
    plain("color_nr", K_DEVELOP_COLOUR_NOISE_REDUCTION, |r| &mut r.color_nr),
    companion("color_nr_detail", K_DEVELOP_COLOUR_NOISE_DETAIL, SliderFeel::Int),
    companion("color_nr_smooth", K_DEVELOP_COLOUR_NOISE_SMOOTHNESS, SliderFeel::Int),
];

/// TRANSFORM.
pub(crate) static TRANSFORM: &[ControlRow] = &[
    plain("perspective_vertical", K_DEVELOP_VERTICAL, |r| &mut r.perspective_vertical),
    plain("perspective_horizontal", K_DEVELOP_HORIZONTAL, |r| &mut r.perspective_horizontal),
    plain("perspective_rotate", K_DEVELOP_ROTATE, |r| &mut r.perspective_rotate),
    plain("perspective_scale", K_DEVELOP_TRANSFORM_SCALE, |r| &mut r.perspective_scale),
    plain("perspective_aspect", K_DEVELOP_ASPECT, |r| &mut r.perspective_aspect),
    plain("perspective_x", K_DEVELOP_X_OFFSET, |r| &mut r.perspective_x),
    plain("perspective_y", K_DEVELOP_Y_OFFSET, |r| &mut r.perspective_y),
];
