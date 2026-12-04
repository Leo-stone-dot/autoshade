use autoshade::pipeline::{fresh_lens_profile, fresh_lens_profile_for_sidecar};
use autoshade::recipe::{EditRecipe, MaskWarpSource};

mod support;

/// A minimal little-endian TIFF/DNG carrying the three lens-correction knot
/// arrays `lensmeta` reads: vignetting, distortion and chromatic aberration.
/// A zero knot is the identity for every component, which is enough to arm
/// all three toggles — the state a real camera's metadata produces.
fn synthetic_dng_with_lens_knots() -> Vec<u8> {
    fn entry(out: &mut Vec<u8>, tag: u16, kind: u16, count: u32, value: u32) {
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
    }

    const LONG: u16 = 4;
    const SHORT: u16 = 3;
    const SSHORT: u16 = 8;
    // VignettingCorrParams, DistortionCorrParams, ChromaticAberrationCorrParams.
    const VIGNETTE_TAG: u16 = 0x7032;
    const DISTORTION_TAG: u16 = 0x7037;
    const CA_TAG: u16 = 0x7035;

    let entries: u16 = 7;
    let data_at = 8 + 2 + u32::from(entries) * 12 + 4;
    // First element is the knot count; the knots themselves are identity.
    let vignette: [i16; 4] = [3, 0, 0, 0];
    let distortion: [i16; 4] = [3, 0, 0, 0];
    // The CA pair needs an even count of at least 8 knots per channel.
    let ca: [i16; 9] = [8, 0, 0, 0, 0, 0, 0, 0, 0];
    let vignette_at = data_at;
    let distortion_at = vignette_at + 2 * vignette.len() as u32;
    let ca_at = distortion_at + 2 * distortion.len() as u32;

    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"II");
    bytes.extend_from_slice(&42_u16.to_le_bytes());
    bytes.extend_from_slice(&8_u32.to_le_bytes());
    bytes.extend_from_slice(&entries.to_le_bytes());
    entry(&mut bytes, 0x0100, LONG, 1, 64);
    entry(&mut bytes, 0x0101, LONG, 1, 64);
    entry(&mut bytes, 0x0106, SHORT, 1, 32_803);
    entry(&mut bytes, 0x0115, SHORT, 1, 1);
    entry(&mut bytes, VIGNETTE_TAG, SSHORT, vignette.len() as u32, vignette_at);
    entry(&mut bytes, DISTORTION_TAG, SSHORT, distortion.len() as u32, distortion_at);
    entry(&mut bytes, CA_TAG, SSHORT, ca.len() as u32, ca_at);
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    for value in vignette {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    for value in distortion {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    for value in ca {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

fn sidecar(attrs: &str) -> String {
    format!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
         xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description \
         rdf:about=\"\" xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\" \
         {attrs} crs:Version=\"15.0\"></rdf:Description></rdf:RDF></x:xmpmeta>"
    )
}

fn camera_with_lens_knots(tree: &support::TempTree) -> std::path::PathBuf {
    let raw = tree.path().join("camera.dng");
    std::fs::write(&raw, synthetic_dng_with_lens_knots()).unwrap();
    raw
}

#[test]
fn a_disabled_sidecar_switch_turns_off_the_camera_profile_correction() {
    let tree = support::TempTree::new("lens-switch");
    let raw = camera_with_lens_knots(&tree);

    let armed = fresh_lens_profile(&raw);
    assert_eq!(
        (armed.vignette_on, armed.distortion_on, armed.ca_on),
        (true, true, true),
        "premise: the camera's knots arm every component"
    );

    let off = sidecar(r#"crs:LensProfileEnable="0""#);
    let on = sidecar(r#"crs:LensProfileEnable="1""#);
    assert_eq!(
        autoshade::xmp::lens_profile_enabled(&off),
        Some(false),
        "premise: the switch reads"
    );

    let disabled = fresh_lens_profile_for_sidecar(&raw, Some(&off));
    assert_eq!(
        (disabled.vignette_on, disabled.distortion_on, disabled.ca_on),
        (false, false, true),
        "the switch takes the profile's light and geometry off, not the camera's CA"
    );

    for doc in [None, Some(on.as_str())] {
        let p = fresh_lens_profile_for_sidecar(&raw, doc);
        assert_eq!(
            (p.vignette_on, p.distortion_on, p.ca_on),
            (true, true, true),
            "a switch that is absent or ON says nothing about the camera's toggles"
        );
    }

    let manual = EditRecipe {
        ca_r: 8.0,
        lens_distortion: -20.0,
        lens_vignette: 30.0,
        lens_profile: disabled.clone(),
        ..EditRecipe::default()
    };
    assert!(
        autoshade::render::geometry_profile(&manual).ca_on,
        "the manual CA pair still composes its own geometry"
    );
}

#[test]
fn a_custom_lens_setup_drops_the_camera_ca_and_the_switch_drops_the_rest() {
    let tree = support::TempTree::new("lens-custom-setup");
    let raw = camera_with_lens_knots(&tree);

    let custom = sidecar(r#"crs:LensProfileEnable="1" crs:LensProfileSetup="Custom""#);
    let defaults = sidecar(r#"crs:LensProfileEnable="1" crs:LensProfileSetup="LensDefaults""#);
    let custom_off = sidecar(r#"crs:LensProfileEnable="0" crs:LensProfileSetup="Custom""#);

    let custom_profile = fresh_lens_profile_for_sidecar(&raw, Some(&custom));
    assert!(!custom_profile.ca_on, "a hand-picked profile takes the camera's CA away");
    assert!(
        fresh_lens_profile_for_sidecar(&raw, Some(&defaults)).ca_on,
        "Lightroom's default setup leaves the camera's CA alone"
    );

    let off = fresh_lens_profile_for_sidecar(&raw, Some(&custom_off));
    assert_eq!(
        (off.vignette_on, off.distortion_on, off.ca_on),
        (false, false, false),
        "Custom with the profile switched off has no correction left"
    );

    if autoshade::lcp::pool_present() {
        assert_eq!(
            (custom_profile.vignette_on, custom_profile.distortion_on, custom_profile.ca_on),
            (false, false, false),
            "a Custom name this machine's pool does not hold resolves to no profile correction"
        );
    } else {
        assert_eq!(
            (custom_profile.vignette_on, custom_profile.distortion_on, custom_profile.ca_on),
            (true, true, false),
            "with no pool the name is unknown, not absent, so the camera's correction stays"
        );
    }
}

#[test]
fn a_sidecar_that_switched_the_lens_profile_off_names_its_identity_warp() {
    let tree = support::TempTree::new("lens-identity-warp");
    let missing = tree.path().join("not-a-photo.dng");
    let off = sidecar(r#"crs:LensProfileEnable="0""#);
    let on = sidecar(r#"crs:LensProfileEnable="1""#);

    assert_eq!(
        fresh_lens_profile(&missing).mask_warp_src,
        MaskWarpSource::Absent,
        "premise: a photo with no profile answers Absent"
    );
    assert_eq!(
        fresh_lens_profile_for_sidecar(&missing, None).mask_warp_src,
        MaskWarpSource::Absent,
        "no document = no opinion"
    );
    assert_eq!(
        fresh_lens_profile_for_sidecar(&missing, Some(&on)).mask_warp_src,
        MaskWarpSource::Absent,
        "an ON switch is not a reason"
    );
    assert_eq!(
        fresh_lens_profile_for_sidecar(&missing, Some(&off)).mask_warp_src,
        MaskWarpSource::DisabledInSidecar,
        "the switch is a reason, and it is named"
    );

    let raw = camera_with_lens_knots(&tree);
    let disabled = fresh_lens_profile_for_sidecar(&raw, Some(&off));
    assert!(
        disabled.mask_warp.is_empty(),
        "no correction means the stored frame is the delivered frame"
    );
    assert_eq!(
        disabled.mask_warp_src,
        MaskWarpSource::DisabledInSidecar,
        "the stamp still says WHY it is identity"
    );
    // The camera's solved map is not thrown away: RADIAL stops using it, but
    // LINEAR's handle rule still reads it, and the fact is PERSISTED.
    let armed = fresh_lens_profile_for_sidecar(&raw, Some(&on));
    assert!(
        !armed.mask_warp.is_empty(),
        "premise: the camera's knots solve a mask warp"
    );
    assert_eq!(
        disabled.linear_handle_warp(),
        armed.mask_warp,
        "the solved map is retained for the linear handles, not deleted"
    );
    let json = serde_json::to_string(&disabled).unwrap();
    assert!(json.contains("\"linear_handle_warp\""), "the frame fact is persisted: {json}");
    let reopened: autoshade::recipe::LensProfile = serde_json::from_str(&json).unwrap();
    assert_eq!(reopened, disabled, "the persisted profile round-trips");
    let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
    legacy.as_object_mut().unwrap().remove("linear_handle_warp");
    let legacy: autoshade::recipe::LensProfile = serde_json::from_value(legacy).unwrap();
    assert!(
        legacy.linear_handle_warp().is_empty(),
        "a recipe written before this fact existed reads as legacy identity"
    );
}
