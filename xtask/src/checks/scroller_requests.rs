use ra_ap_rustc_lexer::TokenKind;

use crate::checks::{Check, Violation, line_violation};
use crate::layers_file::Placement;
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "scroller-requests",
    rule: 11,
    summary: "only the interface kit talks to the host about scrolling",
    limits: None,
    reads_docs: false,
    run,
};

const SCROLLER_NAMES: &[&str] = &["Scroller", "SetScroller", "RemoveScroller", "ScrollerMoved"];
const PROBLEM: &str =
    "names a host's scroller; only the interface kit talks to the host about scrolling";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let mut violations = Vec::new();
    for file in &workspace.source_files()?.rust {
        let Some(crate_name) = file.crate_name.as_deref() else {
            continue;
        };
        let host_side = layers.is_kit(crate_name)
            || layers.is_tool(crate_name)
            || matches!(
                layers.placement(crate_name),
                Some(Placement::Adapter | Placement::TestOnly)
            );
        if host_side {
            continue;
        }
        for token in file.code_tokens() {
            if token.kind == TokenKind::Ident && SCROLLER_NAMES.contains(&file.token_text(&token)) {
                violations.push(line_violation(11, &file.path, token.line, PROBLEM));
            }
        }
    }
    Ok(violations)
}
