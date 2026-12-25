use std::cell::{RefCell, RefMut};

use drawing::{Colour, DisplayItem, DisplayList, Layer};
use geometry::{Point, Rect, Size};
use host_contract::{
    App, Capitalize, EventOutcome, HostEvent, HostEventKind, InputContentType, InputRange, Key,
    ModifierKey, Modifiers, NamedKey, ReturnKey, TextCommand, TextInputDocument,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlStates, DrawContext, KitApp, Leaf,
    LeafContext, OverlayOfViews, Role, View, button, column, leaf,
};
use reactive_values::Reactive;

use crate::own_text_input::OneWord;
use crate::support::{NoProps, WHOLE_AREA, click, press_key_with_text};
use crate::view_tree::logged_app::{
    BUTTON, Log, Logged, Model, Values, focused, letter, log_view, logged, press_key,
    started_with_window_focus, tab,
};
use crate::view_tree::{at, frame_at, sized, state};

const FIELD_SIZE: Size = Size::new(100.0, 20.0);

#[derive(PartialEq, Eq)]
enum MenuBarChoices {
    Taken,
    Ignored,
}

struct TextTaker {
    name: &'static str,
    document: RefCell<OneWord>,
    takes_focus: bool,
    holds_own_text_input: bool,
    menu_bar_choices: MenuBarChoices,
    describes_itself: bool,
}

impl TextTaker {
    fn field_of_the_overlay() -> Self {
        Self {
            name: "overlay field",
            document: RefCell::new(OneWord::default()),
            takes_focus: true,
            holds_own_text_input: false,
            menu_bar_choices: MenuBarChoices::Ignored,
            describes_itself: true,
        }
    }

    fn page() -> Self {
        Self {
            name: "page",
            document: RefCell::new(OneWord::default()),
            takes_focus: false,
            holds_own_text_input: true,
            menu_bar_choices: MenuBarChoices::Taken,
            describes_itself: true,
        }
    }

    fn inside_a_described_view() -> Self {
        Self {
            name: "inside",
            describes_itself: false,
            ..Self::field_of_the_overlay()
        }
    }
}

impl Leaf<Logged> for TextTaker {
    fn measure(&self) -> Size {
        FIELD_SIZE
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn takes_focus(&self) -> bool {
        self.takes_focus
    }

    fn holds_own_text_input(&self) -> bool {
        self.holds_own_text_input
    }

    fn text_input_content_type(&self) -> Option<InputContentType> {
        Some(InputContentType {
            multiline: false,
            autocorrect: false,
            spellcheck: false,
            capitalize: Capitalize::None,
            return_key: ReturnKey::Done,
        })
    }

    fn text_input(&self) -> Option<RefMut<'_, dyn TextInputDocument>> {
        Some(RefMut::map(self.document.borrow_mut(), |document| {
            document as &mut dyn TextInputDocument
        }))
    }

    fn text_command(&self, _: TextCommand, context: &mut LeafContext<'_, Logged>) -> EventOutcome {
        context.send(Logged::Field(self.name));
        EventOutcome::Handled
    }

    fn platform_event(
        &self,
        event: &HostEvent,
        context: &mut LeafContext<'_, Logged>,
    ) -> EventOutcome {
        let is_menu_bar_choice = matches!(event.kind, HostEventKind::MenuBarItemChosen { .. });
        if is_menu_bar_choice && self.menu_bar_choices == MenuBarChoices::Ignored {
            return EventOutcome::Ignored;
        }
        context.send(Logged::Field(self.name));
        EventOutcome::Handled
    }

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        if !self.describes_itself {
            return;
        }
        descriptions.push(ControlDescription {
            id: ControlId::new(self.name, 0),
            parent: None,
            role: Role::TextField,
            label: self.name.to_owned(),
            value: None,
            rect: Rect::new(Point::new(0.0, 0.0), FIELD_SIZE),
            states: ControlStates::NONE,
            place_in_set: None,
            steps: None,
            problem: None,
        });
    }
}

fn overlay_with_a_field_first(_: NoProps) -> View<Logged> {
    column((
        leaf("overlay field", TextTaker::field_of_the_overlay()),
        button("Press")
            .named("press")
            .style(BUTTON)
            .describe(Role::Button, "Press")
            .on_press(Logged::Pressed("press")),
    ))
    .style(WHOLE_AREA)
}

