use std::ops::Range;

use ra_ap_rustc_lexer::TokenKind;

use crate::checks::{Check, Violation, line_violation};
use crate::source_files::{SourceFile, SourceToken};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "host-platform-readers",
    rule: 32,
    summary: "only the interface kit's picking function reads the host's platform",
    limits: Some(
        "a pattern that names every field of HostAbilities, the platform told from settings_platform or from a \
         whole HostAbilities compared with another or printed, and an adaptive component or a call of VersionChoice::picked_on used to tell it \
         (docs/not-yet.md)",
    ),
    reads_docs: false,
    run,
};

const FIELD: &str = "host_platform";
const DECLARED_IN: &str = "crates/host-contract/src/state.rs";
const PICKED_IN: &str = "crates/interface-kit/src/picked_version.rs";
const PICKING_FUNCTION: &str = "picked_version";
const PROBLEM: &str = "uses the host's platform; only the interface kit's picking function reads it, and a host names it \
                       as `host_platform: HostPlatform::Ios` and the like";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let mut violations = Vec::new();
    for file in &workspace.source_files()?.rust {
        let tokens = file.code_tokens();
        let picking = if file.path == PICKED_IN {
            picking_function(file, &tokens)
        } else {
            0..0
        };
        for (index, token) in tokens.iter().enumerate() {
            if token.kind == TokenKind::Ident
                && file.token_text(token) == FIELD
                && !picking.contains(&index)
                && !(file.path == DECLARED_IN && declares_the_field(file, &tokens[index + 1..]))
                && !names_the_platform(file, &tokens[index + 1..])
            {
                violations.push(line_violation(32, &file.path, token.line, PROBLEM));
            }
        }
    }
    Ok(violations)
}

fn picking_function(file: &SourceFile, tokens: &[SourceToken]) -> Range<usize> {
    let start = tokens.windows(2).position(|pair| {
        file.token_text(&pair[0]) == "fn" && file.token_text(&pair[1]) == PICKING_FUNCTION
    });
    let Some(start) = start else {
        return 0..0;
    };
    let mut depth = 0_usize;
    for (index, token) in tokens.iter().enumerate().skip(start) {
        match token.kind {
            TokenKind::OpenBrace => depth += 1,
            TokenKind::CloseBrace if depth <= 1 => return start..index,
            TokenKind::CloseBrace => depth -= 1,
            _ => {}
        }
    }
    0..0
}

fn declares_the_field(file: &SourceFile, after_field: &[SourceToken]) -> bool {
    after_field
        .iter()
        .take(3)
        .map(|token| file.token_text(token))
        .eq([":", "HostPlatform", ","])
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
