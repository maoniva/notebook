use notebook_model::Formats;

/// Text written as Markdown with the formats in it, each format's marks lying inside those opened before it.
///
/// A format is written with its marks where a Markdown reader reads them, by the rules of `CommonMark` for emphasis,
/// which readers of `~~` and `==` follow too, and with its tag elsewhere. Those rules read marks by the characters on
/// their two sides. One that is neither a letter, a digit, whitespace nor ASCII punctuation, such as an emoji, is
/// punctuation to some readers only, so marks beside it are kept only where both kinds of reader read them.
#[derive(Default)]
pub struct MarkedText {
    pieces: Vec<Piece>,
    opened_formats: Vec<MarkdownFormat>,
    open: Vec<usize>,
    stars_opened_inside_another: Vec<(usize, usize)>,
}

enum Piece {
    Text(String),
    Opening(usize),
    Closing(usize),
}

/// How Markdown writes a format: with `marks`, when it has any, or else with the tag named `tag`.
#[derive(Clone, Copy)]
pub struct MarkdownFormat {
    pub format: Formats,
    marks: Option<&'static str>,
    tag: &'static str,
}

impl MarkdownFormat {
    const fn new(format: Formats, marks: Option<&'static str>, tag: &'static str) -> Self {
        Self { format, marks, tag }
    }

    fn mark(self) -> Option<char> {
        self.marks.and_then(|marks| marks.chars().next())
    }
}

pub const FORMATS_OUTERMOST_FIRST: [MarkdownFormat; 5] = [
    MarkdownFormat::new(Formats::UNDERLINE, None, "u"),
    MarkdownFormat::new(Formats::HIGHLIGHT, Some("=="), "mark"),
    MarkdownFormat::new(Formats::STRIKETHROUGH, Some("~~"), "s"),
    MarkdownFormat::new(Formats::BOLD, Some("**"), "b"),
    MarkdownFormat::new(Formats::ITALIC, Some("*"), "i"),
];

impl MarkedText {
    /// Adds the text that `write` writes.
    pub fn write(&mut self, write: impl FnOnce(&mut String)) {
        if !matches!(self.pieces.last(), Some(Piece::Text(_))) {
            self.pieces.push(Piece::Text(String::new()));
        }
        if let Some(Piece::Text(text)) = self.pieces.last_mut() {
            write(text);
        }
        if matches!(self.pieces.last(), Some(Piece::Text(text)) if text.is_empty()) {
            self.pieces.pop();
        }
    }

    pub fn has_open(&self, format: Formats) -> bool {
        self.open
            .iter()
            .any(|opened| self.opened_formats[*opened].format == format)
    }

    /// Opens `format` inside every format that is open.
    pub fn open(&mut self, format: MarkdownFormat) {
        let opened = self.opened_formats.len();
        if format.mark() == Some('*') {
            let around = self
                .open
                .iter()
                .filter(|open| self.opened_formats[**open].mark() == Some('*'));
            self.stars_opened_inside_another
                .extend(around.map(|around| (*around, opened)));
        }
        self.opened_formats.push(format);
        self.open.push(opened);
        self.pieces.push(Piece::Opening(opened));
    }

    /// Closes every open format that `formats` lacks, and those opened inside one of them.
    pub fn close_all_but(&mut self, formats: Formats) {
        let kept = self
            .open
            .iter()
            .position(|opened| !formats.contains(self.opened_formats[*opened].format))
            .unwrap_or(self.open.len());
        let closed = self.open.split_off(kept);
        self.pieces
            .extend(closed.into_iter().rev().map(Piece::Closing));
    }

    pub fn into_markdown(mut self) -> String {
        loop {
            let unread = self.opened_with_marks_unread();
            if unread.is_empty() {
                break;
            }
            for opened in unread {
                self.opened_formats[opened].marks = None;
            }
        }
        (0..self.pieces.len())
            .map(|place| self.written(place))
            .collect()
    }

    fn opened_with_marks_unread(&self) -> Vec<usize> {
        let mut nested_with_another = vec![false; self.opened_formats.len()];
        for (around, inside) in &self.stars_opened_inside_another {
            if self.opened_formats[*around].mark() == self.opened_formats[*inside].mark() {
                nested_with_another[*around] = true;
                nested_with_another[*inside] = true;
            }
        }
        let mut unread = Vec::new();
        let mut run_start = 0;
        while run_start < self.pieces.len() {
            let Some(mark) = self.mark_at(run_start) else {
                run_start += 1;
                continue;
            };
            let run_len = (run_start..self.pieces.len())
                .take_while(|place| self.mark_at(*place) == Some(mark))
                .count();
            let run = run_start..run_start + run_len;
            unread.extend(self.unread_in_run(run.clone(), &nested_with_another));
            run_start = run.end;
        }
        unread
    }

    fn unread_in_run(
        &self,
        run: std::ops::Range<usize>,
        nested_with_another: &[bool],
    ) -> Vec<usize> {
        let before = run
            .start
            .checked_sub(1)
            .and_then(|place| self.written(place).chars().next_back());
        let after = (run.end < self.pieces.len())
            .then(|| self.written(run.end).chars().next())
            .flatten();
        let (mut opening, mut closing) = (Vec::new(), Vec::new());
        for piece in &self.pieces[run] {
            match piece {
                Piece::Opening(opened) => opening.push(*opened),
                Piece::Closing(opened) => closing.push(*opened),
                Piece::Text(_) => {}
            }
        }
        let (in_run, reading) = match (opening.is_empty(), closing.is_empty()) {
            (false, false) => return opening,
            (false, true) => (opening, MarksReading::between(before, after)),
            (true, _) => (closing, MarksReading::between(after, before)),
        };
        in_run
            .into_iter()
            .filter(|opened| match reading {
                MarksReading::OnlyAsMeant => false,
                MarksReading::OpeningOrClosing => nested_with_another[*opened],
                MarksReading::PlainText => true,
            })
            .collect()
    }

    fn mark_at(&self, place: usize) -> Option<char> {
        match self.pieces[place] {
            Piece::Text(_) => None,
            Piece::Opening(opened) | Piece::Closing(opened) => self.opened_formats[opened].mark(),
        }
    }

    fn written(&self, place: usize) -> String {
        let (opened, slash) = match &self.pieces[place] {
            Piece::Text(text) => return text.clone(),
            Piece::Opening(opened) => (*opened, ""),
            Piece::Closing(opened) => (*opened, "/"),
        };
        let MarkdownFormat { marks, tag, .. } = self.opened_formats[opened];
        marks.map_or_else(|| format!("<{slash}{tag}>"), ToOwned::to_owned)
    }
}

#[derive(Clone, Copy)]
enum MarksReading {
    OnlyAsMeant,
    OpeningOrClosing,
    PlainText,
}

impl MarksReading {
    fn between(outside: Option<char>, inside: Option<char>) -> Self {
        let inside_a_word = inside.is_some_and(char::is_alphanumeric);
        match outside {
            None => Self::OnlyAsMeant,
            Some(outside) if outside.is_whitespace() => Self::OnlyAsMeant,
            Some(outside) if outside.is_ascii_punctuation() => {
                if inside_a_word {
                    Self::OnlyAsMeant
                } else {
                    Self::OpeningOrClosing
                }
            }
            Some(_) if inside_a_word => Self::OpeningOrClosing,
            Some(_) => Self::PlainText,
        }
    }
}
