use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use super::Measurement;
use super::key_parts;
use super::logs::{Log, PresentedFrame};
use super::measuring::{self, RunningProgram, VirtualScreen};
use super::saving::{BLOCK_IN_LONG_NOTE, LONG_NOTE};
use super::statistics::Sorted;
use crate::speed_budgets::{self, ShareWithin};

pub const MEASUREMENT: Measurement = Measurement {
    name: "typing",
    summary: "types into the 8,200-block note of the large generated library with both sidebars open, then selects all of it",
    take,
    report,
    in_each_note_order: false,
};

const LOG_FILE: &str = "typing.log";
const TYPING_STARTED: &str = "typing started";
const TYPING_STOPPED: &str = "typing stopped";
const SELECT_ALL_STARTED: &str = "select all started";
const SELECT_ALL_STOPPED: &str = "select all stopped";
const KEY_PRESSED: &str = "key pressed";
const OPEN_INFO_SIDEBAR: &str = "ctrl+2";
const TYPED_WORDS: &str = "the quick brown fox jumps over the lazy dog ";
const KEYS: usize = 200;
const MILLISECONDS_BETWEEN_KEYS: u32 = 50;
const WAIT_AFTER_THE_FIRST_FRAME: Duration = Duration::from_secs(1);
const WAIT_AFTER_FOCUS: Duration = Duration::from_secs(1);
const WAIT_AFTER_TYPING: Duration = Duration::from_millis(300);
const WAIT_FOR_THE_SAVE: Duration = Duration::from_secs(2);
const LONGEST_WAIT_FOR_SELECT_ALL: Duration = Duration::from_secs(30);
const WAIT_AFTER_SELECT_ALL: Duration = Duration::from_millis(500);

fn take(root: &Path, folder: &Path, note_order: Option<&str>) -> Result<(), String> {
    let library = folder.join("library.sqlite");
    measuring::copy_large_library(root, &library, note_order)?;
    measuring::save_viewport_anchor(root, &library, LONG_NOTE, BLOCK_IN_LONG_NOTE)?;
    let mut screen = VirtualScreen::start(root, folder)?;
    let quiet = measuring::QuietLease::acquire()?;
    let program = screen.launch(root, &library, &folder.join(LOG_FILE))?;
    program.wait_for_first_frame()?;
    thread::sleep(WAIT_AFTER_THE_FIRST_FRAME);
    thread::sleep(WAIT_AFTER_FOCUS);
    screen.send_input(&format!("keys {OPEN_INFO_SIDEBAR}"))?;
    thread::sleep(WAIT_AFTER_THE_FIRST_FRAME);
    type_keys(&mut screen, &program)?;
    thread::sleep(WAIT_FOR_THE_SAVE);
    select_all(&mut screen, &program)?;
    program.stop();
    quiet.release()
}

fn type_keys(screen: &mut VirtualScreen, program: &RunningProgram) -> Result<(), String> {
    let text: String = TYPED_WORDS.chars().cycle().take(KEYS).collect();
    program.write_to_log(&format!(
        "{TYPING_STARTED}: unix_ms={:.3} keys={KEYS} milliseconds_apart={MILLISECONDS_BETWEEN_KEYS}",
        measuring::unix_milliseconds()
    ))?;
    screen.send_input(&format!("type {MILLISECONDS_BETWEEN_KEYS} {text}"))?;
    thread::sleep(WAIT_AFTER_TYPING);
    program.write_to_log(&format!(
        "{TYPING_STOPPED}: unix_ms={:.3}",
        measuring::unix_milliseconds()
    ))
}

fn select_all(screen: &mut VirtualScreen, program: &RunningProgram) -> Result<(), String> {
    let frames_before = program.presented_frames();
    program.write_to_log(&format!(
        "{SELECT_ALL_STARTED}: unix_ms={:.3}",
        measuring::unix_milliseconds()
    ))?;
    screen.send_input("keys ctrl+a")?;
    let started = Instant::now();
    while program.presented_frames() == frames_before {
        if started.elapsed() > LONGEST_WAIT_FOR_SELECT_ALL {
            return Err(format!(
                "Select All presented no frame in {} s",
                LONGEST_WAIT_FOR_SELECT_ALL.as_secs()
            ));
        }
        thread::sleep(Duration::from_millis(50));
    }
    thread::sleep(WAIT_AFTER_SELECT_ALL);
    program.write_to_log(&format!(
        "{SELECT_ALL_STOPPED}: unix_ms={:.3}",
        measuring::unix_milliseconds()
    ))
}

