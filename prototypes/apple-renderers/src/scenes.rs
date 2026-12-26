//! The app's real frames, taken from the test host running the app: whole scenes, frame by frame.
use std::path::Path;
use std::time::{Duration, Instant};

use drawing::{DisplayList, FrameSize};
use geometry::{Insets, Point, Scale, Size, whole_pixels_covering, whole_pixels_u16};
use host_contract::{
    EmojiFont, EmojiFontSizing, HostState, Key, KeyEvent, KeyState, ModifierKey, Modifiers,
    PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase, ScrollerMotion,
};
use host_test::{TestHost, ios_state, macos_desktop_state};
use notebook_app::NotebookApp;
use notebook_model::Time;
use notebook_store_sqlite::start_storage_thread;

const FRAME_INTERVAL: Duration = Duration::from_millis(16);
const APPLES_EMOJI_FONTS: [&str; 2] = [
    "/System/Library/Fonts/Apple Color Emoji.ttc",
    "/System/Library/Fonts/CoreAddition/AppleColorEmoji-160px.ttc",
];
const LAUNCHED_AT: Time = Time::from_unix_millis(1_796_472_000_000);

pub struct Scene {
    pub name: &'static str,
    pub scale: Scale,
    pub size: FrameSize,
    pub frames: Vec<DisplayList>,
    pub app_times: Vec<Duration>,
}

struct Taking {
    host: TestHost<NotebookApp>,
    frames: Vec<DisplayList>,
    app_times: Vec<Duration>,
}

impl Taking {
    fn open(library: &Path, state: HostState) -> Result<Self, String> {
        let storage = start_storage_thread().map_err(|error| error.to_string())?;
        let app = NotebookApp::new(storage, library.to_owned(), LAUNCHED_AT, 305);
        let app = match APPLES_EMOJI_FONTS
            .iter()
            .find(|file| Path::new(file).exists())
        {
            Some(file) => app.with_emoji_font(&EmojiFont {
                file: file.into(),
                sizing: EmojiFontSizing::CoreText,
            }),
            None => app,
        };
        let mut taking = Self {
            host: TestHost::new(app, state),
            frames: Vec::new(),
            app_times: Vec::new(),
        };
        for _ in 0..4000 {
            std::thread::sleep(Duration::from_millis(1));
            taking.host.answer_key_store_requests();
            taking.host.pass_thread_wakes();
            taking.host.advance_time(FRAME_INTERVAL);
            let still = taking.host.refresh().is_none();
            if still && taking.host.app().viewport_anchor().is_some() {
                return Ok(taking);
            }
        }
        Err(format!(
            "the library did not open and settle: anchor {:?}, scrolling {:?}",
            taking.host.app().viewport_anchor(),
            taking.host.state().abilities.settings_platform
        ))
    }

    fn step(&mut self, input: impl FnOnce(&mut TestHost<NotebookApp>)) -> bool {
        self.host.pass_thread_wakes();
        self.host.advance_time(FRAME_INTERVAL);
        let started = Instant::now();
        input(&mut self.host);
        let Some(frame) = self.host.refresh() else {
            return false;
        };
        let list = frame.display_list.clone();
        self.app_times.push(started.elapsed());
        self.frames.push(list);
        true
    }

    fn until_rest(&mut self) {
        for _ in 0..400 {
            std::thread::sleep(Duration::from_micros(300));
            self.host.answer_key_store_requests();
            if !self.step(|_| {}) {
                return;
            }
        }
    }

    fn scene(&mut self, name: &'static str) -> Scene {
        let state = self.host.state();
        let device =
            |length: f32| whole_pixels_u16(whole_pixels_covering(length * state.area.scale.0));
        Scene {
            name,
            scale: state.area.scale,
            size: FrameSize {
                width: device(state.area.size.width),
                height: device(state.area.size.height),
            },
            frames: std::mem::take(&mut self.frames),
            app_times: std::mem::take(&mut self.app_times),
        }
    }

    fn still(&mut self, name: &'static str) -> Scene {
        self.until_rest();
        self.frames.clear();
        self.app_times.clear();
        let list = self.host.force_frame().display_list.clone();
        self.frames.push(list);
        self.scene(name)
    }

