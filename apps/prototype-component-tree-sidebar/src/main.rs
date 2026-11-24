//! PROTOTYPE, never merged (issue 287): the notes sidebar with search as a component tree, Taffy and reactive values.
//!
//! `prototype-component-tree-sidebar window <library>` opens it in a window on the Linux host.
//! `prototype-component-tree-sidebar measure <library> [--repeat N] [--search-delay-ms D] [--out FOLDER]` drives it
//! with no window, prints what each step drew again and how long it took, and writes rendered images.
//! `PROTOTYPE_CHECK_READS=1` turns on the switch that works out every derived value again each frame;
//! `PROTOTYPE_MISS_A_READ=1` makes a row read whether it is marked untracked, which that switch must catch.

mod description;
mod group;
mod library;
mod reactive;
mod sidebar;
mod tree;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use drawing::{Colour, DisplayItem, DisplayList, FrameRenderer};
use drawing_vello::{Image, ImageSize, ProcessorRenderer};
use geometry::{Point, Rect, Scale, Size, Vector};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest, HostTime, Key, KeyEvent,
    KeyState, Modifiers, NamedKey, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase, ScrollDelta,
    ScrollEvent, ScrollPhase, TextInputDocument, ThreadWaker,
};

use crate::library::Library;
use crate::sidebar::{Actions, InterfaceModel, ModelValues, Sidebar};
use crate::tree::Tree;

#[derive(Clone, Debug, Default)]
struct FrameTimes {
    refresh: Duration,
    layout: Duration,
    build: Duration,
    flatten: Duration,
    groups: usize,
    items: usize,
    draws: BTreeMap<&'static str, u64>,
}

impl FrameTimes {
    fn drawn(&self) -> u64 {
        self.draws.values().sum()
    }
}

struct SidebarApp {
    tree: Tree,
    model: InterfaceModel,
    values: ModelValues,
    actions: Actions,
    size: Size,
    scale: Scale,
    requests: Vec<HostRequest>,
    last: FrameTimes,
}

impl SidebarApp {
    fn new(library: &Library, size: Size) -> Self {
        let model = InterfaceModel::default();
        let values = ModelValues::new(&model);
        let actions: Actions = Rc::new(RefCell::new(Vec::new()));
        let root = Sidebar::new(&values, library, &actions);
        Self { tree: Tree::new(root), model, values, actions, size, scale: Scale(1.0), requests: Vec::new(), last: FrameTimes::default() }
    }

    fn apply_actions(&mut self) {
        let actions: Vec<_> = self.actions.borrow_mut().drain(..).collect();
        for action in &actions {
            self.model = self.model.apply(action);
        }
        if !actions.is_empty() {
            self.values.stamp(&self.model);
        }
    }

    fn frame(&mut self) -> Frame {
        let started = Instant::now();
        reactive::refresh_workers();
        reactive::take_in_answers();
        let refreshed = Instant::now();
        self.tree.lay_out(self.size);
        let laid_out = Instant::now();
        let root = self.tree.frame();
        let built = Instant::now();
        let draws = tree::take_draw_counts();
        reactive::check_every_derived_value();
        let _ = tree::take_draw_counts();
        let flatten_started = Instant::now();
        let mut display_list = DisplayList::new();
        display_list.push(DisplayItem::FillRect { rect: Rect::new(Point::new(0.0, 0.0), self.size), colour: Colour::opaque(255, 255, 255) });
        root.draw_into(Vector::new(0.0, 0.0), &mut display_list);
        let flattened = Instant::now();
        self.last = FrameTimes {
            refresh: refreshed - started,
            layout: laid_out - refreshed,
            build: built - laid_out,
            flatten: flattened - flatten_started,
            groups: root.count(),
            items: count_items(&display_list),
            draws,
        };
        Frame { size: self.size, scale: self.scale, display_list, paste_control: None, over_selection: DisplayList::new() }
    }
}

fn count_items(list: &DisplayList) -> usize {
    list.items()
        .iter()
        .map(|item| match item {
            DisplayItem::Clip { items, .. } | DisplayItem::Faded { items, .. } | DisplayItem::Scaled { items, .. } => 1 + count_items(items),
            _ => 1,
        })
        .sum()
}

