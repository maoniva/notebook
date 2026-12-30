use ra_ap_rustc_lexer::TokenKind;

use crate::checks::{Check, Violation, line_violation};
use crate::source_files::{SourceFile, SourceToken};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "host-platform-readers",
    rule: 31,
    summary: "only the interface kit's picking function reads the host's platform",
    limits: Some(
        "a pattern that names every field of HostAbilities, and the platform told from another value, such as \
         settings_platform or a whole HostAbilities compared with another",
    ),
    reads_docs: false,
    run,
};

const FIELD: &str = "host_platform";
const DECLARED_IN: &str = "crates/host-contract/src/state.rs";
const PICKED_IN: &str = "crates/interface-kit/src/picked_version.rs";
const PROBLEM: &str = "reads the host's platform; only the interface kit's picking function does, and other code asks \
                       what the host provides";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let mut violations = Vec::new();
    for file in &workspace.source_files()?.rust {
        if file.path == DECLARED_IN || file.path == PICKED_IN {
            continue;
        }
        let tokens = file.code_tokens();
        for (index, token) in tokens.iter().enumerate() {
            if token.kind == TokenKind::Ident
                && file.token_text(token) == FIELD
                && !names_the_platform(file, &tokens[index + 1..])
            {
                violations.push(line_violation(31, &file.path, token.line, PROBLEM));
            }
        }
    }
    Ok(violations)
}

fn names_the_platform(file: &SourceFile, after_field: &[SourceToken]) -> bool {
    let value_end = after_field
        .iter()
        .position(|token| matches!(token.kind, TokenKind::Comma | TokenKind::CloseBrace));
    let Some(value_end) = value_end else {
        return false;
    };
    let value: String = after_field[..value_end]
        .iter()
        .map(|token| file.token_text(token))
        .collect();
    let value = value.strip_prefix(':').unwrap_or_default();
    let value = value.strip_prefix("host_contract::").unwrap_or(value);
    [
        "HostPlatform::Ios",
        "HostPlatform::Macos",
        "HostPlatform::Linux",
    ]
    .contains(&value)
        && !ends_as_a_pattern(&after_field[value_end..])
}

fn ends_as_a_pattern(rest_of_fields: &[SourceToken]) -> bool {
    let mut depth = 0_usize;
    for (index, token) in rest_of_fields.iter().enumerate() {
        match token.kind {
            TokenKind::OpenBrace => depth += 1,
            TokenKind::CloseBrace if depth == 0 => {
                return index >= 2
                    && rest_of_fields[index - 2..index]
                        .iter()
                        .all(|token| token.kind == TokenKind::Dot);
            }
            TokenKind::CloseBrace => depth -= 1,
            _ => {}
        }
    }
    false
}