    fn scroll(&mut self, name: &'static str) -> Scene {
        let scroller = self.host.scrollers()[0];
        let step = if scroller.scroller_offset > scroller.extent / 2.0 {
            -24.0
        } else {
            24.0
        };
        for number in 1..=120_u8 {
            std::thread::sleep(Duration::from_millis(2));
            let motion = if number == 120 {
                ScrollerMotion::Settled
            } else {
                ScrollerMotion::Decelerating
            };
            self.step(|host| {
                let scroller = host.scrollers()[0];
                host.move_scroller(scroller.name, scroller.scroller_offset + step, motion);
            });
        }
        let scene = self.scene(name);
        self.until_rest();
        scene
    }

    fn type_text(&mut self, name: &'static str) -> Scene {
        self.until_rest();
        self.frames.clear();
        self.app_times.clear();
        for typed in "the quick brown fox jumps over the lazy dog again and again".chars() {
            self.step(|host| host.commit_text(&typed.to_string()));
            self.step(|_| {});
        }
        self.scene(name)
    }

    fn press_command(&mut self, key: &str) {
        self.step(|host| {
            for state in [KeyState::Pressed, KeyState::Released] {
                host.send_key(KeyEvent {
                    key: Key::Character(key.to_owned()),
                    text: Some(key.to_owned()),
                    state,
                    repeat: false,
                    modifiers: Modifiers::NONE.with(ModifierKey::Command),
                });
            }
        });
    }

    fn pointer(&mut self, kind: PointerKind, phase: PointerPhase, x: f32, y: f32) {
        self.step(|host| {
            host.send_pointer(PointerEvent {
                pointer: PointerId(0),
                kind,
                phase,
                button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
                position: Point::new(x, y),
                modifiers: Modifiers::NONE,
            });
        });
    }
}

fn mac() -> HostState {
    let mut state = macos_desktop_state(Size::new(1200.0, 900.0));
    state.area.scale = Scale(2.0);
    state
}

fn iphone() -> HostState {
    let mut state = ios_state(Size::new(393.0, 852.0));
    state.area.scale = Scale(3.0);
    state.area.covered = Insets {
        top: 59.0,
        bottom: 34.0,
        ..Insets::ZERO
    };
    state
}

/// Every scene, opened on copies of `library` that it types into.
pub fn scenes(library: &Path) -> Result<Vec<Scene>, String> {
    let mut scenes = Vec::new();
    let mut on_mac = Taking::open(library, mac())?;
    scenes.push(on_mac.still("mac-notes"));
    scenes.push(on_mac.scroll("mac-scroll"));
    on_mac.pointer(PointerKind::Mouse, PointerPhase::Down, 650.0, 420.0);
    on_mac.pointer(PointerKind::Mouse, PointerPhase::Up, 650.0, 420.0);
    scenes.push(on_mac.type_text("mac-typing"));
    on_mac.until_rest();
    on_mac.scene("dropped");
    for _ in 0..2 {
        on_mac.press_command("1");
        on_mac.until_rest();
    }
    scenes.push(on_mac.scene("mac-notes-sidebar-slides"));
    on_mac.step(|host| host.commit_text("😀 🎉 👩‍👩‍👧 ❤️ 🇳🇿 🍏🍎🍐🍊🍋🍌🍉🍇"));
    scenes.push(on_mac.still("mac-emoji"));
    on_mac.press_command("2");
    on_mac.until_rest();
    scenes.push(on_mac.scene("mac-info-sidebar-slides"));
    on_mac.press_command(",");
    scenes.push(on_mac.still("mac-settings"));
    drop(on_mac);

    let mut on_iphone = Taking::open(library, iphone())?;
    scenes.push(on_iphone.still("iphone-notes"));
    on_iphone.press_command("1");
    on_iphone.until_rest();
    scenes.push(on_iphone.scene("iphone-strip-pan"));
    scenes.push(on_iphone.still("iphone-notes-sidebar"));
    on_iphone.press_command("1");
    on_iphone.until_rest();
    on_iphone.press_command("2");
    on_iphone.until_rest();
    on_iphone.scene("dropped");
    scenes.push(on_iphone.still("iphone-info-sidebar"));
    drop(on_iphone);
    let mut on_iphone = Taking::open(library, iphone())?;
    scenes.push(on_iphone.scroll("iphone-scroll"));
    Ok(scenes)
}