impl App for SidebarApp {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        let before = reactive::revision();
        let handled = match &event.kind {
            HostEventKind::Started(state) | HostEventKind::StateChanged(state) => {
                self.size = state.area.size;
                self.scale = state.area.scale;
                self.requests.push(HostRequest::Frame);
                true
            }
            HostEventKind::Pointer(pointer) => self.tree.pointer(pointer),
            HostEventKind::Scroll(scroll) => self.tree.scroll(scroll),
            HostEventKind::Key(key) => {
                if key.state == KeyState::Pressed {
                    log(&format!("key {:?} pressed", key.key));
                }
                self.tree.key(key)
            }
            HostEventKind::WokenByThread => reactive::take_in_answers() > 0,
            _ => false,
        };
        self.apply_actions();
        if reactive::revision() != before {
            self.requests.push(HostRequest::Frame);
        }
        if handled { EventOutcome::Handled } else { EventOutcome::Ignored }
    }

    fn draw_frame(&mut self, _: FrameRequest) -> Frame {
        let frame = self.frame();
        let times = &self.last;
        log(&format!(
            "frame built: drew again {} ({:?}), layout {} µs, build {} µs, flatten {} µs",
            times.drawn(),
            times.draws,
            micros(times.layout),
            micros(times.build),
            micros(times.flatten)
        ));
        frame
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        None
    }

    fn hit_kind(&self, _: Point) -> HitKind {
        HitKind::Control
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        requests.append(&mut self.requests);
    }

    fn wake_from_threads_with(&mut self, waker: ThreadWaker) {
        reactive::wake_workers_with(move || waker.wake());
    }
}

thread_local! {
    static STARTED: Instant = Instant::now();
}

fn log(line: &str) {
    if std::env::var_os("PROTOTYPE_LOG").is_some() {
        let since = STARTED.with(Instant::elapsed);
        eprintln!("prototype {:.3} ms: {line}", since.as_secs_f64() * 1e3);
    }
}

struct Options {
    library: PathBuf,
    repeat: usize,
    search_delay: Duration,
    out: PathBuf,
}

fn options() -> (String, Options) {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| "window".into());
    let library = PathBuf::from(args.next().expect("a library file"));
    let mut options = Options { library, repeat: 1, search_delay: Duration::ZERO, out: PathBuf::from("/var/tmp/notebook-rust/component-tree-sidebar") };
    while let Some(arg) = args.next() {
        let value = args.next().expect("a value");
        match arg.as_str() {
            "--repeat" => options.repeat = value.parse().expect("a count"),
            "--search-delay-ms" => options.search_delay = Duration::from_millis(value.parse().expect("milliseconds")),
            "--out" => options.out = PathBuf::from(value),
            other => panic!("unknown option {other}"),
        }
    }
    (mode, options)
}

fn main() {
    let (mode, options) = options();
    reactive::check_reads(std::env::var_os("PROTOTYPE_CHECK_READS").is_some());
    let library = Library::open(options.library.clone(), options.repeat, options.search_delay);
    match mode.as_str() {
        "window" => {
            let app = SidebarApp::new(&library, Size::new(300.0, 760.0));
            let window = host::window::WindowOptions {
                title: "PROTOTYPE component tree sidebar".into(),
                surface_size: Size::new(300.0, 760.0),
                frame_log: std::env::var_os("NOTEBOOK_FRAME_LOG").map(|_| Instant::now()),
                cache_folder: None,
                data_folder: None,
            };
            host::window::run(app, window).expect("window");
        }
        "measure" => measure(&library, &options),
        "measure-description" => measure_description(&options),
        other => panic!("unknown mode {other}"),
    }
}

// --- Driving it with no window -----------------------------------------------------------------------------------

struct Wake(Mutex<u64>, Condvar);

struct Driver {
    app: SidebarApp,
    wake: Arc<Wake>,
    seen_wakes: u64,
    clock: Duration,
}