struct KeyPress {
    arrived_at: f64,
    arrived_since_start: f64,
    handled: f64,
}

pub struct TypedKey {
    handled: f64,
    frames_before_its_own: usize,
    its_frame: Option<PresentedFrame>,
    arrived_since_start: f64,
}

impl TypedKey {
    pub fn work(&self) -> Option<f64> {
        self.its_frame.map(|frame| self.handled + frame.app)
    }

    pub fn app_part(&self) -> Option<f64> {
        self.its_frame.map(|frame| frame.app)
    }

    pub fn drawing(&self) -> Option<f64> {
        self.its_frame.map(|frame| frame.drawing)
    }

    pub fn to_its_frame(&self) -> Option<f64> {
        self.its_frame
            .map(|frame| frame.presented_since_start - self.arrived_since_start)
    }

    /// Whether the first frame presented after the key is its own, holding its text and its caret.
    pub const fn in_one_frame(&self) -> bool {
        self.its_frame.is_some() && self.frames_before_its_own == 0
    }
}

fn key_presses(log: &Log, from: f64, to: f64) -> Result<Vec<KeyPress>, String> {
    Ok(log
        .values_of_every(KEY_PRESSED, &["unix_ms", "since_start_ms", "handled_ms"])?
        .into_iter()
        .map(|values| KeyPress {
            arrived_at: values[0],
            arrived_since_start: values[1],
            handled: values[2],
        })
        .filter(|key| key.arrived_at >= from && key.arrived_at < to)
        .collect())
}

fn typed_keys(log: &Log) -> Result<Vec<TypedKey>, String> {
    keys_between(
        log,
        log.value(TYPING_STARTED, "unix_ms")?,
        log.value(TYPING_STOPPED, "unix_ms")?,
    )
}

fn print_typed_key_parts(log: &Log) -> Result<(), String> {
    println!();
    key_parts::print_key_parts(
        log,
        log.value(TYPING_STARTED, "unix_ms")?,
        log.value(TYPING_STOPPED, "unix_ms")?,
    )
}

/// The keys pressed between `started` and `stopped`, each with its own frame: the first presented after it and
/// before the next whose work started after the key arrived, and so after the app handled it, since the app handles
/// a key and draws a frame on one thread. Frames presented before it were drawn before the key, and frames after it,
/// such as those of the chrome fading, belong to other animations. `started` and `stopped` are on the wall clock, as
/// the measuring wrote them, and a key is held to its frames on the program's monotonic clock.
pub fn keys_between(log: &Log, started: f64, stopped: f64) -> Result<Vec<TypedKey>, String> {
    let presses = key_presses(log, started, stopped)?;
    let frames = log.presented_frames()?;
    let next_keys = presses
        .iter()
        .skip(1)
        .map(|key| Some(key.arrived_since_start))
        .chain([None]);
    Ok(presses
        .iter()
        .zip(next_keys)
        .map(|(key, next_key)| {
            let after_key: Vec<PresentedFrame> = frames
                .iter()
                .filter(|frame| {
                    frame.presented_since_start > key.arrived_since_start
                        && next_key.is_none_or(|next| frame.presented_since_start <= next)
                        && frame.presented_at <= stopped
                })
                .copied()
                .collect();
            let own = after_key
                .iter()
                .position(|frame| frame.started_since_start() >= key.arrived_since_start);
            TypedKey {
                handled: key.handled,
                frames_before_its_own: own.unwrap_or(after_key.len()),
                its_frame: own.map(|place| after_key[place]),
                arrived_since_start: key.arrived_since_start,
            }
        })
        .collect())
}

