use notebook_model::{
    Alt, AltState, Annotation, AnnotationData, AnnotationsError, Block, BlockError, BlockId,
    BlockParts, DatePart, GenerationId, GenerationTextOffset, GivenDatePart, Id, Indent, Kind,
    OrderKey, Reading, SettledDatePart, Source, SourcesError, TextOffset, Time,
    WrittenDateAnnotation,
};

const TEXT: &str = "June 17th: the quick fox";

fn generation(number: u8) -> GenerationId {
    let mut bytes = [0; 16];
    bytes[15] = number;
    GenerationId::new(Id::from_bytes(bytes))
}

fn block(
    text: &str,
    sources: Vec<Source>,
    annotations: Vec<Annotation>,
) -> Result<Block, BlockError> {
    Block::new(parts(text, sources, annotations))
}

fn parts(text: &str, sources: Vec<Source>, annotations: Vec<Annotation>) -> BlockParts {
    BlockParts {
        id: BlockId::new(Id::new(Time::from_unix_millis(1_700_000_000_000), [7; 10])),
        order_key: OrderKey::between(None, None),
        kind: Kind::Body,
        indent: Indent::new(0).expect("0 is an indent"),
        text: text.to_owned(),
        spans: Vec::new(),
        sources,
        annotations,
    }
}

fn text_offset(byte: usize) -> TextOffset {
    TextOffset::new(&"x".repeat(100), byte).expect("a place in a long text")
}

fn source(start: usize, end: usize, generation_number: u8, generation_start: u32) -> Source {
    Source {
        start: text_offset(start),
        end: text_offset(end),
        generation: generation(generation_number),
        generation_start: GenerationTextOffset::new(generation_start),
    }
}

fn reading(text: &str, confidence: Option<u8>) -> Reading {
    Reading {
        text: text.to_owned(),
        confidence,
    }
}

fn quick_alt() -> Alt {
    Alt {
        made_by_correction: false,
        state: AltState::Unresolved,
        generation: generation(1),
        generation_start: GenerationTextOffset::new(15),
        generation_end: GenerationTextOffset::new(20),
        readings: vec![reading("quick", None), reading("quiet", Some(87))],
    }
}

fn alt_over(start: usize, end: usize, alt: Alt) -> Annotation {
    Annotation {
        start: text_offset(start),
        end: text_offset(end),
        data: AnnotationData::Alt(alt),
    }
}

fn alt(start: usize, end: usize) -> Annotation {
    alt_over(start, end, quick_alt())
}

const fn shown(value: u16) -> DatePart {
    DatePart::as_given(GivenDatePart::Shown(value))
}

const fn june_17th() -> WrittenDateAnnotation {
    WrittenDateAnnotation {
        day: shown(17),
        month: shown(6),
        year: DatePart::as_given(GivenDatePart::Guessed(Some(2024))),
    }
}

fn date_over(start: usize, end: usize, date: WrittenDateAnnotation) -> Annotation {
    Annotation {
        start: text_offset(start),
        end: text_offset(end),
        data: AnnotationData::WrittenDateAnnotation(date),
    }
}

fn date(start: usize, end: usize) -> Annotation {
    date_over(start, end, june_17th())
}

fn problem_of_sources(sources: Vec<Source>) -> SourcesError {
    match block(TEXT, sources, Vec::new()) {
        Err(BlockError::Sources(problem)) => problem,
        other => panic!("the sources are refused, not {other:?}"),
    }
}

fn problem_of(annotations: Vec<Annotation>) -> AnnotationsError {
    match block(TEXT, Vec::new(), annotations) {
        Err(BlockError::Annotations(problem)) => problem,
        other => panic!("the annotations are refused, not {other:?}"),
    }
}

fn problem_of_alt(change: impl FnOnce(&mut Alt)) -> AnnotationsError {
    let mut alt = quick_alt();
    change(&mut alt);
    problem_of(vec![alt_over(15, 20, alt)])
}

#[test]
fn a_block_keeps_its_sources_and_annotations() {
    let sources = vec![source(0, 24, 1, 0)];
    let annotations = vec![date(0, 9), alt(15, 20)];
    let built = block(TEXT, sources.clone(), annotations.clone()).expect("a block");
    assert_eq!(built.sources(), sources);
    assert_eq!(built.annotations(), annotations);
    let moved = built
        .with_id(BlockId::new(Id::from_bytes([9; 16])))
        .with_order_key(OrderKey::from_bytes(vec![0x42]).expect("an order key"));
    assert_eq!(moved.sources(), sources);
    assert_eq!(moved.annotations(), annotations);
}

