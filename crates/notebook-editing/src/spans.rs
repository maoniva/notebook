use notebook_model::{Formats, Span, TextOffset};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stretch {
    start: usize,
    end: usize,
    formats: Formats,
}

pub struct Replacement {
    pub start: usize,
    pub end: usize,
    pub inserted_len: usize,
    pub formats: Formats,
}

pub fn spans_after_replacing(spans: &[Span], replacement: &Replacement, text: &str) -> Vec<Span> {
    let Replacement {
        start,
        end,
        inserted_len,
        formats,
    } = *replacement;
    let inserted_end = start + inserted_len;
    let mut stretches = Vec::new();
    for stretch in spans.iter().map(stretch_of) {
        stretches.push(Stretch {
            end: stretch.end.min(start),
            ..stretch
        });
        stretches.push(Stretch {
            start: stretch.start.max(end) - end + inserted_end,
            end: stretch.end.max(end) - end + inserted_end,
            ..stretch
        });
    }
    stretches.push(Stretch {
        start,
        end: inserted_end,
        formats,
    });
    canonical(stretches, text)
}

pub fn spans_before(spans: &[Span], at: usize, text: &str) -> Vec<Span> {
    let stretches = spans
        .iter()
        .map(stretch_of)
        .map(|stretch| Stretch {
            end: stretch.end.min(at),
            ..stretch
        })
        .collect();
    canonical(stretches, text)
}

pub fn spans_after(spans: &[Span], at: usize, text: &str) -> Vec<Span> {
    let stretches = spans
        .iter()
        .map(stretch_of)
        .map(|stretch| Stretch {
            start: stretch.start.max(at) - at,
            end: stretch.end.max(at) - at,
            ..stretch
        })
        .collect();
    canonical(stretches, text)
}

pub fn spans_joined(first: &[Span], first_len: usize, second: &[Span], text: &str) -> Vec<Span> {
    let stretches = first
        .iter()
        .map(stretch_of)
        .chain(second.iter().map(stretch_of).map(|stretch| Stretch {
            start: stretch.start + first_len,
            end: stretch.end + first_len,
            ..stretch
        }))
        .collect();
    canonical(stretches, text)
}

const fn stretch_of(span: &Span) -> Stretch {
    Stretch {
        start: span.start.get(),
        end: span.end.get(),
        formats: span.formats,
    }
}

fn canonical(mut stretches: Vec<Stretch>, text: &str) -> Vec<Span> {
    stretches.retain(|stretch| stretch.start < stretch.end && !stretch.formats.is_none());
    stretches.sort_by_key(|stretch| stretch.start);
    let mut joined: Vec<Stretch> = Vec::with_capacity(stretches.len());
    for stretch in stretches {
        let joins_last = joined.last().is_some_and(|last| {
            let touching = last.end == stretch.start;
            touching && last.formats == stretch.formats
        });
        match joined.last_mut() {
            Some(last) if joins_last => last.end = stretch.end,
            _ => joined.push(stretch),
        }
    }
    joined
        .into_iter()
        .map(|stretch| Span {
            start: offset_in(text, stretch.start),
            end: offset_in(text, stretch.end),
            formats: stretch.formats,
        })
        .collect()
}

fn offset_in(text: &str, byte: usize) -> TextOffset {
    TextOffset::new(text, byte).expect("a span edited on character boundaries stays on them")
}

pub struct FormatChange {
    pub start: usize,
    pub end: usize,
    pub format: Formats,
    pub on: bool,
}

pub fn spans_with_format(spans: &[Span], change: &FormatChange, text: &str) -> Vec<Span> {
    let mut whole_text = Vec::with_capacity(spans.len() * 2 + 1);
    let mut covered = 0;
    for stretch in spans.iter().map(stretch_of) {
        whole_text.push(Stretch {
            start: covered,
            end: stretch.start,
            formats: Formats::NONE,
        });
        whole_text.push(stretch);
        covered = stretch.end;
    }
    whole_text.push(Stretch {
        start: covered,
        end: text.len(),
        formats: Formats::NONE,
    });
    let changed = |formats: Formats| {
        if change.on {
            formats.with(change.format)
        } else {
            formats.without(change.format)
        }
    };
    let stretches = whole_text
        .into_iter()
        .flat_map(|stretch| {
            [
                Stretch {
                    end: stretch.end.min(change.start),
                    ..stretch
                },
                Stretch {
                    start: stretch.start.max(change.start),
                    end: stretch.end.min(change.end),
                    formats: changed(stretch.formats),
                },
                Stretch {
                    start: stretch.start.max(change.end),
                    ..stretch
                },
            ]
        })
        .collect();
    canonical(stretches, text)
}
