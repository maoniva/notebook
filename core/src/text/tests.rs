use super::*;

fn document(lines: &[&str]) -> Document {
    Document::new(lines.iter().map(|line| Paragraph::plain(line)).collect())
}

fn texts(document: &Document) -> Vec<&str> {
    document
        .paragraphs()
        .iter()
        .map(|paragraph| paragraph.text.as_str())
        .collect()
}

#[test]
fn length_counts_utf16_units_and_one_separator_between_paragraphs() {
    let doc = document(&["ab", "😀", "日本", ""]);
    assert_eq!(doc.utf16_len(), 2 + 1 + 2 + 1 + 2 + 1);
    assert_eq!(doc.paragraph_start(1), 3);
    assert_eq!(doc.paragraph_start(2), 6);
    assert_eq!(doc.paragraph_start(3), 9);
}

#[test]
fn offsets_map_to_byte_positions_through_surrogate_pairs() {
    let doc = document(&["a😀b", "日本語"]);
    let cases = [
        (0, 0, 0),
        (1, 0, 1),
        (3, 0, 5),
        (4, 0, 6),
        (5, 1, 0),
        (6, 1, 3),
        (8, 1, 9),
    ];
    for (offset, paragraph, byte) in cases {
        assert_eq!(doc.position(offset), Position { paragraph, byte }, "{offset}");
        assert_eq!(doc.offset(Position { paragraph, byte }), offset);
    }
}

#[test]
fn an_offset_inside_a_surrogate_pair_snaps_to_the_character_start() {
    let doc = document(&["a😀b"]);
    assert_eq!(doc.position(2), Position { paragraph: 0, byte: 1 });
}

#[test]
fn offsets_past_the_end_clamp_to_the_end() {
    let doc = document(&["ab", "c"]);
    assert_eq!(doc.position(99), Position { paragraph: 1, byte: 1 });
}

#[test]
fn text_in_joins_paragraphs_with_newlines() {
    let doc = document(&["héllo", "wörld"]);
    assert_eq!(doc.text_in(3..8), "lo\nwö");
}

#[test]
fn insert_inside_a_paragraph() {
    let mut doc = document(&["héllo", "x"]);
    let splice = doc.replace(2..2, "y😀");
    assert_eq!(texts(&doc), ["héy😀llo", "x"]);
    assert_eq!(splice, Splice { first: 0, removed: 1, inserted: 1 });
    assert_eq!(doc.utf16_len(), 8 + 1 + 1);
}

#[test]
fn inserting_a_newline_splits_the_paragraph() {
    let mut doc = document(&["one two"]);
    let splice = doc.replace(3..4, "\n");
    assert_eq!(texts(&doc), ["one", "two"]);
    assert_eq!(splice, Splice { first: 0, removed: 1, inserted: 2 });
    assert_eq!(doc.paragraph_start(1), 4);
}

#[test]
fn deleting_across_paragraphs_joins_them() {
    let mut doc = document(&["abc", "def", "ghi"]);
    let splice = doc.replace(2..9, "");
    assert_eq!(texts(&doc), ["abhi"]);
    assert_eq!(splice, Splice { first: 0, removed: 3, inserted: 1 });
    assert_eq!(doc.utf16_len(), 4);
}

#[test]
fn bold_runs_survive_an_edit_before_and_after_them() {
    let mut doc = Document::new(vec![Paragraph {
        text: "aa BOLD bb".into(),
        bold: vec![3..7],
    }]);
    doc.replace(0..1, "xyz");
    assert_eq!(doc.paragraphs()[0].text, "xyza BOLD bb");
    assert_eq!(doc.paragraphs()[0].bold, [5..9]);
    doc.replace(5..7, "\n");
    assert_eq!(texts(&doc), ["xyza ", "LD bb"]);
    assert_eq!(doc.paragraphs()[0].bold, Vec::<Range<usize>>::new());
    assert_eq!(doc.paragraphs()[1].bold, [0..2]);
}

#[test]
fn an_empty_document_has_one_empty_paragraph() {
    let doc = Document::new(Vec::new());
    assert_eq!(doc.utf16_len(), 0);
    assert_eq!(doc.position(0), Position { paragraph: 0, byte: 0 });
}

#[test]
fn clamp_snaps_inside_a_surrogate_pair_and_a_grapheme_cluster_to_its_start() {
    let doc = document(&["a👍🏽b", "x🇯🇵"]);
    assert_eq!(doc.clamp(2), 1);
    assert_eq!(doc.clamp(3), 1);
    assert_eq!(doc.clamp(4), 1);
    assert_eq!(doc.clamp(5), 5);
    assert_eq!(doc.clamp(9), 8);
    assert_eq!(doc.clamp(10), 8);
    assert_eq!(doc.clamp(12), 12);
}

#[test]
fn grapheme_steps_cross_whole_emoji_sequences_and_paragraph_separators() {
    let family = "👨‍👩‍👧‍👦";
    let doc = document(&[&format!("a{family}"), "🇯🇵"]);
    let family_len = family.encode_utf16().count();
    assert_eq!(doc.grapheme_before(1 + family_len), 1);
    assert_eq!(doc.grapheme_after(1), 1 + family_len);
    assert_eq!(doc.grapheme_before(2 + family_len), 1 + family_len);
    assert_eq!(doc.grapheme_after(1 + family_len), 2 + family_len);
    assert_eq!(doc.grapheme_before(2 + family_len + 4), 2 + family_len);
}

#[test]
fn a_slice_replaced_back_restores_text_and_bold_runs() {
    let mut doc = Document::new(vec![
        Paragraph { text: "plain BOLD".into(), bold: vec![6..10] },
        Paragraph::bold("Title"),
    ]);
    let removed = doc.slice(8..13);
    assert_eq!(removed.text(), "LD\nTi");
    doc.replace(8..13, "");
    assert_eq!(texts(&doc), ["plain BOtle"]);
    assert_eq!(doc.paragraphs()[0].bold, [6..11]);
    doc.replace_fragment(8..8, &removed);
    assert_eq!(texts(&doc), ["plain BOLD", "Title"]);
    assert_eq!(doc.paragraphs()[0].bold, [6..10]);
    assert_eq!(doc.paragraphs()[1].bold, [0..5]);
}

#[test]
fn typed_text_takes_bold_from_the_character_before_it() {
    let doc = Document::new(vec![Paragraph { text: "ab CD".into(), bold: vec![3..5] }]);
    assert_eq!(doc.typed(5, "x").paragraphs[0].bold, [0..1]);
    assert_eq!(doc.typed(3, "x").paragraphs[0].bold, Vec::<Range<usize>>::new());
    assert_eq!(doc.typed(4, "x\ny").paragraphs[1].bold, Vec::<Range<usize>>::new());
}

#[test]
fn splices_remap_paragraph_indices_after_the_edit() {
    let splice = Splice { first: 3, removed: 2, inserted: 1 };
    assert_eq!(splice.remap(2), Some(2));
    assert_eq!(splice.remap(3), None);
    assert_eq!(splice.remap(4), None);
    assert_eq!(splice.remap(5), Some(4));
}
