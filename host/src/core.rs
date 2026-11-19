use std::ops::Range;

use nb_core::editor::Editor;
use nb_core::ffi::{self, NbRect};
use nb_core::ffi_access;
use nb_core::ffi_text::{self, NbCaret, NbChange, NbRange, NbSelection, NbSelectionRect};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};

#[derive(Clone, Copy)]
pub enum EditKind {
    Replace = 2,
    Other = 3,
}

#[derive(Clone, Copy)]
pub struct Core {
    pub handle: *mut Editor,
}

pub fn cg_rect(rect: NbRect) -> CGRect {
    CGRect::new(CGPoint::new(rect.x, rect.y), CGSize::new(rect.width, rect.height))
}

fn span(range: Range<usize>) -> NbRange {
    NbRange { start: range.start, end: range.end }
}

impl Core {
    pub fn length(self) -> usize {
        ffi::nb_editor_utf16_len(self.handle)
    }

    pub fn selection(self) -> NbSelection {
        ffi_text::nb_editor_selection(self.handle)
    }

    pub fn selected_range(self) -> Range<usize> {
        let selection = self.selection();
        selection.anchor.min(selection.focus)..selection.anchor.max(selection.focus)
    }

    pub fn marked(self) -> Option<Range<usize>> {
        let selection = self.selection();
        selection.has_marked.then(|| selection.marked.start..selection.marked.end)
    }

    pub fn text(self, range: Range<usize>) -> Vec<u16> {
        let count = unsafe { ffi_text::nb_editor_text(self.handle, span(range.clone()), std::ptr::null_mut(), 0) };
        let mut units = vec![0u16; count];
        unsafe { ffi_text::nb_editor_text(self.handle, span(range), units.as_mut_ptr(), count) };
        units
    }

    pub fn insert(self, text: &[u16]) -> NbChange {
        ffi_text::nb_editor_insert(self.handle, text.as_ptr(), text.len())
    }

    pub fn replace(self, range: Range<usize>, text: &[u16], kind: EditKind) -> NbChange {
        ffi_text::nb_editor_replace(self.handle, span(range), text.as_ptr(), text.len(), kind as u8)
    }

    pub fn delete_backward(self) -> NbChange {
        ffi_text::nb_editor_delete_backward(self.handle)
    }

    pub fn set_marked(self, text: &[u16], selected: Range<usize>) -> NbChange {
        ffi_text::nb_editor_set_marked(self.handle, text.as_ptr(), text.len(), span(selected))
    }

    pub fn unmark(self) {
        ffi_text::nb_editor_unmark(self.handle);
    }

    pub fn select(self, anchor: usize, focus: usize, upstream: bool) {
        ffi_text::nb_editor_select(self.handle, anchor, focus, upstream);
    }

    pub fn undo(self) {
        ffi_text::nb_editor_undo(self.handle);
    }

    pub fn redo(self) {
        ffi_text::nb_editor_redo(self.handle);
    }

    pub fn close_undo_group(self) {
        ffi_text::nb_editor_close_undo_group(self.handle);
    }

    pub fn toggle_bold(self) -> NbChange {
        ffi_text::nb_editor_toggle_bold(self.handle)
    }

    pub fn caret_rect(self, offset: usize, upstream: bool) -> CGRect {
        cg_rect(ffi_text::nb_editor_caret_rect(self.handle, NbCaret { offset, upstream }))
    }

    pub fn selection_rects(self, range: Range<usize>) -> Vec<NbSelectionRect> {
        let count = unsafe { ffi_text::nb_editor_selection_rects(self.handle, span(range.clone()), std::ptr::null_mut(), 0) };
        let mut rects = vec![NbSelectionRect::default(); count];
        unsafe { ffi_text::nb_editor_selection_rects(self.handle, span(range), rects.as_mut_ptr(), count) };
        rects
    }

    pub fn closest(self, point: CGPoint) -> NbCaret {
        ffi_text::nb_editor_closest(self.handle, point.x, point.y)
    }

    pub fn moved(self, from: NbCaret, direction: u8) -> NbCaret {
        ffi_text::nb_editor_move(self.handle, from, direction)
    }

    pub fn line_bounds(self, caret: NbCaret) -> Range<usize> {
        let range = ffi_text::nb_editor_line_bounds(self.handle, caret);
        range.start..range.end.max(range.start)
    }

    pub fn clamp(self, offset: usize) -> usize {
        ffi_text::nb_editor_clamp(self.handle, offset)
    }

    pub fn grapheme_after(self, offset: usize) -> usize {
        ffi_text::nb_editor_grapheme_after(self.handle, offset)
    }

    pub fn is_right_to_left(self, offset: usize) -> bool {
        ffi_text::nb_editor_is_rtl(self.handle, offset)
    }

    pub fn paragraph_of(self, offset: usize) -> usize {
        ffi_access::nb_editor_paragraph_of(self.handle, offset)
    }

    pub fn paragraph_start(self, paragraph: usize) -> usize {
        ffi_access::nb_editor_paragraph_start(self.handle, paragraph)
    }

    pub fn paragraph_count(self) -> usize {
        ffi::nb_editor_paragraph_count(self.handle)
    }
}
