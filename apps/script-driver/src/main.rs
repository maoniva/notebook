//! Runs one script against the real Notebook program, in a real window that it drives itself, and records
//! and compares traces of scrolling on macOS.
//!
//! `notebook-script-driver <script> <output-folder>` opens the script's library with the program's storage thread,
//! opens a window through the platform's host and takes the script's steps, as `docs/design/driving-a-host.md`
//! describes. Each step's input is given to the host where the platform's events arrive, and each frame the host
//! presents is saved as `frame-<n>.png` in the output folder (of a script that presents more than 100, only the
//! first 100 and the last 10), beside the frame log `frame-log.txt` and the report `report.txt`. The frames of a
//! script that passes are removed when it ends, and a script that fails says where its library is kept. Nothing is
//! posted to the system and nothing is read back from the screen. With `NOTEBOOK_WARM_UP_CHECK` set, the window on
//! Linux warms up with the app's views once its first frame is presented and names in the frame log each program the
//! graphics card compiles, for `livetree task warm-up-check`.
//!
//! `notebook-script-driver trace <scroll> app <library-file> <trace-file>` runs the program on the library file on
//! macOS and records a scroll trace while it plays the scroll named, inside the program; `trace <scroll> native
//! <generated-library> <trace-file>` does the same for the platform's own text view showing that generated library's
//! text. The scroll `by-hand` plays nothing and ends when the person closes the window. With `NOTEBOOK_FRAME_LOG` set,
//! a trace of the app also writes the desktop program's frame log to standard error, and with `NOTEBOOK_FIRST_USE`
//! naming an arrangement for a first use, as the desktop program reads it, the host follows it. With
//! `NOTEBOOK_TRACED_MENUS` set to `kit`, the kit draws the app's menus and not the platform, to compare the two with
//! the scroll `menu-openings`.
//! `notebook-script-driver compare <app-trace> <native-trace> <budget>=<limit>...` prints where two traces of one
//! scroll differ, against the Mac's budgets for a scroll, each named as `cargo xtask speed-budget` prints it.
//! `notebook-script-driver frames <trace-file> <budget>=<limit>...` prints how a trace's frames stand against the
//! Mac's two budgets for a frame, named the same way, and fails when it is over either.
//! `notebook-script-driver menus <trace-file>...` prints over several traces of `menu-openings` how long the menu took
//! from the click to its first sight and from Escape until it had gone, and the refreshes of the display missed
//! meanwhile, the first opening of each trace apart.
//! `notebook-script-driver type <library-file> <log-file>` types 200 keys and then Select All into the program on the
//! library file through the host's driven window, on the wall clock, and writes the frame log that
//! `cargo xtask speed typing --logs` reports, for measuring typing where no keys can be posted to the program.
//!
//! `notebook-script-driver places <script>...` runs nothing, and prints a line for each script: `driven` when this
//! host's window runs it, `not-run` when it does not, as its scene says, or `several-devices`, then the script; and
//! `scene-does-not-say`, the script and why, when it does not run it and the scene does not say so.
//!
//! It prints one line saying how the script or the trace went, and exits with 0 when it passed, 1 when it failed, 2
//! when the arguments are wrong, 3 when it does not run: a script that runs under host abilities this host does not
//! have or takes a step only the test host can, a script on a page of the kit's controls, a script with a step the
//! driven window cannot take as the platform would, such as a scroll view moved past an end on macOS, or a trace on a
//! platform other than macOS; and 4 when it does not run because it is a script of several devices.

mod driven_host;
mod driven_report;
mod frame_budgets;
mod presented_frames;
mod scroll_traces;
mod timed_typing;

use std::cell::RefCell;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;

use host_contract::HostState;
use notebook_app::{NotebookApp, program_words_or_usage};
use notebook_test_support::{
    DrivenPlace, PassedOver, driven_place_of_script_file, run_script_file_on,
    why_a_driven_window_does_not_run,
};

use crate::driven_host::{DrivenScript, open_driven_host};
use crate::frame_budgets::print_frame_budgets;
use crate::scroll_traces::{Traced, print_comparison, print_menu_openings, trace};
use crate::timed_typing::type_into;
use host_driving::driven::HOST_ABILITIES;

const USAGE: &str = "usage: notebook-script-driver <script> <output-folder>, or trace <scroll> app <library-file> \
                     <trace-file>, or trace <scroll> native <generated-library> <trace-file>, or compare <app-trace> \
                     <native-trace> <budget>=<limit>..., or frames <trace-file> <budget>=<limit>..., or menus \
                     <trace-file>..., or type <library-file> \
                     <log-file>, or places <script>...";
