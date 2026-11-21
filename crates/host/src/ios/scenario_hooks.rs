use std::cell::RefCell;
use std::ffi::c_void;
use std::fmt::Write as _;
use std::path::PathBuf;

use objc2::MainThreadMarker;
use objc2::rc::{Retained, Weak};
use objc2_core_foundation::{
    CFDictionary, CFNotificationCenter, CFNotificationName, CFNotificationSuspensionBehavior,
    CFString, CGPoint, CGRect,
};
use objc2_foundation::NSRange;
use objc2_quartz_core::CACurrentMediaTime;
use objc2_ui_kit::{UIScrollView, UITextInput, UITextPosition, UITextRange, UITextView, UIView};

use super::Scenario;
use super::scenario_recording::record_scrolling;
use super::scroll_view::HostScrollView;
use super::text_input_view::TextInputView;
use crate::apple::Utf16Range;

const CARET_TOP_AFTER_SELECT: f64 = 200.0;
const TEXT_READING_Y_BELOW_STATUS_BAR: f64 = 120.0;
const VERBS: [&str; 12] = [
    "dump", "focus", "select", "locate", "place", "showat", "show", "kinds", "scrolled", "record",
    "undo", "redo",
];

/// What the scenario hooks act on: the app's scroll view, or the platform's own `UITextView` that a scenario
/// compares it with.
pub enum HookTarget {
    /// The app, through its scroll view and text input view.
    App(Weak<HostScrollView>),
    /// The `UITextView` the program shows in place of the app.
    Reference(Weak<UITextView>),
}

struct InputState {
    text: String,
    selection: Utf16Range,
    marked: Option<Utf16Range>,
}

thread_local! {
    static SCENARIO: RefCell<Option<Scenario>> = const { RefCell::new(None) };
    static TARGET: RefCell<Option<HookTarget>> = const { RefCell::new(None) };
}

/// Keeps how the program runs a scenario until the scene connects, or nothing when it runs none.
pub fn keep_scenario(scenario: Option<Scenario>) {
    SCENARIO.with(|kept| kept.replace(scenario));
}

/// How the program runs a scenario, if it runs one.
pub fn kept_scenario() -> Option<Scenario> {
    SCENARIO.with(|kept| kept.borrow().clone())
}

/// Listens for the scenario's Darwin notifications, each named the scenario's notification prefix and a verb, and
/// acts on `target` for each. A verb's argument is read from `Documents/scenario-argument.txt` in the app's container,
/// and what a verb reports goes to `Documents/state.json` or `Documents/point.txt` there.
pub fn listen(target: HookTarget) {
    TARGET.with(|kept| kept.replace(Some(target)));
    let (Some(center), Some(scenario)) = (
        CFNotificationCenter::darwin_notify_center(),
        kept_scenario(),
    ) else {
        return;
    };
    for verb in VERBS {
        let name = CFString::from_str(&format!("{}{verb}", scenario.notification_prefix));
        // SAFETY: the observer is null, which the Darwin center takes as no observer; the callback has the type the
        // center calls and lives for the process; the object is null, as the Darwin center requires.
        unsafe {
            center.add_observer(
                std::ptr::null(),
                Some(notified),
                Some(&name),
                std::ptr::null(),
                CFNotificationSuspensionBehavior::DeliverImmediately,
            );
        }
    }
}

unsafe extern "C-unwind" fn notified(
    _center: *mut CFNotificationCenter,
    _observer: *mut c_void,
    name: *const CFNotificationName,
    _object: *const c_void,
    _user_info: *const CFDictionary,
) {
    // SAFETY: the Darwin center passes the name it was registered with, a valid CFString, or null.
    let Some(name) = (unsafe { name.as_ref() }) else {
        return;
    };
    if MainThreadMarker::new().is_none() {
        return;
    }
    let name = name.to_string();
    let Some(scenario) = kept_scenario() else {
        return;
    };
    if let Some(verb) = name.strip_prefix(&scenario.notification_prefix) {
        act(verb, &argument());
    }
}

fn documents() -> PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_default();
    PathBuf::from(home).join("Documents")
}

