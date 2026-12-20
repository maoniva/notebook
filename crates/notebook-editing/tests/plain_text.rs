use notebook_editing::fragment_from_plain_text;
use notebook_model::{Indent, Kind};

fn kinds_indents_and_texts(text: &str) -> Vec<(Kind, u8, String)> {
    fragment_from_plain_text(text)
        .expect("a fragment")
        .blocks()
        .iter()
        .map(|block| (block.kind(), block.indent().get(), block.text().to_owned()))
        .collect()
}

#[test]
fn a_number_of_any_length_before_a_full_stop_and_a_space_is_a_numbered_head() {
    assert_eq!(
        kinds_indents_and_texts("12. Twelve\n1.Tight\n. Bare\n1) Bracket"),
        [
            (Kind::Numbered, 0, "Twelve".to_owned()),
            (Kind::Body, 0, "1.Tight".to_owned()),
            (Kind::Body, 0, ". Bare".to_owned()),
            (Kind::Body, 0, "1) Bracket".to_owned()),
        ]
    );
}

#[test]
fn tabs_past_the_deepest_indent_stop_at_it_and_tabs_inside_a_line_stay_in_its_text() {
    assert_eq!(
        kinds_indents_and_texts("\t\t\t\t\t\t\t\t\t\t- Deep\nA\tB"),
        [
            (Kind::Dash, Indent::DEEPEST, "Deep".to_owned()),
            (Kind::Body, 0, "A\tB".to_owned()),
        ]
    );
}

#[test]
fn a_hyphen_is_a_dash_s_head_and_an_asterisk_or_a_bullet_a_bullet_s() {
    assert_eq!(
        kinds_indents_and_texts("- Eggs\n* Milk\n• Jam\n– Tea\n•Tight"),
        [
            (Kind::Dash, 0, "Eggs".to_owned()),
            (Kind::Bullet, 0, "Milk".to_owned()),
            (Kind::Bullet, 0, "Jam".to_owned()),
            (Kind::Body, 0, "– Tea".to_owned()),
            (Kind::Body, 0, "•Tight".to_owned()),
        ]
    );
}

#[test]
fn nul_characters_are_dropped_and_text_of_nothing_else_pastes_nothing() {
    assert_eq!(
        kinds_indents_and_texts("A\0B\n\0"),
        [
            (Kind::Body, 0, "AB".to_owned()),
            (Kind::Body, 0, String::new())
        ]
    );
    assert_eq!(fragment_from_plain_text("\0"), None);
}
