use crate::checks::{Check, Violation, line_violation};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "source-size",
    rule: 8,
    summary: "a source file stays within 500 lines, a test file within 800 and a crate within 20,000",
    limits: None,
    reads_docs: false,
    run,
};

const SOURCE_FILE_LIMIT: usize = 500;
const TEST_FILE_LIMIT: usize = 800;
const CRATE_LIMIT: usize = 20_000;
const TEST_FOLDERS: &[&str] = &["tests/", "benches/"];

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let files = workspace.source_files()?;
    let mut violations = Vec::new();
    for file in &files.rust {
        let is_test = file.crate_name.is_some()
            && TEST_FOLDERS
                .iter()
                .any(|folder| file.path_in_crate.starts_with(folder));
        let (kind, limit) = if is_test {
            ("test file", TEST_FILE_LIMIT)
        } else {
            ("source file", SOURCE_FILE_LIMIT)
        };
        let count = file.line_count();
        if count > limit {
            let problem = format!(
                "is past the limit; a {kind} stays within {limit} lines, and this one has {count}"
            );
            violations.push(line_violation(8, &file.path, limit + 1, &problem));
        }
    }
    for source_crate in &files.crates {
        let count: usize = files
            .rust
            .iter()
            .filter(|file| file.is_in_crate(&source_crate.name))
            .map(crate::source_files::SourceFile::line_count)
            .sum();
        if count > CRATE_LIMIT {
            violations.push(Violation {
                place: source_crate.folder.clone(),
                message: format!(
                    "rule 8: {} holds {count} lines of Rust; a crate stays within {CRATE_LIMIT} lines, \
                     and one that passes it is split along a concept",
                    source_crate.folder
                ),
            });
        }
    }
    Ok(violations)
}
