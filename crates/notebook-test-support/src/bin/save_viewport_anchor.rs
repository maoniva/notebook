//! Saves a viewport anchor into a generated library: `save-viewport-anchor <recipe> <library-file> <note> <block>`,
//! with the note and the block counted from 1, so that the next launch opens at that block with the caret at its
//! start.

use std::path::Path;
use std::process::ExitCode;

use notebook_test_support::{Recipe, save_viewport_anchor};

const USAGE: &str = "usage: save-viewport-anchor <recipe> <library-file> <note> <block>";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [recipe, path, note, block] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let (Some(recipe), Ok(note), Ok(block)) = (Recipe::named(recipe), note.parse(), block.parse())
    else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match save_viewport_anchor(&recipe, Path::new(path), note, block) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("save-viewport-anchor: {message}");
            ExitCode::FAILURE
        }
    }
}