fn page_with_text_input_under_the_overlay(values: &Values) -> View<Logged> {
    column((leaf("page", TextTaker::page()), log_view(values)))
        .named("root")
        .overlay(
            Reactive::new("overlay open", true),
            "overlay",
            NoProps,
            overlay_with_a_field_first,
        )
}

fn started_page() -> KitApp<Model, Values, Logged> {
    started_with_window_focus(page_with_text_input_under_the_overlay)
}

fn type_through_the_text_input(app: &mut KitApp<Model, Values, Logged>, text: &str) -> String {
    let document = app.text_input().expect("a leaf lends its document");
    document.replace_range(InputRange::default(), text);
    document.text_in_range(InputRange::default())
}

const EDIT_MENU_WANTED: HostEventKind = HostEventKind::EditMenuWanted {
    after_tap_in_place: false,
};

#[test]
fn the_first_leaf_of_an_overlay_of_views_takes_no_text_input_without_the_focus() {
    let mut app = started_page();
    type_through_the_text_input(&mut app, "Milk");
    app.handle_event(at(10, EDIT_MENU_WANTED));
    let select_all = app.handle_event(at(20, HostEventKind::TextCommand(TextCommand::SelectAll)));
    click(&mut app, 30, 10.0, 10.0);

    assert_eq!(type_through_the_text_input(&mut app, "Figs"), "Figs");
    assert_eq!(select_all, EventOutcome::Ignored);
    assert_eq!(logged(&app), "Field(\"page\")");
}

#[test]
fn the_focused_field_of_an_overlay_of_views_takes_text_commands_and_platform_events_first() {
    let mut app = started_page();
    click(&mut app, 10, 10.0, 10.0);
    app.handle_event(at(20, HostEventKind::TextCommand(TextCommand::SelectAll)));
    app.handle_event(at(30, EDIT_MENU_WANTED));
    app.handle_event(at(
        40,
        HostEventKind::MenuBarItemChosen {
            action: "new note".to_owned(),
        },
    ));

    assert_eq!(focused(&app), vec![ControlId::new("overlay field", 0)]);
    assert_eq!(
        logged(&app),
        "Field(\"overlay field\"), Field(\"overlay field\"), Field(\"page\")"
    );
}

#[test]
fn a_press_on_a_button_of_an_overlay_of_views_leaves_the_focus_in_its_field() {
    let mut app = started_page();
    click(&mut app, 10, 10.0, 10.0);
    click(&mut app, 20, 10.0, 30.0);

    assert_eq!(focused(&app), vec![ControlId::new("overlay field", 0)]);
    assert_eq!(logged(&app), "Pressed(\"press\")");
}

fn overlay_with_a_leaf_inside_a_described_view(_: NoProps) -> View<Logged> {
    column((
        column((leaf("inside", TextTaker::inside_a_described_view()),))
            .named("text area")
            .describe(Role::TextArea, "Notes"),
    ))
    .style(WHOLE_AREA)
}

fn page_under_a_leaf_inside_a_described_view(values: &Values) -> View<Logged> {
    column((log_view(values),)).named("root").overlay(
        Reactive::new("overlay open", true),
        "overlay",
        NoProps,
        overlay_with_a_leaf_inside_a_described_view,
    )
}

#[test]
fn a_text_command_on_a_focused_view_of_an_overlay_reaches_the_leaf_inside_it() {
    let mut app = started_with_window_focus(page_under_a_leaf_inside_a_described_view);
    press_key(&mut app, 10, tab());

    let outcome = app.handle_event(at(20, HostEventKind::TextCommand(TextCommand::SelectAll)));

    assert_eq!(focused(&app), vec![ControlId::new("text area", 0)]);
    assert_eq!(
        (outcome, logged(&app)),
        (EventOutcome::Handled, "Field(\"inside\")".to_owned())
    );
}

fn overlay_that_keeps_keys(_: NoProps) -> View<Logged> {
    column((leaf("overlay field", TextTaker::field_of_the_overlay()).focused_at_start(),))
        .style(WHOLE_AREA)
}

fn page_under_an_overlay_that_keeps_keys(values: &Values) -> View<Logged> {
    column((log_view(values),)).named("root").overlay_of_views(
        Reactive::new("overlay open", true),
        "overlay",
        NoProps,
        OverlayOfViews {
            set_up: overlay_that_keeps_keys,
            close: Logged::Pressed("shut"),
        },
    )
}

