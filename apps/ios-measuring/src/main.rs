//! The measuring build of the Notebook program for iOS, installed as `com.maoniva.notebook.measuring` beside the app
//! and never over it (`docs/installing.md`, "The measuring build").
//!
//! `notebook-ios-measuring` opens the library in its own data folder inside its container, first copying the starter
//! library from its bundle there when the data folder holds none, and takes no library file named: it opens only the
//! generated library it carries. It shows the notebook under the measuring screen of `ios-measuring`, and posts what
//! it measures to the listener `NOTEBOOK_MEASURING_LISTENER` named when it was built or names when it runs. With
//! `NOTEBOOK_MEASURING_STARTS_ITSELF` set, it starts the pass that drives itself with no touch, as in the simulator.
//! `NOTEBOOK_FIRST_USE` names the arrangement for a first use, as for `notebook-ios`, and `NOTEBOOK_FRAME_LOG` writes
//! the frame log. It syncs nothing. On any platform other than iOS it stops at once with an error.
//!
//! With the feature `ganesh-comparison` or `graphite-comparison` it first runs the Graphite comparison's section
//! (`notebook-graphite-comparison`): the app's real frame of the starter library it carries, drawn off the screen
//! with that engine, its report written to standard error. Built with `graphite-comparison` and no default
//! features, it runs that section alone and stops, since the app draws with Ganesh and no build holds both engines.

#[cfg(any(feature = "ganesh-comparison", feature = "graphite-comparison"))]
mod graphite_comparison;
#[cfg(feature = "measuring")]
mod measuring;

use std::process::ExitCode;

fn main() -> ExitCode {
    #[cfg(any(feature = "ganesh-comparison", feature = "graphite-comparison"))]
    if let Err(error) = graphite_comparison::run_section() {
        eprintln!("notebook-ios-measuring: the Graphite comparison: {error}");
        return ExitCode::FAILURE;
    }
    open_notebook()
}

#[cfg(feature = "measuring")]
fn open_notebook() -> ExitCode {
    match measuring::open_notebook() {
        Ok(not_ios) => eprintln!("notebook-ios-measuring: {not_ios}"),
        Err(error) => eprintln!("notebook-ios-measuring: {error}"),
    }
    ExitCode::FAILURE
}

#[cfg(not(feature = "measuring"))]
const fn open_notebook() -> ExitCode {
    ExitCode::SUCCESS
}
