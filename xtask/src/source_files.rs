use std::path::Path;

use ra_ap_rustc_lexer::{FrontmatterAllowed, LiteralKind, TokenKind};

const SKIPPED_FOLDER: &str = "target";
const RUST_EXTENSION: &str = "rs";

/// Every file of the workspace that the source checks read, with the crate each belongs to.
#[derive(Debug)]
pub struct SourceFiles {
    /// The Rust files, ordered by path.
    pub rust: Vec<SourceFile>,
    /// Every other file, ordered by path.
    pub other: Vec<SourceFile>,
    /// The crates, ordered by folder.
    pub crates: Vec<SourceCrate>,
}

/// One crate: a folder that holds a `Cargo.toml` with a `[package]`.
#[derive(Debug, Clone)]
pub struct SourceCrate {
    /// The package name.
    pub name: String,
    /// The folder, relative to the workspace root, with `/` between names.
    pub folder: String,
}

/// One file under the workspace root.
#[derive(Debug)]
pub struct SourceFile {
    /// The path relative to the workspace root, with `/` between names.
    pub path: String,
    /// The file's text.
    pub text: String,
    /// The crate whose folder holds the file, if any.
    pub crate_name: Option<String>,
    /// The file's path relative to its crate's folder, or to the root when it is in no crate.
    pub path_in_crate: String,
    /// The file's tokens in order, with whitespace and comments. Empty for a file that is not Rust.
    pub tokens: Vec<SourceToken>,
}

/// One token of a Rust file.
#[derive(Debug, Clone, Copy)]
pub struct SourceToken {
    /// What the lexer found.
    pub kind: TokenKind,
    /// Where the token starts, in bytes from the start of the file.
    pub start: usize,
    /// Where the token ends, in bytes from the start of the file.
    pub end: usize,
    /// The line the token starts on, counted from 1.
    pub line: usize,
}

impl SourceFile {
    /// The text of one token.
    pub fn token_text(&self, token: &SourceToken) -> &str {
        &self.text[token.start..token.end]
    }

    /// The tokens that are neither whitespace nor comments.
    pub fn code_tokens(&self) -> Vec<SourceToken> {
        self.tokens
            .iter()
            .filter(|token| !is_trivia(token.kind))
            .copied()
            .collect()
    }

    /// Whether the file belongs to the crate of that name.
    pub fn is_in_crate(&self, name: &str) -> bool {
        self.crate_name.as_deref() == Some(name)
    }

    /// The text inside the quotes of a string literal token, or `None` for any other token.
    pub fn string_contents(&self, token: &SourceToken) -> Option<&str> {
        let TokenKind::Literal { kind, .. } = token.kind else {
            return None;
        };
        if !matches!(
            kind,
            LiteralKind::Str { .. }
                | LiteralKind::RawStr { .. }
                | LiteralKind::ByteStr { .. }
                | LiteralKind::RawByteStr { .. }
                | LiteralKind::CStr { .. }
                | LiteralKind::RawCStr { .. }
        ) {
            return None;
        }
        let text = self.token_text(token);
        let opening = text.find('"')?;
        let closing = text.rfind('"')?;
        text.get(opening + 1..closing)
    }

    /// The number of lines in the file.
    pub fn line_count(&self) -> usize {
        self.text.lines().count()
    }
}

/// Whether the path's file name ends in the extension, which is given without its dot, in any case.
pub fn has_extension(path: &str, extension: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(extension))
}

/// Whether a token is whitespace or a comment.
pub const fn is_trivia(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Whitespace | TokenKind::LineComment { .. } | TokenKind::BlockComment { .. }
    )
}

impl SourceFiles {
    /// Reads every file under the root, except in folders named `target` or starting with a dot.
    pub fn read(root: &Path) -> Result<Self, String> {
        let mut paths = Vec::new();
        collect_paths(root, "", &mut paths)?;
        paths.sort();
        let crates = read_crates(root, &paths)?;
        let mut files = Self {
            rust: Vec::new(),
            other: Vec::new(),
            crates,
        };
        for path in paths {
            let Ok(text) = std::fs::read_to_string(root.join(&path)) else {
                continue;
            };
            let is_rust = has_extension(&path, RUST_EXTENSION);
            let file = files.source_file(path, text, is_rust);
            if is_rust {
                files.rust.push(file);
            } else {
                files.other.push(file);
            }
        }
        Ok(files)
    }

    fn source_file(&self, path: String, text: String, is_rust: bool) -> SourceFile {
        let owner = self
            .crates
            .iter()
            .filter(|source_crate| path.starts_with(&format!("{}/", source_crate.folder)))
            .max_by_key(|source_crate| source_crate.folder.len());
        let path_in_crate = owner.map_or_else(
            || path.clone(),
            |source_crate| path[source_crate.folder.len() + 1..].to_owned(),
        );
        let tokens = if is_rust { tokenize(&text) } else { Vec::new() };
        SourceFile {
            crate_name: owner.map(|source_crate| source_crate.name.clone()),
            path_in_crate,
            path,
            text,
            tokens,
        }
    }
}

fn collect_paths(root: &Path, folder: &str, paths: &mut Vec<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(root.join(folder))
        .map_err(|error| format!("cannot read the folder {folder:?}: {error}"))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read the folder {folder:?}: {error}"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        let file_type = entry
            .file_type()
            .map_err(|error| format!("cannot read {path}: {error}"))?;
        if file_type.is_dir() {
            if name != SKIPPED_FOLDER && !name.starts_with('.') {
                collect_paths(root, &path, paths)?;
            }
        } else if file_type.is_file() {
            paths.push(path);
        }
    }
    Ok(())
}

fn read_crates(root: &Path, paths: &[String]) -> Result<Vec<SourceCrate>, String> {
    let mut crates = Vec::new();
    for path in paths {
        let folder = match path.strip_suffix("/Cargo.toml") {
            Some(folder) => folder,
            None if path == "Cargo.toml" => "",
            None => continue,
        };
        let text = std::fs::read_to_string(root.join(path))
            .map_err(|error| format!("cannot read {path}: {error}"))?;
        let manifest: toml::Table =
            toml::from_str(&text).map_err(|error| format!("{path}: {error}"))?;
        let name = manifest
            .get("package")
            .and_then(|package| package.get("name"))
            .and_then(toml::Value::as_str);
        if let (Some(name), false) = (name, folder.is_empty()) {
            crates.push(SourceCrate {
                name: name.to_owned(),
                folder: folder.to_owned(),
            });
        }
    }
    Ok(crates)
}

fn tokenize(text: &str) -> Vec<SourceToken> {
    let mut tokens = Vec::new();
    let mut start = 0;
    let mut line = 1;
    for token in ra_ap_rustc_lexer::tokenize(text, FrontmatterAllowed::No) {
        let end = start + token.len as usize;
        tokens.push(SourceToken {
            kind: token.kind,
            start,
            end,
            line,
        });
        line += text[start..end].matches('\n').count();
        start = end;
    }
    tokens
}