impl Driver {
    fn event(&mut self, kind: HostEventKind) -> Duration {
        self.clock += Duration::from_millis(16);
        let started = Instant::now();
        self.app.handle_event(HostEvent { time: HostTime(self.clock), kind });
        started.elapsed()
    }

    fn frame(&mut self) -> (Frame, Duration) {
        let started = Instant::now();
        let frame = self.app.frame();
        (frame, started.elapsed())
    }

    /// Waits until every worker value has the answer to its latest request, then frames until no new request starts.
    fn wait_for_answer(&mut self) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        while reactive::pending_workers() > 0 {
            let (count, woken) = (&self.wake.0, &self.wake.1);
            let guard = count.lock().unwrap();
            let left = deadline.saturating_duration_since(Instant::now());
            let (guard, timeout) = woken.wait_timeout_while(guard, left, |count| *count == self.seen_wakes).unwrap();
            self.seen_wakes = *guard;
            drop(guard);
            if timeout.timed_out() {
                return false;
            }
            self.event(HostEventKind::WokenByThread);
        }
        true
    }

    fn pointer(&mut self, phase: PointerPhase, x: f32, y: f32) -> Duration {
        let button = matches!(phase, PointerPhase::Down | PointerPhase::Up).then_some(PointerButton::Primary);
        self.event(HostEventKind::Pointer(PointerEvent {
            pointer: PointerId(1),
            kind: PointerKind::Mouse,
            phase,
            position: Point::new(x, y),
            button,
            modifiers: Modifiers::NONE,
        }))
    }

    fn key(&mut self, key: Key, text: Option<&str>) -> Duration {
        self.event(HostEventKind::Key(KeyEvent { key, state: KeyState::Pressed, repeat: false, modifiers: Modifiers::NONE, text: text.map(str::to_owned) }))
    }

    fn letter(&mut self, letter: &str) -> Duration {
        self.key(Key::Character(letter.into()), Some(letter))
    }

    fn scroll(&mut self, lines: f32) -> Duration {
        self.event(HostEventKind::Scroll(ScrollEvent {
            delta: ScrollDelta::Lines(Vector::new(0.0, lines)),
            phase: ScrollPhase::Wheel,
            position: Point::new(150.0, 400.0),
            modifiers: Modifiers::NONE,
        }))
    }
}

fn micros(duration: Duration) -> String {
    format!("{:.0}", duration.as_secs_f64() * 1e6)
}

fn report(step: &str, times: &FrameTimes, whole: Duration) {
    let draws: Vec<String> = times.draws.iter().map(|(name, count)| format!("{name} {count}")).collect();
    println!(
        "| {step} | {} | {} | {} | {} | {} | {} | {} | {} |",
        times.drawn(),
        draws.join(", "),
        micros(times.layout),
        micros(times.build),
        micros(times.flatten),
        micros(whole),
        times.groups,
        times.items
    );
}

fn median(mut values: Vec<Duration>) -> Duration {
    values.sort();
    values[values.len() / 2]
}

fn write_image(frame: &Frame, path: &PathBuf) {
    let scale = Scale(2.0);
    let size = ImageSize { width: (frame.size.width * scale.0) as u16, height: (frame.size.height * scale.0) as u16 };
    let mut image = Image::blank(size);
    let started = Instant::now();
    let Ok(()) = ProcessorRenderer::new().draw_frame(&frame.display_list, scale, &mut image);
    println!("rendered {} on the processor in {} µs", path.display(), micros(started.elapsed()));
    std::fs::write(path, image.into_png()).expect("image");
}

