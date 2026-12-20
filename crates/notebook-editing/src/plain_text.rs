use notebook_model::{Block, Fragment, FragmentBlock, Indent, Kind};

const TAB: char = '\t';

const LIST_HEADS_WRITTEN: [(Kind, &str); 5] = [
    (Kind::Bullet, "• "),
    (Kind::Dash, "- "),
    (Kind::Numbered, "1. "),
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
/// `- ` asks for a dash, `• ` and `* ` for a bullet, `1. ` for a numbered item, and `[ ] ` and `[x] ` for a checkbox list
/// item, unchecked or checked. It is `None` for any other text, such as another number.
#[must_use]
pub fn kind_of_typed_list_marker(typed: &str) -> Option<Kind> {
    LIST_MARKERS_TYPED
        .iter()
        .find_map(|(marker, kind)| (*marker == typed).then_some(*kind))
}

/// The plain text written beside a fragment for other apps.
///
/// A fragment of one block is its text alone, so copying part of a block gives just that text. A fragment of more
/// blocks is one line for each block, with a line break between each two: a tab for each step of the block's
/// indent, then for a list item its head, `• ` for a bullet, `- ` for a dash, `1. ` for a numbered item, and `[ ] ` or
/// `[x] ` for a checkbox list item, unchecked or checked, then its text. Headings and body text have no head, and
/// formats are not written.
#[must_use]
pub fn fragment_plain_text(fragment: &Fragment) -> String {
    match fragment.blocks() {
        [block] => block.text().to_owned(),
        blocks => blocks
            .iter()
            .map(plain_text_line)
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn plain_text_line(block: &FragmentBlock) -> String {
    let tabs = TAB.to_string().repeat(usize::from(block.indent().get()));
    let head = LIST_HEADS_WRITTEN
        .iter()
        .find(|(kind, _)| *kind == block.kind())
        .map_or("", |(_, head)| *head);
    format!("{tabs}{head}{}", block.text())
}

/// The fragment that plain text from another app pastes as, or `None` for empty text.
///
/// Text of one line is one body block holding the line as it is. Text of more lines, split at `\r\n` and at each
/// of [`Block::LINE_BREAKS`], is one block for each line, a line break at the end making an empty block after the last line. Each tab at
/// a line's start is a step of the block's indent, up to the deepest, and a head after the tabs makes the block a
/// list item and is not kept in its text: `- ` a dash, `* ` or `• ` a bullet, a number and `. ` a numbered item, and
/// `[ ] ` or `[x] ` a checkbox list item, unchecked or checked. A line with no head is body text. NUL characters are dropped,
/// and nothing is formatted.
#[must_use]
pub fn fragment_from_plain_text(text: &str) -> Option<Fragment> {
    let text = text.replace('\0', "");
    if text.is_empty() {
        return None;
    }
    let text = text.replace("\r\n", "\n");
    let lines: Vec<&str> = text.split(Block::LINE_BREAKS).collect();
    let blocks = if let [line] = lines.as_slice() {
        vec![block_of(Kind::Body, 0, line)]
    } else {
        lines.iter().map(|line| line_block(line)).collect()
    };
    Fragment::new(blocks).ok()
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