#[test]
fn a_date_part_holds_what_settled_it_and_keeps_what_the_generation_gave() {
    let given = GivenDatePart::Guessed(Some(2024));
    assert_eq!(DatePart::as_given(given).value(), Some(2024));
    let resolved = DatePart {
        given,
        settled: Some(SettledDatePart::Resolved(2025)),
    };
    assert_eq!(resolved.value(), Some(2025));
    assert_eq!(resolved.given.value(), Some(2024));
    let carried = DatePart {
        given: GivenDatePart::Guessed(None),
        settled: Some(SettledDatePart::AutoResolved(2026)),
    };
    assert_eq!(carried.value(), Some(2026));
    assert_eq!(carried.given.value(), None);
}

#[test]
fn sources_that_overlap_or_are_out_of_order_are_refused() {
    assert_eq!(
        problem_of_sources(vec![source(0, 5, 1, 0), source(4, 8, 2, 0)]),
        SourcesError::OutOfOrder
    );
    assert_eq!(
        problem_of_sources(vec![source(6, 8, 1, 0), source(0, 5, 1, 0)]),
        SourcesError::OutOfOrder
    );
}

#[test]
fn a_source_over_no_text_is_refused() {
    assert_eq!(
        problem_of_sources(vec![source(4, 4, 1, 0)]),
        SourcesError::Empty
    );
    assert_eq!(
        problem_of_sources(vec![source(4, 2, 1, 0)]),
        SourcesError::Empty
    );
}

#[test]
fn a_source_past_the_text_or_inside_a_character_is_refused() {
    assert_eq!(
        problem_of_sources(vec![source(0, 25, 1, 0)]),
        SourcesError::OffTheText
    );
    assert_eq!(
        block("café", vec![source(0, 4, 1, 0)], Vec::new()),
        Err(BlockError::Sources(SourcesError::OffTheText))
    );
}

#[test]
fn touching_sources_that_run_on_in_one_generation_are_refused_until_they_are_joined() {
    assert_eq!(
        problem_of_sources(vec![source(0, 5, 1, 30), source(5, 8, 1, 35)]),
        SourcesError::NotJoined
    );
    for apart in [
        [source(0, 5, 1, 30), source(5, 8, 1, 36)],
        [source(0, 5, 1, 30), source(5, 8, 2, 35)],
        [source(0, 5, 1, 30), source(6, 8, 1, 36)],
    ] {
        assert!(block(TEXT, apart.to_vec(), Vec::new()).is_ok());
    }
}

#[test]
fn annotations_that_overlap_or_are_out_of_order_are_refused() {
    for annotations in [
        vec![alt(0, 5), alt(4, 8)],
        vec![alt(6, 8), alt(0, 5)],
        vec![date(0, 9), alt(5, 9)],
    ] {
        assert_eq!(problem_of(annotations), AnnotationsError::OutOfOrder);
    }
}

#[test]
fn annotations_may_touch() {
    assert!(block(TEXT, Vec::new(), vec![date(0, 9), alt(9, 14), alt(14, 20)]).is_ok());
}

#[test]
fn an_alt_over_no_text_lies_beside_other_annotations_and_never_inside_one() {
    for annotations in [
        vec![alt(9, 9)],
        vec![date(0, 9), alt(9, 9), alt(9, 14)],
        vec![alt(0, 0), date(0, 9)],
    ] {
        assert!(block(TEXT, Vec::new(), annotations).is_ok());
    }
    for annotations in [vec![date(0, 9), alt(4, 4)], vec![alt(9, 14), alt(9, 9)]] {
        assert_eq!(problem_of(annotations), AnnotationsError::OutOfOrder);
    }
}

#[test]
fn an_annotation_that_ends_before_it_starts_is_refused() {
    assert_eq!(
        problem_of(vec![alt(5, 4)]),
        AnnotationsError::EndsBeforeItStarts
    );
}

#[test]
fn an_annotation_past_the_text_or_inside_a_character_is_refused() {
    assert_eq!(problem_of(vec![alt(15, 25)]), AnnotationsError::OffTheText);
    assert_eq!(
        block("café", Vec::new(), vec![alt(4, 5)]),
        Err(BlockError::Annotations(AnnotationsError::OffTheText))
    );
}

