//! Times the frames of one animation running on the kit's animation page of the test app: `measure-animation`.
//!
//! It presses "Spring" 40 times, each moving the page's box to its other end on the theme's spring, and writes
//! `animation frame: ms=..` to standard output for each frame until the box rests: the app's part on the test host.

use std::process::ExitCode;

use notebook_app::program_words_or_usage;
use notebook_test_support::time_animation;

const USAGE: &str = "usage: measure-animation";

fn main() -> ExitCode {
    let arguments = match program_words_or_usage(std::env::args().skip(1), &[], USAGE) {
        Ok(arguments) => arguments,
        Err(code) => return code,
    };
    if !arguments.is_empty() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    match time_animation(&mut std::io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-animation: {message}");
            ExitCode::FAILURE
        }
    }
}
