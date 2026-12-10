use std::path::Path;

use crate::checks::{Check, Violation, line_violation};
use crate::source_files::{SourceFile, has_extension};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "protected-data-folders",
    rule: 19,
    summary: "no code names a protected data folder but its one list, and every script under tools/ that names a \
              data home, a library file or a key store uses the guard",
    limits: Some(
        "a folder's name built from pieces at run time, a name of the app identifier's start written with no / \
         beside it (an argument to Path::join), a # inside a string of a shell or Python file, which is taken \
         for a comment, whether a script passes each path it handles to the guard, and scripts outside tools/ or \
         not ending in .sh or .py",
    ),
    reads_docs: false,
    run,
};

const LIST_FILE: &str = "tools/protected-data-folders.txt";
const IDENTIFIER_MARK: &str = "identifier";
const SCANNED_FOLDERS: &[&str] = &["tools/", "xtask/", "crates/", "apps/"];
const WORKFLOWS_FOLDER: &str = ".github/workflows";
const SKIPPED_EXTENSIONS: &[&str] = &["md"];
const HASH_COMMENT_EXTENSIONS: &[&str] = &["sh", "py", "toml", "yml", "yaml"];
const RUST_EXTENSION: &str = "rs";
const SHELL_EXTENSION: &str = "sh";
const PYTHON_EXTENSION: &str = "py";
const SCRIPTS_FOLDER: &str = "tools/";
const GUARD_FILES: &[&str] = &[
    "tools/protected-data-folders.sh",
    "tools/protected_data_folders.py",
];
const SHELL_GUARD: &str = "protected-data-folders.sh";
const SHELL_GUARD_CALLS: &[&str] = &["refuse_protected_data_folder", "use_scratch_data_home"];
const PYTHON_GUARD: &str = "protected_data_folders";
const PYTHON_GUARD_CALL: &str = "refuse_protected_data_folder(";
const GUARDED_WORDS: &[(&str, &str)] = &[
    ("XDG_DATA_HOME", "a data home"),
    (".local/share", "a data home"),
    ("Application Support", "a data home"),
    ("data folder", "a data folder"),
    ("library.sqlite", "a library file"),
    ("library file", "a library file"),
    ("--library", "a library file"),
    ("library-keys", "a key store"),
    ("config/sync-server", "the sync server's address file"),
    (":-/var/tmp", "a folder it was given"),
    (":-$worktree_scratch_folder", "a folder it was given"),
];

struct Prefix {
    text: String,
    is_identifier_start: bool,
}

struct CodeLine {
    number: usize,
    text: String,
}

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let prefixes = read_prefixes(workspace.root())?;
    let source_files = workspace.source_files()?;
    let mut violations = Vec::new();
    let scanned = source_files
        .rust
        .iter()
        .chain(&source_files.other)
        .filter(|file| {
            SCANNED_FOLDERS
                .iter()
                .any(|folder| file.path.starts_with(folder))
        })
        .filter(|file| file.path != LIST_FILE)
        .filter(|file| {
            !SKIPPED_EXTENSIONS
                .iter()
                .any(|extension| has_extension(&file.path, extension))
        });
    for file in scanned {
        let lines = code_lines(file);
        violations.extend(named_folders(&file.path, &lines, &prefixes));
        violations.extend(unguarded_script(&file.path, &lines));
    }
    for (path, text) in workflow_files(workspace.root())? {
        let lines = hash_commented_lines(&text);
        violations.extend(named_folders(&path, &lines, &prefixes));
    }
    Ok(violations)
}

/// The starts of the names of the protected data folders, read from the one list.
pub fn protected_folder_name_starts(root: &Path) -> Result<Vec<String>, String> {
    Ok(read_prefixes(root)?
        .into_iter()
        .map(|prefix| prefix.text)
        .collect())
}

fn read_prefixes(root: &Path) -> Result<Vec<Prefix>, String> {
    let text = std::fs::read_to_string(root.join(LIST_FILE)).map_err(|error| {
        format!("cannot read {LIST_FILE}, the list of the protected data folders: {error}")
    })?;
    let prefixes: Vec<Prefix> = text
        .lines()
        .filter_map(|line| {
            let mut words = line.split('#').next()?.split_whitespace();
            let start = words.next()?;
            Some(Prefix {
                text: start.to_owned(),
                is_identifier_start: words.next() == Some(IDENTIFIER_MARK),
            })
        })
        .collect();
    if prefixes.is_empty() {
        return Err(format!("{LIST_FILE} names no protected data folder"));
    }
    Ok(prefixes)
}

