use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use serde::Deserialize;

use crate::checks::{Check, Violation};
use crate::dependency_graph::DependencyGraph;
use crate::layers_file::{Layers, Placement};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "platforms",
    rule: 7,
    summary: "every crate but the adapters compiles for the web and Android, and with them for macOS and iOS",
    limits: Some(
        "linking a program, the targets x86_64-apple-darwin and aarch64-apple-ios-sim, the programs, the tools \
         and the test-only crates but the platform crates, Objective-C method names in defined classes, which system versions have an \
         API, and running (docs/research/apple-check-from-linux.md)",
    ),
    reads_docs: false,
    run,
};

struct Platform {
    name: &'static str,
    target: &'static str,
    checks_adapters: bool,
}

const PLATFORMS: &[Platform] = &[
    Platform {
        name: "the web",
        target: "wasm32-unknown-unknown",
        checks_adapters: false,
    },
    Platform {
        name: "Android",
        target: "aarch64-linux-android",
        checks_adapters: false,
    },
    Platform {
        name: "macOS",
        target: "aarch64-apple-darwin",
        checks_adapters: true,
    },
    Platform {
        name: "iOS",
        target: "aarch64-apple-ios",
        checks_adapters: true,
    },
];

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let graph = workspace.dependency_graph()?;
    let mut violations = Vec::new();
    for platform in PLATFORMS {
        let crates = crates_checked(layers, graph, platform);
        let outcome = lint_for_target(workspace.root(), graph, platform.target, &crates)?;
        for crate_name in &crates {
            if !outcome.compiled.contains(crate_name) {
                violations.push(Violation {
                    place: format!("{crate_name} for {}", platform.target),
                    message: failure_message(crate_name, platform, &outcome),
                });
            }
        }
    }
    Ok(violations)
}

fn crates_checked(layers: &Layers, graph: &DependencyGraph, platform: &Platform) -> Vec<String> {
    let top_layer = layers.top_layer();
    graph
        .members()
        .iter()
        .filter(|member| match layers.placement(member) {
            Some(Placement::Layer(number)) => number < top_layer,
            Some(Placement::Adapter) => platform.checks_adapters,
            Some(Placement::TestOnly) => {
                platform.checks_adapters && layers.is_platform_crate(member)
            }
            None => false,
        })
        .cloned()
        .collect()
}

fn failure_message(crate_name: &str, platform: &Platform, outcome: &LintOutcome) -> String {
    let failure = format!(
        "rule 7: {crate_name} does not compile for {} ({})",
        platform.name, platform.target
    );
    match outcome.first_errors.get(crate_name) {
        Some(error) => format!("{failure}: {error}"),
        None if !outcome.failed_build_scripts.is_empty() => format!(
            "{failure}, because the build script of {} fails",
            outcome.failed_build_scripts.join(", ")
        ),
        None if outcome.first_errors.is_empty() => format!(
            "{failure}; run cargo clippy --target {} --package {crate_name} to see why",
            platform.target
        ),
        None => format!("{failure}, because a crate it depends on does not"),
    }
}

struct LintOutcome {
    compiled: BTreeSet<String>,
    first_errors: BTreeMap<String, String>,
    failed_build_scripts: Vec<String>,
}

#[derive(Deserialize)]
struct CargoMessage {
    reason: String,
    package_id: Option<String>,
    message: Option<CompilerMessage>,
}

#[derive(Deserialize)]
struct CompilerMessage {
    level: String,
    message: String,
    code: Option<ErrorCode>,
    spans: Vec<Span>,
}

#[derive(Deserialize)]
struct ErrorCode {
    code: String,
}

#[derive(Deserialize)]
struct Span {
    file_name: String,
    line_start: u32,
    column_start: u32,
    is_primary: bool,
}

fn lint_for_target(
    root: &Path,
    graph: &DependencyGraph,
    target: &str,
    crates: &[String],
) -> Result<LintOutcome, String> {
    require_target(root, target)?;
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command.current_dir(root).args([
        "clippy",
        "--keep-going",
        "--message-format=json",
        "--target",
        target,
    ]);
    for crate_name in crates {
        command.args(["--package", crate_name]);
    }
    let output = command
        .args(["--", "-D", "warnings"])
        .output()
        .map_err(|error| format!("cannot run cargo clippy: {error}"))?;
    let mut outcome = read_lint_output(graph, &String::from_utf8_lossy(&output.stdout));
    outcome.failed_build_scripts = failed_build_scripts(&String::from_utf8_lossy(&output.stderr));
    let every_crate_compiled = crates
        .iter()
        .all(|crate_name| outcome.compiled.contains(crate_name));
    if !output.status.success() && every_crate_compiled {
        return Err(format!(
            "cargo clippy for {target} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(outcome)
}

fn require_target(root: &Path, target: &str) -> Result<(), String> {
    let output = Command::new("rustc")
        .current_dir(root)
        .args(["--print", "sysroot"])
        .output()
        .map_err(|error| format!("cannot run rustc: {error}"))?;
    let sysroot = String::from_utf8_lossy(&output.stdout);
    if Path::new(sysroot.trim())
        .join("lib/rustlib")
        .join(target)
        .is_dir()
    {
        Ok(())
    } else {
        Err(format!(
            "the toolchain lacks the target {target}; run tools/setup-linux.sh"
        ))
    }
}

fn read_lint_output(graph: &DependencyGraph, stdout: &str) -> LintOutcome {
    let mut outcome = LintOutcome {
        compiled: BTreeSet::new(),
        first_errors: BTreeMap::new(),
        failed_build_scripts: Vec::new(),
    };
    for line in stdout.lines() {
        let Ok(message) = serde_json::from_str::<CargoMessage>(line) else {
            continue;
        };
        let Some(package) = message
            .package_id
            .as_deref()
            .and_then(|id| graph.package_name(id))
        else {
            continue;
        };
        match (message.reason.as_str(), message.message) {
            ("compiler-artifact", _) => {
                outcome.compiled.insert(package.to_owned());
            }
            ("compiler-message", Some(compiler)) if compiler.level == "error" => {
                if let Some(error) = describe_error(&compiler) {
                    outcome
                        .first_errors
                        .entry(package.to_owned())
                        .or_insert(error);
                }
            }
            _ => {}
        }
    }
    outcome
}

fn describe_error(compiler: &CompilerMessage) -> Option<String> {
    let span = compiler.spans.iter().find(|span| span.is_primary)?;
    let code = compiler
        .code
        .as_ref()
        .map_or(String::new(), |code| format!("[{}]", code.code));
    Some(format!(
        "error{code}: {} at {}:{}:{}",
        compiler.message, span.file_name, span.line_start, span.column_start
    ))
}

fn failed_build_scripts(stderr: &str) -> Vec<String> {
    stderr
        .lines()
        .filter_map(|line| line.strip_prefix("error: failed to run custom build command for `"))
        .filter_map(|rest| rest.split_once('`'))
        .map(|(package, _)| {
            package
                .split_once(" (")
                .map_or(package, |(name_and_version, _)| name_and_version)
                .to_owned()
        })
        .collect()
}
