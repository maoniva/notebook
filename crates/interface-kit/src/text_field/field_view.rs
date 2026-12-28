use std::cell::{Cell, RefCell, RefMut};

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    ClipboardContent, ClipboardRepresentation, EventOutcome, HitKind, HostEvent, HostEventKind,
    HostRequest, HostState, HostTime, InputChanges, InputContentType, KeyEvent, PLAIN_TEXT_FORMAT,
    PointerEvent, RequestId, ServiceRequest, ServiceResult, TextCommand, TextInputDocument,
    TextInputRequest,
};
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

use super::{FieldClipboard, FieldEnd, FieldHost, TextField, TextFieldLook, TextFieldResponse};
use crate::describing::{ControlDescriptions, ControlId};
use crate::theme::Theme;
use crate::view_tree::{DrawContext, Leaf, LeafContext, Property, View, leaf, with_kit_fonts};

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

const EVERY_INPUT_CHANGE: InputChanges = InputChanges {
    text: true,
    selection: true,
    geometry: true,
};

struct TextFieldLeaf<A> {
    field: RefCell<TextField>,
    outside_values: TextFieldOutsideValues,
    changed_outside_an_event: Cell<bool>,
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
    field_view(name, label, look, events, TextFieldOutsideValues::default())
}

/// A text field, as [`text_field`] makes one, marked while `problem` holds the words of what is wrong with its text.
///
/// While marked it is drawn with its hairline in the destructive colour and described with those words. With no
/// problem, it is drawn and described as a field with nothing wrong.
#[must_use]
pub fn text_field_marked<A: 'static>(
    name: &'static str,
    label: &str,
    look: TextFieldLook,
    events: TextFieldEvents<A>,
    problem: impl Property<Option<String>>,
) -> View<A> {
    let problem = derived_for_kit("text field problem", move || {
        problem.read_with(Clone::clone)
    });
    field_view(
        name,
        label,
        look,
        events,
        TextFieldOutsideValues {
            followed_text: None,
            problem: Some(problem),
        },
    )
}

/// A text field, as [`text_field`] makes one, whose text follows the value `text`, such as an app's search text.
///
/// Its user changes the value as its edits come. A change of the value that the field did not send, such as the text
/// cleared by an action, replaces the field's text, and the host's text input is told while the field has it.
#[must_use]
pub fn text_field_following<A: 'static>(
    name: &'static str,
    label: &str,
    look: TextFieldLook,
    events: TextFieldEvents<A>,
    text: Reactive<String>,
) -> View<A> {
    field_view(
        name,
        label,
        look,
        events,
        TextFieldOutsideValues {
            followed_text: Some(FollowedText::Kept(text)),
            problem: None,
        },
    )
}

/// The value a text field made by [`text_field_following_marked`] follows, and what tells its problem.
#[derive(Clone, Copy, Debug)]
pub struct FollowedTextWithProblem {
    /// The value the field's text follows, derived from where its user keeps every edit, one with a problem too, apart
    /// from what it stores.
    pub text: Derived<String>,
    /// The words of what is wrong with a text, or none.
    pub problem: fn(&str) -> Option<String>,
}

/// A text field whose text follows a value, as [`text_field_following`] makes one, and which is marked while that text
/// has a problem, as [`text_field_marked`] makes one.
///
/// The problem is worked out from the value the field follows, so a change of the value that the field did not send
/// changes the text and its mark together.
#[must_use]
pub fn text_field_following_marked<A: 'static>(
    name: &'static str,
    label: &str,
    look: TextFieldLook,
    events: TextFieldEvents<A>,
    followed: FollowedTextWithProblem,
) -> View<A> {
    let FollowedTextWithProblem { text, problem } = followed;
    field_view(
        name,
        label,
        look,
        events,
        TextFieldOutsideValues {
            followed_text: Some(FollowedText::Derived(text)),
            problem: Some(derived_for_kit("followed text problem", move || {
                text.with(|text| problem(text))
            })),
        },
    )
}

#[derive(Clone, Copy, Default)]
struct TextFieldOutsideValues {
    followed_text: Option<FollowedText>,
    problem: Option<Derived<Option<String>>>,
}

#[derive(Clone, Copy)]
enum FollowedText {
    Kept(Reactive<String>),
    Derived(Derived<String>),
}

