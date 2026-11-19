//! Runs one script against the real Notebook Rust program, in a real window that it drives itself.
//!
//! `notebook-script-driver <script> <output-folder>` opens the script's library with the program's storage thread,
//! opens a window through the Linux host and takes the script's steps, as `docs/design/driving-a-host.md`
//! describes. Each step's input is given to the host where the platform's events arrive, and each frame the host
//! presents is saved as `frame-<n>.png` in the output folder, beside the frame log `frame-log.txt` and the report
//! `report.txt`. Nothing is posted to the system and nothing is read back from the screen. Only the Linux host offers
//! a driven window so far: on macOS the driver runs no script, and says so.
//!
//! It prints one line saying how the script went, and exits with 0 when it passed, 1 when it failed, 2 when the
//! arguments are wrong, and 3 when it does not run the script: when the script runs under host abilities this host
//! does not have, or on a platform whose host offers no driven window.

#[cfg(target_os = "linux")]
mod driven_host;
#[cfg(target_os = "macos")]
mod no_driven_host;

#[cfg(target_os = "linux")]
use driven_host as platform_host;
#[cfg(target_os = "macos")]
use no_driven_host as platform_host;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use host_contract::HostState;
use notebook_app::NotebookApp;
use notebook_test_support::run_script_file_on;

use crate::platform_host::{HOST_ABILITIES, NO_DRIVEN_WINDOW, open_driven_host};

const USAGE: &str = "usage: notebook-script-driver <script> <output-folder>";
const NOT_RUN: u8 = 3;

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let [script, output_folder] = arguments.as_slice() else {
        eprintln!("notebook-script-driver: {USAGE}");
        return ExitCode::from(2);
    };
    drive(Path::new(script), &PathBuf::from(output_folder))
}

fn drive(script: &Path, output_folder: &Path) -> ExitCode {
    let mut not_run = None;
    let mut ran_under_a_host = false;
    let mut open_host = |app: NotebookApp, state: HostState, host_words: &str| {
        let why = if state.abilities != HOST_ABILITIES {
            format!(
                "the script runs under the host abilities of {host_words}, which this host does not have"
            )
        } else if let Some(why) = NO_DRIVEN_WINDOW {
            why.to_owned()
        } else {
            ran_under_a_host = true;
            return open_driven_host(app, state, script, output_folder).map(Some);
        };
        not_run = Some(why);
        Ok(None)
    };
    let result = run_script_file_on(script, &mut open_host);
    if let Some(why) = not_run.filter(|_| !ran_under_a_host) {
        println!("{}: not run: {why}", script.display());
        return ExitCode::from(NOT_RUN);
    }
    let (said, code) = match result {
        Ok(()) => (
            format!(
                "{}: passed; its frames, frame log and report are in {}",
                script.display(),
                output_folder.display()
            ),
            ExitCode::SUCCESS,
        ),
        Err(failure) => (failure.to_string(), ExitCode::FAILURE),
    };
    append_to_report(output_folder, &said);
    println!("{said}");
    code
}

fn append_to_report(output_folder: &Path, said: &str) {
    let report = output_folder.join("report.txt");
    if !report.exists() {
        return;
    }
    let appended = std::fs::read_to_string(&report)
        .map(|written| format!("{written}\n{said}\n"))
        .and_then(|text| std::fs::write(&report, text));
    if let Err(error) = appended {
        eprintln!(
            "notebook-script-driver: {} cannot be written: {error}",
            report.display()
        );
    }
}
