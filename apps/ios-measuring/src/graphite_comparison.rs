//! The Graphite comparison's section: the app's real frame of the starter library the bundle carries, drawn off the
//! screen with the build's engine, on a copy of the library in the temporary folder.

use notebook_app::STARTER_LIBRARY_FILE_NAME;
use notebook_graphite_comparison::compare_engine;

const FRAMES: usize = 100;
const COPY_FILE_NAME: &str = "graphite-comparison.sqlite";

/// Runs the section and writes its report to standard error.
pub fn run_section() -> Result<(), String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let starter_library = program
        .parent()
        .ok_or("the program is in no folder")?
        .join(STARTER_LIBRARY_FILE_NAME);
    let copy = std::env::temp_dir().join(COPY_FILE_NAME);
    std::fs::copy(&starter_library, &copy)
        .map_err(|error| format!("cannot copy {}: {error}", starter_library.display()))?;
    let compared = compare_engine(&copy, FRAMES, &mut std::io::stderr());
    let _copy_left_in_the_temporary_folder = std::fs::remove_file(&copy);
    compared
}
