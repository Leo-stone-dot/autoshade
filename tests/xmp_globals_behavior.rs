use autoshade::recipe::EditRecipe;
use autoshade::render::LensBlur;

mod support;

#[test]
fn the_write_path_names_the_global_controls_the_sidecar_cannot_carry() {
    let tree = support::TempTree::new("xmp-globals");
    let mut env = support::ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    let raw = tree.path().join("globals.dng");
    std::fs::write(&raw, b"raw").unwrap();
    let recipe = EditRecipe {
        lens_blur: Some(LensBlur {
            depth_map: "depth.png".into(),
            ..LensBlur::default()
        }),
        ..EditRecipe::default()
    };

    let collector = autoshade::diag::Collector::new();
    let (_, _, losses) =
        autoshade::pipeline::write_xmp(&raw, &recipe, &collector).unwrap();
    let said: Vec<String> = collector.take().into_iter().map(|l| l.text).collect();
    assert!(
        said.iter().any(|t| t.contains("lens blur")),
        "the CLI channel must name the lens blur: {said:?}"
    );

    let lines = autoshade::pipeline::xmp_loss_lines(&recipe, &losses);
    assert!(
        lines.iter().any(|t| t.contains("lens blur")),
        "…and so must the lines a web reply carries: {lines:?}"
    );

    // A faithful projection says nothing.
    let clean = EditRecipe {
        exposure_ev: 0.3,
        ..EditRecipe::default()
    };
    let (_, _, none) = autoshade::pipeline::write_xmp(&raw, &clean, &collector).unwrap();
    assert!(
        autoshade::pipeline::xmp_loss_lines(&clean, &none).is_empty(),
        "a faithful projection says nothing"
    );
}

#[test]
fn an_analyzed_develop_over_a_generated_master_clears_the_projection() {
    let tree = support::TempTree::new("analyze-gen");
    let mut env = support::ScopedEnv::new();
    env.set("AUTOSHADE_DATA_DIR", tree.path());
    let raw = tree.path().join("analyze-gen.dng");
    std::fs::write(&raw, b"raw").unwrap();
    let dev = autoshade::store::develop_dir(&raw);
    std::fs::create_dir_all(&dev).unwrap();
    let master = dev.join("generated-1.png");
    std::fs::write(&master, b"png").unwrap();
    autoshade::store::write_pixel_source(&raw, &master, true).unwrap();
    let target = autoshade::store::xmp_target(&raw);
    std::fs::write(&target, b"<x:xmpmeta/>").unwrap();
    let recipe = EditRecipe {
        exposure_ev: 0.4,
        ..EditRecipe::default()
    };

    let outcome = autoshade::pipeline::commit_analyzed_develop(
        &raw,
        &recipe,
        autoshade::diag::silent(),
    )
    .unwrap();

    assert!(
        matches!(outcome, autoshade::pipeline::ProjectionOutcome::Cleared),
        "AI pixels: no sidecar"
    );
    assert!(!target.exists(), "the stale projection is retired in the same generation");
    assert!(autoshade::store::recipe_target(&raw).exists(), "the recipe landed");

    // A develop over the SOURCE does project.
    let raw2 = tree.path().join("analyze-src.dng");
    std::fs::write(&raw2, b"raw").unwrap();
    let outcome = autoshade::pipeline::commit_analyzed_develop(
        &raw2,
        &recipe,
        autoshade::diag::silent(),
    )
    .unwrap();
    assert!(
        matches!(outcome, autoshade::pipeline::ProjectionOutcome::Written { .. }),
        "a source develop projects"
    );
    assert!(autoshade::store::xmp_target(&raw2).exists());
}
