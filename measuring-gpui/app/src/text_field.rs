//! A text field of several wrapped lines, laid out by GPUI's text system and edited through GPUI's input handler,
//! which is what the iPhone's keyboard calls.

use gpui::{
    App, Bounds, Context, ElementId, ElementInputHandler, Entity, EntityInputHandler, FocusHandle, Focusable,
    GlobalElementId, LayoutId, MouseButton, MouseDownEvent, Pixels, Point, SharedString, Style, TextRun,
    UTF16Selection, Window, WrappedLine, div, fill, point, prelude::*, px, relative, rgb, size,
};
use std::ops::Range;

pub const FIELD_LINES: f32 = 8.0;
pub const LINE_HEIGHT: f32 = 26.0;

pub struct TextField {
    focus_handle: FocusHandle,
    pub content: String,
    selected_range: Range<usize>,
    marked_range: Option<Range<usize>>,
    laid_out: Vec<(Range<usize>, WrappedLine, Pixels)>,
    bounds: Option<Bounds<Pixels>>,
    pub edits: usize,
}

impl TextField {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: String::new(),
            selected_range: 0..0,
            marked_range: None,
            laid_out: Vec::new(),
            bounds: None,
            edits: 0,
        }
    }

    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.content.clear();
        self.selected_range = 0..0;
        self.marked_range = None;
        self.edits = 0;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut units = 0;
        for (index, character) in self.content.char_indices() {
            if units >= offset {
                return index;
            }
            units += character.len_utf16();
        }
        self.content.len()
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        self.content[..offset.min(self.content.len())].encode_utf16().count()
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn position_for_offset(&self, offset: usize) -> Option<Point<Pixels>> {
        let (range, line, top) =
            self.laid_out.iter().rev().find(|(range, _, _)| range.start <= offset && offset <= range.end)?;
        let position = line.position_for_index(offset - range.start, px(LINE_HEIGHT))?;
        Some(point(position.x, position.y + *top))
    }

    fn offset_for_position(&self, position: Point<Pixels>) -> usize {
        let Some(bounds) = self.bounds else { return self.content.len() };
        let local = point(position.x - bounds.left(), position.y - bounds.top());
        for (range, line, top) in &self.laid_out {
            let height = line.size(px(LINE_HEIGHT)).height;
            if local.y < *top + height {
                let in_line = point(local.x, local.y - *top);
                let index = match line.closest_index_for_position(in_line, px(LINE_HEIGHT)) {
                    Ok(index) | Err(index) => index,
                };
                return range.start + index.min(range.len());
            }
        }
        self.content.len()
    }

    fn on_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
        window.request_virtual_keyboard();
        let offset = self.offset_for_position(event.position);
        self.selected_range = offset..offset;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.range_to_utf16(&self.selected_range), reversed: false })
    }

    fn set_selected_text_range(&mut self, range_utf16: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(&self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked_range.as_ref().map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range| self.range_from_utf16(range))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());
        self.content.replace_range(range.clone(), new_text);
        let caret = range.start + new_text.len();
        self.selected_range = caret..caret;
        self.marked_range = None;
        self.edits += 1;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range| self.range_from_utf16(range))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());
        self.content.replace_range(range.clone(), new_text);
        self.marked_range = (!new_text.is_empty()).then(|| range.start..range.start + new_text.len());
        let start_utf16 = self.offset_to_utf16(range.start);
        let caret = range.start + new_text.len();
        self.selected_range = new_selected_range_utf16
            .map(|selected| self.range_from_utf16(&(start_utf16 + selected.start..start_utf16 + selected.end)))
            .unwrap_or(caret..caret);
        self.edits += 1;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.range_from_utf16(&range_utf16);
        let start = self.position_for_offset(range.start)?;
        let end = self.position_for_offset(range.end).filter(|end| end.y == start.y).unwrap_or(start);
        Some(Bounds::from_corners(
            point(bounds.left() + start.x, bounds.top() + start.y),
            point(bounds.left() + end.x.max(start.x + px(1.0)), bounds.top() + start.y + px(LINE_HEIGHT)),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, bounds, window, cx).into_iter().collect()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.offset_to_utf16(self.offset_for_position(point)))
    }
}

struct TextFieldElement {
    field: Entity<TextField>,
}

impl Element for TextFieldElement {
    type RequestLayoutState = ();
    type PrepaintState = Vec<(Range<usize>, WrappedLine, Pixels)>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = px(FIELD_LINES * LINE_HEIGHT).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let field = self.field.read(cx);
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let mut laid_out = Vec::new();
        let mut top = px(0.0);
        let mut start = 0;
        for text in field.content.split('\n') {
            let run = TextRun {
                len: text.len(),
                font: style.font(),
                color: style.color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let shaped = window
                .text_system()
                .shape_text(SharedString::new(text), font_size, &[run], Some(bounds.size.width), None)
                .unwrap_or_default();
            if shaped.is_empty() {
                top += px(LINE_HEIGHT);
            }
            for line in shaped {
                let height = line.size(px(LINE_HEIGHT)).height.max(px(LINE_HEIGHT));
                laid_out.push((start..start + text.len(), line, top));
                top += height;
            }
            start += text.len() + 1;
        }
        laid_out
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        laid_out: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.field.read(cx).focus_handle.clone();
        window.handle_input(&focus_handle, ElementInputHandler::new(bounds, self.field.clone()), cx);
        for (_, line, top) in laid_out.iter() {
            let origin = point(bounds.left(), bounds.top() + *top);
            line.paint(origin, px(LINE_HEIGHT), gpui::TextAlign::Left, None, window, cx).ok();
        }
        let laid_out = std::mem::take(laid_out);
        let caret = self.field.update(cx, |field, _| {
            field.laid_out = laid_out;
            field.bounds = Some(bounds);
            field.position_for_offset(field.selected_range.end).unwrap_or_default()
        });
        window.paint_quad(fill(
            Bounds::new(point(bounds.left() + caret.x, bounds.top() + caret.y), size(px(2.0), px(LINE_HEIGHT))),
            rgb(0x0a84ff),
        ));
    }
}

impl Render for TextField {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.focus_handle)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .mx(px(16.0))
            .my(px(8.0))
            .border_1()
            .border_color(rgb(0xc7c7cc))
            .overflow_hidden()
            .child(TextFieldElement { field: cx.entity() })
    }
}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