fn press_with_text(key: Key, text: &str, modifiers: Modifiers) -> EventOutcome {
    let mut app = started_with_window_focus(page_under_an_overlay_that_keeps_keys);
    assert_eq!(focused(&app), vec![ControlId::new("overlay field", 0)]);
    press_key_with_text(&mut app, 10, key, text, modifiers)
}

#[test]
fn an_overlay_that_keeps_keys_lets_past_its_field_only_a_key_whose_text_can_be_typed() {
    let alt = Modifiers::NONE.with(ModifierKey::Alt);

    assert_eq!(
        press_with_text(letter("a"), "a", Modifiers::NONE),
        EventOutcome::Ignored
    );
    assert_eq!(
        press_with_text(letter("a"), "å", alt),
        EventOutcome::Ignored
    );
    for (key, control_character) in [
        (NamedKey::Backspace, "\u{8}"),
        (NamedKey::Enter, "\r"),
        (NamedKey::Delete, "\u{7f}"),
    ] {
        assert_eq!(
            press_with_text(Key::Named(key), control_character, alt),
            EventOutcome::Handled,
            "{key:?} held with Alt"
        );
    }
}

fn overlay_with_a_field_and_a_box_that_shows_the_log(log: Reactive<Log>) -> View<Logged> {
    column((
        leaf("overlay field", TextTaker::field_of_the_overlay()).focused_at_start(),
        column(())
            .style(sized(40.0, 30.0))
            .fill_from(log, |log, _| {
                Some(Colour::opaque(if log.is_empty() { 10 } else { 200 }, 0, 0))
            }),
    ))
    .style(WHOLE_AREA)
}

fn page_under_a_box_that_shows_the_log(values: &Values) -> View<Logged> {
    column((log_view(values),)).named("root").overlay_of_views(
        Reactive::new("overlay open", true),
        "overlay",
        values.log,
        OverlayOfViews {
            set_up: overlay_with_a_field_and_a_box_that_shows_the_log,
            close: Logged::Pressed("shut"),
        },
    )
}

fn root_layer_drawn(app: &mut KitApp<Model, Values, Logged>, millis: u64) -> Layer {
    let frame = app.draw_frame(frame_at(millis));
    assert_eq!(frame.display_list.slots().len(), 1);
    match &frame.display_list.items()[0] {
        DisplayItem::Group(root) => root.layer.expect("the root is a layer group"),
        other => panic!("expected the root's group, found {other:?}"),
    }
}

#[test]
fn an_overlay_drawn_in_the_root_s_layer_for_its_slot_counts_in_what_the_root_covers_and_its_content_number()
 {
    let mut app = started_with_window_focus(page_under_a_box_that_shows_the_log);
    let mut draws_selection = state(Size::new(400.0, 300.0), 1.0);
    draws_selection.abilities.draws_selection = true;
    app.handle_event(at(10, HostEventKind::StateChanged(draws_selection)));

    let before = root_layer_drawn(&mut app, 20);
    let unchanged = root_layer_drawn(&mut app, 30);
    app.handle_event(at(40, HostEventKind::TextCommand(TextCommand::SelectAll)));
    let filled_otherwise = root_layer_drawn(&mut app, 50);

    assert_eq!(
        before.covered,
        Rect::new(Point::new(0.0, 20.0), Size::new(40.0, 30.0))
    );
    assert_eq!(before, unchanged);
    assert_ne!(unchanged.content_number, filled_otherwise.content_number);
}

#[test]
fn a_layer_is_named_after_the_view_that_declares_it_also_when_that_is_an_overlay() {
    let mut app = started_with_window_focus(page_under_a_box_that_shows_the_log);
    let frame = app.draw_frame(frame_at(20));

    let mut names = Vec::new();
    for item in frame.display_list.items() {
        let DisplayItem::Group(root) = item else {
            continue;
        };
        for group in
            std::iter::once(root).chain(root.items.items().iter().filter_map(|item| match item {
                DisplayItem::Group(group) => Some(group),
                _ => None,
            }))
        {
            names.extend(group.layer.map(|layer| app.name_of_layer(layer.key)));
        }
    }
    assert_eq!(names, [Some("root".to_owned()), Some("overlay".to_owned())]);
    assert_eq!(app.name_of_layer(7), None);
}
