use notebook_merge::{BlockMerge, block_kept_beside, merge_block};
use notebook_model::{Formats, Kind};

use crate::support::{Sketch, block_id, key, sketch};

fn merged(base: Option<Sketch>, local: Sketch, remote: Sketch) -> BlockMerge {
    let base = base.map(Sketch::block);
    merge_block(base.as_ref(), &local.block(), &remote.block())
}

fn merged_into(sketch: Sketch) -> BlockMerge {
    BlockMerge::Merged(sketch.block())
}

fn kept_both(server: Sketch, local: Sketch) -> BlockMerge {
    BlockMerge::KeptBoth {
        server: server.block(),
        local: local.block(),
    }
}

#[test]
fn disjoint_edits_from_both_sides_both_apply_in_either_order() {
    let base = || Some(sketch("The quick brown fox"));
    assert_eq!(
        merged(
            base(),
            sketch("A quick brown fox"),
            sketch("The quick brown fox jumps")
        ),
        merged_into(sketch("A quick brown fox jumps"))
    );
    assert_eq!(
        merged(
            base(),
            sketch("The quick brown fox jumps"),
            sketch("A quick brown fox")
        ),
        merged_into(sketch("A quick brown fox jumps"))
    );
}

#[test]
fn edits_that_overlap_or_insert_at_one_offset_keep_both_blocks() {
    let base = || Some(sketch("The quick brown fox"));
    assert_eq!(
        merged(
            base(),
            sketch("The slow brown fox"),
            sketch("The quick red fox")
        ),
        merged_into(sketch("The slow red fox"))
    );
    assert_eq!(
        merged(base(), sketch("The slow fox"), sketch("The quick red dog")),
        kept_both(sketch("The quick red dog"), sketch("The slow fox"))
    );
    assert_eq!(
        merged(
            base(),
            sketch("The very quick brown fox"),
            sketch("The not quick brown fox")
        ),
        kept_both(
            sketch("The not quick brown fox"),
            sketch("The very quick brown fox")
        )
    );
}

#[test]
fn a_deletion_beside_text_that_could_match_either_side_keeps_both_blocks() {
    assert_eq!(
        merged(
            Some(sketch("Book the hall c1.")),
            sketch("Book the hall c1"),
            sketch("Book the hal c1. d2.")
        ),
        kept_both(sketch("Book the hal c1. d2."), sketch("Book the hall c1"))
    );
    assert_eq!(
        merged(
            Some(sketch(".c1 hall")),
            sketch("c1 hall"),
            sketch(".d2 .c1 hal")
        ),
        kept_both(sketch(".d2 .c1 hal"), sketch("c1 hall"))
    );
}

#[test]
fn with_no_base_equal_text_is_kept_and_different_text_keeps_both() {
    assert_eq!(
        merged(None, sketch("a"), sketch("b")),
        kept_both(sketch("b"), sketch("a"))
    );
    assert_eq!(
        merged(None, sketch("a"), sketch("a")),
        merged_into(sketch("a"))
    );
}

#[test]
fn a_replacement_and_an_insertion_at_one_offset_keep_both_blocks() {
    let base = || Some(sketch("abc"));
    assert_eq!(
        merged(base(), sketch("aXc"), sketch("aYbc")),
        kept_both(sketch("aYbc"), sketch("aXc"))
    );
    assert_eq!(
        merged(base(), sketch("aYbc"), sketch("aXc")),
        kept_both(sketch("aXc"), sketch("aYbc"))
    );
}

#[test]
fn a_deletion_and_an_insertion_at_the_start_keep_both_blocks() {
    let base = || Some(sketch("Hello world"));
    assert_eq!(
        merged(base(), sketch("world"), sketch("Dear Hello world")),
        kept_both(sketch("Dear Hello world"), sketch("world"))
    );
    assert_eq!(
        merged(base(), sketch("Dear Hello world"), sketch("world")),
        kept_both(sketch("world"), sketch("Dear Hello world"))
    );
}

