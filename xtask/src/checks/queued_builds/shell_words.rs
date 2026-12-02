/// A word of a shell script as the shell splits it, with its quotes taken off, and the line it starts on.
#[derive(Debug, PartialEq, Eq)]
pub struct ShellWord {
    /// The word's text without its quotes; a quoted string with spaces stays one word.
    pub text: String,
    /// The line of the script the word starts on, counting from 1.
    pub line: usize,
}

/// The simple commands of a shell script, each as its words, in order. A command ends at a line's end, at `;`,
/// `&`, `|`, a parenthesis or a backquote, and at the start of a command substitution. Comments and the bodies of
/// here-documents are left out, and a quoted string is one word, so text that only mentions a command is no
/// command.
pub fn simple_commands(script: &str) -> Vec<Vec<ShellWord>> {
    let mut splitter = Splitter {
        characters: script.chars().collect(),
        index: 0,
        line: 1,
        commands: Vec::new(),
        command: Vec::new(),
        word: None,
        here_document_ends: Vec::new(),
    };
    splitter.split();
    splitter.commands
}

struct HereDocumentEnd {
    delimiter: String,
    strips_tabs: bool,
}

struct Splitter {
    characters: Vec<char>,
    index: usize,
    line: usize,
    commands: Vec<Vec<ShellWord>>,
    command: Vec<ShellWord>,
    word: Option<ShellWord>,
    here_document_ends: Vec<HereDocumentEnd>,
}

impl Splitter {
    fn split(&mut self) {
        while let Some(character) = self.peek(0) {
            self.index += 1;
            match character {
                ' ' | '\t' => self.end_word(),
                '\n' => self.end_line(),
                '#' if self.word.is_none() => self.skip_comment(),
                '\\' => self.escaped_character(),
                '\'' => self.single_quoted(),
                '"' => self.double_quoted(),
                '$' if self.peek(0) == Some('{') => self.braced_expansion(),
                '$' if self.peek(0) == Some('(') => self.end_command(),
                '<' if self.peek(0) == Some('<') => self.here_document_start(),
                ';' | '&' | '|' | '(' | ')' | '`' => self.end_command(),
                _ => self.push(character),
            }
        }
        self.end_command();
    }

    fn peek(&self, ahead: usize) -> Option<char> {
        self.characters.get(self.index + ahead).copied()
    }

    fn push(&mut self, character: char) {
        self.push_str(character.encode_utf8(&mut [0; 4]));
    }

    fn push_str(&mut self, text: &str) {
        let line = self.line;
        self.word
            .get_or_insert_with(|| ShellWord {
                text: String::new(),
                line,
            })
            .text
            .push_str(text);
    }

    fn end_word(&mut self) {
        if let Some(word) = self.word.take() {
            self.command.push(word);
        }
    }

    fn end_command(&mut self) {
        self.end_word();
        if !self.command.is_empty() {
            self.commands.push(std::mem::take(&mut self.command));
        }
    }

    fn end_line(&mut self) {
        self.end_command();
        self.line += 1;
        let ends = std::mem::take(&mut self.here_document_ends);
        for end in ends {
            self.skip_here_document(&end);
        }
    }

    fn skip_comment(&mut self) {
        while self.peek(0).is_some_and(|character| character != '\n') {
            self.index += 1;
        }
    }

    fn escaped_character(&mut self) {
        match self.peek(0) {
            Some('\n') => {
                self.index += 1;
                self.line += 1;
            }
            Some(character) => {
                self.index += 1;
                self.push(character);
            }
            None => {}
        }
    }

    fn single_quoted(&mut self) {
        self.start_word();
        while let Some(character) = self.take() {
            if character == '\'' {
                return;
            }
            self.push(character);
        }
    }

    fn double_quoted(&mut self) {
        self.start_word();
        while let Some(character) = self.take() {
            match character {
                '"' => return,
                '\\' => {
                    if let Some(escaped) = self.take() {
                        self.push(escaped);
                    }
                }
                _ => self.push(character),
            }
        }
    }

    fn braced_expansion(&mut self) {
        self.push('$');
        while let Some(character) = self.take() {
            self.push(character);
            if character == '}' {
                return;
            }
        }
    }

    fn start_word(&mut self) {
        self.push_str("");
    }

    fn take(&mut self) -> Option<char> {
        let character = self.peek(0)?;
        self.index += 1;
        if character == '\n' {
            self.line += 1;
        }
        Some(character)
    }

    fn here_document_start(&mut self) {
        self.end_word();
        self.index += 1;
        if self.peek(0) == Some('<') {
            self.index += 1;
            return;
        }
        let strips_tabs = self.peek(0) == Some('-');
        if strips_tabs {
            self.index += 1;
        }
        while self.peek(0).is_some_and(|character| character == ' ') {
            self.index += 1;
        }
        let mut delimiter = String::new();
        while let Some(character) = self.peek(0) {
            if character.is_whitespace() || ";&|()<>".contains(character) {
                break;
            }
            if character != '\'' && character != '"' && character != '\\' {
                delimiter.push(character);
            }
            self.index += 1;
        }
        self.here_document_ends.push(HereDocumentEnd {
            delimiter,
            strips_tabs,
        });
    }

    fn skip_here_document(&mut self, end: &HereDocumentEnd) {
        while self.index < self.characters.len() {
            let line_start = self.index;
            while self.peek(0).is_some_and(|character| character != '\n') {
                self.index += 1;
            }
            let text: String = self.characters[line_start..self.index].iter().collect();
            self.index += 1;
            self.line += 1;
            let text = if end.strips_tabs {
                text.trim_start_matches('\t')
            } else {
                text.as_str()
            };
            if text == end.delimiter {
                return;
            }
        }
    }
}
