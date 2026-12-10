//! Runs one script on the test host, as the crate's test program does: `run-script <script-file>`.
//!
//! It prints the script's failure, naming the file, the line and what differed, and exits 1 when the script does not
//! pass. `cargo xtask instruction-counts` runs it under Callgrind for each script of `instruction-counts/`.

use std::path::Path;
use std::process::ExitCode;

use notebook_app::program_words_or_usage;
use notebook_test_support::run_script_file;

const USAGE: &str = "usage: run-script <script-file>";

fn main() -> ExitCode {
    let arguments = match program_words_or_usage(std::env::args().skip(1), &[], USAGE) {
        Ok(arguments) => arguments,
        Err(code) => return code,
    };
    let [script_file] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match run_script_file(Path::new(script_file)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("{}", failure.report());
            ExitCode::FAILURE
        }
    }
}
