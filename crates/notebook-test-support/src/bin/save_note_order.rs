//! Saves the chosen note order into a library file: `save-note-order <library-file> <written|created|edited>`, so
//! that the next launch reads the notebook in that order.

use std::path::Path;
use std::process::ExitCode;

use notebook_app::program_words_or_usage;
use notebook_model::NoteOrder;
use notebook_test_support::save_note_order;

const USAGE: &str = "usage: save-note-order <library-file> <written|created|edited>";

fn main() -> ExitCode {
    let arguments = match program_words_or_usage(std::env::args().skip(1), &[], USAGE) {
        Ok(arguments) => arguments,
        Err(code) => return code,
    };
    let [path, order] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let note_order = match order.as_str() {
        "written" => NoteOrder::Written,
        "created" => NoteOrder::Created,
        "edited" => NoteOrder::Modified,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match save_note_order(Path::new(path), note_order) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("save-note-order: {message}");
            ExitCode::FAILURE
        }
    }
}
