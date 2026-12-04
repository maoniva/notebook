//! The checks that enforce the rules of `docs/architecture.md`, run as `cargo xtask check`, the speed
//! measurements that hold the program to its budgets, run as `cargo xtask speed`, and the choice of the pre-push
//! hook whether a push runs the real Worker's tests, run as `cargo xtask touches-sync`.

mod checks;
mod dependency_graph;
mod exceptions;
mod layers_file;
mod number_claims;
mod runner;
mod source_files;
mod speed;
mod touches_sync;
mod tracked_files;
mod version_lists;
mod workspace;

use std::process::ExitCode;

const USAGE: &str = "usage: cargo xtask check [--docs | --quick | check...]\n\nchecks:\n";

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
        Some((command, speed_arguments)) if command == "speed" => {
            speed::run(&root, speed_arguments)
        }
        Some((command, [])) if command == "touches-sync" => touches_sync::run(&root),
        _ => {
            eprint!("{USAGE}");
            for check in checks::ALL {
                eprintln!(
                    "  {:<18} rule {}: {}",
                    check.name, check.rule, check.summary
                );
            }
            eprint!("\n{}", speed::usage());
            eprint!(
                "\nusage: cargo xtask touches-sync < <changed paths>\n  says yes when a push changes the sync Worker, \
                 the sync engine, the sync contract or what runs the real Worker's tests\n"
            );
            ExitCode::FAILURE
        }
    }
}
