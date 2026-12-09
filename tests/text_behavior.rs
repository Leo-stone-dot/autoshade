use autoshade::text::{Key, Lang, trf};

#[test]
fn braces_in_an_inserted_path_are_not_interpreted_as_placeholders() {
    assert_eq!(
        trf(Lang::En, Key::Raw("Saved {path}: {count}"), &[("path", "photos/{count}.png"), ("count", "2")]),
        "Saved photos/{count}.png: 2",
    );
}

#[test]
fn unknown_and_unclosed_placeholders_stay_visible() {
    assert_eq!(
        trf(Lang::En, Key::Raw("{known} {unknown} {unfinished"), &[("known", "done")]),
        "done {unknown} {unfinished",
    );
}

#[test]
fn repeated_placeholders_use_the_first_supplied_value() {
    assert_eq!(
        trf(Lang::En, Key::Raw("{name}/{name}"), &[("name", "first"), ("name", "second")]),
        "first/first",
    );
}

#[test]
fn engine_terms_in_a_chinese_message_are_translated() {
    assert_eq!(
        trf(Lang::Zh, Key::Raw("{kind}"), &[("kind", autoshade::rationale::values::LUMA_RANGES)]),
        "明度范围",
    );
}
