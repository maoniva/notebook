use ra_ap_rustc_lexer::TokenKind;

use crate::checks::{Check, Violation};
use crate::source_files::{SourceFile, SourceToken};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "drawn-expectations",
    rule: 13,
    summary: "a script expectation of what a frame drew reads the display list, not the app's records",
    limits: Some(
        "the records of the paper in place of blocks and the chosen heading's raised fill, which no expectation \
         reads from the display list yet (docs/not-yet.md)",
    ),
    reads_docs: false,
    run,
};

const SCRIPT_RUNNER: &str = "crates/notebook-test-support/src/script/";
const CHECK_AFTER_EVERY_FRAME: &str =
    "crates/notebook-test-support/src/script/run/frame_record_checks.rs";

const RECORDS_OF_WHAT_WAS_DRAWN: &[&str] = &[
    "drawn_blocks",
    "blocks_drawn_at",
    "lifted_item_drawn_at",
    "drawn_list_numbers",
    "drawn_caret",
    "selection_rects_drawn",
    "found_word_rects_drawn",
    "drawn_toolbar",
    "drawn_controls",
];

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let mut violations = Vec::new();
    for file in &workspace.source_files()?.rust {
        if !file.path.starts_with(SCRIPT_RUNNER) || file.path == CHECK_AFTER_EVERY_FRAME {
            continue;
        }
        violations.extend(records_read(file));
    }
    Ok(violations)
}

fn records_read(file: &SourceFile) -> Vec<Violation> {
    let tokens = file.code_tokens();
    let mut functions = EnclosingFunctions::default();
    let mut violations = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let next = tokens.get(index + 1);
        functions.step(file, token, next);
        let text = file.token_text(token);
        let called = next.is_some_and(|next| next.kind == TokenKind::OpenParen);
        if token.kind == TokenKind::Ident && called && RECORDS_OF_WHAT_WAS_DRAWN.contains(&text) {
            let function = functions.innermost().unwrap_or("outside any function");
            violations.push(Violation {
                place: format!("{} {function}", file.path),
                message: format!(
                    "rule 13: {}:{} reads NotebookApp::{text}, the app's record of what it drew; an expectation \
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
