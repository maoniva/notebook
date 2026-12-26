//! The checks that enforce the rules of `docs/architecture.md`, run as `cargo xtask check`, the speed
//! measurements that hold the program to its budgets, run as `cargo xtask speed`, a budget printed for a script
//! that measures outside `xtask`, run as `cargo xtask speed-budget`, the choice of the pull request's checks
//! whether to run the real Worker's tests, run as `cargo xtask touches-sync`, the instruction count of each user
//! interaction held to its baseline, run as `cargo xtask instruction-counts`, and the drawing of whole scenarios timed on
//! the graphics card, run as `cargo xtask drawing-scenarios`.

mod checks;
mod dependency_graph;
mod drawing_scenarios;
mod exceptions;
mod instruction_counts;
mod layers_file;
mod number_claims;
mod runner;
mod source_files;
mod speed;
mod speed_budgets;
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
        Some((command, [name])) if command == "speed-budget" => print_speed_budget(name),
        Some((command, [])) if command == "touches-sync" => touches_sync::run(&root),
        Some((command, count_arguments)) if command == "instruction-counts" => {
            instruction_counts::run(&root, count_arguments)
        }
        Some((command, scenario_arguments)) if command == "drawing-scenarios" => {
            drawing_scenarios::run(&root, scenario_arguments)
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
            eprint!("\n{}", speed_budgets::usage());
            eprint!("\n{}", instruction_counts::usage());
            eprint!("\n{}", drawing_scenarios::usage());
            eprint!(
                "\nusage: cargo xtask touches-sync < <changed paths>\n  says yes when a push changes the sync Worker, \
                 the sync engine, the sync contract or what runs the real Worker's tests\n"
            );
            ExitCode::FAILURE
        }
    }
}

fn print_speed_budget(name: &str) -> ExitCode {
    let Some(budget) = speed_budgets::printed_budget(name) else {
        eprint!(
            "there is no budget to print named {name}\n\n{}",
            speed_budgets::usage()
        );
        return ExitCode::FAILURE;
    };
    println!("{budget}");
    ExitCode::SUCCESS
}
