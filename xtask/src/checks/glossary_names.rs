use ra_ap_rustc_lexer::TokenKind;

use crate::checks::{Check, Violation, line_violation};
use crate::tracked_files::is_repository_top;
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "glossary-names",
    rule: 22,
    summary: "no identifier holds the words a GLOSSARY.md entry keeps out of code",
    limits: Some(
        "names a macro puts together from pieces, and words in comments, string literals and Markdown",
    ),
    reads_docs: true,
    run,
};

const RULE: u8 = 22;
const GLOSSARY_FILE: &str = "GLOSSARY.md";
const NOT_IN_CODE_FIELD: &str = "_Not in code_:";
const FIELD_START: &str = "_";
const TERM_START: &str = "**";
const TERM_END: &str = "**:";
const RAW_IDENTIFIER_START: &str = "r#";
const PLURAL_ENDINGS: [&str; 2] = ["s", "es"];

struct KeptOutFragment {
    words: Vec<String>,
    term: String,
}

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let glossary = match std::fs::read_to_string(workspace.root().join(GLOSSARY_FILE)) {
        Ok(glossary) => glossary,
        Err(error) if is_repository_top(workspace.root()) => {
            return Err(format!(
                "{GLOSSARY_FILE} cannot be read in a git repository, which holds one: {error}"
            ));
        }
        Err(_) => return Ok(Vec::new()),
    };
    let fragments = read_fragments(&glossary)?;
    let mut violations = Vec::new();
    for file in &workspace.source_files()?.rust {
        let mut reported: Vec<(usize, &str)> = Vec::new();
        for token in file.code_tokens() {
            if !matches!(token.kind, TokenKind::Ident | TokenKind::RawIdent) {
                continue;
            }
            let identifier = file.token_text(&token);
            if reported.contains(&(token.line, identifier)) {
                continue;
            }
            if let Some(problem) = identifier_problem(identifier, &fragments) {
                reported.push((token.line, identifier));
                violations.push(line_violation(RULE, &file.path, token.line, &problem));
            }
        }
    }
    Ok(violations)
}

fn identifier_problem(identifier: &str, fragments: &[KeptOutFragment]) -> Option<String> {
    let words = identifier_words(identifier);
    let fragment = fragments
        .iter()
        .find(|fragment| holds_fragment(&words, &fragment.words))?;
    Some(format!(
        "names {identifier}, which holds the words \"{}\" that {GLOSSARY_FILE} keeps out of code; the term is {}",
        fragment.words.join(" "),
        fragment.term
    ))
}

struct NotInCodeField<'a> {
    line_number: usize,
    term: Option<&'a str>,
    text: String,
}

fn read_fragments(glossary: &str) -> Result<Vec<KeptOutFragment>, String> {
    let mut fragments = Vec::new();
    for field in not_in_code_fields(glossary) {
        let line_number = field.line_number;
        let term = field.term.ok_or_else(|| {
            format!(
                "{GLOSSARY_FILE}:{line_number} has a _Not in code_ field outside a term's entry"
            )
        })?;
        for fragment in field.text.split(',') {
            let words: Vec<String> = fragment.split_whitespace().map(str::to_lowercase).collect();
            if words.is_empty() {
                return Err(format!(
                    "{GLOSSARY_FILE}:{line_number} has an empty fragment in its _Not in code_ field"
                ));
            }
            fragments.push(KeptOutFragment {
                words,
                term: term.to_owned(),
            });
        }
    }
    Ok(fragments)
}

fn not_in_code_fields(glossary: &str) -> Vec<NotInCodeField<'_>> {
    let mut fields: Vec<NotInCodeField> = Vec::new();
    let mut term: Option<&str> = None;
    let mut in_field = false;
    for (index, line) in glossary.lines().enumerate() {
        let line = line.trim();
        let starts_field = line.starts_with(FIELD_START) || line.starts_with(TERM_START);
        if line.is_empty() {
            term = None;
        } else if let Some(name) = line
            .strip_prefix(TERM_START)
            .and_then(|rest| rest.strip_suffix(TERM_END))
        {
            term = Some(name);
        } else if let Some(text) = line.strip_prefix(NOT_IN_CODE_FIELD) {
            fields.push(NotInCodeField {
                line_number: index + 1,
                term,
                text: text.to_owned(),
            });
            in_field = true;
            continue;
        } else if let Some(field) = fields.last_mut().filter(|_| in_field && !starts_field) {
            field.text.push(' ');
            field.text.push_str(line);
            continue;
        }
        in_field = false;
    }
    fields
}

fn identifier_words(identifier: &str) -> Vec<String> {
    let identifier = identifier
        .strip_prefix(RAW_IDENTIFIER_START)
        .unwrap_or(identifier);
    let mut words = Vec::new();
    for part in identifier.split('_').filter(|part| !part.is_empty()) {
        let characters: Vec<char> = part.chars().collect();
        let mut word = String::new();
        for (at, &character) in characters.iter().enumerate() {
            if at > 0 && starts_word(&characters, at) {
                words.push(std::mem::take(&mut word));
            }
            word.extend(character.to_lowercase());
        }
        words.push(word);
    }
    words
}

fn starts_word(characters: &[char], at: usize) -> bool {
    let character = characters[at];
    let before = characters[at - 1];
    let after_is_lower = characters
        .get(at + 1)
        .is_some_and(|after| after.is_lowercase());
    character.is_uppercase()
        && (before.is_lowercase()
            || before.is_numeric()
            || (before.is_uppercase() && after_is_lower))
}

fn holds_fragment(words: &[String], fragment: &[String]) -> bool {
    words.windows(fragment.len()).any(|run| {
        run.iter()
            .zip(fragment)
            .all(|(word, fragment_word)| is_word_or_plural(word, fragment_word))
    })
}

fn is_word_or_plural(word: &str, fragment_word: &str) -> bool {
    word.strip_prefix(fragment_word)
        .is_some_and(|ending| ending.is_empty() || PLURAL_ENDINGS.contains(&ending))
}
