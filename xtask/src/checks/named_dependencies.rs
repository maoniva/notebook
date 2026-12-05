use std::collections::BTreeSet;

use ra_ap_rustc_lexer::TokenKind;

use crate::checks::{Check, Violation, dependency_place};
use crate::dependency_graph::DependencyKind;
use crate::source_files::SourceFiles;
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "named-dependencies",
    rule: 25,
    summary: "each workspace crate a crate depends on, in its dependencies or dev-dependencies, is named in its sources",
    limits: Some(
        "a crate named by any identifier of its name, such as a local variable, a name under tests/ for an entry \
         of [dependencies], and a crate renamed in Cargo.toml or given another library name (docs/not-yet.md)",
    ),
    reads_docs: false,
    run,
};

const RULE: u8 = 25;

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let files = workspace.source_files()?;
    let mut violations: Vec<Violation> = Vec::new();
    for dependency in workspace.dependency_graph()?.member_dependencies() {
        let (from, to) = (dependency.from.as_str(), dependency.to.as_str());
        if !dependency.to_member || dependency.kind == DependencyKind::Build {
            continue;
        }
        let identifier = to.replace('-', "_");
        let place = dependency_place(from, to);
        if !names_in_crate(files, from).contains(identifier.as_str())
            && !violations.iter().any(|violation| violation.place == place)
        {
            violations.push(Violation {
                place,
                message: format!(
                    "rule {RULE}: {from} depends on {to}, which no .rs file of {from} names as {identifier}; a \
                     dependency between crates is a decision, so remove it or give the exception's reason"
                ),
            });
        }
    }
    Ok(violations)
}

fn names_in_crate<'a>(files: &'a SourceFiles, crate_name: &str) -> BTreeSet<&'a str> {
    files
        .rust
        .iter()
        .filter(|file| file.is_in_crate(crate_name))
        .flat_map(|file| {
            file.tokens
                .iter()
                .filter(|token| matches!(token.kind, TokenKind::Ident | TokenKind::RawIdent))
                .map(|token| file.token_text(token))
        })
        .collect()
}
