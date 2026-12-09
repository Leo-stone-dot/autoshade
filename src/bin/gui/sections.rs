//! The develop panel's section table: display order, the control families whose
//! activity lights the section's ●, and the section's OWN draw.
//!
//! A row here is the whole registration: `develop_panel` walks the table and
//! calls `(section.draw)(self, ui, active)` — adding a section is a row plus its
//! draw function in the section's module, never an enum variant and a central
//! `match` in the panel. The table lives in the view layer because a row owns
//! view behaviour; the headless logic layer never sees it.

use crate::*;
use autoshade::advisor::catalogue::{family_is_active, CONTROL_FAMILIES};
use autoshade::recipe::EditRecipe;

/// A section draws through the panel projection.
pub(crate) type SectionDraw = fn(&mut PanelView<'_>, &mut egui::Ui, bool) -> bool;

/// One row of the panel.
pub(crate) struct Section {
    /// The control families the section's ● reads (empty = no dot of its own).
    pub families: &'static [&'static str],
    /// The section's draw, in one uniform shape so the panel needs no match.
    pub draw: SectionDraw,
}

/// The panel's sections, in the order it draws them.
pub(crate) const SECTIONS: &[Section] = &[
    Section {
        families: &["tone", "white_balance"],
        draw: |view, ui, active| view.dev_tone_wb(ui, active),
    },
    Section {
        families: &["presence"],
        draw: |view, ui, active| view.dev_presence(ui, active),
    },
    Section {
        families: &["curves", "parametric"],
        draw: |view, ui, active| view.dev_curves(ui, active),
    },
    Section {
        families: &["hsl", "black_white", "point_color"],
        draw: |view, ui, active| view.dev_hsl(ui, active),
    },
    Section {
        families: &["color_grade"],
        draw: |view, ui, active| view.dev_grading(ui, active),
    },
    Section {
        families: &["calibration"],
        draw: |view, ui, active| view.dev_calibration(ui, active),
    },
    Section {
        families: &["detail", "detail_effects"],
        draw: |view, ui, active| view.dev_detail(ui, active),
    },
    Section {
        families: &["effects"],
        draw: |view, ui, active| view.dev_effects(ui, active),
    },
    // Lens Blur returns ACTIONS (its build is a worker verb): the row's draw
    // applies them, and the section has no ● of its own and no family.
    Section {
        families: &[],
        draw: |view, ui, active| view.dev_lens_blur(ui, active),
    },
    Section {
        families: &["lens", "lens_effects"],
        draw: |view, ui, active| view.dev_lens(ui, active),
    },
    Section {
        families: &["transform"],
        draw: |view, ui, active| view.dev_transform(ui, active),
    },
    // Crop/straighten live in the `framing` family; the section derives that ●
    // itself (the same rule as the others).
    Section {
        families: &["framing"],
        draw: |view, ui, active| view.dev_crop(ui, active),
    },
    Section {
        families: &[],
        draw: |view, ui, active| view.dev_masks(ui, active),
    },
    Section {
        families: &[],
        draw: |view, ui, active| view.dev_versions(ui, active),
    },
    Section {
        families: &[],
        draw: |view, ui, active| view.dev_stack(ui, active),
    },
    Section {
        families: &["hdr"],
        draw: |view, ui, active| view.dev_hdr(ui, active),
    },
    Section {
        families: &[],
        draw: |view, ui, active| view.dev_export(ui, active),
    },
];

/// Is any of `section`'s families active on this recipe (its ● predicate)?
pub(crate) fn section_active(recipe: &EditRecipe, section: &Section) -> bool {
    section.families.iter().any(|name| {
        CONTROL_FAMILIES
            .iter()
            .find(|f| f.name == *name)
            .is_some_and(|f| family_is_active(f, recipe))
    })
}