impl FollowedText {
    fn with<R>(self, read: impl FnOnce(&String) -> R) -> R {
        match self {
            Self::Kept(text) => text.with(read),
            Self::Derived(text) => text.with(read),
        }
    }
}

fn field_view<A: 'static>(
    name: &'static str,
    label: &str,
    look: TextFieldLook,
    events: TextFieldEvents<A>,
    outside_values: TextFieldOutsideValues,
) -> View<A> {
    let mut field = TextField::new(ControlId::new(name, 0), label, look, &Theme::LIGHT);
    let sent_text = outside_values
        .followed_text
        .map_or_else(String::new, |text| text.with(Clone::clone));
    field.set_text(&sent_text, false);
    let mut view = leaf(
        name,
        TextFieldLeaf {
            field: RefCell::new(field),
            outside_values,
            changed_outside_an_event: Cell::new(false),
            theme: Reactive::new_for_kit("text field theme", Theme::LIGHT),
            drawn_changes: Reactive::new_for_kit("text field drawn changes", 0),
            sent_text: RefCell::new(sent_text),
            paste_request: Cell::new(None),
            events,
        },
    );
    view.named_by_builder = false;
    view
}

impl<A> TextFieldLeaf<A> {
    fn with_problem_words<R>(&self, read: impl FnOnce(Option<&str>) -> R) -> R {
        match self.outside_values.problem {
            Some(problem) => problem.with(|words| read(words.as_deref())),
            None => read(None),
        }
    }

    fn follow_text(&self, followed: &str) -> bool {
        let mut sent = self.sent_text.borrow_mut();
        if *sent == followed {
            return false;
        }
        followed.clone_into(&mut sent);
        self.field.borrow_mut().set_text(followed, false);
        true
    }

    fn follow_text_before_an_event(&self, context: &mut LeafContext<'_, A>) {
        let Some(followed) = self.outside_values.followed_text else {
            return;
        };
        if followed.with(|text| self.follow_text(text)) {
            context.request(HostRequest::TextInput(TextInputRequest::Changed(
                EVERY_INPUT_CHANGE,
            )));
        }
    }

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
        self.follow_text_before_an_event(context);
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
        if let Some(followed) = self.outside_values.followed_text
            && followed.with(|text| self.follow_text(text))
        {
            self.changed_outside_an_event.set(true);
        }
        let mut field = self.field.borrow_mut();
        field.set_has_problem(self.with_problem_words(|words| words.is_some()));
        field.set_focused(context.focused());
        with_kit_fonts(|fonts| field.lay_out(fonts));
        field.draw(display_list);
    }

    fn sized(&self, size: Size) {
        (self.field.borrow_mut()).place(Rect::new(Point::new(0.0, 0.0), size));
    }

    fn key(&self, key: &KeyEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        self.take_event(context, |field, _| field.take_key(key))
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
        self.take_event(context, |field, _| field.take_command(command))
    }

    fn platform_event(&self, event: &HostEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        if event.kind == HostEventKind::PlatformPasteControlPressed {
            self.text_command(TextCommand::Paste, context)
        } else {
            EventOutcome::Ignored
        }
    }

    fn takes_focus(&self) -> bool {
        true
    }

    fn follow_host(&self, state: &HostState) {
        let theme = Theme::for_host(state);
        let host = FieldHost::from_state(state);
        let mut field = self.field.borrow_mut();
        field.set_theme(&theme);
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
        self.field.borrow().hit_kind(point)
    }

    fn text_input_content_type(&self) -> Option<InputContentType> {
        Some(TextField::content_type())
    }

    fn text_input(&self) -> Option<RefMut<'_, dyn TextInputDocument>> {
        Some(RefMut::map(self.laid_out_field(), |field| {
            field as &mut dyn TextInputDocument
        }))
    }

    fn text_input_changed(&self) -> Option<InputChanges> {
        self.changed_outside_an_event
            .replace(false)
            .then_some(EVERY_INPUT_CHANGE)
    }

    fn text_input_written(&self, context: &mut LeafContext<'_, A>) {
        self.note_drawn_change();
        self.send_edit(context);
    }

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        self.with_problem_words(|words| {
            self.field
                .borrow()
                .describe_focused(None, words, false, descriptions);
        });
    }
}
