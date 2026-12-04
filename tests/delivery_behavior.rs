use std::path::Path;

mod support;

#[test]
fn every_deliverable_name_is_claimed_under_the_delivery_root() {
    let root = autoshade::config::delivery_root();
    let raw = Path::new("<library>/Raw/2024/Trip/DSC0001.ARW");

    // The deliverable, the match report, the style prompt and the preview all
    // come off default_out — one funnel, one root.
    for (kind, ext) in [
        ("developed", "tif"),
        ("matched", "json"),
        ("style", "txt"),
        ("preview", "jpg"),
    ] {
        assert_eq!(
            autoshade::pipeline::default_out(raw, kind, ext),
            root.join(format!("DSC0001.{kind}.{ext}")),
            "{kind}.{ext} must be claimed under the delivery root"
        );
    }

    // The batch dedup spelling borrows the parent directory too, so a moved
    // root cannot split one batch across two folders.
    let tree = support::TempTree::new("delivery-root");
    let mut names = autoshade::pipeline::BatchNames::default();
    let a = names.claim(
        &tree.path().join("roll-a/DSC0001.ARW"),
        "developed",
        "tif",
    );
    let b = names.claim(
        &tree.path().join("roll-b/DSC0001.ARW"),
        "developed",
        "tif",
    );
    assert_eq!(a, root.join("DSC0001.developed.tif"));
    assert_eq!(b, root.join("DSC0001 (2).developed.tif"));

    // An explicitly ROOTED batch (the GUI's export destination) overrides
    // both: the setting is the default, not a ceiling.
    let deliver = tree.path().join("deliver");
    let mut rooted = autoshade::pipeline::BatchNames::rooted(deliver.clone());
    assert_eq!(
        rooted.claim(raw, "developed", "tif"),
        deliver.join("DSC0001.developed.tif")
    );

    // And the guard counts the delivery root as ours.
    let src = root.join("DSC0001.preview.jpg");
    let dst = root.join("DSC0001.matched.json");
    assert!(
        autoshade::pipeline::guard_readonly(&dst, &src).is_ok(),
        "the delivery root is always writable"
    );
}

#[test]
fn pixel_masters_are_claimed_outside_the_delivery_folder() {
    let tree = support::TempTree::new("master-claim");
    let mut env = support::ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    let raw = tree.path().join("_masters.ARW");
    std::fs::write(&raw, b"raw").unwrap();

    let first = autoshade::pipeline::unique_out(&raw, "denoise").expect("a free master name");
    let second = autoshade::pipeline::unique_out(&raw, "denoise").expect("a second free name");

    for p in [&first, &second] {
        assert!(
            p.starts_with(autoshade::store::masters_dir()),
            "{} is not in the masters folder",
            p.display()
        );
        assert!(
            !p.starts_with(autoshade::config::delivery_root()),
            "{} sits in the delivery folder the user cleans",
            p.display()
        );
        assert!(
            autoshade::pipeline::guard_readonly(p, &raw).is_ok(),
            "the masters folder is ours to write"
        );
    }
    assert_eq!(
        first.file_name().unwrap().to_string_lossy(),
        "_masters.denoise.png"
    );
    assert_eq!(
        second.file_name().unwrap().to_string_lossy(),
        "_masters.denoise-2.png"
    );
}

#[test]
fn a_pixel_master_carries_the_working_space_tag_and_reads_back_exactly() {
    let tree = support::TempTree::new("master-tag");
    let img = image::DynamicImage::ImageRgb16(image::ImageBuffer::from_fn(64, 48, |x, y| {
        image::Rgb([(x * 1021) as u16, (y * 1361) as u16, ((x + y) * 577) as u16])
    }));

    // PNG: the profile lives in an iCCP chunk.
    let png = tree.path().join("heal.png");
    autoshade::pipeline::save_master(&png, img.clone(), None).unwrap();
    let bytes = std::fs::read(&png).unwrap();
    assert!(
        bytes.windows(4).any(|w| w == b"iCCP"),
        "the PNG master carries an iCCP chunk"
    );
    let back = autoshade::decode::load_image(&png).unwrap();
    assert!(
        back.as_bytes() == img.as_bytes(),
        "the PNG master reads back as the pixels written"
    );

    // TIFF: image's TIFF probe folds a limits error into "no profile", so the
    // tag is read at the byte level — an ICC profile embeds "acsp".
    let tif = tree.path().join("stack.tif");
    autoshade::pipeline::save_master(&tif, img.clone(), None).unwrap();
    let bytes = std::fs::read(&tif).unwrap();
    assert!(
        bytes.windows(4).any(|w| w == b"acsp"),
        "the TIFF master carries an ICC profile tag"
    );
    let back = autoshade::decode::load_image(&tif).unwrap();
    assert!(
        back.as_bytes() == img.as_bytes(),
        "the TIFF master reads back as the pixels written"
    );
}

#[test]
fn outputs_always_default_outside_the_library() {
    // The store root is process-wide: hold the override so another test's
    // temp store cannot change what xmp_target answers here.
    let tree = support::TempTree::new("outputs-default");
    let mut env = support::ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    let raw = Path::new("<library>/Raw/2024/Trip/DSC0001.ARW");

    // Exports stay in the delivery root; develop STATE lives in the photo's
    // central develop dir. Neither ever lands beside the RAW.
    assert!(
        autoshade::pipeline::default_out(raw, "developed", "tif")
            .starts_with(autoshade::config::delivery_root())
    );
    assert_eq!(
        autoshade::store::xmp_target(raw),
        autoshade::store::develop_dir(raw).join("DSC0001.xmp")
    );
    assert!(
        autoshade::pipeline::guard_readonly(&autoshade::store::xmp_target(raw), raw).is_ok(),
        "the store is always writable"
    );
    // Same stem in a DIFFERENT folder: a different develop dir.
    let other = Path::new("<library>/Raw/2025/DSC0001.ARW");
    assert_ne!(
        autoshade::store::xmp_target(raw),
        autoshade::store::xmp_target(other)
    );
}
