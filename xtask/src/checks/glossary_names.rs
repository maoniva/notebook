use ra_ap_rustc_lexer::TokenKind;

use crate::checks::{Check, Violation, line_violation};
use crate::source_files::{SourceFile, SourceToken};
use crate::tracked_files::is_repository_top;
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "glossary-names",
    rule: 22,
    summary: "no identifier holds the words a GLOSSARY.md entry keeps out of code",
    limits: Some(
        "names a macro puts together from pieces, words in comments, string literals and Markdown, and a function \
         giving a TextOffset unless it is named exactly offset or offsets (docs/not-yet.md)",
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
const BARE_OFFSET_NAMES: [&str; 2] = ["offset", "offsets"];
const TEXT_OFFSET_TYPE: &str = "TextOffset";

struct KeptOutFragment {
    words: Vec<String>,
    term: String,
}

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let fragments = match std::fs::read_to_string(workspace.root().join(GLOSSARY_FILE)) {
        Ok(glossary) => read_fragments(&glossary)?,
        Err(error) if is_repository_top(workspace.root()) => {
            return Err(format!(
                "{GLOSSARY_FILE} cannot be read in a git repository, which holds one: {error}"
            ));
        }
        Err(_) => Vec::new(),
    };
    let mut violations = Vec::new();
    for file in &workspace.source_files()?.rust {
        let tokens = file.code_tokens();
        for (line, name) in functions_giving_a_text_offset(file, &tokens) {
            let problem = format!(
                "names the function {name}, which gives a {TEXT_OFFSET_TYPE}; \"offset\" on its own is a word \
                 {GLOSSARY_FILE} avoids for a text offset, so the name is text_{name}"
            );
            violations.push(line_violation(RULE, &file.path, line, &problem));
        }
        let mut reported: Vec<(usize, &str)> = Vec::new();
        for token in tokens {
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

fn functions_giving_a_text_offset<'a>(
    file: &'a SourceFile,
    tokens: &[SourceToken],
) -> Vec<(usize, &'a str)> {
    let text = |at: usize| tokens.get(at).map_or("", |token| file.token_text(token));
    let mut found = Vec::new();
    for at in 0..tokens.len() {
        let name = text(at + 1);
        if text(at) != "fn" || !BARE_OFFSET_NAMES.contains(&name) {
            continue;
        }
        let signature_end = (at..tokens.len())
            .find(|&end| matches!(text(end), "{" | ";" | "where"))
            .unwrap_or(tokens.len());
        let return_type_start = (at..signature_end)
            .find(|&arrow| text(arrow) == "-" && text(arrow + 1) == ">")
            .unwrap_or(signature_end);
        if (return_type_start..signature_end).any(|place| text(place) == TEXT_OFFSET_TYPE) {
            found.push((tokens[at + 1].line, file.token_text(&tokens[at + 1])));
        }
    }
    found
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
