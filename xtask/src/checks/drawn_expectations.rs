use std::collections::BTreeSet;

use ra_ap_rustc_lexer::TokenKind;

use crate::checks::{Check, Violation};
use crate::source_files::{SourceFile, SourceToken};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "drawn-expectations",
    rule: 23,
    summary: "a script expectation of what a frame drew reads the display list, not the app's records",
    limits: Some(
        "a record of what the app drew whose accessor on NotebookApp has no \"drawn\" in its name, other than \
         block_text_offset",
    ),
    reads_docs: false,
    run,
};

const SCRIPT_RUNNER: &str = "crates/notebook-test-support/src/script/";
const CHECK_AFTER_EVERY_FRAME: &str =
    "crates/notebook-test-support/src/script/run/frame_record_checks.rs";

const NOTEBOOK_APP: &str = "crates/notebook-app/src/";
const RECORD_WITHOUT_DRAWN_IN_ITS_NAME: &str = "block_text_offset";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let files = &workspace.source_files()?.rust;
    let records: BTreeSet<&str> = files
        .iter()
        .filter(|file| file.path.starts_with(NOTEBOOK_APP))
        .flat_map(records_of_what_was_drawn)
        .collect();
    let mut violations = Vec::new();
    for file in files {
        if !file.path.starts_with(SCRIPT_RUNNER) || file.path == CHECK_AFTER_EVERY_FRAME {
            continue;
        }
        violations.extend(records_read(file, &records));
    }
    Ok(violations)
}

fn records_of_what_was_drawn(file: &SourceFile) -> Vec<&str> {
    let tokens = file.code_tokens();
    let text = |index: usize| tokens.get(index).map(|token| file.token_text(token));
    (0..tokens.len())
        .filter(|&index| text(index) == Some("fn"))
        .filter(|&index| {
            let before = index.checked_sub(1).and_then(text);
            let two_before = index.checked_sub(2).and_then(text);
            before == Some("pub") || (before == Some("const") && two_before == Some("pub"))
        })
        .filter_map(|index| text(index + 1))
        .filter(|name| is_named_as_a_record(name))
        .collect()
}

fn is_named_as_a_record(name: &str) -> bool {
    name.split('_').any(|word| word == "drawn") || name == RECORD_WITHOUT_DRAWN_IN_ITS_NAME
}

fn records_read(file: &SourceFile, records: &BTreeSet<&str>) -> Vec<Violation> {
    let tokens = file.code_tokens();
    let mut functions = EnclosingFunctions::default();
    let mut violations = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let next = tokens.get(index + 1);
        functions.step(file, token, next);
        let text = file.token_text(token);
        let called = next.is_some_and(|next| next.kind == TokenKind::OpenParen);
        if token.kind == TokenKind::Ident && called && records.contains(text) {
            let function = functions.innermost().unwrap_or("outside any function");
            violations.push(Violation {
                place: format!("{} {function} NotebookApp::{text}", file.path),
                message: format!(
                    "rule 23: {}:{} reads NotebookApp::{text}, the app's record of what it drew; an expectation \
                     of what a frame drew reads the frame's display list",
                    file.path, token.line
                ),
            });
        }
    }
    violations
}

#[derive(Default)]
struct EnclosingFunctions {
    open: Vec<(String, usize)>,
    named_without_body: Option<String>,
    brace_depth: usize,
}

impl EnclosingFunctions {
    fn step(&mut self, file: &SourceFile, token: &SourceToken, next: Option<&SourceToken>) {
        match token.kind {
            TokenKind::Ident if file.token_text(token) == "fn" => {
                self.named_without_body = next
                    .filter(|next| next.kind == TokenKind::Ident)
                    .map(|next| file.token_text(next).to_owned());
            }
            TokenKind::Semi => self.named_without_body = None,
            TokenKind::OpenBrace => {
                self.brace_depth += 1;
                if let Some(name) = self.named_without_body.take() {
                    self.open.push((name, self.brace_depth));
                }
            }
            TokenKind::CloseBrace => {
                if self
                    .open
                    .last()
                    .is_some_and(|(_, depth)| *depth == self.brace_depth)
                {
                    self.open.pop();
                }
                self.brace_depth = self.brace_depth.saturating_sub(1);
            }
            _ => {}
        }
    }

    fn innermost(&self) -> Option<&str> {
        self.open.last().map(|(name, _)| name.as_str())
    }
}
