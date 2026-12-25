use notebook_editing::{
    LoadedRun, Refusal, fragment_from_plain_text, lift_fragment_with_plain_text,
};
use notebook_model::{Indent, Kind, ListNumbering, TextSelection};

use crate::support::{BODY, at, blocks, whole_run, written};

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

fn plain_text(
    run: LoadedRun<'_>,
    selection: TextSelection,
    numbering_before_run: ListNumbering,
) -> Result<String, Refusal> {
    lift_fragment_with_plain_text(run, selection, &[], numbering_before_run)
        .map(|(_, plain_text)| plain_text)
}

#[test]
fn a_selection_s_plain_text_is_a_line_for_each_block_with_its_indent_and_head() {
    let loaded = blocks(&[
        written((1, 1, 0x40), Kind::LargeHeading, "Plan"),
        written((1, 2, 0x80), Kind::Checkbox { checked: true }, "é").indented(1),
    ]);
    let selection = TextSelection {
        anchor: at(1, "Plan", 0),
        head: at(2, "é", 2),
    };

    assert_eq!(
        plain_text(whole_run(&loaded), selection, ListNumbering::default()),
        Ok("Plan\n\t[x] é".to_owned())
    );
}

#[test]
fn numbered_items_go_on_from_the_numbering_before_the_run_whichever_end_the_selection_starts_at() {
    let list = blocks(&[
        written((1, 1, 0x20), Kind::Numbered, "Wake"),
        written((1, 2, 0x40), Kind::Numbered, "Wash"),
        written((1, 3, 0x60), Kind::Numbered, "Dress"),
        written((1, 4, 0x80), Kind::Numbered, "Eat"),
        written((1, 5, 0xa0), BODY, "Leave"),
    ]);
    let (above, loaded) = list.split_at(1);
    let mut numbering_before_run = ListNumbering::default();
    numbering_before_run.number(above[0].note, &above[0].block);
    let selection = TextSelection {
        anchor: at(5, "Leave", 5),
        head: at(3, "Dress", 0),
    };

    assert_eq!(
        plain_text(whole_run(loaded), selection, numbering_before_run),
        Ok("3. Dress\n4. Eat\nLeave".to_owned())
    );
}