const NOT_RUN: u8 = 3;
const NOT_RUN_ON_SEVERAL_DEVICES: u8 = 4;

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let typed_words = arguments
        .iter()
        .map(|word| word.to_string_lossy().into_owned());
    if let Err(code) = program_words_or_usage(typed_words, &[], USAGE) {
        return code;
    }
    let words: Vec<&str> = arguments.iter().filter_map(|word| word.to_str()).collect();
    match words.as_slice() {
        ["trace", scroll, "app", library_file, trace_file] => trace(
            scroll,
            &Traced::App(Path::new(library_file)),
            Path::new(trace_file),
        ),
        ["trace", scroll, "native", recipe, trace_file] => {
            trace(scroll, &Traced::Native(recipe), Path::new(trace_file))
        }
        ["compare", app_trace, native_trace, budgets @ ..] => {
            print_comparison(Path::new(app_trace), Path::new(native_trace), budgets)
        }
        ["frames", trace_file, budgets @ ..] => print_frame_budgets(Path::new(trace_file), budgets),
        ["menus", trace_files @ ..] if !trace_files.is_empty() => print_menu_openings(trace_files),
        ["type", library_file, log_file] => type_into(Path::new(library_file), Path::new(log_file)),
        ["places", _, ..] => print_places(&arguments[1..]),
        _ => match arguments.as_slice() {
            [script, output_folder]
                if !matches!(
                    words.first(),
                    Some(&"trace" | &"compare" | &"frames" | &"menus" | &"type" | &"places")
                ) =>
            {
                drive(Path::new(script), &PathBuf::from(output_folder))
            }
            _ => {
                eprintln!("notebook-script-driver: {USAGE}");
                ExitCode::from(2)
            }
        },
    }
}

fn print_places(scripts: &[OsString]) -> ExitCode {
    let mut code = ExitCode::SUCCESS;
    for script in scripts {
        let place = match driven_place_of_script_file(Path::new(script), HOST_ABILITIES) {
            Ok(DrivenPlace::DrivenWindow) => "driven",
            Ok(DrivenPlace::NotThisWindow) => "not-run",
            Ok(DrivenPlace::SeveralDevices) => "several-devices",
            Ok(DrivenPlace::SceneDoesNotSay(why)) => {
                println!("scene-does-not-say {}: {why}", Path::new(script).display());
                continue;
            }
            Err(failure) => {
                eprintln!("notebook-script-driver: {failure}");
                code = ExitCode::FAILURE;
                continue;
            }
        };
        println!("{place} {}", Path::new(script).display());
    }
    code
}

fn drive(script: &Path, output_folder: &Path) -> ExitCode {
    let mut not_run = None;
    let mut ran_under_a_host = false;
    let driven = DrivenScript {
        script,
        output_folder,
        step_not_taken: Rc::new(RefCell::new(None)),
        stored_images_skipped: Rc::default(),
    };
    let mut open_host =
        |app: NotebookApp, state: HostState, host_words: &str, test_host_step: Option<&str>| {
            if let Some(why) =
                why_a_driven_window_does_not_run(&state, HOST_ABILITIES, host_words, test_host_step)
            {
                not_run = Some(why);
                return Ok(None);
            }
            ran_under_a_host = true;
            open_driven_host(app, &state, &driven).map(Some)
        };
    let result = run_script_file_on(script, &mut open_host);
    if let Some(why) = driven.step_not_taken.take() {
        let said = format!("{}: not run: {why}", script.display());
        append_to_report(output_folder, &said);
        println!("{said}");
        return ExitCode::from(NOT_RUN);
    }
    if result == Ok(Some(PassedOver::SeveralDevices)) {
        println!(
            "{}: not run: the script runs on several devices, which only the test host runs side by side",
            script.display()
        );
        return ExitCode::from(NOT_RUN_ON_SEVERAL_DEVICES);
    }
    if result == Ok(Some(PassedOver::KeptOnTheTestHost)) {
        not_run = Some("the script's scene keeps it on the test host".to_owned());
    }
    if result == Ok(Some(PassedOver::PageOfControls)) {
        not_run = Some(
            "the script runs on a page of the kit's controls, which only the test host shows"
                .to_owned(),
        );
    }
    if let Some(why) = not_run.filter(|_| !ran_under_a_host) {
        println!("{}: not run: {why}", script.display());
        return ExitCode::from(NOT_RUN);
    }
    let (said, code) = match result {
        Ok(_) => (
            passed(script, output_folder, driven.stored_images_skipped.get()),
            ExitCode::SUCCESS,
        ),
        Err(failure) => (failure.report(), ExitCode::FAILURE),
    };
    append_to_report(output_folder, &said);
    println!("{said}");
    code
}

fn passed(script: &Path, output_folder: &Path, stored_images_skipped: usize) -> String {
    remove_frames(output_folder);
    format!(
        "{}: passed, {stored_images_skipped} stored images skipped; its frames are removed, and its frame log and \
         report are in {}",
        script.display(),
        output_folder.display()
    )
}

fn remove_frames(output_folder: &Path) {
    let Ok(entries) = std::fs::read_dir(output_folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("frame-")
            && name.ends_with(".png")
            && let Err(error) = std::fs::remove_file(entry.path())
        {
            eprintln!(
                "notebook-script-driver: {} cannot be removed: {error}",
                entry.path().display()
            );
        }
    }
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
