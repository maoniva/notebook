use geometry::{Point, Rect, Size};
use host_apple::{MarkedText, ParagraphLines, Utf16Clause, Utf16Document, Utf16Range, Utf16Rect};
use host_contract::{ComposingClause, InputOffset, InputRange, TextDirection, TextUnit};

use host_test_apps::DocumentApp;

const FACE_AND_ACCENT: &str = "a😀é b";

const fn units(start: usize, end: usize) -> Utf16Range {
    Utf16Range { start, end }
}

#[test]
fn the_input_text_is_counted_in_utf16_code_units() {
    let mut app = DocumentApp::holding(FACE_AND_ACCENT, (1, 5));
    let document = Utf16Document::new(&mut app);

    assert_eq!(document.len(), 6);
    assert_eq!(document.text(units(1, 3)), "😀");
    assert_eq!(document.selected_range(), units(1, 3));
    assert_eq!(document.marked_range(), None);
}

#[test]
fn a_count_inside_a_character_or_past_the_end_is_moved_to_a_character_s_start_or_the_end() {
    let mut app = DocumentApp::holding(FACE_AND_ACCENT, (0, 0));
    let mut document = Utf16Document::new(&mut app);

    assert_eq!(document.text(units(2, 40)), "😀é b");
    document.set_selected_range(units(2, 2));

    assert_eq!(app.selection_bytes(), (1, 1));
}

#[test]
fn the_code_units_of_a_range_are_exactly_the_ones_asked_for_even_half_a_character() {
    let mut app = DocumentApp::holding(FACE_AND_ACCENT, (0, 0));
    let document = Utf16Document::new(&mut app);

    assert_eq!(document.code_units(units(2, 5)), [0xDE00, 0xE9, 0x20]);
    assert_eq!(document.code_units(units(0, 2)), [0x61, 0xD83D]);
    assert_eq!(document.code_units(units(4, 40)), [0x20, 0x62]);
}

#[test]
fn inserted_text_replaces_the_composing_text_or_else_the_selection() {
    let mut composing = DocumentApp::holding("ab日本", (2, 8)).composing((2, 8));
    Utf16Document::new(&mut composing).insert_text("日本語", None);
    let mut selecting = DocumentApp::holding("a😀é b", (1, 5));
    Utf16Document::new(&mut selecting).insert_text("x", None);

    assert_eq!(
        (composing.text.as_str(), composing.composing_bytes()),
        ("ab日本語", None)
    );
    assert_eq!(
        (selecting.text.as_str(), selecting.selection_bytes()),
        ("axé b", (2, 2))
    );
}

#[test]
fn inserted_text_replaces_the_range_the_platform_names() {
    let mut app = DocumentApp::holding(FACE_AND_ACCENT, (0, 0));
    Utf16Document::new(&mut app).insert_text("ü", Some(units(3, 4)));

    assert_eq!(app.text, "a😀ü b");
}

#[test]
fn marked_text_replaces_the_composing_text_or_else_the_selection_with_its_selection_in_bytes() {
    let mut app = DocumentApp::holding("ab", (1, 1));
    let mut document = Utf16Document::new(&mut app);
    document.set_marked_text("に", units(1, 1), None);
    document.set_marked_text("日本", units(0, 2), None);

    assert_eq!(app.text, "a日本b");
    assert_eq!(app.composing_bytes(), Some((1, 7)));
    assert_eq!(app.selection_bytes(), (1, 7));
    assert_eq!(
        Utf16Document::new(&mut app).marked_range(),
        Some(units(1, 3))
    );
}

#[test]
fn empty_marked_text_removes_the_composition_and_unmarking_keeps_it_as_text() {
    let mut removed = DocumentApp::holding("a日b", (1, 4)).composing((1, 4));
    Utf16Document::new(&mut removed).set_marked_text("", units(0, 0), None);
    let mut kept = DocumentApp::holding("a日b", (4, 4)).composing((1, 4));
    Utf16Document::new(&mut kept).unmark_text();

    assert_eq!(
        (removed.text.as_str(), removed.composing_bytes()),
        ("ab", None)
    );
    assert_eq!((kept.text.as_str(), kept.composing_bytes()), ("a日b", None));
}

#[test]
fn a_word_is_put_in_place_of_a_range_by_its_units_as_a_step_of_its_own_and_typed_text_as_none() {
    let mut app = DocumentApp::holding(FACE_AND_ACCENT, (0, 0));
    let mut document = Utf16Document::new(&mut app);
    document.replace_as_own_step(units(1, 3), "x");
    document.insert_text("y", None);

    assert_eq!(
        (app.text.as_str(), app.selection_bytes()),
        ("axyé b", (3, 3))
    );
    assert_eq!(app.put_in_as_own_steps, ["x"]);
}

