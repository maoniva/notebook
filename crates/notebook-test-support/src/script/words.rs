use std::str::FromStr;

use geometry::Point;

use crate::script::sheet_steps::point_in_its_area;

/// One word of a script's line: a run of characters without spaces, or text in double quotes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub quoted: bool,
}

pub fn split_into_words(line: &str) -> Result<Vec<Word>, String> {
    let mut words = Vec::new();
    let mut characters = line.chars().peekable();
    while let Some(&character) = characters.peek() {
        if character.is_whitespace() {
            characters.next();
        } else if character == ',' {
            characters.next();
            words.push(Word {
                text: ",".to_owned(),
                quoted: false,
            });
        } else if character == '"' {
            characters.next();
            words.push(Word {
                text: quoted_text(&mut characters)?,
                quoted: true,
            });
        } else {
            let mut text = String::new();
            while let Some(character) =
                characters.next_if(|next| !next.is_whitespace() && *next != ',')
            {
                if character == '"' {
                    return Err(format!("a quote begins inside the word \"{text}\""));
                }
                text.push(character);
            }
            words.push(Word {
                text,
                quoted: false,
            });
        }
    }
    Ok(words)
}

fn quoted_text(characters: &mut impl Iterator<Item = char>) -> Result<String, String> {
    let mut text = String::new();
    loop {
        match characters.next() {
            None => return Err("the quoted text is not closed".to_owned()),
            Some('"') => return Ok(text),
            Some('\\') => match characters.next() {
                Some(escaped @ ('"' | '\\')) => text.push(escaped),
                Some('n') => text.push('\n'),
                Some('r') => text.push('\r'),
                Some('t') => text.push('\t'),
                _ => {
                    return Err(
                        "in quoted text, \\ comes only before \", \\, n for a line break, r for a carriage return or t for a tab"
                            .to_owned(),
                    );
                }
            },
            Some(character) => text.push(character),
        }
    }
}

/// The value of the phrase in `table` that the most leading words of `words` spell, and the words after it.
pub fn match_phrase<'w, T: Copy>(
    table: &[(&str, T)],
    words: &'w [Word],
) -> Option<(T, &'w [Word])> {
    table
        .iter()
        .filter_map(|&(phrase, value)| {
            let phrase_words: Vec<&str> = phrase.split(' ').collect();
            let spelled = words.len() >= phrase_words.len()
                && phrase_words
                    .iter()
                    .zip(words)
                    .all(|(phrase_word, word)| !word.quoted && word.text == *phrase_word);
            spelled.then_some((phrase_words.len(), value))
        })
        .max_by_key(|&(length, _)| length)
        .map(|(length, value)| (value, &words[length..]))
}

/// Reads the words of a step's values, one at a time, saying what was expected when one is missing or wrong.
#[derive(Debug)]
pub struct Values<'w> {
    words: &'w [Word],
}

impl<'w> Values<'w> {
    pub const fn new(words: &'w [Word]) -> Self {
        Self { words }
    }

    pub fn word(&mut self, what: &str) -> Result<&'w Word, String> {
        let (first, rest) = self
            .words
            .split_first()
            .ok_or_else(|| format!("expected {what}, but the line ends"))?;
        self.words = rest;
        Ok(first)
    }

    pub fn number<N: FromStr>(&mut self, what: &str) -> Result<N, String> {
        let word = self.word(what)?;
        word.text
            .parse()
            .ok()
            .filter(|_| !word.quoted)
            .ok_or_else(|| format!("expected {what}, but found \"{}\"", word.text))
    }

    pub fn one_of<T: Copy>(&mut self, what: &str, table: &[(&str, T)]) -> Result<T, String> {
        let (value, rest) = match_phrase(table, self.words).ok_or_else(|| {
            self.words.first().map_or_else(
                || format!("expected {what}, but the line ends"),
                |word| format!("expected {what}, but found \"{}\"", word.text),
            )
        })?;
        self.words = rest;
        Ok(value)
    }

    pub fn exactly(&mut self, word: &str) -> Result<(), String> {
        self.one_of(&format!("\"{word}\""), &[(word, ())])
    }

    /// What `read` reads, once for each part of a list divided by commas, or nothing for the word "none".
    pub fn list_or_none<T>(
        &mut self,
        read: impl FnMut(&mut Self) -> Result<T, String>,
    ) -> Result<Vec<T>, String> {
        if self.next_is("none") {
            self.exactly("none")?;
            return Ok(Vec::new());
        }
        self.list(read)
    }

    /// What `read` reads, once for each part of a list divided by commas.
    pub fn list<T>(
        &mut self,
        mut read: impl FnMut(&mut Self) -> Result<T, String>,
    ) -> Result<Vec<T>, String> {
        let mut list = Vec::new();
        loop {
            list.push(read(self)?);
            if !self.next_is(",") {
                return Ok(list);
            }
            self.exactly(",")?;
        }
    }

    pub const fn peek(&self) -> Option<&'w Word> {
        self.words.first()
    }

    pub fn next_is(&self, word: &str) -> bool {
        self.words
            .first()
            .is_some_and(|first| !first.quoted && first.text == word)
    }

    pub const fn rest_is_empty(&self) -> bool {
        self.words.is_empty()
    }

    pub fn rest(&mut self) -> &'w [Word] {
        std::mem::take(&mut self.words)
    }

    pub fn end(&self) -> Result<(), String> {
        self.words.first().map_or(Ok(()), |word| {
            Err(format!(
                "expected the line to end, but found \"{}\"",
                word.text
            ))
        })
    }
}

/// Reads a point of the app area: an x and a y in pixels, or of the sheet area where `in sheet` follows them.
pub fn point(values: &mut Values) -> Result<Point, String> {
    let x = values.number("an x in pixels")?;
    let y = values.number("a y in pixels")?;
    point_in_its_area(Point::new(x, y), values)
}
