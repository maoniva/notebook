/// A word of a shell script as the shell splits it, with its quotes taken off, and the line it starts on.
#[derive(Debug, PartialEq, Eq)]
pub struct ShellWord {
    /// The word's text without its quotes; a quoted string with spaces stays one word.
    pub text: String,
    /// The line of the script the word starts on, counting from 1.
    pub line: usize,
}

/// A simple command of a shell script: its words, and whether `||` ends it, so that the next command runs only when
/// it fails.
#[derive(Debug, PartialEq, Eq)]
pub struct ShellCommand {
    /// The command's words, in order.
    pub words: Vec<ShellWord>,
    /// Whether the command is followed by `||`.
    pub ends_with_or: bool,
}

/// The simple commands of a shell script, in order. A command ends at a line's end, at `;`, `&`, `|`, a
/// parenthesis or a backquote, and at the start of a command substitution; the commands of a substitution inside
/// double quotes come before the command that holds it. Comments, the bodies of here-documents and arithmetic
/// expansions are left out, and a quoted string is one word, so text that only mentions a command is no command.
pub fn simple_commands(script: &str) -> Vec<ShellCommand> {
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
    commands: Vec<ShellCommand>,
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
                '$' if self.starts_arithmetic() => self.arithmetic_expansion(),
                '$' if self.peek(0) == Some('(') => self.end_command(),
                '<' if self.peek(0) == Some('<') => self.here_document_start(),
                '|' if self.peek(0) == Some('|') => {
                    self.index += 1;
                    self.end_command_with(true);
                }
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
        self.end_command_with(false);
    }

    fn end_command_with(&mut self, ends_with_or: bool) {
        self.end_word();
        if !self.command.is_empty() {
            self.commands.push(ShellCommand {
                words: std::mem::take(&mut self.command),
                ends_with_or,
            });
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
                '$' if self.starts_arithmetic() => self.arithmetic_expansion(),
                '$' if self.peek(0) == Some('(') => {
                    self.index += 1;
                    self.quoted_substitution("$(", ")");
                }
                '`' => self.quoted_substitution("`", "`"),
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

    fn starts_arithmetic(&self) -> bool {
        self.peek(0) == Some('(') && self.peek(1) == Some('(')
    }

    fn arithmetic_expansion(&mut self) {
        self.push('$');
        let mut depth = 0_usize;
        while let Some(character) = self.take() {
            self.push(character);
            match character {
                '(' => depth += 1,
                ')' if depth <= 1 => return,
                ')' => depth -= 1,
                _ => {}
            }
        }
    }

    fn quoted_substitution(&mut self, opening: &str, closing: &str) {
        let start_line = self.line;
        let inner = if closing == ")" {
            self.text_to_closing_parenthesis()
        } else {
            self.text_to_closing_backquote()
        };
        for mut command in simple_commands(&inner) {
            for word in &mut command.words {
                word.line += start_line - 1;
            }
            self.commands.push(command);
        }
        self.push_str(opening);
        self.push_str(&inner);
        self.push_str(closing);
    }

    fn text_to_closing_parenthesis(&mut self) -> String {
        let mut inner = String::new();
        let mut depth = 1_usize;
        while let Some(character) = self.take() {
            match character {
                '(' => depth += 1,
                ')' if depth == 1 => return inner,
                ')' => depth -= 1,
                '\\' | '\'' | '"' => {
                    inner.push(character);
                    let ending = if character == '\\' {
                        None
                    } else {
                        Some(character)
                    };
                    self.take_quoted_into(&mut inner, ending);
                    continue;
                }
                _ => {}
            }
            inner.push(character);
        }
        inner
    }

    fn take_quoted_into(&mut self, inner: &mut String, ending: Option<char>) {
        while let Some(character) = self.take() {
            inner.push(character);
            match ending {
                None => return,
                Some('"') if character == '\\' => {
                    if let Some(escaped) = self.take() {
                        inner.push(escaped);
                    }
                }
                Some(ending) if character == ending => return,
                Some(_) => {}
            }
        }
    }

    fn text_to_closing_backquote(&mut self) -> String {
        let mut inner = String::new();
        while let Some(character) = self.take() {
            match character {
                '`' => return inner,
                '\\' => {
                    if let Some(escaped) = self.take() {
                        inner.push(escaped);
                    }
                }
                _ => inner.push(character),
            }
        }
        inner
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
