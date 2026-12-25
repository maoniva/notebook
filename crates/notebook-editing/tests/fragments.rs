use notebook_editing::{Refusal, lift_fragment};
use notebook_model::{Formats, Fragment, FragmentBlock, Kind, Span, TextSelection};

use crate::support::{BODY, at, blocks, caret, indent, span, whole_run, written};

fn fragment_block(kind: Kind, depth: u8, text: &str, spans: Vec<Span>) -> FragmentBlock {
    FragmentBlock::new(kind, indent(depth), text.to_owned(), spans).expect("a fragment block")
}

fn fragment(blocks: Vec<FragmentBlock>) -> Fragment {
    Fragment::new(blocks).expect("a fragment of at least one block")
}

#[test]
fn a_lifted_fragment_holds_the_selected_part_of_each_block_with_its_kind_indent_and_formats() {
    let loaded = blocks(&[
        written((1, 1, 0x40), BODY, "hello world").with_spans(vec![span(0, 11, Formats::BOLD)]),
        written((1, 2, 0x80), Kind::Bullet, "second line").indented(1),
    ]);
    let selection = TextSelection {
        anchor: at(2, "second line", 6),
        head: at(1, "hello world", 6),
    };

    let lifted = lift_fragment(whole_run(&loaded), selection);

    assert_eq!(
        lifted,
        Ok(fragment(vec![
            fragment_block(BODY, 0, "world", vec![span(0, 5, Formats::BOLD)]),
            fragment_block(Kind::Bullet, 1, "second", Vec::new()),
        ]))
    );
}

#[test]
fn a_lifted_fragment_keeps_every_whole_block_between_and_not_the_boundaries_between_notes() {
    let loaded = blocks(&[
        written((1, 1, 0x40), Kind::LargeHeading, "Monday"),
        written((1, 2, 0x80), Kind::Checkbox { checked: true }, "Called"),
        written((2, 3, 0x40), Kind::SmallHeading, "Tuesday"),
        written((2, 4, 0x80), BODY, "Fixed"),
    ]);
    let selection = TextSelection {
        anchor: at(1, "Monday", 3),
        head: at(4, "Fixed", 0),
    };

    let lifted = lift_fragment(whole_run(&loaded), selection);

    assert_eq!(
        lifted,
        Ok(fragment(vec![
            fragment_block(Kind::LargeHeading, 0, "day", Vec::new()),
            fragment_block(Kind::Checkbox { checked: true }, 0, "Called", Vec::new()),
            fragment_block(Kind::SmallHeading, 0, "Tuesday", Vec::new()),
            fragment_block(BODY, 0, "", Vec::new()),
        ]))
    );
}

#[test]
fn a_fragment_lifted_from_inside_one_block_is_one_part_block() {
    let loaded = blocks(&[written((1, 1, 0x40), Kind::Numbered, "Lunch with Sam")
        .with_spans(vec![span(6, 10, Formats::ITALIC)])]);
    let selection = TextSelection {
        anchor: at(1, "Lunch with Sam", 8),
        head: at(1, "Lunch with Sam", 14),
    };

    let lifted = lift_fragment(whole_run(&loaded), selection);

    assert_eq!(
        lifted,
        Ok(fragment(vec![fragment_block(
            Kind::Numbered,
            0,
            "th Sam",
            vec![span(0, 2, Formats::ITALIC)]
        )]))
    );
}

#[test]
fn nothing_is_lifted_from_a_caret_or_from_blocks_not_loaded() {
    let loaded = blocks(&[written((1, 1, 0x40), BODY, "hello")]);

    assert_eq!(
        lift_fragment(whole_run(&loaded), caret(1, "hello", 2)),
        Err(Refusal::NothingSelected)
    );
    assert_eq!(
        lift_fragment(
            whole_run(&loaded),
            TextSelection {
                anchor: at(1, "hello", 0),
                head: at(9, "hello", 2),
            }
        ),
        Err(Refusal::BlockNotLoaded)
    );
}
