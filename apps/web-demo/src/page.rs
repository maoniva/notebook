use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use drawing::FrameRenderer;
use drawing_skia::WebGlRenderer;
use host_contract::{
    Appearance, ClipboardContent, ClipboardRepresentation, EmojiFont, EmojiFontSizing, HostTime,
    Key, ModifierKey, Modifiers, NamedKey, PointerButton, PointerShape, ScrollPhase,
    ServiceFailure, TimeZoneOffsetChange, TimeZoneOffsets,
};
use host_shared::{InputMethodEvent, PlatformClipboard, WheelDelta};
use notebook_app::{NotebookApp, random_seed, wall_clock};

use crate::linux::ON_A_MAC;
use crate::time_zone_files::{TimeZoneFiles, ZONE};
use crate::window_host::{InputMethodRequest, KeyPress, SurfaceSize, WindowHost};
use crate::window_placing::WindowReport;

const LIBRARY: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/page/library.sqlite"));

#[derive(Debug, Default)]
struct Clipboard {
    content: ClipboardContent,
    to_copy: Option<String>,
}

#[derive(Debug)]
struct PageClipboard(Rc<RefCell<Clipboard>>);

impl PlatformClipboard for PageClipboard {
    fn write(&mut self, content: &ClipboardContent) -> Result<(), ServiceFailure> {
        let mut clipboard = self.0.borrow_mut();
        clipboard.to_copy = content.plain_text().map(str::to_owned);
        clipboard.content = content.clone();
        Ok(())
    }

    fn read(&mut self, formats: &[String]) -> Result<ClipboardContent, ServiceFailure> {
        let clipboard = self.0.borrow();
        Ok(ClipboardContent {
            representations: formats
                .iter()
                .filter_map(|format| {
                    clipboard
                        .content
                        .representations
                        .iter()
                        .find(|held| held.format == *format)
                        .cloned()
                })
                .collect(),
        })
    }
}

struct Page {
    host: WindowHost<NotebookApp>,
    renderer: WebGlRenderer,
    clipboard: Rc<RefCell<Clipboard>>,
    /// What the page is to do: lines of words the page reads after each call.
    told: String,
    returned: CString,
}

thread_local! {
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
    static ZONE_CHANGES: RefCell<Vec<TimeZoneOffsetChange>> = const { RefCell::new(Vec::new()) };
}

fn time(millis: f64) -> HostTime {
    HostTime(Duration::from_secs_f64(millis.max(0.0) / 1000.0))
}

fn with<R: Default>(act: impl FnOnce(&mut Page) -> R) -> R {
    PAGE.with_borrow_mut(|page| page.as_mut().map(act).unwrap_or_default())
}

unsafe fn text(pointer: *const c_char) -> String {
    // SAFETY: the page passes a string that lives for the call.
    unsafe { CStr::from_ptr(pointer) }.to_string_lossy().into_owned()
}

fn surface(width: u32, height: u32, scale: f64) -> SurfaceSize {
    SurfaceSize { width, height, scale_factor: scale }
}

const fn appearance(dark: i32) -> Appearance {
    if dark != 0 { Appearance::Dark } else { Appearance::Light }
}

