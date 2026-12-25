use std::collections::BTreeMap;
use std::path::Path;

use crate::source_files::has_extension;
use crate::tracked_files::{git_output, is_repository_top};
use crate::version_lists::{
    LIBRARY_CRATE_FOLDER, SCHEMA_HASHES_SOURCE, folder_names, holds_library_crate, read_optional,
    schema_hashes,
};

const DECISION_RECORDS_FOLDER: &str = "docs/adr";
const OPEN_QUESTIONS_FOLDER: &str = "docs/open-questions";
const CHECKS_FOLDER: &str = "xtask/src/checks";
const SYNC_TABLES_SOURCE: &str = "crates/notebook-sync/src/sync_tables.rs";
const BRANCHES_BUILT_TOGETHER: [&str; 3] = [
    "refs/remotes/origin/main",
    "refs/remotes/origin/phase-*",
    "refs/remotes/origin/spec-*",
];
const REMOTE_REFS: &str = "refs/remotes/";
const CHECK_NAME_FIELD: &str = "    name: \"";
const CHECK_RULE_FIELD: &str = "    rule: ";
const CHECK_FIELDS_PATTERN: &str = "^    (name|rule): ";
const SYNC_STEPS_FIELD: &str = "steps: &[";
const SYNC_FILE_PART_DECLARATION: &str = "SYNC_FILE_PART";
const SOURCES_OF_NUMBERS: [&str; 5] = [
    SCHEMA_HASHES_SOURCE,
    SYNC_TABLES_SOURCE,
    DECISION_RECORDS_FOLDER,
    OPEN_QUESTIONS_FOLDER,
    CHECKS_FOLDER,
];

/// A kind of number that is raised by hand, so that two branches built at the same time can take one number for
/// two different things.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NumberKind {
    /// A library file version, which `SCHEMA_HASHES` gives the hash of its tables.
    LibraryFileVersion,
    /// A step of the sync file part, whose SQL is in `notebook-sync`'s module of statements.
    SyncFilePartStep,
    /// A decision record of `docs/adr/`.
    DecisionRecord,
    /// An open question of `docs/open-questions/`.
    OpenQuestion,
    /// A rule of `docs/architecture.md`, which its checks name.
    Rule,
}

impl NumberKind {
    /// The kind and the number, as a message names them.
    pub fn describe(self, number: &str) -> String {
        let kind = match self {
            Self::LibraryFileVersion => "library file version",
            Self::SyncFilePartStep => "sync file part step",
            Self::DecisionRecord => "decision record",
            Self::OpenQuestion => "open question",
            Self::Rule => "rule",
        };
        format!("{kind} {number}")
    }

    /// What a number of this kind means, as a message says it.
    pub fn describe_meanings(self, meanings: &[String]) -> String {
        let prefix = match self {
            Self::LibraryFileVersion => "the tables of hash ",
            Self::SyncFilePartStep => "the SQL of fingerprint ",
            Self::DecisionRecord | Self::OpenQuestion => "",
            Self::Rule if meanings.len() > 1 => "the checks ",
            Self::Rule => "the check ",
        };
        format!("{prefix}{}", meanings.join(" and "))
    }

    /// Whether one tree may give a number of this kind only one meaning, as one file name.
    pub const fn takes_one_meaning(self) -> bool {
        matches!(self, Self::DecisionRecord | Self::OpenQuestion)
    }
}

/// Each number of each kind a tree takes, with what it means there.
pub type NumberClaims = BTreeMap<(NumberKind, String), Vec<String>>;

/// The files a tree holds: the working tree under a root, or a commit a ref names, read with git.
pub enum Tree<'a> {
    /// The files under the root as they are now.
    Working(&'a Path),
    /// The files of a ref, such as `refs/remotes/origin/main`, read without checking it out.
    Branch {
        /// The root of the repository.
        root: &'a Path,
        /// The full name of the ref.
        reference: &'a str,
    },
}

impl Tree<'_> {
    fn read(&self, path: &str) -> Result<Option<String>, String> {
        match self {
            Self::Working(root) => read_optional(root, path),
            Self::Branch { root, reference } => {
                Ok(git_output(root, &["show", &format!("{reference}:{path}")]))
            }
        }
    }

    fn names(&self, folder: &str) -> Result<Vec<String>, String> {
        match self {
            Self::Working(root) => folder_names(root, folder),
            Self::Branch { root, reference } => {
                let listing = git_output(
                    root,
                    &["ls-tree", "--name-only", reference, &format!("{folder}/")],
                );
                Ok(listing
                    .unwrap_or_default()
                    .lines()
                    .filter_map(|path| Some(path.rsplit_once('/')?.1.to_owned()))
                    .collect())
            }
        }
    }

    fn check_fields(&self) -> Result<Vec<String>, String> {
        let Self::Branch { root, reference } = self else {
            let mut texts = Vec::new();
            for name in self.names(CHECKS_FOLDER)? {
                if has_extension(&name, "rs") {
                    texts.extend(self.read(&format!("{CHECKS_FOLDER}/{name}"))?);
                }
            }
            return Ok(texts);
        };
        let found = git_output(
            root,
            &[
                "grep",
                "-E",
                "-e",
                CHECK_FIELDS_PATTERN,
                reference,
                "--",
                CHECKS_FOLDER,
            ],
        );
        let mut files: BTreeMap<String, String> = BTreeMap::new();
        for line in found.unwrap_or_default().lines() {
            let mut parts = line.splitn(3, ':');
            if let (Some(_), Some(path), Some(text)) = (parts.next(), parts.next(), parts.next()) {
                let file = files.entry(path.to_owned()).or_default();
                file.push_str(text);
                file.push('\n');
            }
        }
        Ok(files.into_values().collect())
    }
}

