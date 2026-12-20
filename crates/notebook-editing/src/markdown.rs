use notebook_model::{FragmentBlock, Indent, Kind, NoteId};

use crate::markdown_text::markdown_text;

const SECTION_BREAK: &str = "***";
const BETWEEN_NOTES: &str = "\n\n---\n\n";

/// A block to write as Markdown, with the note it was lifted from and its number when it is a numbered item.
#[derive(Clone, Copy)]
pub struct MarkdownBlock<'a> {
    pub note: NoteId,
    pub list_number: Option<u32>,
    pub block: &'a FragmentBlock,
}

pub fn markdown_of<'a>(blocks: impl Iterator<Item = MarkdownBlock<'a>>) -> String {
    let mut notes: Vec<(NoteId, NoteMarkdown)> = Vec::new();
    for markdown_block in blocks {
        match notes.last_mut() {
            Some((note, written)) if *note == markdown_block.note => written.push(markdown_block),
            _ => {
                let mut written = NoteMarkdown::default();
                written.push(markdown_block);
                notes.push((markdown_block.note, written));
            }
        }
    }
    notes
        .into_iter()
        .map(|(_, written)| written.markdown)
        .filter(|markdown| !markdown.is_empty())
        .collect::<Vec<_>>()
        .join(BETWEEN_NOTES)
}

struct ListItemAbove {
    indent: Indent,
    text_column: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LineAbove {
    ListItemWithText(Indent),
    EmptyListItem(Indent),
    NotAListItem,
}

#[derive(Default)]
struct NoteMarkdown {
    markdown: String,
    parents: Vec<ListItemAbove>,
    line_above: Option<LineAbove>,
}

impl NoteMarkdown {
    fn push(&mut self, markdown_block: MarkdownBlock<'_>) {
        let MarkdownBlock {
            list_number, block, ..
        } = markdown_block;
        let (kind, indent) = (block.kind(), block.indent());
        let text = if block.is_section_break() {
            SECTION_BREAK.to_owned()
        } else {
            markdown_text(block)
        };
        if kind == Kind::Body && text.is_empty() {
            return;
        }
        self.parents.retain(|parent| parent.indent < indent);
        let column = self.parents.last().map_or(0, |parent| parent.text_column);
        let mark = mark_of(kind, list_number);
        let line = match kind {
            Kind::Checkbox { checked: false } => format!("{mark}[ ] {text}"),
            Kind::Checkbox { checked: true } => format!("{mark}[x] {text}"),
            _ => format!("{mark}{text}"),
        };
        let is_empty_item = kind.is_list_item() && line.len() == mark.len();
        self.separate(kind, indent, is_empty_item);
        self.markdown.push_str(&" ".repeat(column));
        self.markdown.push_str(line.trim_end());
        self.line_above = Some(match (kind.is_list_item(), is_empty_item) {
            (true, true) => LineAbove::EmptyListItem(indent),
            (true, false) => LineAbove::ListItemWithText(indent),
            (false, _) => LineAbove::NotAListItem,
        });
        if kind.is_list_item() {
            self.parents.push(ListItemAbove {
                indent,
                text_column: column + mark.len(),
            });
        }
    }

    fn separate(&mut self, kind: Kind, indent: Indent, is_empty_item: bool) {
        let blank_line = match self.line_above {
            None => return,
            Some(LineAbove::NotAListItem) => true,
            Some(LineAbove::EmptyListItem(above)) => !kind.is_list_item() && above >= indent,
            Some(LineAbove::ListItemWithText(above)) => {
                !kind.is_list_item() || (is_empty_item && above < indent)
            }
        };
        self.markdown
            .push_str(if blank_line { "\n\n" } else { "\n" });
    }
}

fn mark_of(kind: Kind, list_number: Option<u32>) -> String {
    if let Some(list_number) = list_number {
        return format!("{list_number}. ");
    }
    match kind {
        Kind::LargeHeading => "# ",
        Kind::SmallHeading => "## ",
        Kind::Bullet | Kind::Dash | Kind::Checkbox { .. } => "- ",
        Kind::Body | Kind::Numbered => "",
    }
    .to_owned()
}
