use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::str::FromStr;
use std::time::Instant;

use geometry::Size;
use host_contract::{Frame, Menus};
use host_driving::scroll_trace::{
    FirstUse, FirstUseArrangement, FrameContents, FrameMenu, MacScrollingBudgets, MenuOpenings,
    MenuOpeningsReport, RunError, ScrollTrace, ScrollTraceError, ScrollTraceOptions, WindowOptions,
    compare, named_scroll, note_frame_contents, note_frame_menu, trace_native_scrolling,
    trace_scrolling,
};
use notebook_app::{DriftLog, NotebookApp, prepare_library_file, random_seed, wall_clock};
use notebook_store_sqlite::start_storage_thread;
use notebook_test_support::{
    FrameWatch, MenuSight, Recipe, WatchedApp, WatchedNotebook, refuse_protected_data_folder,
};

use crate::NOT_RUN;

const WINDOW_SIZE: Size = Size::new(1200.0, 900.0);
const BODY_TEXT_SIZE: f64 = 13.0;
const BY_HAND: &str = "by-hand";
const FRAME_LOG_VARIABLE: &str = "NOTEBOOK_FRAME_LOG";
const FIRST_USE_VARIABLE: &str = "NOTEBOOK_FIRST_USE";
const MENUS_VARIABLE: &str = "NOTEBOOK_TRACED_MENUS";
const MENU_OPENINGS: &str = "menu-openings";
const MENU_BUTTON: &str = "notes sidebar note list filter";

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
    if scroll == MENU_OPENINGS && matches!(traced, Traced::Native(_)) {
        eprintln!("notebook-script-driver: the native text view has no menu for {scroll} to open");
        return ExitCode::from(2);
    }
    let options_with = |menus| ScrollTraceOptions {
        scroll: steps,
        trace_file: PathBuf::from(trace_file),
        menus,
    };
    let traced_result = match *traced {
        Traced::App(library_file) => {
            traced_menus().and_then(|menus| trace_app(scroll, library_file, options_with(menus)))
        }
        Traced::Native(recipe_name) => trace_native(recipe_name, options_with(Menus::Platform)),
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

const LATE_FRAMES_BUDGET: &str = "mac-scrolling-late-frames-beyond-the-native-view";
const FRAMES_DRAWING_NO_BLOCKS_BUDGET: &str = "mac-scrolling-frames-drawing-no-blocks";
const BOUNCE_DRAWN_WITHIN_BUDGET: &str = "mac-scrolling-bounce-drawn-within";

/// Reads the app's and the native view's traces of one scroll and prints where they differ, against the Mac's budgets
/// for a scroll, each given as `<budget>=<limit>`.
pub fn print_comparison(app_trace: &Path, native_trace: &Path, budgets: &[&str]) -> ExitCode {
    let compared = read_budgets(budgets).and_then(|budgets| {
        Ok(compare(
            &read_trace(app_trace)?,
            &read_trace(native_trace)?,
            &budgets,
        ))
    });
    match compared {
        Ok(comparison) => {
            print!("{comparison}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("notebook-script-driver: {why}");
            ExitCode::FAILURE
        }
    }
}

fn read_budgets(budgets: &[&str]) -> Result<MacScrollingBudgets, String> {
    let mut limits = Vec::new();
    for budget in budgets {
        let (name, limit) = budget
            .split_once('=')
            .ok_or_else(|| format!("{budget} is not <budget>=<limit>"))?;
        if ![
            LATE_FRAMES_BUDGET,
            FRAMES_DRAWING_NO_BLOCKS_BUDGET,
            BOUNCE_DRAWN_WITHIN_BUDGET,
        ]
        .contains(&name)
        {
            return Err(format!("there is no budget for a scroll named {name}"));
        }
        limits.push((name, limit));
    }
    Ok(MacScrollingBudgets {
        late_frames_beyond_the_native_view: read_limit(&limits, LATE_FRAMES_BUDGET)?,
        frames_without_items: read_limit(&limits, FRAMES_DRAWING_NO_BLOCKS_BUDGET)?,
        bounce_drawn_within_points: read_limit(&limits, BOUNCE_DRAWN_WITHIN_BUDGET)?,
    })
}

fn read_limit<Limit: FromStr<Err: Display>>(
    limits: &[(&str, &str)],
    budget: &str,
) -> Result<Limit, String> {
    let (_, limit) = limits
        .iter()
        .find(|(name, _)| *name == budget)
        .ok_or_else(|| format!("no limit was given for the budget {budget}"))?;
    limit.parse().map_err(|error| {
        format!("the limit {limit} of the budget {budget} cannot be read: {error}")
    })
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

const WHAT_MENU_TIMES_SAY: &str = "\
A time to the kit's menu ends at the commit of its frame, up to a refresh before the screen shows it, and a time to \
the platform's when the window server lists its window. The refreshes missed are the main thread's, not frames of the \
menu's own: they leave out a frame of the kit's that the graphics card finished late or lost, and any stutter in the \
platform's own animation.";

/// Prints how long the menu took to show and to go, and the refreshes missed meanwhile, over several traces of
/// `menu-openings`, and fails when no menu was opened in one of them, or none showed.
pub fn print_menu_openings(trace_files: &[&str]) -> ExitCode {
    let read: Result<Vec<MenuOpenings>, String> = trace_files
        .iter()
        .map(|file| {
            let found = MenuOpenings::of(&read_trace(Path::new(file))?);
            if found.openings.is_empty() {
                return Err(format!("no menu was opened in {file}"));
            }
            if found
                .openings
                .iter()
                .all(|opening| opening.shown_after_ms.is_none())
            {
                return Err(format!("no menu that was asked for showed in {file}"));
            }
            Ok(found)
        })
        .collect();
    match read {
        Ok(openings) => {
            print!("{}", MenuOpeningsReport::of(&openings));
            println!("{WHAT_MENU_TIMES_SAY}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("notebook-script-driver: {why}");
            ExitCode::FAILURE
        }
    }
}

fn traced_menus() -> Result<Menus, Untraced> {
    match std::env::var(MENUS_VARIABLE).as_deref() {
        Err(_) | Ok("platform") => Ok(Menus::Platform),
        Ok("kit") => Ok(Menus::Drawn),
        Ok(other) => Err(Untraced::Setup(format!(
            "{MENUS_VARIABLE} is {other}, and the menus are the platform's or the kit's"
        ))),
    }
}

fn trace_app(
    scroll: &str,
    library_file: &Path,
    options: ScrollTraceOptions,
) -> Result<(), Untraced> {
    let program_started = Instant::now();
    refuse_protected_data_folder(library_file).map_err(Untraced::Setup)?;
    let library_file = prepare_library_file(None, Some(library_file))
        .map_err(|error| Untraced::Setup(error.to_string()))?;
    let storage = start_storage_thread().map_err(|error| Untraced::Setup(error.to_string()))?;
    let app = NotebookApp::new(storage, library_file, wall_clock(), random_seed());
    let mut window = window_options("Notebook, scroll trace");
    window.frame_log = std::env::var_os(FRAME_LOG_VARIABLE).map(|_| program_started);
    if let Ok(name) = std::env::var(FIRST_USE_VARIABLE) {
        let arrangement = FirstUseArrangement::named(&name).ok_or_else(|| {
            Untraced::Setup(format!(
                "{FIRST_USE_VARIABLE} names no arrangement for a first use"
            ))
        })?;
        window.first_use = FirstUse::arranged(arrangement);
    }
    let traced = if window.frame_log.is_some() {
        WatchedNotebook::Logged(DriftLog::new(app, Box::new(std::io::stderr())))
    } else {
        WatchedNotebook::Plain(app)
    };
    let notes = ScrollTraceNotes {
        menu: (scroll == MENU_OPENINGS).then(|| MenuSight::of_button(MENU_BUTTON)),
    };
    let watched = WatchedApp::new(traced, notes);
    let watched = if options.menus == Menus::Drawn {
        watched.drawing_its_menus()
    } else {
        watched
    };
    trace_scrolling(watched, window, options).map_err(Untraced::Trace)
}

fn window_options(title: &str) -> WindowOptions {
    WindowOptions {
        title: title.to_owned(),
        surface_size: WINDOW_SIZE,
        frame_log: None,
        cache_folder: None,
        first_use: FirstUse::default(),
        data_folder: None,
        processor_frame_file: None,
    }
}

#[derive(Debug)]
struct ScrollTraceNotes {
    menu: Option<MenuSight>,
}

impl FrameWatch for ScrollTraceNotes {
    fn frame_drawn(&mut self, app: &NotebookApp, frame: &Frame) {
        note_frame_contents(FrameContents {
            drawn_items: u32::try_from(app.drawn_blocks().len()).unwrap_or(u32::MAX),
            bounce: app.drawn_bounce(),
            kept: app.drawn_frame_kept(),
        });
        if let Some(menu) = &mut self.menu {
            let seen = menu.look(app, frame);
            note_frame_menu(FrameMenu {
                button_middle: seen.button_middle,
                shows: seen.shows,
            });
        }
    }
}