/// The refs of the branches built at the same time as this one, `origin/main`, `origin/phase-*` and
/// `origin/spec-*`, leaving out each that `HEAD` already holds. None when the root is not the top of a git repository.
pub fn branches_built_beside(root: &Path) -> Vec<String> {
    if !is_repository_top(root) {
        return Vec::new();
    }
    let mut arguments = vec!["for-each-ref", "--format=%(refname)"];
    arguments.extend(BRANCHES_BUILT_TOGETHER);
    git_output(root, &arguments)
        .unwrap_or_default()
        .lines()
        .filter(|reference| {
            git_output(root, &["merge-base", "--is-ancestor", reference, "HEAD"]).is_none()
        })
        .map(str::to_owned)
        .collect()
}

/// The short name of a remote-tracking ref, such as `origin/main`.
pub fn branch_name(reference: &str) -> &str {
    reference.strip_prefix(REMOTE_REFS).unwrap_or(reference)
}

/// Fails when the root is a git repository that holds `crates/notebook-store` and a file or folder the numbers are
/// read from is not there, since it has moved and the numbers would be compared silently without it.
pub fn require_sources_of_numbers(root: &Path) -> Result<(), String> {
    if !holds_library_crate(root) {
        return Ok(());
    }
    SOURCES_OF_NUMBERS
        .iter()
        .find(|path| !root.join(path).exists())
        .map_or(Ok(()), |missing| {
            Err(format!(
                "{missing} is missing from a git repository that holds {LIBRARY_CRATE_FOLDER}, so the numbers \
                 it holds cannot be compared"
            ))
        })
}

/// Every number of every kind the tree takes.
pub fn claims(tree: &Tree) -> Result<NumberClaims, String> {
    let mut claims = NumberClaims::new();
    let mut claim = |kind: NumberKind, number: String, meaning: String| {
        claims.entry((kind, number)).or_default().push(meaning);
    };
    if let Some((_, hashes)) = tree
        .read(SCHEMA_HASHES_SOURCE)?
        .as_deref()
        .and_then(schema_hashes)
    {
        for line in hashes {
            claim(
                NumberKind::LibraryFileVersion,
                line.number.to_string(),
                line.meaning,
            );
        }
    }
    for (step, fingerprint) in
        sync_file_part_steps(&tree.read(SYNC_TABLES_SOURCE)?.unwrap_or_default())?
    {
        claim(NumberKind::SyncFilePartStep, step.to_string(), fingerprint);
    }
    for (kind, folder) in [
        (NumberKind::DecisionRecord, DECISION_RECORDS_FOLDER),
        (NumberKind::OpenQuestion, OPEN_QUESTIONS_FOLDER),
    ] {
        let mut names = tree.names(folder)?;
        names.sort();
        for name in names {
            if let Some(number) = numbered_document(&name) {
                claim(kind, number.to_owned(), format!("{folder}/{name}"));
            }
        }
    }
    for fields in tree.check_fields()? {
        if let Some((rule, name)) = check_rule(&fields) {
            claim(NumberKind::Rule, rule, name);
        }
    }
    for meanings in claims.values_mut() {
        meanings.sort();
    }
    Ok(claims)
}

fn numbered_document(name: &str) -> Option<&str> {
    let (number, _) = name.strip_suffix(".md")?.split_once('-')?;
    (!number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())).then_some(number)
}

fn check_rule(text: &str) -> Option<(String, String)> {
    let name = text
        .lines()
        .find_map(|line| line.strip_prefix(CHECK_NAME_FIELD)?.strip_suffix("\","))?;
    let rule = text
        .lines()
        .find_map(|line| line.strip_prefix(CHECK_RULE_FIELD)?.strip_suffix(','))?;
    Some((rule.to_owned(), name.to_owned()))
}

fn sync_file_part_steps(text: &str) -> Result<Vec<(usize, String)>, String> {
    if !text.contains(SYNC_FILE_PART_DECLARATION) {
        return Ok(Vec::new());
    }
    let steps: Vec<(usize, String)> = text
        .split_once(SYNC_STEPS_FIELD)
        .and_then(|(_, rest)| Some(rest.split_once(']')?.0))
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .enumerate()
        .filter_map(|(index, name)| {
            let start_marker = format!("const {name}: &str = \"");
            let start = text.find(&start_marker)? + start_marker.len();
            let length = text[start..].find("\";")?;
            Some((
                index + 1,
                format!("{:08x}", fingerprint(&text[start..start + length])),
            ))
        })
        .collect();
    if steps.is_empty() {
        return Err(format!(
            "{SYNC_TABLES_SOURCE} declares SYNC_FILE_PART, but none of its steps could be read from a list \
             `steps: &[...]` of consts written as one string each"
        ));
    }
    Ok(steps)
}

fn fingerprint(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |hash: u32, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}
