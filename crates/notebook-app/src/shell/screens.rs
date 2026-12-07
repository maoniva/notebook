use std::cell::RefCell;
use std::rc::Rc;

use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{
    Composition, EventOutcome, HitKind, HostEvent, HostRequest, HostTime, InputOffset, InputRange,
    InputSelection, RangeRect, TextDirection, TextInputDocument, TextUnit, WritingDirection,
};
use interface_kit::{ControlDescriptions, ControlId, ViewsSeen, WrappedControl};

use super::NotebookShell;
use super::describing::Described;
use super::screen_events::is_app_event;

/// One of today's screens, each wrapped as one control of the view tree while the interface moves onto it, in the
/// order they are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// The notebook view's input, its text input document and its description, with the new note control's and the
    /// pull's, while its leaf draws it and says what lies under a point of it; and the shell's moving on before each
    /// frame and its requests, which every wrapped screen shares.
    NotebookViewInput,
    /// The sidebars, or the strip: the notes sidebar with its search field and note list, and the info sidebar.
    Sidebars,
    /// The paper's fade over the notebook view's pane of the strip, above the bottom's covered part.
    StripFade,
    /// The toolbar's input: its controls' presses, hovering and scrolling, while its views draw it.
    Toolbar,
    /// The ring around the control with the keyboard's focus.
    KeyboardFocus,
    /// The fade under a covered top.
    CoveredTop,
}

impl Screen {
    /// The name of the view that wraps it, which a script and a failing check name it by.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NotebookViewInput => "notebook view input screen",
            Self::Sidebars => "sidebars screen",
            Self::StripFade => "strip fade screen",
            Self::Toolbar => "toolbar screen",
            Self::KeyboardFocus => "keyboard focus screen",
            Self::CoveredTop => "covered top screen",
        }
    }
}

/// One screen of Notebook wrapped as a control of the view tree, over the shell every screen shares
/// (`docs/design/components.md`, "The kit's views").
///
/// It takes its own part of each input the kit offers it, the topmost screen first, draws its own part of the frame,
/// says what lies under a point of it, describes what it shows, and holds the text input document while it has the
/// keyboard's focus. The notebook view's input, the lowest, moves the shell on before each frame and drains its
/// requests: the shell's parts move together while they are wrapped, each reading another's.
#[derive(Debug)]
pub struct WrappedScreen {
    screen: Screen,
    shell: Rc<RefCell<NotebookShell>>,
}

impl WrappedScreen {
    /// `screen` of `shell`.
    pub const fn new(screen: Screen, shell: Rc<RefCell<NotebookShell>>) -> Self {
        Self { screen, shell }
    }

    fn take_input(&self, event: &HostEvent) -> Option<EventOutcome> {
        let mut shell = self.shell.borrow_mut();
        shell.last_event_time = event.time;
        let settled = match self.screen {
            Screen::NotebookViewInput => Some(shell.notebook_view_screen_takes(event))
                .filter(|outcome| *outcome == EventOutcome::Handled),
            Screen::Sidebars => shell.sidebars_screen_takes(event),
            Screen::Toolbar => shell.toolbar_screen_takes(event),
            Screen::KeyboardFocus => {
                shell.keyboard_focus_screen_follows(event);
                None
            }
            Screen::StripFade | Screen::CoveredTop => None,
        };
        if settled.is_some() {
            shell.remember_selection_head_note();
        }
        settled
    }

    fn with_document<R>(&self, use_document: impl FnOnce(&mut dyn TextInputDocument) -> R) -> R {
        self.shell
            .borrow_mut()
            .with_text_input_of(self.screen, use_document)
            .expect("a screen offers the text input document only while it holds it")
    }
}

impl WrappedControl for WrappedScreen {
    fn handle_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        if is_app_event(event) {
            return None;
        }
        self.take_input(event)
    }

    fn advance(&mut self, time: HostTime) {
        if self.screen == Screen::NotebookViewInput {
            self.shell.borrow_mut().advance_frame(time);
        }
    }

    fn draw(&mut self, display_list: &mut DisplayList) {
        self.shell
            .borrow_mut()
            .draw_screen(self.screen, display_list);
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        if self.screen == Screen::NotebookViewInput {
            return HitKind::Background;
        }
        self.shell.borrow().kind_of_hit_on(self.screen, point)
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.shell
            .borrow_mut()
            .with_text_input_of(self.screen, |_| ())?;
        Some(self)
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        if self.screen == Screen::NotebookViewInput {
            self.shell.borrow_mut().drain_requests(requests);
        }
    }

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        self.shell
            .borrow()
            .describe_screen(self.screen, Described::OwnOnly, descriptions);
    }

    fn follow_views(&mut self, views: &ViewsSeen) {
        if self.screen == Screen::KeyboardFocus {
            let mut shell = self.shell.borrow_mut();
            shell.views_described = views.descriptions.clone();
            let described = |focused: &ControlId| {
                views
                    .descriptions
                    .as_slice()
                    .iter()
                    .any(|description| description.id == *focused)
            };
            if let Some(focused) = views.focused_by_views.filter(described) {
                shell.follow_focus_of_views(focused);
            }
        }
    }

    fn keyboard_focus(&self) -> Option<ControlId> {
        (self.screen == Screen::KeyboardFocus).then(|| self.shell.borrow().focus_given_to_views())
    }
}

impl TextInputDocument for WrappedScreen {
    fn text_len(&self) -> InputOffset {
        self.with_document(|document| document.text_len())
    }

    fn text_in_range(&self, range: InputRange) -> String {
        self.with_document(|document| document.text_in_range(range))
    }

    fn selection(&self) -> InputSelection {
        self.with_document(|document| document.selection())
    }

    fn composing_range(&self) -> Option<InputRange> {
        self.with_document(|document| document.composing_range())
    }

    fn line_rects(&self, range: InputRange) -> Vec<RangeRect> {
        self.with_document(|document| document.line_rects(range))
    }

    fn character_rects(&self, range: InputRange) -> Vec<RangeRect> {
        self.with_document(|document| document.character_rects(range))
    }

    fn caret_rect(&self, offset: InputOffset) -> Rect {
        self.with_document(|document| document.caret_rect(offset))
    }

    fn offset_at_point(&self, point: Point) -> InputOffset {
        self.with_document(|document| document.offset_at_point(point))
    }

    fn unit_boundary(
        &self,
        offset: InputOffset,
        unit: TextUnit,
        direction: TextDirection,
    ) -> Option<InputOffset> {
        self.with_document(|document| document.unit_boundary(offset, unit, direction))
    }

    fn writing_direction(&self, offset: InputOffset) -> WritingDirection {
        self.with_document(|document| document.writing_direction(offset))
    }

    fn replace_range(&mut self, range: InputRange, text: &str) {
        self.with_document(|document| document.replace_range(range, text));
    }

    fn set_composing(&mut self, composition: Composition) {
        self.with_document(|document| document.set_composing(composition));
    }

    fn end_composing(&mut self) {
        self.with_document(|document| document.end_composing());
    }

    fn set_selection(&mut self, selection: InputSelection) {
        self.with_document(|document| document.set_selection(selection));
    }
}
