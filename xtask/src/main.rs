//! The checks that enforce the rules of `docs/architecture.md`, run as `cargo xtask check`.

mod checks;
mod dependency_graph;
mod exceptions;
mod layers_file;
mod runner;
mod source_files;
mod workspace;

use std::process::ExitCode;

const USAGE: &str = "usage: cargo xtask check [check...]\n\nchecks:\n";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.split_first() {
        Some((command, check_names)) if command == "check" => {
            let root = match std::env::current_dir() {
                Ok(root) => root,
                Err(error) => {
                    eprintln!("cannot read the current folder: {error}");
                    return ExitCode::FAILURE;
                }
            };
            runner::run(&root, check_names)
        }
        _ => {
            eprint!("{USAGE}");
            for check in checks::ALL {
                eprintln!(
                    "  {:<18} rule {}: {}",
                    check.name, check.rule, check.summary
                );
            }
            ExitCode::FAILURE
        }
    }
}