#[test]
fn a_written_date_annotation_over_no_text_is_refused() {
    assert_eq!(
        problem_of(vec![date(4, 4)]),
        AnnotationsError::WrittenDateAnnotationOverNoText
    );
}

#[test]
fn a_second_written_date_annotation_in_a_block_is_refused() {
    assert_eq!(
        problem_of(vec![date(0, 9), date(10, 12)]),
        AnnotationsError::SecondWrittenDateAnnotation
    );
}

#[test]
fn a_reading_that_holds_a_nul_or_a_line_break_is_refused() {
    for text in ["a\0b", "a\nb", "a\u{2028}b"] {
        assert_eq!(
            problem_of_alt(|alt| alt.readings.push(reading(text, None))),
            AnnotationsError::ReadingHoldsNulOrLineBreak,
            "{text:?}"
        );
    }
}

#[test]
fn a_reading_longer_than_its_stored_length_can_say_is_refused() {
    assert_eq!(
        problem_of_alt(|alt| alt.readings.push(reading(&"a".repeat(65_536), None))),
        AnnotationsError::ReadingTooLong
    );
    let mut longest = quick_alt();
    longest.readings.push(reading(&"a".repeat(65_535), None));
    assert!(block(TEXT, Vec::new(), vec![alt_over(15, 20, longest)]).is_ok());
}

#[test]
fn a_confidence_over_100_per_cent_is_refused() {
    assert_eq!(
        problem_of_alt(|alt| alt.readings[1].confidence = Some(101)),
        AnnotationsError::ConfidenceOverAHundred
    );
}

#[test]
fn an_alt_with_no_reading_or_more_than_255_is_refused() {
    assert_eq!(
        problem_of_alt(|alt| alt.readings.clear()),
        AnnotationsError::NoReadings
    );
    assert_eq!(
        problem_of_alt(|alt| alt.readings = vec![reading("a", None); 256]),
        AnnotationsError::TooManyReadings
    );
}

#[test]
fn an_alt_whose_stretch_of_the_generation_ends_before_it_starts_is_refused() {
    assert_eq!(
        problem_of_alt(|alt| alt.generation_end = GenerationTextOffset::new(14)),
        AnnotationsError::GenerationStretchEndsBeforeItStarts
    );
}

#[test]
fn a_date_part_no_calendar_has_is_refused_whether_held_or_given() {
    let resolved = |value| DatePart {
        given: GivenDatePart::Guessed(None),
        settled: Some(SettledDatePart::Resolved(value)),
    };
    let given_and_resolved = |given, value| DatePart {
        given: GivenDatePart::Shown(given),
        settled: Some(SettledDatePart::Resolved(value)),
    };
    for (day, month, year) in [
        (shown(0), shown(6), shown(2024)),
        (shown(32), shown(6), shown(2024)),
        (shown(17), shown(0), shown(2024)),
        (shown(17), shown(13), shown(2024)),
        (shown(17), shown(6), shown(0)),
        (resolved(32), shown(6), shown(2024)),
        (shown(17), resolved(13), shown(2024)),
        (shown(17), shown(6), resolved(0)),
        (given_and_resolved(32, 1), shown(6), shown(2024)),
    ] {
        assert_eq!(
            problem_of(vec![date_over(
                0,
                9,
                WrittenDateAnnotation { day, month, year }
            )]),
            AnnotationsError::DatePartOutOfRange
        );
    }
}

#[test]
fn a_guessed_part_may_have_no_value() {
    let open = WrittenDateAnnotation {
        year: DatePart::as_given(GivenDatePart::Guessed(None)),
        ..june_17th()
    };
    assert!(block(TEXT, Vec::new(), vec![date_over(0, 9, open)]).is_ok());
}

#[test]
fn an_older_line_break_beside_a_source_or_an_annotation_which_no_build_wrote_is_refused() {
    let text = "one\u{2028}two";
    for kept in [
        parts(text, vec![source(0, 3, 1, 0)], Vec::new()),
        parts(text, Vec::new(), vec![alt(0, 3)]),
    ] {
        assert_eq!(
            Block::new(kept.with_older_line_breaks_as_spaces()),
            Err(BlockError::TextHoldsLineBreak)
        );
    }
}
