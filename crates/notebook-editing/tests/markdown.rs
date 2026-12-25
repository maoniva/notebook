use notebook_editing::{Refusal, lift_markdown};
use notebook_model::{Formats, Kind, ListNumbering, NoteBlock, TextPosition, TextSelection};

use crate::support::{
    BODY, BOLD, CHECKED, ITALIC, UNCHECKED, at, blocks, caret, span, whole_run, written,
};

fn markdown_of_all(loaded: &[NoteBlock]) -> String {
    let (first, last) = (&loaded[0].block, &loaded[loaded.len() - 1].block);
    let selection = TextSelection {
        anchor: TextPosition::start_of(first.id()),
        head: TextPosition::end_of(last),
    };
    lift_markdown(whole_run(loaded), selection, &[], ListNumbering::default()).expect("a selection")
}

#[test]
fn each_kind_has_its_marks_with_a_blank_line_around_every_block_that_is_not_a_list_item() {
    let loaded = blocks(&[
        written((1, 1, 0x10), Kind::LargeHeading, "Plans"),
        written((1, 2, 0x20), Kind::SmallHeading, "Today"),
        written((1, 3, 0x30), BODY, "Shop first."),
        written((1, 4, 0x40), Kind::Bullet, "Bread"),
        written((1, 5, 0x50), Kind::Dash, "Butter"),
        written((1, 6, 0x60), UNCHECKED, "Eggs"),
        written((1, 7, 0x70), CHECKED, "Milk"),
        written((1, 8, 0x80), Kind::Numbered, "Pay"),
        written((1, 9, 0x90), Kind::Numbered, "Leave"),
        written((1, 10, 0xa0), BODY, "Then home."),
        written((1, 11, 0xb0), BODY, "…"),
        written((1, 12, 0xc0), BODY, "Rest."),
    ]);

    assert_eq!(
        markdown_of_all(&loaded),
        "# Plans\n\n## Today\n\nShop first.\n\n- Bread\n- Butter\n- [ ] Eggs\n- [x] Milk\n1. Pay\n2. Leave\n\n\
         Then home.\n\n***\n\nRest."
    );
}

#[test]
fn a_block_under_a_list_item_starts_where_the_text_of_that_item_does() {
    let loaded = blocks(&[
        written((1, 1, 0x10), Kind::Bullet, "Bread"),
        written((1, 2, 0x20), Kind::Numbered, "Rye").indented(1),
        written((1, 3, 0x30), UNCHECKED, "Dark").indented(2),
        written((1, 4, 0x40), Kind::Dash, "Seeded").indented(3),
        written((1, 5, 0x50), BODY, "From the market").indented(1),
        written((1, 6, 0x60), Kind::Bullet, "Jam"),
        written((1, 7, 0x70), BODY, "Set apart").indented(0),
        written((1, 8, 0x80), BODY, "Further in").indented(3),
        written((1, 9, 0x90), Kind::Bullet, "Deep").indented(3),
        written((1, 10, 0xa0), Kind::Bullet, "Deeper").indented(5),
    ]);

    assert_eq!(
        markdown_of_all(&loaded),
        "- Bread\n  1. Rye\n     - [ ] Dark\n       - Seeded\n\n  From the market\n\n- Jam\n\nSet apart\n\n\
         Further in\n\n- Deep\n  - Deeper"
    );
}

#[test]
fn three_dashes_stand_between_notes_and_neither_nesting_nor_numbers_go_on_across_them() {
    let loaded = blocks(&[
        written((1, 1, 0x10), Kind::Numbered, "Wake"),
        written((2, 2, 0x20), Kind::Bullet, "Wash").indented(1),
        written((2, 3, 0x30), Kind::Numbered, "Dress"),
        written((3, 4, 0x40), BODY, " "),
        written((4, 5, 0x50), BODY, "Eat"),
    ]);

    assert_eq!(
        markdown_of_all(&loaded),
        "1. Wake\n\n---\n\n- Wash\n1. Dress\n\n---\n\nEat"
    );
}

#[test]
fn numbered_items_go_on_from_the_numbering_before_the_run_and_nest_by_the_width_of_their_numbers() {
    let list = blocks(&[
        written((1, 1, 0x10), Kind::Numbered, "Wake"),
        written((1, 2, 0x20), Kind::Numbered, "Wash"),
        written((1, 3, 0x30), Kind::Bullet, "Face").indented(1),
        written((1, 4, 0x40), Kind::Numbered, "Dress"),
    ]);
    let (above, loaded) = list.split_at(1);
    let mut numbering_before_run = ListNumbering::default();
    for _ in 0..9 {
        numbering_before_run.number(above[0].note, &above[0].block);
    }
    let selection = TextSelection {
        anchor: at(4, "Dress", 5),
        head: at(2, "Wash", 2),
    };

    assert_eq!(
        lift_markdown(whole_run(loaded), selection, &[], numbering_before_run),
        Ok("10. sh\n    - Face\n11. Dress".to_owned())
    );
}

