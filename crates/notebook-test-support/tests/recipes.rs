use std::collections::{BTreeMap, BTreeSet};

use notebook_model::{Formats, Kind};
use notebook_store::Save;
use notebook_test_support::Recipe;

fn block_counts(content: &Save) -> Vec<usize> {
    let mut counts: BTreeMap<_, usize> = BTreeMap::new();
    for note_block in &content.blocks {
        *counts.entry(note_block.note).or_default() += 1;
    }
    content.notes.iter().map(|note| counts[&note.id]).collect()
}

fn kind_names(content: &Save) -> BTreeSet<&'static str> {
    content
        .blocks
        .iter()
        .map(|note_block| match note_block.block.kind() {
            Kind::Body if note_block.block.is_section_break() => "section break",
            Kind::Body => "body",
            Kind::LargeHeading => "large heading",
            Kind::SmallHeading => "small heading",
            Kind::Bullet => "bullet",
            Kind::Numbered => "numbered",
            Kind::Checkbox { checked: false } => "unchecked checkbox",
            Kind::Checkbox { checked: true } => "checked checkbox",
        })
        .collect()
}

fn indents(content: &Save) -> BTreeSet<u8> {
    content
        .blocks
        .iter()
        .map(|note_block| note_block.block.indent().get())
        .collect()
}

fn formats_used(content: &Save) -> Formats {
    content
        .blocks
        .iter()
        .flat_map(|note_block| note_block.block.spans())
        .fold(Formats::NONE, |formats, span| formats.with(span.formats))
}

const EVERY_KIND: [&str; 8] = [
    "body",
    "bullet",
    "checked checkbox",
    "large heading",
    "numbered",
    "section break",
    "small heading",
    "unchecked checkbox",
];

const EVERY_FORMAT: Formats = Formats::BOLD
    .with(Formats::ITALIC)
    .with(Formats::UNDERLINE)
    .with(Formats::STRIKETHROUGH)
    .with(Formats::HIGHLIGHT);

#[test]
fn the_large_recipe_holds_240_notes_and_one_of_8200_blocks() {
    let content = Recipe::LARGE.content();

    let counts = block_counts(&content);
    assert_eq!(counts.len(), 240);
    assert_eq!(counts.iter().max(), Some(&8_200));
    assert_eq!(counts[120], 8_200);
    assert_eq!((counts[30], counts[200]), (1_500, 3_000));
    assert_eq!(content.notebooks.len(), 1);
}

#[test]
fn the_large_recipe_holds_every_kind_indent_and_format() {
    let content = Recipe::LARGE.content();

    assert_eq!(
        kind_names(&content).into_iter().collect::<Vec<_>>(),
        EVERY_KIND
    );
    assert_eq!(indents(&content), (0..=8).collect());
    assert_eq!(formats_used(&content), EVERY_FORMAT);
}

#[test]
fn the_small_recipe_holds_every_kind_and_format_in_four_notes() {
    let content = Recipe::SMALL.content();

    assert_eq!(block_counts(&content), [9, 7, 8, 12]);
    assert_eq!(
        kind_names(&content).into_iter().collect::<Vec<_>>(),
        EVERY_KIND
    );
    assert_eq!(formats_used(&content), EVERY_FORMAT);
}

#[test]
fn a_recipe_gives_the_same_content_every_time() {
    assert_eq!(Recipe::LARGE.content(), Recipe::LARGE.content());
}

#[test]
fn a_list_item_is_never_more_than_one_deeper_than_the_block_before_it() {
    let content = Recipe::LARGE.content();

    let mut previous: Option<(_, u8)> = None;
    for note_block in &content.blocks {
        let indent = note_block.block.indent().get();
        let is_list_item = matches!(
            note_block.block.kind(),
            Kind::Bullet | Kind::Numbered | Kind::Checkbox { .. }
        );
        let limit = match previous {
            Some((note, previous_indent)) if note == note_block.note => previous_indent + 1,
            _ => 0,
        };
        assert!(!is_list_item || indent <= limit, "{note_block:?}");
        previous = Some((note_block.note, indent));
    }
}

#[test]
fn recipes_are_found_by_name() {
    assert_eq!(Recipe::named("small"), Some(Recipe::SMALL));
    assert_eq!(Recipe::named("large"), Some(Recipe::LARGE));
    assert_eq!(Recipe::named("medium"), None);
}

#[test]
fn the_small_library_as_plain_text_holds_a_line_for_each_block_and_one_between_notes() {
    let text = Recipe::SMALL.plain_text();

    assert_eq!(text.lines().count(), 39);
    assert_eq!(text.lines().filter(|line| line.is_empty()).count(), 3);
}
