use notebook_model::{Block, Formats, Fragment, FragmentBlock, Indent, Kind, Span, TextOffset};

const TAB: char = '\t';

const UNNUMBERED_HEADS_WRITTEN: [(Kind, &str); 4] = [
    (Kind::Bullet, "• "),
    (Kind::Dash, "- "),
    (Kind::Checkbox { checked: false }, "[ ] "),
    (Kind::Checkbox { checked: true }, "[x] "),
];

const LIST_HEADS_READ: [(&str, Kind); 5] = [
    ("- ", Kind::Dash),
    ("• ", Kind::Bullet),
    ("* ", Kind::Bullet),
    ("[ ] ", Kind::Checkbox { checked: false }),
    ("[x] ", Kind::Checkbox { checked: true }),
];

const LIST_MARKERS_TYPED: [(&str, Kind); 6] = [
    ("- ", Kind::Dash),
    ("• ", Kind::Bullet),
    ("* ", Kind::Bullet),
    ("1. ", Kind::Numbered),
    ("[ ] ", Kind::Checkbox { checked: false }),
    ("[x] ", Kind::Checkbox { checked: true }),
];

/// The kind of list item that `typed`, a list marker and the space after it typed at a block's start, asks for.
///
/// `- ` asks for a dash, `• ` and `* ` for a bullet, `1. ` for a numbered item, and `[ ] ` and `[x] ` for a checkbox
/// list item, unchecked or checked. It is `None` for any other text, such as another number.
#[must_use]
pub fn kind_of_typed_list_marker(typed: &str) -> Option<Kind> {
    LIST_MARKERS_TYPED
        .iter()
        .find_map(|(marker, kind)| (*marker == typed).then_some(*kind))
}

pub fn plain_text_of(
    fragment: &Fragment,
    list_numbers: impl Iterator<Item = Option<u32>>,
) -> String {
    match fragment.blocks() {
        [block] => block.text().to_owned(),
        blocks => blocks
            .iter()
            .zip(list_numbers)
            .map(|(block, list_number)| plain_text_line(block, list_number))
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn plain_text_line(block: &FragmentBlock, list_number: Option<u32>) -> String {
    let tabs = TAB.to_string().repeat(usize::from(block.indent().get()));
    let head = list_number.map_or_else(
        || unnumbered_head(block.kind()).to_owned(),
        |list_number| format!("{list_number}. "),
    );
    format!("{tabs}{head}{}", block.text())
}

fn unnumbered_head(kind: Kind) -> &'static str {
    UNNUMBERED_HEADS_WRITTEN
        .iter()
        .find(|(written_kind, _)| *written_kind == kind)
        .map_or("", |(_, head)| *head)
}

/// The fragment that plain text from another app pastes as, or `None` for empty text.
///
/// Text of one line is one body block holding the line as it is. Text of more lines, split at `\r\n` and at each of
/// [`Block::LINE_BREAKS`], is one block for each line, a line break at the end making an empty block after the last
/// line. Each tab at a line's start is a step of the block's indent, up to the deepest, and a head after the tabs makes
/// the block a list item and is not kept in its text: `- ` a dash, `* ` or `• ` a bullet, a number and `. ` a numbered
/// item, and `[ ] ` or `[x] ` a checkbox list item, unchecked or checked. A line with no head is body text. NUL
/// characters are dropped, and nothing is formatted.
#[must_use]
pub fn fragment_from_plain_text(text: &str) -> Option<Fragment> {
    let text = pasted_text(text)?;
    let lines: Vec<&str> = text.split(Block::LINE_BREAKS).collect();
    let blocks = if let [line] = lines.as_slice() {
        vec![block_of(Kind::Body, 0, line)]
    } else {
        lines.iter().map(|line| line_block(line)).collect()
    };
    Fragment::new(blocks).ok()
}

/// The fragment plain text pastes as where it matches the text around it, or `None` for empty text.
///
/// Each line, split as [`fragment_from_plain_text`] splits them, is one body block holding the line as it is, with
/// `formats` over all of it, so that no line starts a list. NUL characters are dropped.
#[must_use]
pub fn fragment_of_lines_in_formats(text: &str, formats: Formats) -> Option<Fragment> {
    let blocks = pasted_text(text)?
        .split(Block::LINE_BREAKS)
        .map(|line| body_block_in_formats(line, formats))
        .collect();
    Fragment::new(blocks).ok()
}

fn pasted_text(text: &str) -> Option<String> {
    let text = text.replace('\0', "").replace("\r\n", "\n");
    (!text.is_empty()).then_some(text)
}

fn body_block_in_formats(line: &str, formats: Formats) -> FragmentBlock {
    let spans = if line.is_empty() || formats.is_none() {
        Vec::new()
    } else {
        vec![Span {
            start: TextOffset::START,
            end: TextOffset::end_of(line),
            formats,
        }]
    };
    let indent = Indent::new(0).expect("0 is an indent");
    FragmentBlock::new(Kind::Body, indent, line.to_owned(), spans).expect(
        "a line holds no NUL character or line break, and one span over all of it is canonical",
    )
}

fn line_block(line: &str) -> FragmentBlock {
    let after_tabs = line.trim_start_matches(TAB);
    let tabs = line.len() - after_tabs.len();
    let (kind, rest) = list_head(after_tabs).unwrap_or((Kind::Body, after_tabs));
    block_of(kind, tabs, rest)
}

fn list_head(line: &str) -> Option<(Kind, &str)> {
    let marked = LIST_HEADS_READ
        .iter()
        .find_map(|(head, kind)| line.strip_prefix(head).map(|rest| (*kind, rest)));
    marked.or_else(|| {
        let after_digits = line.trim_start_matches(|character: char| character.is_ascii_digit());
        let numbered = after_digits.len() < line.len();
        after_digits
            .strip_prefix(". ")
            .filter(|_| numbered)
            .map(|rest| (Kind::Numbered, rest))
    })
}

fn block_of(kind: Kind, tabs: usize, text: &str) -> FragmentBlock {
    let depth = u8::try_from(tabs).map_or(Indent::DEEPEST, |depth| depth.min(Indent::DEEPEST));
    let indent = Indent::new(depth).expect("an indent no deeper than the deepest is an indent");
    FragmentBlock::new(kind, indent, text.to_owned(), Vec::new())
        .expect("a line holds no NUL character or line break, and has no spans")
}