#[test]
fn edits_around_an_emoji_never_split_it() {
    assert_eq!(
        merged(Some(sketch("x😀y")), sketch("x😃y"), sketch("x😀yz")),
        merged_into(sketch("x😃yz"))
    );
    assert_eq!(
        merged(Some(sketch("a👍🏽b")), sketch("a👍🏿b"), sketch("Za👍🏽b")),
        merged_into(sketch("Za👍🏿b"))
    );
    assert_eq!(
        merged(
            Some(sketch("go 🚲 now")),
            sketch("go 🚲 now").formatted(3, 7, Formats::BOLD),
            sketch("go 🚲 now!")
        ),
        merged_into(sketch("go 🚲 now!").formatted(3, 7, Formats::BOLD))
    );
}

#[test]
fn a_move_meeting_a_text_edit_that_clashes_keeps_both_and_a_move_meeting_an_indent_merges() {
    assert_eq!(
        merged(
            Some(sketch("one").at(&[0x80])),
            sketch("two").at(&[0x90]),
            sketch("won").at(&[0x80])
        ),
        kept_both(sketch("won").at(&[0x90]), sketch("two").at(&[0x90]))
    );
    assert_eq!(
        merged(
            Some(sketch("one").at(&[0x80])),
            sketch("one").at(&[0x90]),
            sketch("one").indent(2).at(&[0x80])
        ),
        merged_into(sketch("one").indent(2).at(&[0x90]))
    );
}

#[test]
fn formats_stay_with_their_text_and_untouched_characters_merge_three_ways() {
    assert_eq!(
        merged(
            Some(sketch("alpha beta gamma")),
            sketch("alpha beta gamma").formatted(6, 10, Formats::BOLD),
            sketch("alpha beta delta").formatted(11, 16, Formats::ITALIC)
        ),
        merged_into(
            sketch("alpha beta delta")
                .formatted(6, 10, Formats::BOLD)
                .formatted(11, 16, Formats::ITALIC)
        )
    );
}

#[test]
fn bold_on_one_side_and_italic_on_the_other_over_one_word_is_both() {
    assert_eq!(
        merged(
            Some(sketch("word")),
            sketch("word").formatted(0, 4, Formats::BOLD),
            sketch("word").formatted(0, 4, Formats::ITALIC)
        ),
        merged_into(sketch("word").formatted(0, 4, Formats::BOLD.with(Formats::ITALIC)))
    );
}

#[test]
fn a_kind_changed_on_one_side_and_text_on_the_other_both_apply() {
    assert_eq!(
        merged(
            Some(sketch("milk").kind(Kind::Bullet)),
            sketch("milk").kind(Kind::Numbered),
            sketch("oat milk").kind(Kind::Bullet)
        ),
        merged_into(sketch("oat milk").kind(Kind::Numbered))
    );
}

#[test]
fn a_dash_merges_as_any_kind_does() {
    assert_eq!(
        merged(
            Some(sketch("milk").kind(Kind::Bullet)),
            sketch("milk").kind(Kind::Dash),
            sketch("oat milk").kind(Kind::Bullet)
        ),
        merged_into(sketch("oat milk").kind(Kind::Dash))
    );
    assert_eq!(
        merged(
            Some(sketch("milk").kind(Kind::Checkbox { checked: false })),
            sketch("milk").kind(Kind::Checkbox { checked: true }),
            sketch("milk").kind(Kind::Dash)
        ),
        merged_into(sketch("milk").kind(Kind::Dash))
    );
}

#[test]
fn a_kind_changed_on_both_sides_takes_the_servers_and_checked_merges_on_its_own() {
    let checkbox = |checked| Kind::Checkbox { checked };
    assert_eq!(
        merged(
            Some(sketch("milk").kind(checkbox(false))),
            sketch("milk").kind(Kind::Numbered),
            sketch("milk").kind(Kind::Bullet)
        ),
        merged_into(sketch("milk").kind(Kind::Bullet))
    );
    assert_eq!(
        merged(
            Some(sketch("milk").kind(checkbox(false))),
            sketch("milk").kind(checkbox(true)),
            sketch("oat milk").kind(checkbox(false))
        ),
        merged_into(sketch("oat milk").kind(checkbox(true)))
    );
    assert_eq!(
        merged(
            Some(sketch("milk").kind(checkbox(false))),
            sketch("milk").kind(checkbox(true)),
            sketch("milk").kind(Kind::Bullet)
        ),
        merged_into(sketch("milk").kind(Kind::Bullet))
    );
}

