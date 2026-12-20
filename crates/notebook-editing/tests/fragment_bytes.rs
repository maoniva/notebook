use notebook_editing::{
    FRAGMENT_FORMAT, FragmentBytesError, fragment_bytes, fragment_from_bytes, fragment_plain_text,
};
use notebook_model::{
    BlockError, Formats, Fragment, FragmentBlock, Indent, Kind, Span, TextOffset,
};
use proptest::prelude::*;

fn fragment_block(kind: Kind, depth: u8, text: &str, spans: Vec<Span>) -> FragmentBlock {
    FragmentBlock::new(
        kind,
        Indent::new(depth).expect("an indent"),
        text.to_owned(),
        spans,
    )
    .expect("a fragment block")
}

fn span(text: &str, start: usize, end: usize, formats: Formats) -> Span {
    Span {
        start: TextOffset::new(text, start).expect("a boundary"),
        end: TextOffset::new(text, end).expect("a boundary"),
        formats,
    }
}

fn two_blocks() -> Fragment {
    Fragment::new(vec![
        fragment_block(
            Kind::LargeHeading,
            0,
            "Plan",
            vec![span("Plan", 0, 2, Formats::BOLD)],
        ),
        fragment_block(Kind::Checkbox { checked: true }, 1, "é", Vec::new()),
    ])
    .expect("a fragment")
}

const TWO_BLOCKS_BYTES: [u8; 40] = [
    1, 2, 0, 0, 0, 1, 0, 4, 0, 0, 0, b'P', b'l', b'a', b'n', 1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 1,
    6, 1, 2, 0, 0, 0, 0xc3, 0xa9, 0, 0, 0, 0,
];

#[test]
fn the_app_s_own_clipboard_format_is_named_for_the_app() {
    assert_eq!(FRAGMENT_FORMAT, "com.maoniva.notebook.fragment");
}

#[test]
fn a_fragment_becomes_a_version_its_blocks_and_their_spans_in_bytes() {
    assert_eq!(fragment_bytes(&two_blocks()), TWO_BLOCKS_BYTES);
    assert_eq!(fragment_from_bytes(&TWO_BLOCKS_BYTES), Ok(two_blocks()));
}

#[test]
fn bytes_that_hold_no_fragment_are_refused() {
    let with = |place: usize, byte: u8| {
        let mut bytes = TWO_BLOCKS_BYTES.to_vec();
        bytes[place] = byte;
        fragment_from_bytes(&bytes)
    };
    let mut longer = TWO_BLOCKS_BYTES.to_vec();
    longer.push(0);

    assert_eq!(fragment_from_bytes(&[]), Err(FragmentBytesError::EndsEarly));
    assert_eq!(with(0, 2), Err(FragmentBytesError::UnknownVersion(2)));
    assert_eq!(
        fragment_from_bytes(&[1, 0, 0, 0, 0]),
        Err(FragmentBytesError::NoBlocks)
    );
    assert_eq!(
        fragment_from_bytes(&TWO_BLOCKS_BYTES[..39]),
        Err(FragmentBytesError::EndsEarly)
    );
    assert_eq!(
        fragment_from_bytes(&longer),
        Err(FragmentBytesError::BytesAfterTheEnd)
    );
    assert_eq!(with(5, 8), Err(FragmentBytesError::UnknownKind(8)));
    assert_eq!(with(6, 9), Err(FragmentBytesError::IndentOutOfRange(9)));
    assert_eq!(
        with(13, b'\n'),
        Err(FragmentBytesError::Block(BlockError::TextHoldsLineBreak))
    );
    assert_eq!(with(34, 0xff), Err(FragmentBytesError::TextNotUtf8));
    assert_eq!(with(27, 255), Err(FragmentBytesError::UnknownFormats(255)));
    assert_eq!(with(23, 9), Err(FragmentBytesError::OffTheText));
    assert_eq!(
        with(19, 3),
        Err(FragmentBytesError::Block(BlockError::SpanIsEmpty))
    );
}

#[test]
fn a_dash_is_a_kind_of_its_own_in_bytes_and_every_other_kind_keeps_its_byte() {
    let bytes_of = |kind| {
        fragment_bytes(
            &Fragment::new(vec![fragment_block(kind, 0, "a", Vec::new())]).expect("a fragment"),
        )
    };
    let with_kind_byte = |byte| vec![1, 1, 0, 0, 0, byte, 0, 1, 0, 0, 0, b'a', 0, 0, 0, 0];
    assert_eq!(bytes_of(Kind::Dash), with_kind_byte(7));
    for (kind, byte) in [
        (Kind::Body, 0),
        (Kind::LargeHeading, 1),
        (Kind::SmallHeading, 2),
        (Kind::Bullet, 3),
        (Kind::Numbered, 4),
        (Kind::Checkbox { checked: false }, 5),
        (Kind::Checkbox { checked: true }, 6),
    ] {
        assert_eq!(bytes_of(kind), with_kind_byte(byte));
    }
}

#[test]
fn a_fragment_s_plain_text_is_a_line_for_each_block_with_its_indent_and_head() {
    assert_eq!(fragment_plain_text(&two_blocks()), "Plan\n\t[x] é");
}

const KINDS: [Kind; 8] = [
    Kind::Body,
    Kind::LargeHeading,
    Kind::SmallHeading,
    Kind::Bullet,
    Kind::Dash,
    Kind::Numbered,
    Kind::Checkbox { checked: false },
    Kind::Checkbox { checked: true },
];

const CHARACTERS: [&str; 5] = ["a", " ", "é", "😀", "\t"];

const FORMATS: [Formats; 5] = [
    Formats::NONE,
    Formats::BOLD,
    Formats::ITALIC,
    Formats::HIGHLIGHT,
    Formats::UNDERLINE.with(Formats::STRIKETHROUGH),
];

fn generated_fragment_block(
    kind: usize,
    depth: u8,
    characters: &[(usize, usize)],
) -> FragmentBlock {
    let text: String = characters
        .iter()
        .map(|(character, _)| CHARACTERS[*character])
        .collect();
    let mut spans: Vec<Span> = Vec::new();
    let mut place = 0;
    for (character, formats) in characters {
        let end = place + CHARACTERS[*character].len();
        let formats = FORMATS[*formats];
        match spans.last_mut() {
            Some(last) if last.end.get() == place && last.formats == formats => {
                last.end = TextOffset::new(&text, end).expect("a boundary");
            }
            _ if formats.is_none() => {}
            _ => spans.push(span(&text, place, end, formats)),
        }
        place = end;
    }
    fragment_block(KINDS[kind], depth, &text, spans)
}

proptest! {
    #[test]
    fn any_fragment_turned_into_bytes_and_back_is_the_same_fragment(
        generated in prop::collection::vec(
            (
                0..KINDS.len(),
                0..=Indent::DEEPEST,
                prop::collection::vec((0..CHARACTERS.len(), 0..FORMATS.len()), 0..8),
            ),
            1..6,
        )
    ) {
        let fragment = Fragment::new(
            generated
                .iter()
                .map(|(kind, depth, characters)| generated_fragment_block(*kind, *depth, characters))
                .collect(),
        )
        .expect("at least one block");

        prop_assert_eq!(fragment_from_bytes(&fragment_bytes(&fragment)), Ok(fragment));
    }
}
