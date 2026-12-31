mod app_identifiers;
mod blocking_work;
mod comments;
mod conflict_markers;
mod database_queries;
mod drawn_expectations;
mod glossary_names;
mod graphite_switch;
mod handle_escapes;
mod heavy_libraries;
mod host_platform_readers;
mod kit_crates;
mod layer_order;
mod layer_picture;
mod layers_file;
mod library_versions;
mod lint_markers;
mod named_dependencies;
mod no_settings;
mod not_yet_rows;
mod part_timing_switch;
mod platform_checks;
mod platforms;
mod program_main;
mod protected_data_folders;
mod queued_builds;
mod scroller_requests;
mod shared_numbers;
mod source_size;
mod sync_engine;
mod sync_exports;
mod task_rows;
mod tuple_parameters;
mod unsafe_folders;

use crate::workspace::Workspace;

/// One check of the workspace against a rule of `docs/architecture.md`.
///
/// To add a check, write a module under `checks/` with a function of this shape and add its `Check` to `ALL`.
pub struct Check {
    /// The name that `cargo xtask check <name>` and `exceptions.txt` use.
    pub name: &'static str,
    /// The rule's number in `docs/architecture.md`.
    pub rule: u8,
    /// What the check enforces, in one line.
    pub summary: &'static str,
    /// What the check leaves out, printed after its result, if it leaves out anything a reader could expect.
    pub limits: Option<&'static str>,
    /// Whether the check reads a Markdown file, so that `cargo xtask check --docs` runs it.
    pub reads_docs: bool,
    /// Finds every place that breaks the rule, or says why the check could not run.
    pub run: fn(&Workspace) -> Result<Vec<Violation>, String>,
}

/// One place that breaks a check's rule.
#[derive(Debug, PartialEq, Eq)]
pub struct Violation {
    /// Where the rule is broken, in the form an exception names it, such as `notebook-view -> notebook-app`.
    pub place: String,
    /// What is wrong, naming the rule.
    pub message: String,
}

/// Every check, in the order `cargo xtask check` runs them.
pub const ALL: &[Check] = &[
    layers_file::CHECK,
    layer_order::CHECK,
    kit_crates::CHECK,
    heavy_libraries::CHECK,
    graphite_switch::CHECK,
    part_timing_switch::CHECK,
    layer_picture::CHECK,
    database_queries::CHECK,
    platform_checks::CHECK,
    unsafe_folders::CHECK,
    platforms::CHECK,
    source_size::CHECK,
    lint_markers::CHECK,
    comments::CHECK,
    scroller_requests::CHECK,
    sync_engine::CHECK,
    conflict_markers::CHECK,
    task_rows::CHECK,
    queued_builds::CHECK,
    program_main::CHECK,
    app_identifiers::CHECK,
    tuple_parameters::CHECK,
    library_versions::CHECK,
    shared_numbers::CHECK,
    protected_data_folders::CHECK,
    glossary_names::CHECK,
    drawn_expectations::CHECK,
    sync_exports::CHECK,
    named_dependencies::CHECK,
    not_yet_rows::CHECK,
    handle_escapes::CHECK,
    blocking_work::CHECK,
    no_settings::CHECK,
    host_platform_readers::CHECK,
];

/// The place a dependency from one crate on another is named by.
pub fn dependency_place(from: &str, to: &str) -> String {
    format!("{from} -> {to}")
}

/// How the first crate of a chain of dependencies comes to depend on the last, for a failure's message.
pub fn how_chain_reaches(chain: &[String]) -> String {
    let (member, reached) = (&chain[0], &chain[chain.len() - 1]);
    if chain.len() == 2 {
        format!("{member} depends on {reached}")
    } else {
        format!("{member} reaches {reached} through {}", chain.join(" -> "))
    }
}

/// A violation at one line of a file. The place is the file, which stays the same when unrelated lines move, and
/// the message starts with the rule and the file and line.
pub fn line_violation(rule: u8, path: &str, line: usize, problem: &str) -> Violation {
    Violation {
        place: path.to_owned(),
        message: format!("rule {rule}: {path}:{line} {problem}"),
    }
}
