use crate::checks::{Check, Violation, line_violation};
use crate::source_files::has_extension;
use crate::tracked_files;
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "conflict-markers",
    rule: 14,
    summary: "no tracked text file holds a conflict marker",
    limits: Some(
        "a line of seven equals signs in a Markdown file right under a line of text, where it underlines a \
         heading, and in a git repository the files git does not track",
    ),
    reads_docs: true,
    run,
};

const PROBLEM: &str = "holds a conflict marker; resolve the conflict";
const MARKER_LENGTH: usize = 7;
const MARKER_SIGNS_WITH_LABEL: &[char] = &['<', '>', '|'];
const DIVIDER_SIGN: char = '=';
const MARKDOWN_EXTENSION: &str = "md";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let mut violations = Vec::new();
    for file in tracked_files::read(workspace.root())? {
        let is_markdown = has_extension(&file.path, MARKDOWN_EXTENSION);
        let mut previous_line = "";
        for (index, line) in file.text.lines().enumerate() {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let underlines_heading = is_markdown && !previous_line.trim().is_empty();
            if is_labelled_marker(line) || (is_divider(line) && !underlines_heading) {
                violations.push(line_violation(14, &file.path, index + 1, PROBLEM));
            }
            previous_line = line;
        }
    }
    Ok(violations)
}

fn is_labelled_marker(line: &str) -> bool {
    MARKER_SIGNS_WITH_LABEL.iter().any(|&sign| {
        let marker = sign.to_string().repeat(MARKER_LENGTH);
        line.strip_prefix(&marker)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

fn is_divider(line: &str) -> bool {
    line.len() == MARKER_LENGTH && line.chars().all(|sign| sign == DIVIDER_SIGN)
}
