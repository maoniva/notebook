//! The checks that enforce the rules of `docs/architecture.md`, run as `cargo xtask check`, the choice of what a
//! push runs, made by `cargo xtask push-needs`, and the speed measurements that hold the program to its budgets,
//! run as `cargo xtask speed`.

mod checks;
mod dependency_graph;
mod exceptions;
mod layers_file;
mod push_needs;
mod runner;
mod source_files;
mod speed;
mod workspace;

use std::process::ExitCode;

const USAGE: &str = "usage: cargo xtask check [--docs | check...]\n       cargo xtask push-needs <remote-commit> <local-commit>\n\nchecks:\n";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let root = match std::env::current_dir() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("cannot read the current folder: {error}");
            return ExitCode::FAILURE;
        }
    };
    match arguments.split_first() {
        Some((command, check_names)) if command == "check" => runner::run(&root, check_names),
        Some((command, commits)) if command == "push-needs" => push_needs::run(&root, commits),
        Some((command, speed_arguments)) if command == "speed" => {
            speed::run(&root, speed_arguments)
        }
        _ => {
            eprint!("{USAGE}");
            for check in checks::ALL {
                eprintln!(
                    "  {:<18} rule {}: {}",
                    check.name, check.rule, check.summary
                );
            }
            eprint!("\n{}", speed::usage());
            ExitCode::FAILURE
        }
    }
}
