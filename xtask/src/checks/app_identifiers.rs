use ra_ap_rustc_lexer::TokenKind;

use crate::checks::{Check, Violation, line_violation};
use crate::source_files::{SourceFile, SourceToken};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "app-identifiers",
    rule: 17,
    summary: "a kit crate, in its tests too, writes no app identifier and no name starting Notebook",
    limits: Some("names put together at run time or by a macro from pieces"),
    reads_docs: false,
    run,
};

/// The starts of the names of this app's data folder and of each old app's, which `notebook-store` names as
/// `APP_DATA_FOLDER_PREFIXES`.
pub const APP_IDENTIFIER_PREFIXES: [&str; 2] = ["com.maoniva.", "com.avinoam."];

const RULE: u8 = 17;
const NOTEBOOK_NAME_START: &str = "Notebook";
const APP_IDENTIFIER_PROBLEM: &str = "writes an app identifier in a kit crate; a kit crate holds no Notebook \
                                      names, so it takes the identifier from the program or names \
                                      com.example.app";
const NOTEBOOK_NAME_PROBLEM: &str = "writes a name starting Notebook in a kit crate; a kit crate holds no \
                                     Notebook names, so it takes the name from the program";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let mut violations = Vec::new();
    for file in &workspace.source_files()?.rust {
        let in_kit_crate = file
            .crate_name
            .as_deref()
            .is_some_and(|name| layers.is_kit(name));
        if !in_kit_crate {
            continue;
        }
        for token in file.code_tokens() {
            if let Some(problem) = token_problem(file, &token) {
                violations.push(line_violation(RULE, &file.path, token.line, problem));
            }
        }
    }
    Ok(violations)
}

fn token_problem(file: &SourceFile, token: &SourceToken) -> Option<&'static str> {
    if token.kind == TokenKind::Ident {
        return file
            .token_text(token)
            .starts_with(NOTEBOOK_NAME_START)
            .then_some(NOTEBOOK_NAME_PROBLEM);
    }
    let contents = file.string_contents(token)?;
    if APP_IDENTIFIER_PREFIXES
        .iter()
        .any(|prefix| contents.contains(prefix))
    {
        return Some(APP_IDENTIFIER_PROBLEM);
    }
    holds_notebook_name(contents).then_some(NOTEBOOK_NAME_PROBLEM)
}

fn holds_notebook_name(text: &str) -> bool {
    text.match_indices(NOTEBOOK_NAME_START).any(|(at, _)| {
        let starts_word = !text[..at]
            .chars()
            .next_back()
            .is_some_and(|before| before.is_alphanumeric() || before == '_');
        let continues_name = text[at + NOTEBOOK_NAME_START.len()..]
            .chars()
            .next()
            .is_some_and(|after| after.is_alphanumeric() || after == '_');
        starts_word && continues_name
    })
}