#[unsafe(no_mangle)]
pub extern "C" fn wd_zone_change(at_unix_seconds: f64, offset_seconds: i32) {
    ZONE_CHANGES.with_borrow_mut(|changes| {
        changes.push(TimeZoneOffsetChange { at_unix_seconds: at_unix_seconds as i64, offset_seconds });
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn wd_start(
    now: f64, width: u32, height: u32, scale: f64, dark: i32, mac: i32, first_offset_seconds: i32,
) -> i32 {
    ON_A_MAC.set(mac != 0);
    ZONE.set(TimeZoneOffsets {
        first_offset_seconds,
        changes: Arc::from(ZONE_CHANGES.take()),
    });
    let library = PathBuf::from("/demo/notebook.sqlite");
    std::fs::create_dir_all("/demo").expect("the folder is made in memory");
    std::fs::write(&library, LIBRARY).expect("the library is written in memory");
    let storage = notebook_store_sqlite::storage_on_the_calling_thread();
    let app = NotebookApp::new(storage, library, wall_clock(), random_seed())
        .with_wall_clock(|_| wall_clock());
    let emoji = PathBuf::from("/emoji.ttf");
    let app = if emoji.is_file() {
        app.with_emoji_font(&EmojiFont { file: emoji, sizing: EmojiFontSizing::TextSize })
    } else {
        app
    };
    let now = time(now);
    let mut host = WindowHost::new(app, surface(width, height, scale), now);
    let clipboard = Rc::new(RefCell::new(Clipboard::default()));
    host.use_clipboard(Box::new(PageClipboard(Rc::clone(&clipboard))));
    host.set_appearance(appearance(dark), now);
    host.read_time_zone_from(TimeZoneFiles, now);
    host.report_window(WindowReport { position: None, maximised: true, full_screen: false }, now);
    host.set_focus(true, now);
    let renderer = match WebGlRenderer::new() {
        Ok(renderer) => renderer,
        Err(why) => {
            eprintln!("notebook: {why}");
            return 0;
        }
    };
    PAGE.set(Some(Page { host, renderer, clipboard, told: String::new(), returned: CString::default() }));
    1
}

/// Runs what waits, and draws a frame when the app wants one. Gives 1 when it drew.
#[unsafe(no_mangle)]
pub extern "C" fn wd_refresh(now: f64) -> i32 {
    with(|page| {
        let now = time(now);
        page.host.wake_if_due(now);
        reactive_values::run_waiting_jobs();
        page.host.pass_thread_wakes(now);
        page.host.end_turn(now);
        if !page.host.wants_frame() {
            return 0;
        }
        let frame = page.host.frame(now);
        let mut size = page.host.frame_size();
        if let Err(why) = page.renderer.draw_frame(&frame.display_list, frame.scale, &mut size) {
            eprintln!("notebook: {why}");
        }
        1
    })
}

/// What the page is to do since the last call, a line for each thing.
#[unsafe(no_mangle)]
pub extern "C" fn wd_told(now: f64) -> *const c_char {
    PAGE.with_borrow_mut(|page| {
        let Some(page) = page.as_mut() else { return c"".as_ptr() };
        page.host.end_turn(time(now));
        if let Some(shape) = page.host.take_pointer_shape() {
            page.told.push_str("cursor ");
            page.told.push_str(match shape {
                PointerShape::Arrow => "default",
                PointerShape::Text => "text",
                PointerShape::Hand => "pointer",
                PointerShape::Grab => "grab",
                PointerShape::Grabbing => "grabbing",
                PointerShape::ResizeSideways => "ew-resize",
            });
            page.told.push('\n');
        }
        for change in page.host.take_window_changes() {
            if let crate::window_host::WindowChange::Appearance(asked) = change {
                page.host.set_appearance(asked, time(now));
            }
        }
        for request in page.host.take_input_method_requests() {
            match request {
                InputMethodRequest::Enable(state) | InputMethodRequest::Update(state) => {
                    let caret = state.caret_area;
                    page.told.push_str(&format!(
                        "caret {} {} {}\n",
                        caret.origin.x, caret.origin.y, caret.size.height
                    ));
                }
                InputMethodRequest::Disable => page.told.push_str("nocaret\n"),
            }
        }
        if let Some(copied) = page.clipboard.borrow_mut().to_copy.take() {
            page.told.push_str("copy ");
            page.told.push_str(&copied.replace('\\', "\\\\").replace('\n', "\\n"));
            page.told.push('\n');
        }
        page.returned = CString::new(std::mem::take(&mut page.told).replace('\0', "")).unwrap_or_default();
        page.returned.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn wd_resize(now: f64, width: u32, height: u32, scale: f64) {
    with(|page| {
        page.host.resize(surface(width, height, scale), time(now));
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn wd_appearance(now: f64, dark: i32) {
    with(|page| page.host.set_appearance(appearance(dark), time(now)));
}

#[unsafe(no_mangle)]
pub extern "C" fn wd_focus(now: f64, focused: i32) {
    with(|page| {
        page.host.set_focus(focused != 0, time(now));
    });
}

fn modifiers(held: i32) -> Modifiers {
    [(1, ModifierKey::Shift), (2, ModifierKey::Control), (4, ModifierKey::Alt), (8, ModifierKey::Command)]
        .into_iter()
        .filter(|(bit, _)| held & bit != 0)
        .fold(Modifiers::NONE, |modifiers, (_, key)| modifiers.with(key))
}

/// `phase` is 0 for a move, 1 for a press, 2 for a release.
#[unsafe(no_mangle)]
pub extern "C" fn wd_pointer(now: f64, phase: i32, x: f64, y: f64, button: i32, held: i32) {
    with(|page| {
        let now = time(now);
        page.host.set_modifiers(modifiers(held));
        page.host.move_pointer(x, y, now);
        let button = match button {
            0 => PointerButton::Primary,
            1 => PointerButton::Middle,
            2 => PointerButton::Secondary,
            3 => PointerButton::Back,
            _ => PointerButton::Forward,
        };
        match phase {
            1 => { page.host.press_button(button, now); }
            2 => { page.host.release_button(button, now); }
            _ => {}
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn wd_wheel(now: f64, x: f64, y: f64, held: i32) {
    with(|page| {
        page.host.set_modifiers(modifiers(held));
        page.host.turn_wheel(WheelDelta::DevicePixels { x: -x, y: -y }, ScrollPhase::Wheel, time(now));
    });
}

fn key_of(name: String) -> Key {
    Key::Named(match name.as_str() {
        "Enter" => NamedKey::Enter,
        "Tab" => NamedKey::Tab,
        "Backspace" => NamedKey::Backspace,
        "Delete" => NamedKey::Delete,
        "Escape" => NamedKey::Escape,
        "ArrowLeft" => NamedKey::ArrowLeft,
        "ArrowRight" => NamedKey::ArrowRight,
        "ArrowUp" => NamedKey::ArrowUp,
        "ArrowDown" => NamedKey::ArrowDown,
        "Home" => NamedKey::Home,
        "End" => NamedKey::End,
        "PageUp" => NamedKey::PageUp,
        "PageDown" => NamedKey::PageDown,
        _ if name.chars().count() == 1 => return Key::Character(name),
        _ => NamedKey::Unidentified,
    })
}

/// # Safety
/// `key` is a string that lives for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wd_key(now: f64, down: i32, key: *const c_char, repeat: i32, held: i32) {
    // SAFETY: as this function's own.
    let name = unsafe { text(key) };
    with(|page| {
        let now = time(now);
        page.host.set_modifiers(modifiers(held));
        let types = held & (2 | 8) == 0;
        let key = key_of(name);
        if down == 0 {
            page.host.release_key(key, now);
            return;
        }
        let text = match &key {
            Key::Character(typed) if types => Some(typed.clone()),
            _ => None,
        };
        page.host.press_key(KeyPress { key, text, repeat: repeat != 0 }, now);
    });
}

/// `kind` is 0 for composing text, 1 for a commit.
///
/// # Safety
/// `composed` is a string that lives for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wd_compose(now: f64, kind: i32, composed: *const c_char) {
    // SAFETY: as this function's own.
    let text = unsafe { text(composed) };
    with(|page| {
        let event = if kind == 0 {
            InputMethodEvent::Preedit { text, selection: None }
        } else {
            InputMethodEvent::Commit(text)
        };
        page.host.pass_input_method_event(event, time(now));
    });
}

/// Puts `pasted` on the app's clipboard, unless it is what the app itself copied last, whose formats are kept.
///
/// # Safety
/// `pasted` is a string that lives for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wd_clipboard(pasted: *const c_char) {
    // SAFETY: as this function's own.
    let text = unsafe { text(pasted) };
    with(|page| {
        let mut clipboard = page.clipboard.borrow_mut();
        if clipboard.content.plain_text() != Some(text.as_str()) {
            clipboard.content = ClipboardContent {
                representations: vec![ClipboardRepresentation::plain_text(&text)],
            };
        }
    });
}
