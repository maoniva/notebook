use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use geometry::Size;
use host_driving::scroll_trace::{
    RunError, ScrollTrace, ScrollTraceError, ScrollTraceOptions, WindowOptions, compare,
    named_scroll, trace_native_scrolling, trace_scrolling,
};
use notebook_app::{DriftLog, NotebookApp, prepare_library_file, random_seed, wall_clock};
use notebook_store_sqlite::start_storage_thread;
use notebook_test_support::{Recipe, refuse_protected_data_folder};

use crate::NOT_RUN;
use crate::traced_app::{TracedApp, TracedNotebook};

const WINDOW_SIZE: Size = Size::new(1200.0, 900.0);
const BODY_TEXT_SIZE: f64 = 13.0;
const BY_HAND: &str = "by-hand";
const FRAME_LOG_VARIABLE: &str = "NOTEBOOK_FRAME_LOG";

/// What a trace is of: the app on a library file, or the native view on a generated library's text.
pub enum Traced<'a> {
    /// The real program on the library file.
    App(&'a Path),
    /// `NSTextView` showing the text of the generated library of this recipe.
    Native(&'a str),
}

/// Records a scroll trace of the scroll called `scroll`, or of a scroll by hand, into `trace_file`.
pub fn trace(scroll: &str, traced: &Traced<'_>, trace_file: &Path) -> ExitCode {
    let steps = if scroll == BY_HAND {
        Vec::new()
    } else if let Some(steps) = named_scroll(scroll) {
        steps
    } else {
        eprintln!(
            "notebook-script-driver: no scroll is called {scroll}; the scrolls are {} and {BY_HAND}",
            host_driving::scroll_trace::SCROLL_NAMES.join(", ")
        );
        return ExitCode::from(2);
    };
    let options = ScrollTraceOptions {
        scroll: steps,
        trace_file: PathBuf::from(trace_file),
    };
    let traced_result = match *traced {
        Traced::App(library_file) => trace_app(library_file, options),
        Traced::Native(recipe_name) => trace_native(recipe_name, options),
    };
    match traced_result {
        Ok(()) => {
            println!("the scroll trace is in {}", trace_file.display());
            ExitCode::SUCCESS
        }
        Err(Untraced::Trace(why @ ScrollTraceError::Run(RunError::NotMacos))) => {
            println!("{scroll}: not run: {why}");
            ExitCode::from(NOT_RUN)
        }
        Err(why) => {
            eprintln!("notebook-script-driver: {why}");
            ExitCode::FAILURE
        }
    }
}

/// Reads the app's and the native view's traces of one scroll and prints where they differ.
pub fn print_comparison(app_trace: &Path, native_trace: &Path) -> ExitCode {
    match (read_trace(app_trace), read_trace(native_trace)) {
        (Ok(app), Ok(native)) => {
            print!("{}", compare(&app, &native));
            ExitCode::SUCCESS
        }
        (Err(why), _) | (_, Err(why)) => {
            eprintln!("notebook-script-driver: {why}");
            ExitCode::FAILURE
        }
    }
}

fn read_trace(path: &Path) -> Result<ScrollTrace, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("{} cannot be read: {error}", path.display()))?;
    ScrollTrace::from_text(&text).map_err(|error| format!("{}: {error}", path.display()))
}

enum Untraced {
    Trace(ScrollTraceError),
    Setup(String),
}

impl std::fmt::Display for Untraced {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Trace(why) => why.fmt(f),
            Self::Setup(why) => f.write_str(why),
        }
    }
}

fn trace_native(recipe_name: &str, options: ScrollTraceOptions) -> Result<(), Untraced> {
    let recipe = Recipe::named(recipe_name)
        .ok_or_else(|| Untraced::Setup(format!("no generated library is called {recipe_name}")))?;
    trace_native_scrolling(
        &recipe.plain_text(),
        &window_options("Notebook, native reference"),
        BODY_TEXT_SIZE,
        options,
    )
    .map_err(Untraced::Trace)
}

fn trace_app(library_file: &Path, options: ScrollTraceOptions) -> Result<(), Untraced> {
    let program_started = Instant::now();
    refuse_protected_data_folder(library_file).map_err(Untraced::Setup)?;
    let library_file = prepare_library_file(None, Some(library_file))
        .map_err(|error| Untraced::Setup(error.to_string()))?;
    let storage = start_storage_thread().map_err(|error| Untraced::Setup(error.to_string()))?;
    let app = NotebookApp::new(storage, library_file, wall_clock(), random_seed());
    let mut window = window_options("Notebook, scroll trace");
    window.frame_log = std::env::var_os(FRAME_LOG_VARIABLE).map(|_| program_started);
    let traced = if window.frame_log.is_some() {
        TracedNotebook::Logged(DriftLog::new(app, Box::new(std::io::stderr())))
    } else {
        TracedNotebook::Plain(app)
    };
    trace_scrolling(TracedApp::new(traced), window, options).map_err(Untraced::Trace)
}

fn window_options(title: &str) -> WindowOptions {
    WindowOptions {
        title: title.to_owned(),
        surface_size: WINDOW_SIZE,
        frame_log: None,
        cache_folder: None,
        data_folder: None,
    }
}