type KeyPart = (&'static str, fn(&TypedKey) -> Option<f64>);

pub fn print_key_times(keys: &[TypedKey]) {
    println!("| Milliseconds | Median | 95 in 100 within | 99 in 100 within | Slowest |");
    println!("|---|---|---|---|---|");
    let parts: [KeyPart; 5] = [
        ("Handling the key: the edit", |key| Some(key.handled)),
        ("The frame's app part: layout and display list", |key| {
            key.its_frame.map(|frame| frame.app)
        }),
        ("The work for one keystroke", TypedKey::work),
        ("Drawing on the graphics card and presenting", |key| {
            key.its_frame.map(|frame| frame.drawing)
        }),
        ("A key press to its frame", TypedKey::to_its_frame),
    ];
    for (part, time_of) in parts {
        let times = Sorted::new(keys.iter().filter_map(time_of).collect());
        println!(
            "| {part} | {:.2} | {:.2} | {:.2} | {:.2} |",
            times.median(),
            times.at_rank(0.95),
            times.at_rank(0.99),
            times.largest()
        );
    }
}

fn report(folder: &Path) -> Result<measuring::Verdict, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    let keys = typed_keys(&log)?;
    if keys.is_empty() {
        return Err(format!("{LOG_FILE} has no key pressed while typing"));
    }
    let work_budget = speed_budgets::TYPING_WORK.limit;
    let frame_budget = speed_budgets::KEY_TO_FRAME.limit;
    println!(
        "Typing: {} keys, {} ms apart, into the 8,200-block note of the large generated library\n",
        log.value(TYPING_STARTED, "keys")?,
        log.value(TYPING_STARTED, "milliseconds_apart")?
    );
    print_key_times(&keys);
    print_typed_key_parts(&log)?;
    let in_one_frame = keys.iter().filter(|key| key.in_one_frame()).count();
    println!(
        "\nKeys: {}, of which {in_one_frame} were presented in one frame each\n",
        keys.len()
    );
    let work_at_rank = at_rank(
        &work_budget,
        &keys.iter().map(TypedKey::work).collect::<Vec<_>>(),
    );
    let within_work = measuring::report_against_budget(
        &speed_budgets::TYPING_WORK,
        &format!(
            "{} in {} within {work_at_rank:.2} ms",
            work_budget.count, work_budget.out_of
        ),
        Some(work_at_rank),
    );
    let all_in_one_frame = in_one_frame == keys.len();
    let frame_at_rank = at_rank(
        &frame_budget,
        &keys.iter().map(TypedKey::to_its_frame).collect::<Vec<_>>(),
    );
    let frames_of_each = if all_in_one_frame {
        "each in one frame".to_owned()
    } else {
        format!("{} of them not in one frame", keys.len() - in_one_frame)
    };
    let within_frame = measuring::report_against_budget(
        &speed_budgets::KEY_TO_FRAME,
        &format!(
            "{} in {} within {frame_at_rank:.2} ms, {frames_of_each}",
            frame_budget.count, frame_budget.out_of
        ),
        all_in_one_frame.then_some(frame_at_rank),
    );
    report_select_all(&log)?;
    Ok(measuring::Verdict::all([within_work, within_frame]))
}

pub fn at_rank(budget: &ShareWithin, times: &[Option<f64>]) -> f64 {
    let never_presented = times.iter().filter(|time| time.is_none()).count();
    let mut known: Vec<f64> = times.iter().flatten().copied().collect();
    known.extend(std::iter::repeat_n(f64::INFINITY, never_presented));
    Sorted::new(known).at_rank(budget.fraction())
}

fn report_select_all(log: &Log) -> Result<(), String> {
    let started = log.value(SELECT_ALL_STARTED, "unix_ms")?;
    let stopped = log.value(SELECT_ALL_STOPPED, "unix_ms")?;
    let key = key_presses(log, started, stopped)?
        .pop()
        .ok_or("Select All has no key pressed")?;
    let frame = log
        .presented_frames()?
        .into_iter()
        .find(|frame| frame.presented_since_start > key.arrived_since_start)
        .ok_or("Select All presented no frame")?;
    println!(
        "\nSelect All in the 8,200-block note: {:.1} ms from the key to its frame, of which handling the key took \
         {:.1} ms, the frame's app part {:.1} ms, and drawing it on the graphics card and presenting it {:.1} ms",
        frame.presented_since_start - key.arrived_since_start,
        key.handled,
        frame.app,
        frame.drawing
    );
    Ok(())
}
