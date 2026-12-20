use notebook_model::{Block, Fragment, FragmentBlock, Indent, Kind, ListNumbering, Selection};

use crate::edit::{LoadedRun, Refusal};
use crate::fragments::{lift_fragment, selection_in_order};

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

/// The plain text written beside the fragment `selection` covers in the loaded blocks of `run`, for other apps.
///
/// Part of one block is its text alone, so copying part of a block gives just that text. More blocks are one line for
/// each block, with a line break between each two: a tab for each step of the block's indent, then for a list item its
/// head, `• ` for a bullet, `- ` for a dash, its number and `. ` for a numbered item, and `[ ] ` or `[x] ` for a
/// checkbox list item, unchecked or checked, then its text. Headings and body text have no head, and formats are not
/// written.
///
/// A numbered item's number is the one drawn beside it, counted on from `numbering_before_run`, the list numbering in
/// force before the first block of `run`.
///
/// # Errors
///
/// Returns what [`lift_fragment`] does for the same selection.
pub fn selection_plain_text(
    run: LoadedRun<'_>,
    selection: Selection,
    mut numbering_before_run: ListNumbering,
) -> Result<String, Refusal> {
    let fragment = lift_fragment(run, selection)?;
    if let [block] = fragment.blocks() {
        return Ok(block.text().to_owned());
    }
    let (start, _) = selection_in_order(run, selection)?;
    let list_numbers = run
        .blocks
        .iter()
        .map(|note_block| {
            let list_number = numbering_before_run.number(note_block.note, &note_block.block);
            (note_block.block.id(), list_number)
        })
        .skip_while(|(block, _)| *block != start.block)
        .map(|(_, list_number)| list_number);
    Ok(fragment
        .blocks()
        .iter()
        .zip(list_numbers)
        .map(|(block, list_number)| plain_text_line(block, list_number))
        .collect::<Vec<_>>()
        .join("\n"))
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
        .find(|(headed, _)| *headed == kind)
        .map_or("", |(_, head)| *head)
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