#[test]
fn one_block_has_its_marks_when_all_of_it_is_selected_and_is_its_text_alone_otherwise() {
    let loaded = blocks(&[written((1, 1, 0x10), Kind::LargeHeading, "Plans")]);
    let part = TextSelection {
        anchor: at(1, "Plans", 0),
        head: at(1, "Plans", 4),
    };

    assert_eq!(markdown_of_all(&loaded), "# Plans");
    assert_eq!(
        lift_markdown(whole_run(&loaded), part, &[], ListNumbering::default()),
        Ok("Plan".to_owned())
    );
}

#[test]
fn a_caret_has_no_markdown() {
    let loaded = blocks(&[written((1, 1, 0x10), BODY, "Plans")]);

    assert_eq!(
        lift_markdown(
            whole_run(&loaded),
            caret(1, "Plans", 2),
            &[],
            ListNumbering::default()
        ),
        Err(Refusal::NothingSelected)
    );
}

#[test]
fn blank_body_text_is_left_out_and_an_empty_list_item_keeps_its_mark() {
    let loaded = blocks(&[
        written((1, 1, 0x10), BODY, "    Before "),
        written((1, 2, 0x20), BODY, ""),
        written((1, 3, 0x30), Kind::Bullet, "Bread"),
        written((1, 4, 0x40), Kind::Bullet, ""),
        written((1, 5, 0x50), Kind::Bullet, "Jam"),
        written((1, 6, 0x60), Kind::Bullet, "").indented(1),
        written((1, 7, 0x70), UNCHECKED, "").indented(1),
        written((1, 8, 0x80), Kind::SmallHeading, ""),
    ]);

    assert_eq!(
        markdown_of_all(&loaded),
        "Before\n\n- Bread\n-\n- Jam\n\n  -\n  - [ ]\n\n##"
    );
}

fn markdown_of_body(text: &'static str, spans: &[(usize, usize, Formats)]) -> String {
    let spans = spans
        .iter()
        .map(|(start, end, formats)| span(*start, *end, *formats))
        .collect();
    markdown_of_all(&blocks(&[
        written((1, 1, 0x10), BODY, text).with_spans(spans)
    ]))
}

const BOLD_ITALIC: Formats = BOLD.with(ITALIC);

#[test]
fn each_format_has_its_marks_and_they_lie_inside_each_other_on_the_same_text() {
    assert_eq!(
        markdown_of_body(
            "bold italic struck marked under every",
            &[
                (0, 4, BOLD),
                (5, 11, ITALIC),
                (12, 18, Formats::STRIKETHROUGH),
                (19, 25, Formats::HIGHLIGHT),
                (26, 31, Formats::UNDERLINE),
                (
                    32,
                    37,
                    BOLD_ITALIC
                        .with(Formats::STRIKETHROUGH)
                        .with(Formats::HIGHLIGHT)
                        .with(Formats::UNDERLINE)
                ),
            ]
        ),
        "**bold** *italic* ~~struck~~ ==marked== <u>under</u> <u>==~~***every***~~==</u>"
    );
}

#[test]
fn a_format_inside_a_longer_one_lies_inside_its_marks() {
    assert_eq!(
        markdown_of_body(
            "one two three",
            &[(0, 4, BOLD), (4, 7, BOLD_ITALIC), (7, 13, BOLD)]
        ),
        "**one *two* three**"
    );
    assert_eq!(
        markdown_of_body("one two", &[(0, 3, BOLD_ITALIC), (3, 7, ITALIC)]),
        "***one** two*"
    );
}

#[test]
fn formats_that_overlap_are_closed_and_opened_again_to_lie_inside_each_other() {
    assert_eq!(
        markdown_of_body(
            "one two three",
            &[(0, 4, BOLD), (4, 7, BOLD_ITALIC), (7, 13, ITALIC)]
        ),
        "**one *two*** *three*"
    );
    assert_eq!(
        markdown_of_body("abcd", &[(0, 1, BOLD), (1, 3, BOLD_ITALIC), (3, 4, ITALIC)]),
        "**a<i>bc</i>**<i>d</i>"
    );
}

#[test]
fn marks_never_open_before_a_space_or_close_after_one() {
    let text = "one two three";

    assert_eq!(markdown_of_body(text, &[(3, 8, BOLD)]), "one **two** three");
    assert_eq!(markdown_of_body(text, &[(3, 4, BOLD)]), "one two three");
    assert_eq!(
        markdown_of_body(text, &[(0, 3, BOLD), (4, 7, BOLD)]),
        "**one** **two** three"
    );
    assert_eq!(
        markdown_of_body(text, &[(0, 3, BOLD), (3, 4, BOLD_ITALIC), (4, 13, ITALIC)]),
        "**one** *two three*"
    );
    assert_eq!(markdown_of_body(" one ", &[(0, 5, ITALIC)]), "*one*");
}