#[test]
fn a_blocks_note_and_order_key_merge_together_as_its_place() {
    assert_eq!(
        merged(
            Some(sketch("one").in_note(1).at(&[0x80])),
            sketch("one").in_note(2).at(&[0x80]),
            sketch("one").in_note(1).at(&[0x90])
        ),
        merged_into(sketch("one").in_note(1).at(&[0x90]))
    );
    assert_eq!(
        merged(
            Some(sketch("one").in_note(1).at(&[0x80])),
            sketch("one").in_note(2).at(&[0x70]),
            sketch("one").in_note(1).at(&[0x80])
        ),
        merged_into(sketch("one").in_note(2).at(&[0x70]))
    );
}

#[test]
fn an_indent_changed_on_both_sides_takes_the_servers() {
    assert_eq!(
        merged(
            Some(sketch("one")),
            sketch("one").indent(1),
            sketch("one").indent(2)
        ),
        merged_into(sketch("one").indent(2))
    );
}

#[test]
fn a_block_kept_beside_the_servers_keeps_this_devices_kind_indent_and_checked() {
    assert_eq!(
        merged(
            Some(sketch("one")),
            sketch("two")
                .kind(Kind::Checkbox { checked: true })
                .indent(1),
            sketch("won").kind(Kind::Bullet)
        ),
        kept_both(
            sketch("won").kind(Kind::Bullet).indent(1),
            sketch("two")
                .kind(Kind::Checkbox { checked: true })
                .indent(1)
        )
    );
}

#[test]
fn a_block_kept_beside_takes_the_new_id_and_a_key_between_the_servers_and_the_next() {
    let local = sketch("two")
        .kind(Kind::Checkbox { checked: true })
        .indent(1)
        .at(&[0x80])
        .block();
    assert_eq!(
        block_kept_beside(&local, block_id(9), &key(&[0x80]), Some(&key(&[0x90]))),
        sketch("two")
            .kind(Kind::Checkbox { checked: true })
            .indent(1)
            .at(&[0x88])
            .block_with_id(block_id(9))
    );
    assert_eq!(
        block_kept_beside(&local, block_id(9), &key(&[0x80]), None),
        sketch("two")
            .kind(Kind::Checkbox { checked: true })
            .indent(1)
            .at(&[0x81])
            .block_with_id(block_id(9))
    );
}

#[test]
fn with_no_base_equal_text_takes_the_servers_kind_indent_and_place() {
    assert_eq!(
        merged(
            None,
            sketch("milk").kind(Kind::Numbered).indent(1).at(&[0x70]),
            sketch("milk").kind(Kind::Bullet).indent(2).at(&[0x90])
        ),
        merged_into(sketch("milk").kind(Kind::Bullet).indent(2).at(&[0x90]))
    );
}

#[test]
fn with_no_base_one_sides_empty_text_takes_the_other_sides_text() {
    assert_eq!(
        merged(None, sketch("milk"), sketch("")),
        merged_into(sketch("milk"))
    );
    assert_eq!(
        merged(None, sketch(""), sketch("milk")),
        merged_into(sketch("milk"))
    );
}

#[test]
fn underline_added_on_one_side_and_highlight_removed_on_the_other_over_one_word_is_underlined() {
    assert_eq!(
        merged(
            Some(sketch("word").formatted(0, 4, Formats::HIGHLIGHT)),
            sketch("word").formatted(0, 4, Formats::HIGHLIGHT.with(Formats::UNDERLINE)),
            sketch("word")
        ),
        merged_into(sketch("word").formatted(0, 4, Formats::UNDERLINE))
    );
}
