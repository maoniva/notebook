use std::cell::{Cell, RefCell, RefMut};

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    ClipboardContent, ClipboardRepresentation, EventOutcome, HitKind, HostRequest, HostState,
    HostTime, InputContentType, KeyEvent, PLAIN_TEXT_FORMAT, PointerEvent, RequestId,
    ServiceRequest, ServiceResult, TextCommand, TextInputDocument, TextInputRequest,
};
use reactive_values::{Reactive, Readable};

use super::{FieldClipboard, FieldEnd, FieldHost, TextField, TextFieldLook, TextFieldResponse};
use crate::describing::{ControlDescriptions, ControlId};
use crate::theme::Theme;
use crate::view_tree::{DrawContext, Leaf, LeafContext, View, leaf, with_kit_fonts};

/// The plain functions that make a text field's actions: one of its text after each edit, and one of how its user
/// was asked to finish.
#[derive(Debug)]
pub struct TextFieldEvents<A> {
    /// The action for the field's text after an edit, typed, composed, pasted or cleared.
    pub edited: fn(String) -> A,
    /// The action for Return or Escape.
    pub finished: fn(FieldEnd) -> A,
}

impl<A> Clone for TextFieldEvents<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for TextFieldEvents<A> {}

struct TextFieldLeaf<A> {
    field: RefCell<TextField>,
    theme: Reactive<Theme>,
    drawn_changes: Reactive<u64>,
    sent_text: RefCell<String>,
    paste_request: Cell<Option<RequestId>>,
    events: TextFieldEvents<A>,
}

/// A text field: one line of text a person edits, which takes the keyboard's focus on a press.
///
/// It holds a text input document, so that the host's text input reaches it while it has the focus
/// (`docs/design/components.md`, "The kit's views"). It is described as `name` with part 0, labelled `label`, and
/// makes its actions through `events`.
#[must_use]
pub fn text_field<A: 'static>(
    name: &'static str,
    label: &str,
    look: TextFieldLook,
    events: TextFieldEvents<A>,
) -> View<A> {
    let field = TextField::new(ControlId::new(name, 0), label, look, Theme::LIGHT);
    let mut view = leaf(
        name,
        TextFieldLeaf {
            field: RefCell::new(field),
            theme: Reactive::new_for_kit("text field theme", Theme::LIGHT),
            drawn_changes: Reactive::new_for_kit("text field drawn changes", 0),
            sent_text: RefCell::new(String::new()),
            paste_request: Cell::new(None),
            events,
        },
    );
    view.named_by_builder = false;
    view
}

impl<A> TextFieldLeaf<A> {
    fn laid_out_field(&self) -> RefMut<'_, TextField> {
        let mut field = self.field.borrow_mut();
        with_kit_fonts(|fonts| field.lay_out(fonts));
        field
    }

    fn note_drawn_change(&self) {
        self.drawn_changes
            .set(self.drawn_changes.get_untracked_for_kit() + 1);
    }

    fn send_edit(&self, context: &mut LeafContext<'_, A>) {
        let text = self.field.borrow().text().to_owned();
        let mut sent = self.sent_text.borrow_mut();
        if *sent != text {
            context.send((self.events.edited)(text.clone()));
            *sent = text;
        }
    }

    fn take_response(
        &self,
        response: &TextFieldResponse,
        context: &mut LeafContext<'_, A>,
    ) -> EventOutcome {
        if response.redraw {
            self.note_drawn_change();
        }
        if response.text_changed {
            self.send_edit(context);
        }
        if let Some(end) = response.finished {
            context.send((self.events.finished)(end));
        }
        match &response.clipboard {
            Some(FieldClipboard::Write(text)) => {
                context.ask(ServiceRequest::WriteClipboard(ClipboardContent {
                    representations: vec![ClipboardRepresentation::plain_text(text)],
                }));
            }
            Some(FieldClipboard::Read) => {
                let id = context.ask(ServiceRequest::ReadClipboard {
                    formats: vec![PLAIN_TEXT_FORMAT.to_owned()],
                });
                self.paste_request.set(Some(id));
            }
            None => {}
        }
        if let Some(changes) = response.tell_text_input {
            context.request(HostRequest::TextInput(TextInputRequest::Changed(changes)));
        }
        if response.taken {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }

    fn take_event(
        &self,
        context: &mut LeafContext<'_, A>,
        take: impl FnOnce(&mut TextField, FieldHost) -> TextFieldResponse,
    ) -> EventOutcome {
        let Some(host) = self.field.borrow().host else {
            return EventOutcome::Ignored;
        };
        let response = take(&mut self.laid_out_field(), host);
        self.take_response(&response, context)
    }
}

impl<A: 'static> Leaf<A> for TextFieldLeaf<A> {
    fn measure(&self) -> Size {
        Size::new(0.0, f32::from(self.theme.get().sizes.text_field_height))
    }

    fn draw(&self, context: &DrawContext, display_list: &mut DisplayList) {
        self.drawn_changes.get();
        self.theme.get();
        let mut field = self.field.borrow_mut();
        field.set_focused(context.focused());
        field.place(Rect::new(Point::new(0.0, 0.0), context.size()));
        with_kit_fonts(|fonts| field.lay_out(fonts));
        field.draw(display_list);
    }

    fn key(&self, key: &KeyEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        self.take_event(context, |field, host| field.take_key(key, host))
    }

    fn pointer(
        &self,
        pointer: &PointerEvent,
        time: HostTime,
        context: &mut LeafContext<'_, A>,
    ) -> EventOutcome {
        self.take_event(context, |field, host| {
            field.take_pointer(pointer, time, host.double_click_interval)
        })
    }

    fn text_command(&self, command: TextCommand, context: &mut LeafContext<'_, A>) -> EventOutcome {
        self.take_event(context, |field, host| field.take_command(command, host))
    }

    fn takes_focus(&self) -> bool {
        true
    }

    fn follow_host(&self, state: &HostState) {
        let theme = Theme::LIGHT.for_pointer(state.abilities.primary_pointer);
        let host = FieldHost::from_state(state);
        let mut field = self.field.borrow_mut();
        field.set_theme(theme);
        field.set_host(host);
        drop(field);
        self.theme.set(theme);
        self.note_drawn_change();
    }

    fn reply(&self, id: RequestId, result: &ServiceResult, context: &mut LeafContext<'_, A>) {
        if self.paste_request.get() != Some(id) {
            return;
        }
        self.paste_request.set(None);
        let ServiceResult::ClipboardRead(read) = result else {
            return;
        };
        let Some(text) = read.plain_text() else {
            return;
        };
        let response = self.laid_out_field().paste(text);
        self.take_response(&response, context);
    }

    fn hit_kind(&self, point: Point) -> Option<HitKind> {
        let field = self.field.borrow();
        if field.text_contains(point) {
            Some(HitKind::Text)
        } else {
            field.contains(point).then_some(HitKind::Control)
        }
    }

    fn text_input_content_type(&self) -> Option<InputContentType> {
        Some(self.field.borrow().content_type())
    }

    fn text_input(&self) -> Option<RefMut<'_, dyn TextInputDocument>> {
        Some(RefMut::map(self.laid_out_field(), |field| {
            field as &mut dyn TextInputDocument
        }))
    }

    fn text_input_written(&self, context: &mut LeafContext<'_, A>) {
        self.note_drawn_change();
        self.send_edit(context);
    }

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        self.field
            .borrow()
            .describe_focused(None, None, false, descriptions);
    }
}
