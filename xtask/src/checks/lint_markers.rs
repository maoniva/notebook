use ra_ap_rustc_lexer::TokenKind;

use crate::checks::{Check, Violation, line_violation};
use crate::source_files::{SourceFile, SourceToken};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "lint-markers",
    rule: 9,
    summary: "nothing switches a lint or the formatter off at the spot in the code",
    limits: Some("the lints tables of each Cargo.toml (docs/not-yet.md)"),
    reads_docs: false,
    run,
};

const PROBLEM: &str = "switches a check off; nothing is switched off at the spot in the code";
const LINT_LEVELS_THAT_SWITCH_OFF: &[&str] = &["allow", "expect"];
const FORMATTER_TOOL: &str = "rustfmt";
const FORMATTER_SKIP: &str = "skip";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let mut violations = Vec::new();
    for file in &workspace.source_files()?.rust {
        let tokens = file.code_tokens();
        for (index, token) in tokens.iter().enumerate() {
            if token.kind != TokenKind::Pound {
                continue;
            }
            let bracket = match tokens.get(index + 1).map(|next| next.kind) {
                Some(TokenKind::Bang) => index + 2,
                _ => index + 1,
            };
            if tokens.get(bracket).map(|next| next.kind) == Some(TokenKind::OpenBracket)
                && attribute_switches_off(file, &tokens[bracket..])
            {
                violations.push(line_violation(9, &file.path, token.line, PROBLEM));
            }
        }
    }
    Ok(violations)
}

fn attribute_switches_off(file: &SourceFile, attribute: &[SourceToken]) -> bool {
    let mut depth = 0_usize;
    for (index, token) in attribute.iter().enumerate() {
        let text_at = |offset: usize| {
            attribute
                .get(index + offset)
                .map(|other| file.token_text(other))
        };
        match token.kind {
            TokenKind::OpenBracket | TokenKind::OpenParen | TokenKind::OpenBrace => depth += 1,
            TokenKind::CloseBracket | TokenKind::CloseParen | TokenKind::CloseBrace => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return false;
                }
            }
            TokenKind::Ident => {
                let name = file.token_text(token);
                let switches_lint_off =
                    LINT_LEVELS_THAT_SWITCH_OFF.contains(&name) && text_at(1) == Some("(");
                let skips_formatter = name == FORMATTER_TOOL
                    && text_at(1) == Some(":")
                    && text_at(2) == Some(":")
                    && text_at(3) == Some(FORMATTER_SKIP);
                if switches_lint_off || skips_formatter {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}