fn measure(library: &Library, options: &Options) {
    std::fs::create_dir_all(&options.out).expect("out folder");
    let wake = Arc::new(Wake(Mutex::new(0), Condvar::new()));
    {
        let wake = Arc::clone(&wake);
        reactive::wake_workers_with(move || {
            *wake.0.lock().unwrap() += 1;
            wake.1.notify_all();
        });
    }
    let mut driver = Driver { app: SidebarApp::new(library, Size::new(300.0, 760.0)), wake, seen_wakes: 0, clock: Duration::ZERO };
    println!("| Step | Drew again | By component | Layout µs | Build µs | Flatten µs | Event to frame µs | Groups | Items |");
    println!("|---|---|---|---|---|---|---|---|---|");
    let (_, whole) = driver.frame();
    report("first frame, notes pending", &driver.app.last, whole);
    assert!(driver.wait_for_answer(), "the notes arrive");
    let (frame, whole) = driver.frame();
    report("notes arrive: first full frame", &driver.app.last, whole);
    write_image(&frame, &options.out.join("notes.png"));
    let (_, whole) = driver.frame();
    report("nothing changed", &driver.app.last, whole);

    let event = driver.pointer(PointerPhase::Down, 150.0, 26.0);
    driver.pointer(PointerPhase::Up, 150.0, 26.0);
    let (_, whole) = driver.frame();
    report("click the search field", &driver.app.last, whole + event);

    let event = driver.letter("q");
    let (_, whole) = driver.frame();
    report("type one letter", &driver.app.last, whole + event);
    assert!(driver.wait_for_answer(), "the search answers");
    let (frame, whole) = driver.frame();
    report("a result arrives", &driver.app.last, whole);
    write_image(&frame, &options.out.join("searched.png"));

    let dropped_before = reactive::dropped_answers();
    for letter in ["u", "i"] {
        driver.letter(letter);
        driver.frame();
    }
    driver.wait_for_answer();
    let (_, whole) = driver.frame();
    report("two letters before an answer, then answers", &driver.app.last, whole);
    println!("answers dropped as stale: {}", reactive::dropped_answers() - dropped_before);

    let event = driver.key(Key::Named(NamedKey::Escape), None);
    let (_, whole) = driver.frame();
    report("clear the search, all notes again", &driver.app.last, whole + event);

    let event = driver.scroll(1.0);
    let (_, whole) = driver.frame();
    report("scroll one step", &driver.app.last, whole + event);

    let event = driver.pointer(PointerPhase::Move, 150.0, 120.0);
    let (_, whole) = driver.frame();
    report("pointer onto a row", &driver.app.last, whole + event);
    let event = driver.pointer(PointerPhase::Move, 150.0, 180.0);
    let (_, whole) = driver.frame();
    report("pointer to the next row", &driver.app.last, whole + event);
    let event = driver.pointer(PointerPhase::Move, 150.0, 185.0);
    let (_, whole) = driver.frame();
    report("pointer moves within a row", &driver.app.last, whole + event);
    let event = driver.pointer(PointerPhase::Down, 150.0, 185.0);
    driver.pointer(PointerPhase::Up, 150.0, 185.0);
    let (_, whole) = driver.frame();
    report("click a row", &driver.app.last, whole + event);
    let event = driver.pointer(PointerPhase::Move, 150.0, 300.0);
    let (frame, whole) = driver.frame();
    report("pointer onto another row", &driver.app.last, whole + event);
    write_image(&frame, &options.out.join("hovered-and-marked.png"));

    repeated(&mut driver);
}

fn repeated(driver: &mut Driver) {
    driver.pointer(PointerPhase::Down, 150.0, 26.0);
    driver.pointer(PointerPhase::Up, 150.0, 26.0);
    driver.frame();
    let (mut typing, mut layouts, mut builds, mut arrivals) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for round in 0..40 {
        let letter = ["m", "a", "d", "e", "q", "s"][round % 6];
        let event = driver.letter(letter);
        let (_, whole) = driver.frame();
        typing.push(event + whole);
        layouts.push(driver.app.last.layout);
        builds.push(driver.app.last.build);
        driver.wait_for_answer();
        let (_, whole) = driver.frame();
        arrivals.push(whole);
        driver.key(Key::Named(NamedKey::Backspace), None);
        driver.frame();
        driver.wait_for_answer();
        driver.frame();
    }
    println!(
        "\ntyping, 40 letters: key to frame median {} µs, slowest {} µs; layout median {} µs; build median {} µs; result arriving median {} µs",
        micros(median(typing.clone())),
        micros(*typing.iter().max().unwrap()),
        micros(median(layouts)),
        micros(median(builds)),
        micros(median(arrivals))
    );
    driver.key(Key::Named(NamedKey::Escape), None);
    driver.frame();
    driver.wait_for_answer();
    driver.frame();
    let (mut steps, mut layouts, mut builds, mut flattens) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut drawn = Vec::new();
    for _ in 0..60 {
        let event = driver.scroll(1.0);
        let (_, whole) = driver.frame();
        steps.push(event + whole);
        layouts.push(driver.app.last.layout);
        builds.push(driver.app.last.build);
        flattens.push(driver.app.last.flatten);
        drawn.push(driver.app.last.drawn());
    }
    drawn.sort_unstable();
    println!(
        "scrolling, 60 steps of 40 px: event to frame median {} µs, slowest {} µs; layout median {} µs; build median {} µs; flatten median {} µs; drew again median {} components, most {}",
        micros(median(steps.clone())),
        micros(*steps.iter().max().unwrap()),
        micros(median(layouts)),
        micros(median(builds)),
        micros(median(flattens)),
        drawn[drawn.len() / 2],
        drawn[drawn.len() - 1]
    );
    println!("taffy nodes alive: {}", Tree::taffy_node_count());
}

