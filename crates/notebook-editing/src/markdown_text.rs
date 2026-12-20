use std::cmp::Reverse;

use notebook_model::{Formats, FragmentBlock};

use crate::markdown_escapes::MarkdownEscapes;
use crate::markdown_marks::{FORMATS_OUTERMOST_FIRST, MarkdownFormat, MarkedText};
use crate::written_text::WrittenText;

/// The text of `block` and its formats as Markdown, without what its kind starts with.
pub fn markdown_text(block: &FragmentBlock) -> String {
    let written = WrittenText::of(block);
    let escapes = MarkdownEscapes::new(&written);
    let stretches = unspaced_stretches_of(&written);
    let mut marked = MarkedText::default();
    let mut written_to = 0;
    for (stretch, last_stretches) in stretches.iter().zip(last_stretches_reached(&stretches)) {
        marked.close_all_but(stretch.kept_from_before);
        marked.write(|markdown| escapes.write(written_to, stretch.start, markdown));
        let mut opening: Vec<(MarkdownFormat, usize)> = FORMATS_OUTERMOST_FIRST
            .into_iter()
            .zip(last_stretches)
            .filter(|(format, _)| {
                stretch.formats.contains(format.format) && !marked.has_open(format.format)
            })
            .collect();
        opening.sort_by_key(|(_, last_stretch)| Reverse(*last_stretch));
        for (format, _) in opening {
            marked.open(format);
        }
        marked.write(|markdown| escapes.write(stretch.start, stretch.end, markdown));
        written_to = stretch.end;
    }
    marked.close_all_but(Formats::NONE);
    marked.into_markdown()
}

struct UnspacedStretch {
    start: usize,
    end: usize,
    formats: Formats,
    kept_from_before: Formats,
}

fn unspaced_stretches_of(written: &WrittenText<'_>) -> Vec<UnspacedStretch> {
    let mut stretches: Vec<UnspacedStretch> = Vec::new();
    let mut formats_of_space: Option<Formats> = None;
    for (start, character) in written.text().char_indices() {
        let formats = written.formats_at(start);
        if character.is_whitespace() {
            formats_of_space =
                Some(formats_of_space.map_or(formats, |of_space| of_space.shared_with(formats)));
            continue;
        }
        let end = start + character.len_utf8();
        let of_space = formats_of_space.take();
        match stretches.last_mut() {
            Some(stretch) if of_space.is_none() && stretch.formats == formats => stretch.end = end,
            last => {
                let kept_from_before = last.map_or(Formats::NONE, |stretch| {
                    let shared = stretch.formats.shared_with(formats);
                    of_space.map_or(shared, |of_space| shared.shared_with(of_space))
                });
                stretches.push(UnspacedStretch {
                    start,
                    end,
                    formats,
                    kept_from_before,
                });
            }
        }
    }
    stretches
}

fn last_stretches_reached(
    stretches: &[UnspacedStretch],
) -> Vec<[usize; FORMATS_OUTERMOST_FIRST.len()]> {
    let mut last_stretches = vec![[0; FORMATS_OUTERMOST_FIRST.len()]; stretches.len()];
    let mut kept_from_before = Formats::NONE;
    for (place, stretch) in stretches.iter().enumerate().rev() {
        for (number, format) in FORMATS_OUTERMOST_FIRST.into_iter().enumerate() {
            last_stretches[place][number] = if kept_from_before.contains(format.format) {
                last_stretches[place + 1][number]
            } else {
                place
            };
        }
        kept_from_before = stretch.kept_from_before;
    }
    last_stretches
}