fn workflow_files(root: &Path) -> Result<Vec<(String, String)>, String> {
    let Ok(entries) = std::fs::read_dir(root.join(WORKFLOWS_FOLDER)) else {
        return Ok(Vec::new());
    };
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read {WORKFLOWS_FOLDER}: {error}"))?;
        let path = format!("{WORKFLOWS_FOLDER}/{}", entry.file_name().to_string_lossy());
        if let Ok(text) = std::fs::read_to_string(entry.path()) {
            files.push((path, text));
        }
    }
    files.sort();
    Ok(files)
}

fn code_lines(file: &SourceFile) -> Vec<CodeLine> {
    if has_extension(&file.path, RUST_EXTENSION) {
        return file
            .code_tokens()
            .iter()
            .flat_map(|token| {
                file.token_text(token)
                    .lines()
                    .enumerate()
                    .map(|(index, text)| CodeLine {
                        number: token.line + index,
                        text: text.to_owned(),
                    })
            })
            .collect();
    }
    let has_hash_comments = Path::new(&file.path).extension().is_none()
        || HASH_COMMENT_EXTENSIONS
            .iter()
            .any(|extension| has_extension(&file.path, extension));
    if has_hash_comments {
        hash_commented_lines(&file.text)
    } else {
        (1..)
            .zip(file.text.lines())
            .map(|(number, text)| CodeLine {
                number,
                text: text.to_owned(),
            })
            .collect()
    }
}

fn hash_commented_lines(text: &str) -> Vec<CodeLine> {
    (1..)
        .zip(text.lines())
        .map(|(number, line)| {
            let comment_start = line.char_indices().find(|&(index, character)| {
                character == '#' && line[..index].chars().last().is_none_or(char::is_whitespace)
            });
            CodeLine {
                number,
                text: comment_start
                    .map_or(line, |(index, _)| &line[..index])
                    .to_owned(),
            }
        })
        .collect()
}

fn named_folders(path: &str, lines: &[CodeLine], prefixes: &[Prefix]) -> Vec<Violation> {
    let mut violations = Vec::new();
    for line in lines {
        for prefix in prefixes {
            for (start, _) in line.text.match_indices(&prefix.text) {
                let name = folder_name_at(&line.text[start..]);
                let in_path = line.text[..start].ends_with('/')
                    || line.text[start + name.len()..].starts_with('/');
                let problem = if !prefix.is_identifier_start {
                    format!(
                        "names {name}, a protected data folder; only {LIST_FILE} names one, and code reads the list"
                    )
                } else if in_path {
                    format!(
                        "names {name}, a protected data folder, as a folder in a path; a tool takes the folder its \
                         program makes from a scratch data home, and never writes its name"
                    )
                } else {
                    continue;
                };
                violations.push(line_violation(19, path, line.number, &problem));
            }
        }
    }
    violations
}

fn folder_name_at(text: &str) -> &str {
    let end = text
        .find(|character: char| {
            !(character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_'))
        })
        .unwrap_or(text.len());
    &text[..end]
}

fn unguarded_script(path: &str, lines: &[CodeLine]) -> Option<Violation> {
    let is_shell = has_extension(path, SHELL_EXTENSION);
    let is_python = has_extension(path, PYTHON_EXTENSION);
    if !path.starts_with(SCRIPTS_FOLDER) || GUARD_FILES.contains(&path) || !(is_shell || is_python)
    {
        return None;
    }
    let (line, (word, what)) = lines.iter().find_map(|line| {
        GUARDED_WORDS
            .iter()
            .find(|(word, _)| line.text.contains(word))
            .map(|found| (line, found))
    })?;
    let names = |text: &str| lines.iter().any(|line| line.text.contains(text));
    let uses_guard = if is_shell {
        names(SHELL_GUARD) && SHELL_GUARD_CALLS.iter().any(|call| names(call))
    } else {
        names(PYTHON_GUARD) && names(PYTHON_GUARD_CALL)
    };
    (!uses_guard).then(|| {
        line_violation(
            19,
            path,
            line.number,
            &format!(
                "names {what} ({word}) but does not use the guard of the protected data folders: source \
                 tools/{SHELL_GUARD} and call {} or {}, or import refuse_protected_data_folder from \
                 tools/{PYTHON_GUARD}.py",
                SHELL_GUARD_CALLS[0], SHELL_GUARD_CALLS[1]
            ),
        )
    })
}
