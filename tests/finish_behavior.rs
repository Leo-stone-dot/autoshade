use autoshade::recipe::{Crop, EditRecipe, LensProfile};
use autoshade::render::{frame_and_finish, CropPolicy, FilmScale};
use image::{DynamicImage, GenericImageView, ImageBuffer, Rgb};

fn to_u16(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0).round() as u16
}

fn grey(w: u32, h: u32, v: f32) -> DynamicImage {
    DynamicImage::ImageRgb16(ImageBuffer::from_pixel(w, h, Rgb([to_u16(v); 3])))
}

fn flat(w: u32, h: u32, c: [f32; 3]) -> DynamicImage {
    DynamicImage::ImageRgb16(ImageBuffer::from_pixel(w, h, Rgb([to_u16(c[0]), to_u16(c[1]), to_u16(c[2])])))
}

fn finished(img: DynamicImage, r: &EditRecipe, policy: CropPolicy) -> DynamicImage {
    frame_and_finish(img, r, &LensProfile::default(), FilmScale::NATIVE, policy)
}

fn at(img: &DynamicImage, x: u32, y: u32) -> [f32; 3] {
    match img {
        DynamicImage::ImageRgb16(b) => {
            let p = b.get_pixel(x, y).0;
            [p[0] as f32 / 65535.0, p[1] as f32 / 65535.0, p[2] as f32 / 65535.0]
        }
        DynamicImage::ImageRgb8(b) => {
            let p = b.get_pixel(x, y).0;
            [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0]
        }
        other => panic!("the finishing pass answered in {other:?}"),
    }
}

fn luma(img: &DynamicImage, x: u32, y: u32) -> f32 {
    let p = at(img, x, y);
    0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]
}

fn vignetted(amount: f32) -> EditRecipe {
    EditRecipe { post_crop_vignette: amount, ..Default::default() }
}

fn linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

#[test]
fn the_vignette_is_centred_on_the_crop_and_not_on_the_frame() {
    let r = EditRecipe {
        crop: Some(Crop { left: 0.0, top: 0.0, right: 0.5, bottom: 1.0 }),
        ..vignetted(-100.0)
    };
    let keep = finished(grey(200, 100, 0.5), &r, CropPolicy::Keep);
    assert_eq!(keep.dimensions(), (200, 100));
    let crop_centre = luma(&keep, 50, 50);
    assert!((crop_centre - 0.5).abs() < 1e-3, "the crop's own centre is untouched: {crop_centre}");
    assert!(luma(&keep, 1, 1) < 0.2, "the crop's corner is darkened");
    assert!(luma(&keep, 150, 50) < crop_centre - 0.1, "outside the crop is not a second vignette");
    assert!(luma(&keep, 100, 50) < crop_centre - 0.05, "the frame's centre is not the crop's");

    let cut = finished(grey(200, 100, 0.5), &r, CropPolicy::Cut);
    assert_eq!(cut.dimensions(), (100, 100));
    for (x, y) in [(1, 1), (50, 50), (99, 99), (20, 80)] {
        assert!((luma(&cut, x, y) - luma(&keep, x, y)).abs() < 2e-4, "({x},{y})");
    }
}

#[test]
fn the_vignette_is_sampled_at_the_pixel_centre() {
    let img = finished(grey(100, 100, 0.5), &vignetted(-100.0), CropPolicy::Keep);
    for (a, b) in [((5, 50), (94, 50)), ((50, 5), (50, 94)), ((10, 10), (89, 89))] {
        let (la, lb) = (luma(&img, a.0, a.1), luma(&img, b.0, b.1));
        assert!(la < 0.48, "premise: the vignette reaches ({}, {}): {la}", a.0, a.1);
        assert!((la - lb).abs() < 2e-4, "{a:?} {la} against {b:?} {lb}: not symmetric");
    }
}

#[test]
fn the_companions_render_lightrooms_defaults_when_silent() {
    let silent = vignetted(-80.0);
    let mut spelt = vignetted(-80.0);
    spelt.set_resolved("post_crop_vignette_mid", 50.0);
    spelt.set_resolved("post_crop_vignette_feather", 50.0);
    spelt.set_resolved("post_crop_vignette_style", 1.0);
    let a = finished(grey(64, 64, 0.5), &silent, CropPolicy::Cut);
    let b = finished(grey(64, 64, 0.5), &spelt, CropPolicy::Cut);
    assert_eq!(a.as_bytes(), b.as_bytes(), "absent companions are Lightroom's defaults");
    assert!(luma(&a, 0, 0) < 0.3, "and they really render a vignette");
    assert!((luma(&a, 32, 32) - 0.5).abs() < 1e-3, "whose centre is clean");
}

