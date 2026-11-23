use ra_ap_rustc_lexer::TokenKind;

use crate::checks::{Check, Violation, line_violation};
use crate::source_files::{SourceFile, SourceToken};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "platform-checks",
    rule: 5,
    summary: "a check for the platform appears only in the crates layers.toml lists under platform-crates",
    limits: Some("platform checks made at run time other than std::env::consts (docs/not-yet.md)"),
    reads_docs: false,
    run,
};

const PROBLEM: &str =
    "checks the platform; outside the platform crates, code asks about a host ability";
const PLATFORM_PREDICATES: &[&str] = &[
    "target_os",
    "target_family",
    "target_arch",
    "target_vendor",
    "target_env",
    "target_abi",
    "unix",
    "windows",
];
const CFG_NAMES: &[&str] = &["cfg", "cfg_attr"];
const CFG_SELECT: &str = "cfg_select";
const PLATFORM_CONSTANTS_PATH: [&str; 2] = ["env", "consts"];
const MANIFEST_NAME: &str = "Cargo.toml";
const MANIFEST_TARGET_TABLES: &[&str] = &["[target.", "[[target.", "target."];

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let files = workspace.source_files()?;
    let in_platform_crate = |file: &SourceFile| {
        file.crate_name
            .as_deref()
            .is_some_and(|name| layers.is_platform_crate(name))
    };
    let mut violations = Vec::new();
    for file in files.rust.iter().filter(|file| !in_platform_crate(file)) {
        for line in platform_check_lines(file) {
            violations.push(line_violation(5, &file.path, line, PROBLEM));
        }
    }
    let manifests = files.other.iter().filter(|file| {
        (file.path == MANIFEST_NAME || file.path.ends_with(&format!("/{MANIFEST_NAME}")))
            && !in_platform_crate(file)
    });
    for manifest in manifests {
        for (index, line) in manifest.text.lines().enumerate() {
            let line = line.trim_start();
            if MANIFEST_TARGET_TABLES
                .iter()
                .any(|table| line.starts_with(table))
            {
                violations.push(line_violation(5, &manifest.path, index + 1, PROBLEM));
            }
        }
    }
    Ok(violations)
}

fn platform_check_lines(file: &SourceFile) -> Vec<usize> {
    let tokens = file.code_tokens();
    let text_at = |index: usize| tokens.get(index).map(|token| file.token_text(token));
    let mut lines = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::Ident {
            continue;
        }
        let name = file.token_text(token);
        let after_bang = if text_at(index + 1) == Some("!") {
            index + 2
        } else {
            index + 1
        };
        let checks_platform = if CFG_NAMES.contains(&name) && text_at(after_bang) == Some("(") {
            group_names_platform(file, &tokens[after_bang..], false)
        } else if name == CFG_SELECT && text_at(after_bang) == Some("{") {
            group_names_platform(file, &tokens[after_bang..], true)
        } else {
            name == PLATFORM_CONSTANTS_PATH[0]
                && text_at(index + 1) == Some(":")
                && text_at(index + 2) == Some(":")
                && text_at(index + 3) == Some(PLATFORM_CONSTANTS_PATH[1])
        };
        if checks_platform {
            lines.push(token.line);
        }
    }
    lines
}

fn group_names_platform(file: &SourceFile, group: &[SourceToken], outer_braces_only: bool) -> bool {
    let mut depth = 0_usize;
    let mut brace_depth = 0_usize;
    for token in group {
        match token.kind {
            TokenKind::OpenParen | TokenKind::OpenBracket => depth += 1,
            TokenKind::OpenBrace => {
                depth += 1;
                brace_depth += 1;
            }
            TokenKind::CloseParen | TokenKind::CloseBracket => depth = depth.saturating_sub(1),
            TokenKind::CloseBrace => {
                depth = depth.saturating_sub(1);
                brace_depth = brace_depth.saturating_sub(1);
            }
            TokenKind::Ident => {
                let in_predicate = !outer_braces_only || brace_depth == 1;
                if in_predicate && PLATFORM_PREDICATES.contains(&file.token_text(token)) {
                    return true;
                }
            }
            _ => {}
        }
        if depth == 0 {
            return false;
        }
    }
    false
}
