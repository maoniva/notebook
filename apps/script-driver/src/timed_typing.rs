use std::fs::File;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use geometry::Size;
use host_contract::{Appearance, Key, ModifierKey, Modifiers};
use host_driving::driven::{DrivenWindow, DrivenWindowOptions};
use notebook_app::{NotebookApp, prepare_library_file, random_seed, wall_clock};
use notebook_store_sqlite::start_storage_thread;
use notebook_test_support::refuse_protected_data_folder;

const WINDOW_SIZE: Size = Size::new(1200.0, 900.0);
const TYPED_WORDS: &str = "the quick brown fox jumps over the lazy dog ";
const KEYS: usize = 200;
const BETWEEN_KEYS: Duration = Duration::from_millis(50);
const AFTER_THE_FIRST_FRAME: Duration = Duration::from_secs(1);
const AFTER_TYPING: Duration = Duration::from_millis(300);
const FOR_THE_SAVE: Duration = Duration::from_secs(2);
const LONGEST_FOR_SELECT_ALL: Duration = Duration::from_secs(30);
const AFTER_SELECT_ALL: Duration = Duration::from_millis(500);
const EVENT_LOOP_TURN: Duration = Duration::from_millis(1);

/// Types 200 keys, 50 ms apart on the wall clock, into the program on `library_file` through the host's driven
/// window, then presses Select All, and writes the frame log `cargo xtask speed typing` reports into `log_file`.
///
/// The host's clock follows the wall clock, the app is woken as it asks and each key is followed by a refresh, so
/// each frame is drawn and presented as soon as the key is handled.
pub fn type_into(library_file: &Path, log_file: &Path) -> ExitCode {
    match typing(library_file, log_file) {
        Ok(()) => {
            println!("the typing log is in {}", log_file.display());
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("notebook-script-driver: {why}");
            ExitCode::FAILURE
        }
    }
}

fn typing(library_file: &Path, log_file: &Path) -> Result<(), String> {
    refuse_protected_data_folder(library_file)?;
    let library_file =
        prepare_library_file(None, Some(library_file)).map_err(|error| error.to_string())?;
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let app = NotebookApp::new(storage, library_file, wall_clock(), random_seed());
    let log = File::create(log_file)
        .map_err(|error| format!("{} cannot be written: {error}", log_file.display()))?;
    let window = DrivenWindow::open(
        app,
        DrivenWindowOptions {
            title: "Notebook, typed into".to_owned(),
            surface_size: WINDOW_SIZE,
            appearance: Appearance::Light,
            scale: None,
            spell_checker: host_driving::driven::HOST_ABILITIES.spell_checker,
            frame_log: Box::new(log),
            checks_the_warm_up: false,
        },
    )
    .map_err(|error| error.to_string())?;
    let mut typed = Typed {
        window,
        clock: Instant::now(),
    };
    typed.run_for(AFTER_THE_FIRST_FRAME)?;
    let _ = typed.window.set_focus(true);
    typed.note(&format!(
        "typing started: unix_ms={:.3} keys={KEYS} milliseconds_apart={}",
        unix_milliseconds(),
        BETWEEN_KEYS.as_millis()
    ));
    for character in TYPED_WORDS.chars().cycle().take(KEYS) {
        let text = character.to_string();
        let _ = typed
            .window
            .press_key(Key::Character(text.clone()), Some(text.clone()));
        let _ = typed.window.release_key(Key::Character(text));
        typed.run_for(BETWEEN_KEYS)?;
    }
    typed.run_for(AFTER_TYPING)?;
    typed.note(&format!(
        "typing stopped: unix_ms={:.3}",
        unix_milliseconds()
    ));
    typed.run_for(FOR_THE_SAVE)?;
    typed.select_all()
}

struct Typed {
    window: DrivenWindow<NotebookApp>,
    clock: Instant,
}

impl Typed {
    fn note(&self, line: &str) {
        self.window.write_to_frame_log(line);
    }

    fn select_all(&mut self) -> Result<(), String> {
        self.note(&format!(
            "select all started: unix_ms={:.3}",
            unix_milliseconds()
        ));
        self.window
            .set_modifiers(Modifiers::NONE.with(ModifierKey::Command));
        let _ = self.window.press_key(Key::Character("a".to_owned()), None);
        let _ = self.window.release_key(Key::Character("a".to_owned()));
        self.window.set_modifiers(Modifiers::NONE);
        let started = Instant::now();
        while !self.refresh()? {
            if started.elapsed() > LONGEST_FOR_SELECT_ALL {
                return Err("Select All presented no frame".to_owned());
            }
        }
        self.run_for(AFTER_SELECT_ALL)?;
        self.note(&format!(
            "select all stopped: unix_ms={:.3}",
            unix_milliseconds()
        ));
        Ok(())
    }

    fn run_for(&mut self, duration: Duration) -> Result<(), String> {
        let until = Instant::now() + duration;
        while Instant::now() < until {
            let _ = self.refresh()?;
        }
        Ok(())
    }

    fn refresh(&mut self) -> Result<bool, String> {
        let elapsed = self.clock.elapsed();
        self.clock = Instant::now();
        self.window.advance_time(elapsed);
        self.window.pass_thread_wakes();
        let presented = self
            .window
            .refresh()
            .map_err(|error| error.to_string())?
            .is_some();
        self.window
            .turn_event_loop(EVENT_LOOP_TURN)
            .map_err(|error| error.to_string())?;
        Ok(presented)
    }
}

fn unix_milliseconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
        * 1000.0
}
