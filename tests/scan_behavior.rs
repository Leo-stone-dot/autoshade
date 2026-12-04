use std::path::Path;

mod support;

#[test]
fn find_raws_accepts_every_raw_format_the_app_can_decode() {
    let tree = support::TempTree::new("find-raws-formats");
    let dir = tree.path().to_path_buf();
    std::fs::create_dir_all(dir.join("sub")).unwrap();

    // One file per RAW extension, alternating case so a case-sensitive
    // predicate fails on half of them rather than none; every third file
    // sits in a subdirectory so recursion is exercised across the set.
    let mut expected: Vec<String> = Vec::new();
    for (i, ext) in autoshade::decode::RAW_EXTS.iter().enumerate() {
        let ext = if i % 2 == 0 {
            ext.to_ascii_uppercase()
        } else {
            (*ext).to_string()
        };
        let name = format!("shot{i}.{ext}");
        let at = if i % 3 == 0 {
            dir.join("sub").join(&name)
        } else {
            dir.join(&name)
        };
        std::fs::write(&at, b"").unwrap();
        expected.push(name.to_lowercase());
    }
    for name in ["note.txt", "baked.png", "export.jpg", "shot.webp", "DSC0001.xmp"] {
        std::fs::write(dir.join(name), b"").unwrap();
    }

    let found = autoshade::pipeline::find_raws(&dir).expect("scan");

    let mut names: Vec<String> = found
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().to_lowercase())
        .collect();
    names.sort();
    expected.sort();
    assert_eq!(
        names, expected,
        "find_raws must see every RAW format (case-insensitive, recursive) and no baked/sidecar files"
    );
    assert!(
        found.iter().all(|p| autoshade::decode::is_raw(p)),
        "one RAW predicate, app-wide"
    );
}

#[test]
fn one_raw_list_and_one_baked_list_serve_every_surface() {
    for raw in autoshade::decode::RAW_EXTS {
        assert!(
            !autoshade::pipeline::BAKED_EXTS.contains(&raw),
            "{raw} claims to be both a RAW and a baked format"
        );
    }
    for baked in autoshade::pipeline::BAKED_EXTS {
        assert!(
            !autoshade::decode::RAW_EXTS.contains(&baked),
            "{baked} claims to be both a baked format and a RAW"
        );
    }
}

#[test]
fn photo_scan_finds_one_raw_once_without_any_link() {
    let tree = support::TempTree::new("scan-nolink");
    std::fs::write(tree.path().join("a.arw"), b"raw").unwrap();

    let found = autoshade::pipeline::find_raws(tree.path()).expect("scan");

    assert_eq!(found.len(), 1, "one RAW in a plain directory: {found:?}");
}

#[cfg(unix)]
fn link_dir(target: &Path, at: &Path) {
    std::os::unix::fs::symlink(target, at).expect("a directory link is buildable here");
}

#[cfg(unix)]
#[test]
fn photo_scan_survives_a_directory_link_cycle_and_finds_each_raw_once() {
    let tree = support::TempTree::new("scan-cycle");
    let dir = tree.path().to_path_buf();
    std::fs::write(dir.join("a.arw"), b"raw").unwrap();
    // A directory link back to its own parent: the classic cycle.
    link_dir(&dir, &dir.join("loop"));

    let found = autoshade::pipeline::find_raws(&dir).expect("scan");

    assert_eq!(
        found.len(),
        1,
        "one RAW, found ONCE — never once per traversal: {found:?}"
    );
    assert!(
        found.iter().all(|p| p.components().all(|c| c.as_os_str() != "loop")),
        "the scan must not report a RAW through the link alias: {found:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_directory_first_met_past_the_depth_cap_is_still_scanned_from_a_shallower_path() {
    let tree = support::TempTree::new("scan-deep-first");
    let dir = tree.path().to_path_buf();
    let (a, b) = (dir.join("a"), dir.join("b"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    std::fs::write(a.join("a.arw"), b"raw").unwrap();
    std::fs::write(b.join("b.arw"), b"raw").unwrap();
    // `<folder>/d/d/.../d` (63 levels) holds the link, which the walk meets
    // one past the depth cap.
    let deep_link = |folder: &Path, target: &Path| {
        let mut chain = folder.to_path_buf();
        for _ in 0..63 {
            chain.push("d");
        }
        std::fs::create_dir_all(&chain).unwrap();
        link_dir(target, &chain.join("link"));
    };
    deep_link(&a, &b);
    deep_link(&b, &a);

    let found = autoshade::pipeline::find_raws(&dir).expect("scan");

    let names: Vec<&str> = found
        .iter()
        .filter_map(|p| p.file_name().and_then(|n| n.to_str()))
        .collect();
    assert_eq!(names, ["a.arw", "b.arw"], "both RAWs, each once: {found:?}");
}
