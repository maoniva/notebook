use std::ops::Range;

use crate::editing::Outcome;
use crate::editor::Editor;
use crate::ffi::{NbRect, editor};
use crate::geometry::{Caret, Direction, Rect};
use crate::history::EditKind;
use crate::text::Selection;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct NbRange {
    pub start: usize,
    pub end: usize,
}

impl NbRange {
    fn range(&self) -> Range<usize> {
        self.start.min(self.end)..self.end.max(self.start)
    }

    fn from(range: Range<usize>) -> Self {
        Self {
            start: range.start,
            end: range.end,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct NbCaret {
    pub offset: usize,
    pub upstream: bool,
}

impl NbCaret {
    fn caret(&self) -> Caret {
        Caret {
            offset: self.offset,
            upstream: self.upstream,
        }
    }

    fn from(caret: Caret) -> Self {
        Self {
            offset: caret.offset,
            upstream: caret.upstream,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct NbSelection {
    pub anchor: usize,
    pub focus: usize,
    pub upstream: bool,
    pub has_marked: bool,
    pub marked: NbRange,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct NbSelectionRect {
    pub rect: NbRect,
    pub rtl: bool,
    pub contains_start: bool,
    pub contains_end: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct NbChange {
    pub changed: bool,
    pub new_group: bool,
}

fn rect(rect: Rect) -> NbRect {
    NbRect {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    }
}

fn utf16<'a>(text: *const u16, length: usize) -> String {
    let units: &'a [u16] = match text.is_null() {
        true => &[],
        false => unsafe { std::slice::from_raw_parts(text, length) },
    };
    String::from_utf16_lossy(units)
}

fn change(handle: *mut Editor, outcome: Outcome) -> NbChange {
    let outcome = editor(handle).apply(outcome);
    NbChange {
        changed: !outcome.splices.is_empty(),
        new_group: outcome.new_group,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_insert(handle: *mut Editor, text: *const u16, length: usize) -> NbChange {
    let outcome = editor(handle).text.insert(&utf16(text, length));
    change(handle, outcome)
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_replace(handle: *mut Editor, range: NbRange, text: *const u16, length: usize, kind: u8) -> NbChange {
    let outcome = editor(handle)
        .text
        .replace(range.range(), &utf16(text, length), EditKind::from_code(kind));
    change(handle, outcome)
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_delete_backward(handle: *mut Editor) -> NbChange {
    let outcome = editor(handle).text.delete_backward();
    change(handle, outcome)
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_set_marked(handle: *mut Editor, text: *const u16, length: usize, selected: NbRange) -> NbChange {
    let outcome = editor(handle).text.set_marked(&utf16(text, length), selected.range());
    change(handle, outcome)
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_unmark(handle: *mut Editor) {
    editor(handle).text.unmark();
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_toggle_bold(handle: *mut Editor) -> NbChange {
    let outcome = editor(handle).text.toggle_bold();
    change(handle, outcome)
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_is_bold(handle: *mut Editor) -> bool {
    editor(handle).is_bold()
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_undo(handle: *mut Editor) -> bool {
    match editor(handle).text.undo() {
        Some(outcome) => change(handle, outcome).changed,
        None => false,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_redo(handle: *mut Editor) -> bool {
    match editor(handle).text.redo() {
        Some(outcome) => change(handle, outcome).changed,
        None => false,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_close_undo_group(handle: *mut Editor) {
    editor(handle).text.history.close();
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_selection(handle: *mut Editor) -> NbSelection {
    let document = editor(handle).document();
    let selection = document.selection;
    NbSelection {
        anchor: selection.anchor,
        focus: selection.focus,
        upstream: selection.upstream,
        has_marked: document.marked.is_some(),
        marked: document.marked.clone().map(NbRange::from).unwrap_or_default(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_select(handle: *mut Editor, anchor: usize, focus: usize, upstream: bool) {
    editor(handle).text.select(Selection { anchor, focus, upstream });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn nb_editor_text(handle: *mut Editor, range: NbRange, buffer: *mut u16, capacity: usize) -> usize {
    let document = editor(handle).document();
    let units: Vec<u16> = document.text_in(range.range()).encode_utf16().collect();
    if !buffer.is_null() {
        let count = units.len().min(capacity);
        unsafe { std::ptr::copy_nonoverlapping(units.as_ptr(), buffer, count) };
    }
    units.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_clamp(handle: *mut Editor, offset: usize) -> usize {
    editor(handle).document().clamp(offset)
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_grapheme_before(handle: *mut Editor, offset: usize) -> usize {
    editor(handle).document().grapheme_before(offset)
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_grapheme_after(handle: *mut Editor, offset: usize) -> usize {
    editor(handle).document().grapheme_after(offset)
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_caret_rect(handle: *mut Editor, caret: NbCaret) -> NbRect {
    rect(editor(handle).geometry().caret_rect(caret.caret()))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn nb_editor_selection_rects(
    handle: *mut Editor,
    range: NbRange,
    buffer: *mut NbSelectionRect,
    capacity: usize,
) -> usize {
    let rects = editor(handle).geometry().selection_rects(range.range());
    if !buffer.is_null() {
        for (index, item) in rects.iter().take(capacity).enumerate() {
            let value = NbSelectionRect {
                rect: rect(item.rect),
                rtl: item.rtl,
                contains_start: item.contains_start,
                contains_end: item.contains_end,
            };
            unsafe { buffer.add(index).write(value) };
        }
    }
    rects.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_closest(handle: *mut Editor, x: f64, y: f64) -> NbCaret {
    NbCaret::from(editor(handle).geometry().closest(x, y))
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_move(handle: *mut Editor, from: NbCaret, direction: u8) -> NbCaret {
    NbCaret::from(editor(handle).moved(from.caret(), Direction::from_code(direction)))
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_line_bounds(handle: *mut Editor, caret: NbCaret) -> NbRange {
    NbRange::from(editor(handle).geometry().line_bounds(caret.caret()))
}

#[unsafe(no_mangle)]
pub extern "C" fn nb_editor_is_rtl(handle: *mut Editor, offset: usize) -> bool {
    editor(handle).geometry().is_rtl(offset)
}
