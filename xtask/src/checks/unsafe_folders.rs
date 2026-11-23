use ra_ap_rustc_lexer::TokenKind;

use crate::checks::{Check, Violation, line_violation};
use crate::layers_file::LAYERS_FILE;
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "unsafe",
    rule: 6,
    summary: "unsafe appears only in the folders that layers.toml lists under unsafe-folders",
    limits: None,
    reads_docs: false,
    run,
};

const UNSAFE_KEYWORD: &str = "unsafe";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let folders = &workspace.layers()?.unsafe_folders;
    let files = workspace.source_files()?;
    let mut violations = Vec::new();
    for folder in folders {
        if !workspace.root().join(folder).is_dir() {
            violations.push(Violation {
                place: folder.clone(),
                message: format!(
                    "rule 6: {LAYERS_FILE} lists {folder} under unsafe-folders, and there is no such folder"
                ),
            });
        }
    }
    let problem = format!(
        "uses unsafe; it appears only in the folders that {LAYERS_FILE} lists under unsafe-folders"
    );
    let outside_folders = files.rust.iter().filter(|file| {
        !folders.iter().any(|folder| {
            file.path
                .starts_with(&format!("{}/", folder.trim_end_matches('/')))
        })
    });
    for file in outside_folders {
        for token in &file.tokens {
            if token.kind == TokenKind::Ident && file.token_text(token) == UNSAFE_KEYWORD {
                violations.push(line_violation(6, &file.path, token.line, &problem));
            }
        }
    }
    Ok(violations)
}
