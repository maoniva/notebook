use std::cell::RefCell;
use std::ffi::{CString, c_char, c_int};
use std::fmt::Write as _;

use block2::{DynBlock, RcBlock};
use dispatch2::DispatchQueue;
use objc2::rc::{Retained, Weak};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSHomeDirectory, NSRange, NSUndoManager};
use objc2_ui_kit::{UITextInput, UITextView};

use crate::content_view::EditorContentView;
use crate::controller::EditorViewController;

pub const PREFIX: &str = "com.avinoam.nbrust.ticket10.";
pub const REVEAL_Y: f64 = 200.0;

pub enum Inspected {
    Editor(Weak<EditorContentView>, Weak<EditorViewController>),
    Reference(Weak<UITextView>),
}

thread_local! {
    static TARGET: RefCell<Option<Inspected>> = const { RefCell::new(None) };
}

unsafe extern "C" {
    fn notify_register_dispatch(
        name: *const c_char,
        out_token: *mut c_int,
        queue: &DispatchQueue,
        handler: &DynBlock<dyn Fn(c_int)>,
    ) -> u32;
    fn notify_get_state(token: c_int, state: *mut u64) -> u32;
}

pub fn install(target: Inspected) {
    let first = TARGET.with(|cell| cell.replace(Some(target)).is_none());
    if !first {
        return;
    }
    listen("dump", |_| dump());
    listen("undo", |_| with_undo_manager(|history| history.undo()));
    listen("redo", |_| with_undo_manager(|history| history.redo()));
    listen("focus", |_| focus());
    listen("select", |state| select(state as usize));
    listen("locate", |state| locate(state as usize));
    listen("reveal", |state| reveal(state as usize));
}

fn listen(verb: &str, handler: fn(u64)) {
    let name = CString::new(format!("{PREFIX}{verb}")).expect("no NUL in names");
    let block = RcBlock::new(move |token: c_int| {
        let mut state = 0u64;
        unsafe { notify_get_state(token, &mut state) };
        handler(state);
    });
    let mut token: c_int = 0;
    unsafe { notify_register_dispatch(name.as_ptr(), &mut token, DispatchQueue::main(), &block) };
}

pub fn file(name: &str) -> String {
    format!("{}/Documents/{name}", NSHomeDirectory())
}

fn with_target<T>(body: impl FnOnce(&Inspected) -> Option<T>) -> Option<T> {
    TARGET.with(|cell| cell.borrow().as_ref().and_then(body))
}

fn with_undo_manager(body: impl FnOnce(&NSUndoManager)) {
    let history = with_target(|target| match target {
        Inspected::Editor(view, _) => Some(view.load()?.history()),
        Inspected::Reference(view) => view.load()?.undoManager(),
    });
    if let Some(history) = history {
        body(&history);
    }
}

fn focus() {
    with_target(|target| {
        match target {
            Inspected::Editor(view, _) => view.load()?.becomeFirstResponder(),
            Inspected::Reference(view) => view.load()?.becomeFirstResponder(),
        };
        Some(())
    });
}

fn select(offset: usize) {
    with_target(|target| {
        match target {
            Inspected::Editor(view, _) => view.load()?.select_programmatically(offset),
            Inspected::Reference(view) => {
                let view = view.load()?;
                view.setSelectedRange(NSRange::new(offset, 0));
                view.scrollRangeToVisible(NSRange::new(offset, 0));
            }
        }
        Some(())
    });
}

fn caret_rect(offset: usize) -> Option<CGRect> {
    with_target(|target| match target {
        Inspected::Editor(view, _) => {
            let view = view.load()?;
            let rect = view.core()?.caret_rect(offset, false);
            Some(view.convertRect_toView(rect, None))
        }
        Inspected::Reference(view) => {
            let view = view.load()?;
            let position = view.positionFromPosition_offset(&view.beginningOfDocument(), offset as isize)?;
            Some(view.convertRect_toView(view.caretRectForPosition(&position), None))
        }
    })
}

fn locate(offset: usize) {
    if let Some(rect) = caret_rect(offset) {
        let text = format!(
            "{:.1},{:.1},{:.1}",
            rect.origin.x + rect.size.width / 2.0,
            rect.origin.y + rect.size.height / 2.0,
            rect.size.height
        );
        let _ = std::fs::write(file("point.txt"), text);
    }
}

fn reveal(offset: usize) {
    with_target(|target| {
        match target {
            Inspected::Editor(_, controller) => controller.load()?.reveal_offset(offset, REVEAL_Y),
            Inspected::Reference(view) => {
                let view = view.load()?;
                let position = view.positionFromPosition_offset(&view.beginningOfDocument(), offset as isize)?;
                let mut content = view.contentOffset();
                content.y = view.caretRectForPosition(&position).origin.y - REVEAL_Y;
                view.setContentOffset(content);
            }
        }
        Some(())
    });
}

struct State {
    text: String,
    selection: (usize, usize),
    marked: Option<(usize, usize)>,
    history: Option<Retained<NSUndoManager>>,
}

fn state() -> Option<State> {
    with_target(|target| match target {
        Inspected::Editor(view, _) => {
            let view = view.load()?;
            let core = view.core()?;
            let range = core.selected_range();
            Some(State {
                text: String::from_utf16_lossy(&core.text(0..core.length())),
                selection: (range.start, range.end),
                marked: core.marked().map(|range| (range.start, range.end)),
                history: Some(view.history()),
            })
        }
        Inspected::Reference(view) => {
            let view = view.load()?;
            let range = view.selectedRange();
            let marked = view.markedTextRange().map(|marked| {
                let start = view.offsetFromPosition_toPosition(&view.beginningOfDocument(), &marked.start());
                let end = view.offsetFromPosition_toPosition(&view.beginningOfDocument(), &marked.end());
                (start as usize, end as usize)
            });
            Some(State {
                text: view.text().to_string(),
                selection: (range.location, range.location + range.length),
                marked,
                history: view.undoManager(),
            })
        }
    })
}

fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            character if (character as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", character as u32);
            }
            character => out.push(character),
        }
    }
    out.push('"');
    out
}

fn dump() {
    let Some(state) = state() else { return };
    let (can_undo, can_redo, undo_name) = match &state.history {
        Some(history) => (history.canUndo(), history.canRedo(), history.undoActionName().to_string()),
        None => (false, false, String::new()),
    };
    let mut json = String::from("{");
    let _ = write!(json, "\"canRedo\": {can_redo}, \"canUndo\": {can_undo}, ");
    if let Some((start, end)) = state.marked {
        let _ = write!(json, "\"marked\": [{start}, {end}], ");
    }
    let _ = write!(
        json,
        "\"selection\": [{}, {}], \"text\": {}, \"undoName\": {}}}",
        state.selection.0,
        state.selection.1,
        quoted(&state.text),
        quoted(&undo_name)
    );
    let _ = std::fs::write(file("state.json"), json);
}
