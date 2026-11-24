//! PROTOTYPE, never merged (issue 309): the notes sidebar with screens as functions on an arena of values.
//!
//! `prototype-function-components-sidebar window <library>` opens it in a window on the Linux host.
//! `prototype-function-components-sidebar measure <library> [--shape a|c] [--repeat N] [--search-delay-ms D]
//! [--out FOLDER]` drives it with no window, prints what each step drew again and how long it took, and writes
//! rendered images. `PROTOTYPE_CHECK_READS=1` turns on the switch that works out every derived value again each frame;
//! `PROTOTYPE_MISTAKE=<name>` plants one of the mistakes in `mistakes.rs`.

mod graph;
mod group;
mod kit;
mod library;
mod mistakes;
mod sidebar;
#[cfg(not(feature = "strict"))]
mod sidebar_rc;

use std::collections::BTreeMap;
use std::path::PathBuf;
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

use crate::graph as reactive;
use crate::kit::{Tree, column, search_field};
use crate::library::Library;
use crate::sidebar::{Action, InterfaceModel, ModelValues};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Arena,
    Shared,
}

enum Values {
    Arena(ModelValues),
    #[cfg(not(feature = "strict"))]
    Shared(sidebar_rc::ModelValues),
}

impl Values {
    fn stamp(&self, model: &InterfaceModel) {
        match self {
            Self::Arena(values) => values.stamp(model),
            #[cfg(not(feature = "strict"))]
            Self::Shared(values) => values.stamp(model),
        }
    }
}

fn root(shape: Shape, values: &Values, library: &Library) -> kit::Piece<Action> {
    let library = library.clone();
    match (values, mistakes::chosen()) {
        (Values::Arena(values), None) => sidebar::sidebar(*values, library),
        (Values::Arena(values), Some(mistake)) => mistakes::sidebar(&mistake, *values, library),
        #[cfg(not(feature = "strict"))]
        (Values::Shared(values), Some(mistake)) => mistakes::sidebar_rc(&mistake, values, library),
        #[cfg(not(feature = "strict"))]
        (Values::Shared(values), None) => {
            assert_eq!(shape, Shape::Shared);
            const FIELD: kit::FieldColours =
                kit::FieldColours { fill: sidebar::THEME.field_fill, ink: sidebar::THEME.ink, placeholder: sidebar::THEME.secondary_ink };
            column((
                search_field(values.search_text.clone(), "Search", sidebar::BODY, FIELD, Action::SearchEdited),
                sidebar_rc::note_list(values, library),
            ))
            .named("sidebar")
            .style(sidebar::SIDEBAR)
            .draw(sidebar::sidebar_back)
        }
    }
}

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
    tree: Tree<Action>,
    model: InterfaceModel,
    values: Values,
    size: Size,
    scale: Scale,
    requests: Vec<HostRequest>,
    last: FrameTimes,
}

impl SidebarApp {
    fn new(library: &Library, size: Size, shape: Shape) -> Self {
        let model = InterfaceModel::default();
        let values = reactive::setting_up(|| match shape {
            Shape::Arena => Values::Arena(ModelValues::new(&model)),
            #[cfg(not(feature = "strict"))]
            Shape::Shared => Values::Shared(sidebar_rc::ModelValues::new(&model)),
            #[cfg(feature = "strict")]
            Shape::Shared => panic!("shape C is not built with the strict feature"),
        });
        let tree = Tree::new(|| root(shape, &values, library));
        Self { tree, model, values, size, scale: Scale(1.0), requests: Vec::new(), last: FrameTimes::default() }
    }

    fn apply_actions(&mut self) {
        let actions = self.tree.take_actions();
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
        let draws = kit::take_draw_counts();
        reactive::check_every_derived_value();
        let _ = kit::take_draw_counts();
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
    shape: Shape,
    library: PathBuf,
    repeat: usize,
    search_delay: Duration,
    out: PathBuf,
}

fn options() -> (String, Options) {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| "window".into());
    let library = PathBuf::from(args.next().expect("a library file"));
    let mut options = Options {
        shape: Shape::Arena,
        library,
        repeat: 1,
        search_delay: Duration::ZERO,
        out: PathBuf::from("/var/tmp/notebook-rust/function-components-sidebar"),
    };
    while let Some(arg) = args.next() {
        let value = args.next().expect("a value");
        match arg.as_str() {
            "--repeat" => options.repeat = value.parse().expect("a count"),
            "--search-delay-ms" => options.search_delay = Duration::from_millis(value.parse().expect("milliseconds")),
            "--out" => options.out = PathBuf::from(value),
            "--shape" => options.shape = if value == "c" { Shape::Shared } else { Shape::Arena },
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
            let app = SidebarApp::new(&library, Size::new(300.0, 760.0), options.shape);
            let window = host::window::WindowOptions {
                title: "PROTOTYPE function components sidebar".into(),
                surface_size: Size::new(300.0, 760.0),
                frame_log: std::env::var_os("NOTEBOOK_FRAME_LOG").map(|_| Instant::now()),
                cache_folder: None,
                data_folder: None,
            };
            host::window::run(app, window).expect("window");
        }
        "measure" => measure(&library, &options),
        "measure-reads" => measure_reads(),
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
    let app = SidebarApp::new(library, Size::new(300.0, 760.0), options.shape);
    let mut driver = Driver { app, wake, seen_wakes: 0, clock: Duration::ZERO };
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
    println!("taffy nodes alive: {}", driver.app.tree.taffy_node_count());
    println!("arena values alive: {}; derived values alive: {}", reactive::live_values(), reactive::derived_alive());
}

fn measure_reads() {
    use crate::graph::{Readable, rc};
    const READS: u32 = 1_000_000;
    let (arena, shared) = reactive::setting_up(|| (reactive::Reactive::new("measured", 7_i64), rc::Reactive::new(7_i64)));
    let arena_derived = reactive::setting_up(|| reactive::derived("measured derived", move || arena.get() + 1));
    let shared_derived = { let shared = shared.clone(); rc::Derived::new("measured derived", move || shared.get() + 1) };
    for round in 0..3 {
        let time = |read: &dyn Fn() -> i64| {
            let started = Instant::now();
            let mut sum = 0;
            for _ in 0..READS {
                sum += std::hint::black_box(read());
            }
            std::hint::black_box(sum);
            started.elapsed().as_secs_f64() * 1e9 / f64::from(READS)
        };
        let tracked = |read: &dyn Fn() -> i64| reactive::run_recording(|| time(read)).0;
        println!(
            "round {round}: ns per read, untracked arena {:.1}, shared {:.1}; inside a derived run, arena {:.1}, shared {:.1}; derived value, arena {:.1}, shared {:.1}",
            time(&|| arena.get()),
            time(&|| shared.get()),
            tracked(&|| arena.get()),
            tracked(&|| shared.get()),
            time(&|| arena_derived.get()),
            time(&|| shared_derived.get()),
        );
    }
}
