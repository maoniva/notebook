use notebook_model::Formats;

/// Text written as Markdown with the formats in it, each format's marks lying inside those opened before it.
///
/// A format is written with its marks where a Markdown reader reads them, by the rules of `CommonMark` for emphasis,
/// which readers of `~~` and `==` follow too, and with its tag elsewhere.
#[derive(Default)]
pub struct MarkedText {
    pieces: Vec<Piece>,
    stretches: Vec<Stretch>,
    open: Vec<usize>,
    star_stretches_inside_another: Vec<(usize, usize)>,
}

enum Piece {
    Text(String),
    Opening(usize),
    Closing(usize),
}

#[derive(Clone, Copy)]
struct Stretch {
    format: Formats,
    notation: Notation,
}

#[derive(Clone, Copy)]
enum Notation {
    Marks(&'static str),
    Tag(&'static str),
}

impl Stretch {
    const fn new(format: Formats) -> Self {
        let notation = match format {
            Formats::BOLD => Notation::Marks("**"),
            Formats::ITALIC => Notation::Marks("*"),
            Formats::STRIKETHROUGH => Notation::Marks("~~"),
            Formats::HIGHLIGHT => Notation::Marks("=="),
            _ => Notation::Tag("u"),
        };
        Self { format, notation }
    }

    const fn with_tag(self) -> Self {
        let tag = match self.format {
            Formats::BOLD => "b",
            Formats::ITALIC => "i",
            Formats::STRIKETHROUGH => "s",
            Formats::HIGHLIGHT => "mark",
            _ => "u",
        };
        Self {
            notation: Notation::Tag(tag),
            ..self
        }
    }

    fn mark(self) -> Option<char> {
        match self.notation {
            Notation::Marks(marks) => marks.chars().next(),
            Notation::Tag(_) => None,
        }
    }
}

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
            .any(|stretch| self.stretches[*stretch].format == format)
    }

    /// Opens `format` inside every format that is open.
    pub fn open(&mut self, format: Formats) {
        let opened = self.stretches.len();
        let stretch = Stretch::new(format);
        if stretch.mark() == Some('*') {
            let around = self
                .open
                .iter()
                .filter(|open| self.stretches[**open].mark() == Some('*'));
            self.star_stretches_inside_another
                .extend(around.map(|around| (*around, opened)));
        }
        self.stretches.push(stretch);
        self.open.push(opened);
        self.pieces.push(Piece::Opening(opened));
    }

    /// Closes every open format that `formats` lacks, and those opened inside one of them.
    pub fn close_all_but(&mut self, formats: Formats) {
        let kept = self
            .open
            .iter()
            .position(|stretch| !formats.contains(self.stretches[*stretch].format))
            .unwrap_or(self.open.len());
        let closed = self.open.split_off(kept);
        self.pieces
            .extend(closed.into_iter().rev().map(Piece::Closing));
    }

    pub fn into_markdown(mut self) -> String {
        loop {
            let unread = self.stretches_with_marks_unread();
            if unread.is_empty() {
                break;
            }
            for stretch in unread {
                self.stretches[stretch] = self.stretches[stretch].with_tag();
            }
        }
        (0..self.pieces.len())
            .map(|place| self.written(place))
            .collect()
    }

    fn stretches_with_marks_unread(&self) -> Vec<usize> {
        let mut beside_another = vec![false; self.stretches.len()];
        for (around, inside) in &self.star_stretches_inside_another {
            if self.stretches[*around].mark() == self.stretches[*inside].mark() {
                beside_another[*around] = true;
                beside_another[*inside] = true;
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
            unread.extend(self.unread_in_run(run.clone(), &beside_another));
            run_start = run.end;
        }
        unread
    }

    fn unread_in_run(&self, run: std::ops::Range<usize>, beside_another: &[bool]) -> Vec<usize> {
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
                Piece::Opening(stretch) => opening.push(*stretch),
                Piece::Closing(stretch) => closing.push(*stretch),
                Piece::Text(_) => {}
            }
        }
        let (stretches, reading) = match (opening.is_empty(), closing.is_empty()) {
            (false, false) => return opening,
            (false, true) => (opening, MarksReading::between(before, after)),
            (true, _) => (closing, MarksReading::between(after, before)),
        };
        stretches
            .into_iter()
            .filter(|stretch| match reading {
                MarksReading::OneWay => false,
                MarksReading::EitherWay => beside_another[*stretch],
                MarksReading::AsText => true,
            })
            .collect()
    }

    fn mark_at(&self, place: usize) -> Option<char> {
        match self.pieces[place] {
            Piece::Text(_) => None,
            Piece::Opening(stretch) | Piece::Closing(stretch) => self.stretches[stretch].mark(),
        }
    }

    fn written(&self, place: usize) -> String {
        let notation = |stretch: &usize| self.stretches[*stretch].notation;
        match &self.pieces[place] {
            Piece::Text(text) => text.clone(),
            Piece::Opening(stretch) => match notation(stretch) {
                Notation::Marks(marks) => marks.to_owned(),
                Notation::Tag(tag) => format!("<{tag}>"),
            },
            Piece::Closing(stretch) => match notation(stretch) {
                Notation::Marks(marks) => marks.to_owned(),
                Notation::Tag(tag) => format!("</{tag}>"),
            },
        }
    }
}

/// How a Markdown reader reads a run of marks from the characters on its two sides.
#[derive(Clone, Copy)]
enum MarksReading {
    OneWay,
    EitherWay,
    AsText,
}

impl MarksReading {
    /// How marks read that lie between a character `outside` the format, or none at an end of the text, and one
    /// `inside` it. A character that is neither a letter, a digit, whitespace nor ASCII punctuation, such as an emoji,
    /// is punctuation to some readers only, and is read so that the marks stand for both.
    fn between(outside: Option<char>, inside: Option<char>) -> Self {
        let inside_a_word = inside.is_some_and(char::is_alphanumeric);
        match outside {
            None => Self::OneWay,
            Some(outside) if outside.is_whitespace() => Self::OneWay,
            Some(outside) if outside.is_ascii_punctuation() => {
                if inside_a_word {
                    Self::OneWay
                } else {
                    Self::EitherWay
                }
            }
            Some(_) if inside_a_word => Self::EitherWay,
            Some(_) => Self::AsText,
        }
    }
}
