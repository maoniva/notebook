use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::dependency_graph::DependencyGraph;
use crate::tracked_files::git_output;

enum Readers {
    NoCrate,
    Crates(&'static [&'static str]),
    EveryCrate,
}

const CRATE_PARENT_FOLDERS: [&str; 2] = ["crates/", "apps/"];

const READERS_OF_PATHS_OUTSIDE_THE_CRATES: [(&str, Readers); 15] = [
    ("docs/", Readers::NoCrate),
    ("layers.toml", Readers::NoCrate),
    ("exceptions.txt", Readers::NoCrate),
    (".gitignore", Readers::NoCrate),
    (".claude/", Readers::NoCrate),
    ("services/", Readers::NoCrate),
    (
        "services/sync/wrangler.toml",
        Readers::Crates(&["sync-test-server"]),
    ),
    ("tools/", Readers::Crates(&["xtask"])),
    (
        "tools/protected-data-folders.txt",
        Readers::Crates(&["notebook-store", "xtask"]),
    ),
    (
        "tools/measuring-listener.py",
        Readers::Crates(&["notebook-measuring-build", "xtask"]),
    ),
    (
        "tools/worktree-scratch-folder.sh",
        Readers::Crates(&["notebook-test-support", "xtask"]),
    ),
    ("tools/verify.sh", Readers::EveryCrate),
    ("tools/ci-image/", Readers::EveryCrate),
    ("tools/setup-ci-linux.sh", Readers::EveryCrate),
    ("tools/install-nextest.sh", Readers::EveryCrate),
];

enum TestedCrates {
    Every {
        reason: String,
    },
    Some {
        base: String,
        changed: Vec<String>,
        dependents: Vec<String>,
    },
}

/// Prints the package arguments of the crates whose tests a change since the base can affect, on one line of standard
/// output, and why on standard error: `--workspace`, `-p <crate> ...` or an empty line.
pub fn run(root: &Path, arguments: &[String]) -> ExitCode {
    let tested = match arguments {
        [] => TestedCrates::Every {
            reason: "no base is named, as on a push".to_owned(),
        },
        [base] => match choose(root, base) {
            Ok(tested) => tested,
            Err(error) => {
                eprintln!("tested-crates: {error}");
                return ExitCode::FAILURE;
            }
        },
        _ => {
            eprint!("{}", usage());
            return ExitCode::FAILURE;
        }
    };
    print_tested(tested);
    ExitCode::SUCCESS
}

/// How to call `cargo xtask tested-crates`, and what it prints.
pub const fn usage() -> &'static str {
    "usage: cargo xtask tested-crates [<base>]\n  prints the package arguments of the crates that differ from the merge \
     base of HEAD and <base>, or whose tests read a file that does, and of the crates that depend on them; every \
     crate when no base is named or found, or when a file differs that every crate's build or tests may read\n"
}

fn print_tested(tested: TestedCrates) {
    match tested {
        TestedCrates::Every { reason } => {
            println!("--workspace");
            eprintln!("tested-crates: every crate, since {reason}");
        }
        TestedCrates::Some { base, changed, .. } if changed.is_empty() => {
            println!();
            eprintln!(
                "tested-crates: no crate, since no crate or file its tests read differs from {base}"
            );
        }
        TestedCrates::Some {
            base,
            changed,
            dependents,
        } => {
            let mut tested: Vec<&String> = changed.iter().chain(&dependents).collect();
            tested.sort();
            let arguments: Vec<String> = tested.iter().map(|name| format!("-p {name}")).collect();
            println!("{}", arguments.join(" "));
            let dependents = if dependents.is_empty() {
                "none".to_owned()
            } else {
                dependents.join(", ")
            };
            eprintln!(
                "tested-crates: these crates, or files their tests read, differ from {base}: {}; these depend on \
                 them: {dependents}",
                changed.join(", ")
            );
        }
    }
}

fn choose(root: &Path, base: &str) -> Result<TestedCrates, String> {
    let every = |reason: String| Ok(TestedCrates::Every { reason });
    let Some(merge_base) = git_output(root, &["merge-base", "HEAD", base]) else {
        return every(format!("the base {base} has no merge base with HEAD here"));
    };
    let Some(paths) = changed_paths(root, merge_base.trim()) else {
        return every(format!("git cannot list the paths that differ from {base}"));
    };
    let mut changed: Vec<String> = Vec::new();
    let mut in_crate_folders: Vec<&str> = Vec::new();
    for path in &paths {
        match readers_of_path_outside_the_crates(path) {
            None => in_crate_folders.push(path),
            Some(Readers::NoCrate) => {}
            Some(Readers::Crates(readers)) => {
                changed.extend(readers.iter().map(|&name| name.to_owned()));
            }
            Some(Readers::EveryCrate) => {
                return every(format!(
                    "{path} differs from {base} and every crate's build or tests may read it"
                ));
            }
        }
    }
    let graph = DependencyGraph::read(root)?;
    let member_folders = relative_member_folders(root, &graph);
    for path in in_crate_folders {
        let Some(member) = member_of_path(&member_folders, path) else {
            return every(format!("{path} differs from {base} and is in no crate"));
        };
        changed.push(member);
    }
    if let Some(missing) = changed.iter().find(|name| !graph.members().contains(name)) {
        return every(format!(
            "{missing}, whose tests read files outside it, is not a crate of the workspace"
        ));
    }
    changed.sort();
    changed.dedup();
    let dependents = (graph.members().iter())
        .filter(|member| !changed.contains(member))
        .filter(|member| {
            (graph.members_reached(member).iter()).any(|(reached, _)| changed.contains(reached))
        })
        .cloned()
        .collect();
    Ok(TestedCrates::Some {
        base: base.to_owned(),
        changed,
        dependents,
    })
}

fn changed_paths(root: &Path, merge_base: &str) -> Option<Vec<String>> {
    let listing = git_output(
        root,
        &[
            "diff",
            "-z",
            "--name-only",
            "--no-renames",
            merge_base,
            "HEAD",
        ],
    )?;
    Some(
        (listing.split('\0'))
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}

fn readers_of_path_outside_the_crates(path: &str) -> Option<&'static Readers> {
    if (CRATE_PARENT_FOLDERS.iter()).any(|folder| path.starts_with(folder)) {
        return None;
    }
    let markdown = Path::new(path)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("md"));
    if markdown && !path.contains('/') {
        return Some(&Readers::NoCrate);
    }
    let holds_path =
        |entry: &str| path == entry || (entry.ends_with('/') && path.starts_with(entry));
    let entry = (READERS_OF_PATHS_OUTSIDE_THE_CRATES.iter())
        .filter(|(entry, _)| holds_path(entry))
        .max_by_key(|(entry, _)| entry.len());
    Some(entry.map_or(&Readers::EveryCrate, |(_, readers)| readers))
}

fn relative_member_folders(root: &Path, graph: &DependencyGraph) -> Vec<(String, PathBuf)> {
    let canonical_root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    (graph.member_folders().iter())
        .filter_map(|(name, folder)| {
            let relative = (folder.strip_prefix(root).ok())
                .or_else(|| folder.strip_prefix(&canonical_root).ok())?;
            Some((name.clone(), relative.to_owned()))
        })
        .collect()
}

fn member_of_path(member_folders: &[(String, PathBuf)], path: &str) -> Option<String> {
    (member_folders.iter())
        .filter(|(_, folder)| Path::new(path).starts_with(folder))
        .max_by_key(|(_, folder)| folder.components().count())
        .map(|(name, _)| name.clone())
}