#[test]
fn rectangles_name_their_ranges_in_units() {
    let mut app = DocumentApp::holding(FACE_AND_ACCENT, (0, 0));
    let document = Utf16Document::new(&mut app);

    assert_eq!(
        document.line_rects(units(1, 4)),
        [Utf16Rect {
            range: units(1, 4),
            rect: Rect::new(Point::new(10.0, 0.0), Size::new(20.0, 20.0)),
        }]
    );
    assert_eq!(
        document.caret_rect(3),
        Rect::new(Point::new(20.0, 0.0), Size::new(2.0, 20.0))
    );
}

#[test]
fn a_point_and_a_boundary_are_answered_in_units() {
    let mut app = DocumentApp::holding(FACE_AND_ACCENT, (0, 0));
    let document = Utf16Document::new(&mut app);

    assert_eq!(document.units_at_point(Point::new(21.0, 5.0)), 3);
    assert_eq!(
        document.unit_boundary(1, TextUnit::Character, TextDirection::Forward),
        Some(3)
    );
    assert_eq!(
        document.unit_boundary(6, TextUnit::Character, TextDirection::Forward),
        None
    );
}

#[test]
fn marked_text_in_clauses_gives_each_clause_in_bytes_of_the_composing_text() {
    let mut app = DocumentApp::holding("ab", (1, 1));
    Utf16Document::new(&mut app).set_marked_text_in_clauses(
        MarkedText {
            text: "日本語",
            selected_in_text: units(3, 3),
            clauses: &[
                Utf16Clause {
                    range: units(0, 2),
                    active: true,
                },
                Utf16Clause {
                    range: units(2, 3),
                    active: false,
                },
            ],
        },
        None,
    );

    assert_eq!(app.text, "a日本語b");
    assert_eq!(app.composing_bytes(), Some((1, 10)));
    assert_eq!(
        app.clauses,
        [
            ComposingClause {
                range: InputRange {
                    start: InputOffset(0),
                    end: InputOffset(6),
                },
                active: true,
            },
            ComposingClause {
                range: InputRange {
                    start: InputOffset(6),
                    end: InputOffset(9),
                },
                active: false,
            },
        ]
    );
}

#[test]
fn setting_the_range_the_selection_already_covers_keeps_its_direction() {
    let mut app = DocumentApp::holding(FACE_AND_ACCENT, (7, 5));
    Utf16Document::new(&mut app).set_selected_range(units(3, 4));

    assert_eq!(app.selection_bytes(), (7, 5));
}

#[test]
fn a_caret_is_set_anew_where_it_is_but_no_selection_and_none_while_text_is_composed() {
    let sets_of = |mut app: DocumentApp| {
        Utf16Document::new(&mut app).set_caret_anew();
        app.selections_set
            .iter()
            .map(|set| (set.anchor.0, set.head.0))
            .collect::<Vec<_>>()
    };

    assert_eq!(
        sets_of(DocumentApp::holding(FACE_AND_ACCENT, (5, 5))),
        [(5, 5)]
    );
    assert_eq!(sets_of(DocumentApp::holding(FACE_AND_ACCENT, (1, 5))), []);
    assert_eq!(
        sets_of(DocumentApp::holding("a日b", (4, 4)).composing((1, 4))),
        []
    );
}

#[test]
fn paragraph_lines_walk_the_document_s_unit_boundaries_and_stop_at_line_breaks() {
    let mut app = DocumentApp::holding("ab\ncd", (0, 0));
    let document = Utf16Document::new(&mut app);
    let paragraphs = ParagraphLines {
        document: &document,
        unit: TextUnit::Paragraph,
    };
    let lines = ParagraphLines {
        document: &document,
        unit: TextUnit::Line,
    };

    assert_eq!(
        [
            paragraphs.enclosing(1, true),
            paragraphs.enclosing(2, false),
            paragraphs.enclosing(2, true),
            paragraphs.enclosing(4, true),
            lines.enclosing(1, true),
        ],
        [
            Some(units(1, 2)),
            Some(units(1, 2)),
            None,
            Some(units(4, 5)),
            Some(units(1, 2)),
        ]
    );
    assert_eq!(
        [
            paragraphs.end_after(0),
            paragraphs.start_before(5),
            lines.end_after(2),
            lines.start_before(3),
        ],
        [Some(1), Some(4), Some(4), Some(1)]
    );
    assert_eq!(
        [
            paragraphs.is_start(3),
            paragraphs.is_end(2),
            lines.is_end(1)
        ],
        [true, true, true]
    );
}
