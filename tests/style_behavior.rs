#[test]
fn a_develop_names_the_reference_looks_it_followed() {
    let files: Vec<String> = ["sunset-01", "harbour", "dune-03"]
        .map(String::from)
        .to_vec();

    let note = autoshade::pipeline::references_note(&files).expect("a search discloses itself");
    let text = autoshade::rationale::render_one(&note);

    assert!(
        text.contains("sunset-01, harbour, dune-03"),
        "the looks by name: {text}"
    );
    assert!(text.contains("the 3 closest"), "…and how many answered: {text}");
    // Nothing found means no claim: the gap note owns that case.
    assert!(autoshade::pipeline::references_note(&[]).is_none());
}

#[test]
fn a_develop_is_guided_by_the_library_or_the_direction_never_both() {
    use autoshade::pipeline::Guide;

    // Unsaid, the words decide; said, it is obeyed.
    assert_eq!(Guide::resolve(None, None).unwrap(), Guide::Library);
    assert_eq!(Guide::resolve(None, Some("   ")).unwrap(), Guide::Library);
    assert_eq!(Guide::resolve(None, Some("warmer")).unwrap(), Guide::Direction);
    assert_eq!(
        Guide::resolve(Some(Guide::Direction), None).unwrap(),
        Guide::Direction
    );
    // …except `library` WITH words, which is refused rather than dropping them.
    let error = Guide::resolve(Some(Guide::Library), Some("warmer"))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("direction") || error.contains("words"),
        "the refusal names what would be dropped: {error}"
    );
}

#[test]
fn adherence_note_rides_only_with_a_direction() {
    use autoshade::pipeline::direction_adherence_tier;
    use autoshade::recipe::DirectionAdherence;

    assert_eq!(
        direction_adherence_tier(None, DirectionAdherence::default()),
        None
    );
    assert_eq!(
        direction_adherence_tier(Some("   "), DirectionAdherence::default()),
        None
    );
    assert_eq!(
        direction_adherence_tier(Some("warmer"), DirectionAdherence::new(0.2)),
        Some("hint")
    );
    assert_eq!(
        direction_adherence_tier(Some("warmer"), DirectionAdherence::default()),
        Some("direct")
    );
    assert_eq!(
        direction_adherence_tier(Some("warmer"), DirectionAdherence::new(0.9)),
        Some("brief")
    );
}