#[test]
fn a_format_whose_marks_would_not_be_read_beside_the_text_has_its_tag() {
    assert_eq!(
        markdown_of_body("unbelievable", &[(2, 8, BOLD)]),
        "un**believ**able"
    );
    assert_eq!(markdown_of_body("f(x)y", &[(1, 4, BOLD)]), "f<b>(x)</b>y");
    assert_eq!(markdown_of_body("a😀b", &[(1, 5, BOLD)]), "a<b>😀</b>b");
    assert_eq!(
        markdown_of_body("f(x)y", &[(1, 4, Formats::HIGHLIGHT)]),
        "f<mark>(x)</mark>y"
    );
    assert_eq!(
        markdown_of_body("Note:this", &[(0, 5, Formats::STRIKETHROUGH)]),
        "<s>Note:</s>this"
    );
    assert_eq!(
        markdown_of_body("Done. Next", &[(0, 5, BOLD)]),
        "**Done.** Next"
    );
    assert_eq!(
        markdown_of_body("ab", &[(0, 1, BOLD), (1, 2, ITALIC)]),
        "**a**<i>b</i>"
    );
    assert_eq!(
        markdown_of_body(
            "abcd",
            &[(0, 1, BOLD_ITALIC), (1, 2, BOLD), (2, 4, BOLD_ITALIC)]
        ),
        "**<i>a</i>b<i>cd</i>**"
    );
}

#[test]
fn characters_that_markdown_would_read_as_marks_are_escaped() {
    for (text, markdown) in [
        ("2 * 3 * 4", r"2 \* 3 \* 4"),
        ("snake_case and _this_", r"snake_case and \_this\_"),
        ("[a](b) [ ]", r"\[a](b) \[ ]"),
        (r"a\b `c` ~d~", r"a\\b \`c\` \~d\~"),
        ("x == y = z", r"x \=\= y = z"),
        ("a < b <c> </d>", r"a < b \<c> \</d>"),
        ("&amp; &#39; B&B & co;", r"\&amp; \&#39; B&B & co;"),
    ] {
        assert_eq!(markdown_of_body(text, &[]), markdown);
    }
    assert_eq!(
        markdown_of_body("a_b=c", &[(2, 4, BOLD)]),
        r"a\_<b>b\=</b>c"
    );
    assert_eq!(
        markdown_of_body("a= b = c", &[(0, 3, Formats::HIGHLIGHT)]),
        r"==a\=== b = c"
    );
}

#[test]
fn text_that_markdown_would_read_as_the_start_of_another_block_is_escaped() {
    for (text, markdown) in [
        ("1. One", r"1\. One"),
        ("12) Twelve", r"12\) Twelve"),
        ("  3.", r"3\."),
        ("1.5 and 2. More", "1.5 and 2. More"),
        ("# One", r"\# One"),
        ("#tag C# #", "#tag C# #"),
        ("- One", r"\- One"),
        ("+ One", r"\+ One"),
        ("-5 + 3 - 1", "-5 + 3 - 1"),
        ("---", r"\---"),
        ("-- -", r"\-- -"),
        ("--- ---", r"\--- ---"),
        ("> One > two", r"\> One > two"),
    ] {
        assert_eq!(markdown_of_body(text, &[]), markdown);
    }
    let loaded = blocks(&[
        written((1, 1, 0x10), Kind::LargeHeading, "Learn C ##"),
        written((1, 2, 0x20), Kind::Bullet, "[ ] 1. One"),
        written((1, 3, 0x30), Kind::Numbered, "1. One"),
        written((1, 4, 0x40), Kind::Bullet, "-- -"),
    ]);
    assert_eq!(
        markdown_of_all(&loaded),
        "# Learn C \\##\n\n- \\[ ] 1. One\n1. 1\\. One\n- \\-- -"
    );
}

#[test]
fn a_section_break_cut_out_of_a_longer_text_is_text() {
    let loaded = blocks(&[written((1, 1, 0x10), BODY, "a ***")]);
    let part = TextSelection {
        anchor: at(1, "a ***", 2),
        head: at(1, "a ***", 5),
    };

    assert_eq!(
        lift_markdown(whole_run(&loaded), part, &[], ListNumbering::default()),
        Ok(r"\*\*\*".to_owned())
    );

    let loaded = blocks(&[
        written((1, 1, 0x10), BODY, "wait..."),
        written((1, 2, 0x20), BODY, "Next"),
        written((1, 3, 0x30), BODY, "*** a"),
    ]);
    let part = TextSelection {
        anchor: at(1, "wait...", 4),
        head: at(3, "*** a", 3),
    };
    assert_eq!(
        lift_markdown(whole_run(&loaded), part, &[], ListNumbering::default()),
        Ok("...\n\nNext\n\n\\*\\*\\*".to_owned())
    );
}

#[test]
fn a_block_right_under_an_empty_list_item_follows_it_with_no_blank_line_to_stay_in_the_list() {
    let loaded = blocks(&[
        written((1, 1, 0x10), Kind::Numbered, ""),
        written((1, 2, 0x20), BODY, "From the market").indented(1),
        written((1, 3, 0x30), Kind::Bullet, "Rye").indented(1),
        written((1, 4, 0x40), Kind::Numbered, ""),
        written((1, 5, 0x50), BODY, "Home"),
    ]);

    assert_eq!(
        markdown_of_all(&loaded),
        "1.\n   From the market\n\n   - Rye\n2.\n\nHome"
    );
}