fn argument() -> String {
    std::fs::read_to_string(documents().join("scenario-argument.txt"))
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn act(verb: &str, argument: &str) {
    TARGET.with(|target| {
        let target = target.borrow();
        match target.as_ref() {
            Some(HookTarget::App(scroll_view)) => {
                if let Some(scroll_view) = scroll_view.load() {
                    act_on_app(&scroll_view, verb, argument);
                }
            }
            Some(HookTarget::Reference(text_view)) => {
                if let Some(text_view) = text_view.load() {
                    act_on_reference(&text_view, verb, argument);
                }
            }
            None => {}
        }
    });
}

fn act_on_app(scroll_view: &HostScrollView, verb: &str, argument: &str) {
    let units = argument.parse::<usize>().unwrap_or(0);
    let Some(view) = scroll_view.text_input_view() else {
        return;
    };
    match verb {
        "dump" => {
            let state = view.with_document(|document| InputState {
                text: document.text(Utf16Range {
                    start: 0,
                    end: document.len(),
                }),
                selection: document.selected_range(),
                marked: document.marked_range(),
            });
            if let Some(state) = state {
                write_state(&state);
            }
        }
        "focus" => {
            view.becomeFirstResponder();
        }
        "select" => {
            scroll_view.show_start();
            view.select_and_tell(Utf16Range {
                start: units,
                end: units,
            });
            let caret = view.caret_rect_on_screen(units);
            scroll_view.show_content_at(caret.origin.y - CARET_TOP_AFTER_SELECT);
        }
        "locate" => {
            scroll_view.show_start();
            write_point(view.caret_rect_on_screen(units));
        }
        "place" => write_point(view.caret_rect_on_screen(units)),
        "showat" => {
            let (units, y) = units_and_height_on_screen(argument);
            scroll_view.show_start();
            let caret = view.caret_rect_on_screen(units);
            scroll_view.show_content_at(caret.origin.y - y);
        }
        "undo" => view.undo_or_redo(true),
        "redo" => view.undo_or_redo(false),
        _ => act_on_app_scrolling(scroll_view, view, verb, argument),
    }
}

fn act_on_app_scrolling(
    scroll_view: &HostScrollView,
    view: &TextInputView,
    verb: &str,
    argument: &str,
) {
    match verb {
        "show" => {
            let furthest = scroll_view.contentSize().height - scroll_view.bounds().size.height;
            let wanted = match argument {
                "middle" => furthest / 2.0,
                "end" => furthest,
                _ => 0.0,
            };
            scroll_view.show_content_at(wanted - scroll_view.contentOffset().y);
            let middle = view
                .window()
                .map_or_else(CGRect::default, |window| window.bounds());
            write_point(middle);
        }
        "kinds" => {
            let mut kinds = String::new();
            let (middle, runs) = view.hit_kinds_down_the_middle();
            for (kind, top, bottom) in runs {
                let _ = writeln!(kinds, "{kind:?},{middle:.1},{top:.1},{bottom:.1}");
            }
            let _ = std::fs::write(documents().join("kinds.txt"), kinds);
        }
        "scrolled" => {
            let mut children = String::new();
            for (name, offset) in scroll_view.child_offsets() {
                let _ = write!(children, ",{}={offset:.1}", name.0);
            }
            write_scrolled(scroll_view, argument, &children);
        }
        "record" => record_app(scroll_view, view, argument),
        _ => {}
    }
}

fn act_on_reference(text_view: &UITextView, verb: &str, argument: &str) {
    let units = argument.parse::<usize>().unwrap_or(0);
    match verb {
        "scrolled" => write_scrolled(text_view, argument, ""),
        "record" => record_reference(text_view, argument),
        "showat" => show_reference_at(text_view, argument),
        "dump" => write_state(&reference_state(text_view)),
        "focus" => {
            text_view.becomeFirstResponder();
        }
        "select" => {
            let start = text_view.beginningOfDocument();
            let offset = isize::try_from(units).unwrap_or(isize::MAX);
            if let Some(position) = text_view.positionFromPosition_offset(&start, offset) {
                let caret = text_view.textRangeFromPosition_toPosition(&position, &position);
                text_view.setSelectedTextRange(caret.as_deref());
                text_view.scrollRangeToVisible(NSRange::new(units, 0));
            }
        }
        "locate" | "place" => {
            let start = text_view.beginningOfDocument();
            let offset = isize::try_from(units).unwrap_or(isize::MAX);
            if let Some(position) = text_view.positionFromPosition_offset(&start, offset) {
                let view: &UIView = text_view.as_ref();
                write_point(
                    view.convertRect_toView(text_view.caretRectForPosition(&position), None),
                );
            }
        }
        "undo" | "redo" => {
            if let Some(history) = text_view.undoManager() {
                if verb == "undo" {
                    history.undo();
                } else {
                    history.redo();
                }
            }
        }
        _ => {}
    }
}

fn write_scrolled(scroll_view: &UIScrollView, name: &str, children: &str) {
    let scrolled = format!(
        "{:.1},{:.1}{children},at={:.4}",
        scroll_view.contentOffset().y,
        scroll_view.contentSize().height,
        CACurrentMediaTime()
    );
    let _ = std::fs::write(documents().join(format!("scrolled-{name}.txt")), scrolled);
}

fn record_app(scroll_view: &HostScrollView, view: &TextInputView, argument: &str) {
    let text_input_view = Weak::from(view);
    let reading = move || {
        text_input_view
            .load()
            .map(|view| {
                let selection = view.with_document(|document| document.selected_range());
                let width = view
                    .window()
                    .map_or(0.0, |window| window.bounds().size.width);
                let shown = view.units_at_screen_point(CGPoint::new(
                    width / 2.0,
                    TEXT_READING_Y_BELOW_STATUS_BAR,
                ));
                text_reading(selection, shown)
            })
            .unwrap_or_default()
    };
    record(scroll_view, argument, Box::new(reading));
}

fn record_reference(text_view: &UITextView, argument: &str) {
    let reference = Weak::from(text_view);
    let reading = move || {
        reference
            .load()
            .map(|text_view| {
                let view: &UIView = text_view.as_ref();
                let width = view.bounds().size.width;
                let point = view.convertPoint_fromView(
                    CGPoint::new(width / 2.0, TEXT_READING_Y_BELOW_STATUS_BAR),
                    None,
                );
                let start = text_view.beginningOfDocument();
                let shown = text_view
                    .closestPositionToPoint(point)
                    .and_then(|position| {
                        usize::try_from(text_view.offsetFromPosition_toPosition(&start, &position))
                            .ok()
                    });
                text_reading(Some(reference_state_selection(&text_view)), shown)
            })
            .unwrap_or_default()
    };
    record(text_view, argument, Box::new(reading));
}

fn show_reference_at(text_view: &UITextView, argument: &str) {
    let (units, y) = units_and_height_on_screen(argument);
    let start = text_view.beginningOfDocument();
    let offset = isize::try_from(units).unwrap_or(isize::MAX);
    if let Some(position) = text_view.positionFromPosition_offset(&start, offset) {
        let view: &UIView = text_view.as_ref();
        text_view.setContentOffset_animated(CGPoint::new(0.0, 0.0), false);
        view.layoutIfNeeded();
        let caret = view.convertRect_toView(text_view.caretRectForPosition(&position), None);
        text_view.setContentOffset_animated(CGPoint::new(0.0, caret.origin.y - y), false);
    }
}

fn record(scroll_view: &UIScrollView, argument: &str, text_reading: Box<dyn Fn() -> String>) {
    let seconds = argument.parse().unwrap_or(0.0);
    record_scrolling(
        scroll_view,
        seconds,
        documents().join("scrolled-recording.txt"),
        text_reading,
    );
}

fn text_reading(selection: Option<Utf16Range>, shown: Option<usize>) -> String {
    let or_dash =
        |units: Option<usize>| units.map_or_else(|| "-".to_owned(), |units| units.to_string());
    format!(
        "{} {} {}",
        or_dash(selection.map(|range| range.start)),
        or_dash(selection.map(|range| range.end)),
        or_dash(shown)
    )
}

fn units_and_height_on_screen(argument: &str) -> (usize, f64) {
    let (units, height) = argument.split_once(',').unwrap_or((argument, "300"));
    (units.parse().unwrap_or(0), height.parse().unwrap_or(300.0))
}

fn reference_state_selection(text_view: &UITextView) -> Utf16Range {
    let start = text_view.beginningOfDocument();
    let units = |position: Retained<UITextPosition>| {
        usize::try_from(text_view.offsetFromPosition_toPosition(&start, &position)).unwrap_or(0)
    };
    text_view
        .selectedTextRange()
        .map(|range| Utf16Range {
            start: units(range.start()),
            end: units(range.end()),
        })
        .unwrap_or_default()
}

fn reference_state(text_view: &UITextView) -> InputState {
    let start = text_view.beginningOfDocument();
    let units_of = |range: Retained<UITextRange>| {
        let units = |position: Retained<UITextPosition>| {
            usize::try_from(text_view.offsetFromPosition_toPosition(&start, &position)).unwrap_or(0)
        };
        Utf16Range {
            start: units(range.start()),
            end: units(range.end()),
        }
    };
    let marked = text_view.markedTextRange().map(units_of);
    let selection = text_view
        .selectedTextRange()
        .map(units_of)
        .unwrap_or_default();
    InputState {
        text: text_view.text().to_string(),
        selection,
        marked,
    }
}

fn write_point(rect: CGRect) {
    let point = format!(
        "{:.1},{:.1},{:.1}",
        rect.origin.x + rect.size.width / 2.0,
        rect.origin.y + rect.size.height / 2.0,
        rect.size.height
    );
    let _ = std::fs::write(documents().join("point.txt"), point);
}

fn write_state(state: &InputState) {
    let mut json = String::from("{");
    if let Some(marked) = state.marked {
        let _ = write!(json, "\"marked\": [{}, {}], ", marked.start, marked.end);
    }
    let _ = write!(
        json,
        "\"selection\": [{}, {}], \"text\": {}}}",
        state.selection.start,
        state.selection.end,
        quoted(&state.text)
    );
    let _ = std::fs::write(documents().join("state.json"), json);
}

fn quoted(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            character if u32::from(character) < 0x20 => {
                let _ = write!(quoted, "\\u{:04x}", u32::from(character));
            }
            character => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}