fn measure_description(options: &Options) {
    let connection = rusqlite::Connection::open_with_flags(&options.library, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).expect("library");
    let mut statement = connection.prepare("SELECT note_row, coalesce(preview, '') FROM notes WHERE deleted IS NULL ORDER BY created DESC").expect("query");
    let notes: Vec<(i64, String)> = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?))).expect("notes").map(Result::unwrap).collect();
    let mut rows = Vec::new();
    for copy in 0..options.repeat {
        for (note, preview) in &notes {
            let title = preview.split(['.', '\n']).next().unwrap_or_default().to_owned();
            rows.push((note + i64::try_from(copy).unwrap_or(0) * 1_000_000, title, "17 Jul 2026".to_owned()));
        }
    }
    let size = Size::new(300.0, 760.0);
    let mut kept = description::Kept::default();
    let mut search_text = String::new();
    let (mut offset, mut hovered, marked) = (0.0, None, None);
    let mut step = |name: &str, kept: &mut description::Kept, search_text: &str, offset: f32, hovered: Option<i64>| {
        let state = description::ViewState { search_text, focused: true, rows: &rows, offset, hovered, marked };
        let drawn_before = kept.drawn;
        let started = Instant::now();
        let (describe, layout, draw, items) = description::frame(kept, &state, size);
        let whole = started.elapsed();
        if !name.is_empty() {
            println!("| {name} | {} | {} | {} | {} | {} | {} |", kept.drawn - drawn_before, micros(describe), micros(layout), micros(draw), micros(whole), items.len());
        }
        whole
    };
    println!("| Step | Drew again | Describe µs | Layout µs | Draw and build µs | Whole µs | Items |");
    println!("|---|---|---|---|---|---|---|");
    step("first frame", &mut kept, &search_text, offset, hovered);
    step("nothing changed", &mut kept, &search_text, offset, hovered);
    search_text.push('q');
    step("type one letter", &mut kept, &search_text, offset, hovered);
    offset += 40.0;
    step("scroll one step", &mut kept, &search_text, offset, hovered);
    hovered = Some(rows[3].0);
    step("pointer onto a row", &mut kept, &search_text, offset, hovered);
    hovered = Some(rows[4].0);
    step("pointer to the next row", &mut kept, &search_text, offset, hovered);
    let mut typing = Vec::new();
    for round in 0..40 {
        if round % 2 == 0 { search_text.push('a') } else { search_text.pop(); }
        typing.push(step("", &mut kept, &search_text, offset, hovered));
    }
    let mut scrolling = Vec::new();
    for _ in 0..60 {
        offset += 40.0;
        scrolling.push(step("", &mut kept, &search_text, offset, hovered));
    }
    println!("\ntyping, 40 frames: median {} µs, slowest {} µs", micros(median(typing.clone())), micros(*typing.iter().max().unwrap()));
    println!("scrolling, 60 steps: median {} µs, slowest {} µs", micros(median(scrolling.clone())), micros(*scrolling.iter().max().unwrap()));
}