#[test]
fn the_three_vignette_styles_differ_the_way_adobe_describes_them() {
    let colour = [1.0, 0.45, 0.45];
    let style = |n: f32, hl: f32| {
        let mut r = vignetted(-100.0);
        r.post_crop_vignette_hl = hl;
        r.set_resolved("post_crop_vignette_style", n);
        at(&finished(flat(48, 48, colour), &r, CropPolicy::Cut), 0, 0)
    };
    let (hp, cp, po) = (style(1.0, 100.0), style(2.0, 100.0), style(3.0, 100.0));
    let ratio = |p: [f32; 3]| linear(p[0]) / linear(p[1]).max(1e-6);
    assert!(hp[0] > cp[0] + 0.05, "Highlight Priority recovers the clipped channel: {hp:?}");
    assert!(ratio(hp) > ratio(colour) * 1.5, "and the ratio moves: {} vs {}", ratio(hp), ratio(colour));
    assert!((ratio(cp) / ratio(colour) - 1.0).abs() < 0.02, "Colour Priority keeps the hue");
    assert!(po[0] < cp[0] && po[0] < 0.05, "Paint Overlay flattens toward black: {po:?}");
    let shadow = |n: f32| {
        let mut r = vignetted(-50.0);
        r.set_resolved("post_crop_vignette_style", n);
        luma(&finished(grey(48, 48, 0.05), &r, CropPolicy::Cut), 0, 0)
    };
    assert!(shadow(3.0) > shadow(2.0) * 1.5, "a flat mix is not a gain");
}

#[test]
fn highlights_only_spare_a_vignette_that_darkens() {
    const TONE: f32 = 0.80;
    const AMOUNT: f32 = 15.0;
    let run = |amount: f32, hl: f32| {
        let mut r = vignetted(amount);
        r.post_crop_vignette_hl = hl;
        finished(grey(48, 48, TONE), &r, CropPolicy::Cut)
    };
    let darken = |hl: f32| luma(&run(-AMOUNT, hl), 0, 0);
    assert!(darken(100.0) > darken(0.0) + 0.01, "the highlight window must be open here");
    assert_eq!(run(AMOUNT, 0.0).as_bytes(), run(AMOUNT, 100.0).as_bytes(), "brightening has nothing to spare");
    let deep = |hl: f32| {
        let mut r = vignetted(-100.0);
        r.post_crop_vignette_hl = hl;
        luma(&finished(grey(48, 48, 0.12), &r, CropPolicy::Cut), 0, 0)
    };
    assert!((deep(100.0) - deep(0.0)).abs() < 1e-3, "a shadow is not a highlight");
}

#[test]
fn roundness_moves_the_contour_between_the_crops_edge_and_a_circle() {
    let shape = |round: f32| {
        let mut r = vignetted(-100.0);
        r.post_crop_vignette_round = round;
        let img = finished(grey(200, 100, 0.5), &r, CropPolicy::Cut);
        (luma(&img, 100, 0), luma(&img, 0, 50))
    };
    let (top0, left0) = shape(0.0);
    assert!((top0 - left0).abs() < 0.02, "at 0 the contour follows the crop's aspect");
    let (top_round, left_round) = shape(100.0);
    assert!(left_round < left0 - 0.05, "+100 is a circle inscribed in the short edge");
    assert!((top_round - top0).abs() < 0.02, "the short edge keeps its contour");
    let (top_rect, _) = shape(-100.0);
    assert!(top_rect < top0 - 0.02, "−100 hugs the crop's edges");
}

#[test]
fn grain_is_deterministic_sized_in_film_pixels_and_fades_out_of_both_ends() {
    let r = EditRecipe { grain: 100.0, ..Default::default() };
    let once = finished(grey(96, 96, 0.5), &r, CropPolicy::Cut);
    let again = finished(grey(96, 96, 0.5), &r, CropPolicy::Cut);
    assert_eq!(once.as_bytes(), again.as_bytes(), "the same frame grains the same way");
    assert!((0..96).any(|x| (luma(&once, x, 48) - 0.5).abs() > 0.01), "and it does something");
    let runs = |img: &DynamicImage| {
        (1..96)
            .filter(|&x| (luma(img, x, 48) - 0.5).signum() != (luma(img, x - 1, 48) - 0.5).signum())
            .count()
    };
    let downscaled = frame_and_finish(
        grey(96, 96, 0.5),
        &r,
        &LensProfile::default(),
        FilmScale::of(Some(384), 96, 96),
        CropPolicy::Cut,
    );
    assert!(runs(&downscaled) > runs(&once) * 2, "film pixels, not raster pixels");
    for tone in [0.0, 1.0] {
        let ends = grey(48, 48, tone);
        let out = finished(ends.clone(), &r, CropPolicy::Cut);
        assert_eq!(out.as_bytes(), ends.as_bytes(), "no grain in pure black or white");
    }
}

#[test]
fn a_recipe_with_neither_effect_leaves_every_byte_alone() {
    let src = flat(40, 30, [0.2, 0.5, 0.8]);
    let out = finished(src.clone(), &EditRecipe::default(), CropPolicy::Keep);
    assert_eq!(out.as_bytes(), src.as_bytes());
    let preview = DynamicImage::ImageRgb8(ImageBuffer::from_pixel(40, 30, Rgb([51u8, 128, 204])));
    let out = finished(preview.clone(), &EditRecipe::default(), CropPolicy::Keep);
    assert_eq!(out.as_bytes(), preview.as_bytes());
    assert!(matches!(out, DynamicImage::ImageRgb8(_)));
}

#[test]
fn an_eight_bit_preview_gets_the_same_vignette_as_the_sixteen_bit_render() {
    let r = vignetted(-70.0);
    let eight = finished(DynamicImage::ImageRgb8(ImageBuffer::from_pixel(64, 64, Rgb([128u8; 3]))), &r, CropPolicy::Cut);
    let sixteen = finished(grey(64, 64, 0.5), &r, CropPolicy::Cut);
    for (x, y) in [(0, 0), (32, 32), (63, 10)] {
        assert!((luma(&eight, x, y) - luma(&sixteen, x, y)).abs() < 0.01, "({x},{y})");
    }
}
