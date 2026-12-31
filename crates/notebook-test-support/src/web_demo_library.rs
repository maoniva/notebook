use std::path::Path;

use notebook_model::{Block, BlockId, BlockParts, Formats, Id, Indent, Kind, NoteId, NotebookId, Span, TextOffset, Time};
use notebook_store::{NoteBlock, NoteToPut, NotebookToPut, Save};

use crate::content::evenly_spread_order_key;
use crate::make_library_file;
use crate::random::SeededNumbers;

/// PROTOTYPE: writes the web demo's made-up library from its text.
///
/// # Panics
///
/// When a line does not read.
pub fn make_web_demo_library(text: &str, path: &Path) {
    let mut numbers = SeededNumbers::new(31);
    let mut save = Save::default();
    let mut notes: Vec<(NoteId, Time, Vec<&str>)> = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        if let Some(name) = line.strip_prefix("@notebook ") {
            let created = millis("2026-10-01 08:00");
            save.notebooks.push(NotebookToPut { id: NotebookId::new(Id::new(created, numbers.bytes())), name: name.to_owned(), created });
        } else if let Some(date) = line.strip_prefix("@note ") {
            let created = millis(date);
            let id = NoteId::new(Id::new(created, numbers.bytes()));
            let notebook = save.notebooks.last().expect("a notebook first").id;
            save.notes.push(NoteToPut { id, notebook, created, modified: created, written: None, deleted: None });
            notes.push((id, created, Vec::new()));
        } else {
            notes.last_mut().expect("a note first").2.push(line);
        }
    }
    for (note, created, lines) in notes {
        let count = u32::try_from(lines.len()).expect("few lines");
        for (index, line) in (0_u32..).zip(lines) {
            let indent = (line.len() - line.trim_start().len()) / 2;
            let (kind, rest) = kind_of(line.trim_start());
            let (text, spans) = formatted(rest);
            let spans = spans.into_iter().map(|(start, end, formats)| Span {
                start: TextOffset::new(&text, start).expect("on a character"),
                end: TextOffset::new(&text, end).expect("on a character"),
                formats,
            }).collect();
            let block = Block::new(BlockParts {
                id: BlockId::new(Id::new(Time::from_unix_millis(created.unix_millis() + i64::from(index)), numbers.bytes())),
                order_key: evenly_spread_order_key(index, count),
                kind,
                indent: Indent::new(u8::try_from(indent).expect("a small indent")).expect("a small indent"),
                text: text.clone(),
                spans,
            }).expect("a block");
            save.blocks.push(NoteBlock { note, block });
        }
    }
    make_library_file(save, path).expect("the library is written");
}

fn kind_of(line: &str) -> (Kind, &str) {
    for (start, kind) in [
        ("## ", Kind::SmallHeading), ("# ", Kind::LargeHeading), ("- ", Kind::Bullet), ("– ", Kind::Dash),
        ("[x] ", Kind::Checkbox { checked: true }), ("[ ] ", Kind::Checkbox { checked: false }),
    ] {
        if let Some(rest) = line.strip_prefix(start) {
            return (kind, rest);
        }
    }
    match line.split_once(". ") {
        Some((number, rest)) if number.parse::<u32>().is_ok() => (Kind::Numbered, rest),
        _ => (Kind::Body, line),
    }
}

fn formatted(mut line: &str) -> (String, Vec<(usize, usize, Formats)>) {
    let mut text = String::new();
    let mut spans = Vec::new();
    while !line.is_empty() {
        let marked = [("**", Formats::BOLD), ("__", Formats::UNDERLINE), ("~~", Formats::STRIKETHROUGH), ("==", Formats::HIGHLIGHT), ("*", Formats::ITALIC)]
            .into_iter()
            .find_map(|(mark, formats)| {
                let inside = line.strip_prefix(mark)?;
                let (inside, rest) = inside.split_once(mark)?;
                Some((inside, rest, formats))
            });
        if let Some((inside, rest, formats)) = marked {
            let start = text.len();
            text.push_str(inside);
            spans.push((start, text.len(), formats));
            line = rest;
        } else {
            let character = line.chars().next().expect("not empty");
            text.push(character);
            line = &line[character.len_utf8()..];
        }
    }
    (text, spans)
}

const HOURS_BEHIND_UTC: i64 = 5;

fn millis(date: &str) -> Time {
    let numbers: Vec<i64> = date.split(['-', ' ', ':']).map(|part| part.parse().expect("a number")).collect();
    let [year, month, day, hour, minute] = numbers[..] else { panic!("{date} is no date") };
    let days_before_month = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][usize::try_from(month - 1).expect("a month")];
    let years = year - 1970;
    let days = years * 365 + (years + 1) / 4 + days_before_month + day - 1;
    Time::from_unix_millis(((days * 24 + hour + HOURS_BEHIND_UTC) * 60 + minute) * 60_000)
}
