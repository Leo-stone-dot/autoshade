mod support;

#[test]
fn preflight_out_refuses_a_directory_target() {
    let tree = support::TempTree::new("preflight-dir");
    let target_dir = tree.path().join("exports");
    std::fs::create_dir_all(&target_dir).unwrap();
    let raw_dir = tree.path().join("library");
    std::fs::create_dir_all(&raw_dir).unwrap();
    let raw = raw_dir.join("photo.arw");

    let error = autoshade::pipeline::preflight_out(&target_dir, &raw)
        .unwrap_err()
        .to_string();

    assert!(error.contains("is a directory"), "{error}");
}

#[test]
fn preflight_out_leaves_no_probe_residue() {
    let tree = support::TempTree::new("preflight-probe");
    let raw_dir = tree.path().join("library");
    std::fs::create_dir_all(&raw_dir).unwrap();
    let raw = raw_dir.join("photo.arw");
    let target = tree.path().join("exports").join("x.png");

    autoshade::pipeline::preflight_out(&target, &raw).expect("a writable parent passes");

    let leftovers: Vec<String> = std::fs::read_dir(tree.path().join("exports"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        leftovers.is_empty(),
        "the probe cleaned up after itself: {leftovers:?}"
    );
}

#[test]
fn preflight_out_creates_a_missing_parent_and_refuses_a_file_parent() {
    let tree = support::TempTree::new("preflight-parent");
    let raw_dir = tree.path().join("library");
    std::fs::create_dir_all(&raw_dir).unwrap();
    let raw = raw_dir.join("photo.arw");
    let target = tree.path().join("exports").join("a").join("c.png");

    autoshade::pipeline::preflight_out(&target, &raw).expect("a missing parent chain is created");
    assert!(
        tree.path().join("exports").join("a").is_dir(),
        "the parent now exists"
    );

    let f = tree.path().join("f.txt");
    std::fs::write(&f, b"x").unwrap();
    assert!(
        autoshade::pipeline::preflight_out(&f.join("x.png"), &raw).is_err(),
        "a file in the parent chain refuses"
    );
}

