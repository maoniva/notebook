use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostState, HostTime, PointerPhase, TextInputDocument,
    TextInputRequest,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlStates, Dialog, DialogBody,
    DialogButton, DialogButtonKind, DialogContent, FieldHost, Role, Theme,
};
use text_layout::{Fonts, Paragraph, TextColours};

/// Where the dialog page's button that renames the fruit lies.
pub const RENAME_BUTTON: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(120.0, 28.0));

/// Where the dialog page's button that throws the fruit away lies.
pub const THROW_AWAY_BUTTON: Rect = Rect::new(Point::new(160.0, 20.0), Size::new(120.0, 28.0));

const NAME_LINE: Point = Point::new(20.0, 64.0);
const DIALOG: ControlId = ControlId::new("fruit dialog", 0);
const RENAME_ID: ControlId = ControlId::new("rename button", 0);
const THROW_AWAY_ID: ControlId = ControlId::new("throw away button", 0);
const NAME_ID: ControlId = ControlId::new("fruit name", 0);
const CANCEL: u32 = 0;
const CONFIRM: u32 = 1;
const TAKEN_NAME: &str = "pears";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asking {
    Rename,
    ThrowAway,
}

/// The dialog page: a line that names the fruit, a button "Rename…" that asks for a new name in a dialog with a
/// text field, and a button "Throw Away…" that asks first in a dialog with a destructive button.
#[derive(Debug)]
pub struct DialogPage {
    name: Option<String>,
    dialog: Option<(Asking, Dialog)>,
    host: Option<FieldHost>,
    area: Rect,
    theme: Theme,
    time: HostTime,
    requests: Vec<HostRequest>,
}

fn problem_with(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        Some("A fruit needs a name.".to_owned())
    } else if name.eq_ignore_ascii_case(TAKEN_NAME) {
        Some("There is already a fruit named Pears.".to_owned())
    } else {
        None
    }
}

impl DialogPage {
    pub fn new() -> Self {
        Self {
            name: Some("Apples".to_owned()),
            dialog: None,
            host: None,
            area: Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
            theme: Theme::LIGHT,
            time: HostTime(std::time::Duration::ZERO),
            requests: Vec::new(),
        }
    }

    pub const fn follow_state(&mut self, state: HostState, theme: &Theme) {
        self.theme = *theme;
        self.area = Rect::new(Point::new(0.0, 0.0), state.area.size);
        self.host = Some(FieldHost {
            key_conventions: state.abilities.key_conventions,
            double_click_interval: state.preferences.double_click_interval,
            draws_caret: state.abilities.draws_caret,
            draws_selection: state.abilities.draws_selection,
        });
    }

    fn name_words(&self) -> String {
        self.name
            .as_ref()
            .map_or_else(|| "No Fruit".to_owned(), |name| format!("Fruit: {name}"))
    }

    pub fn handle_event(&mut self, event: &HostEvent, fonts: &mut Fonts) -> (bool, bool) {
        self.time = event.time;
        let Some(host) = self.host else {
            return (false, false);
        };
        if let Some((asking, dialog)) = self.dialog.as_mut().filter(|(_, dialog)| dialog.is_open())
        {
            let asking = *asking;
            dialog.place((self.area, self.area), fonts);
            Self::check_name_of(asking, dialog);
            let response = dialog.handle_event(event, host);
            if let Some(changes) = response.tell_text_input {
                self.requests
                    .push(HostRequest::TextInput(TextInputRequest::Changed(changes)));
            }
            if let Some(pressed) = response.pressed {
                self.answer(asking, pressed);
            }
            self.check_name();
            return (response.taken, true);
        }
        let HostEventKind::Pointer(pointer) = &event.kind else {
            return (false, false);
        };
        if pointer.phase != PointerPhase::Down {
            return (false, false);
        }
        if RENAME_BUTTON.contains(pointer.position) && self.name.is_some() {
            self.ask(Asking::Rename);
            return (true, true);
        }
        if THROW_AWAY_BUTTON.contains(pointer.position) && self.name.is_some() {
            self.ask(Asking::ThrowAway);
            return (true, true);
        }
        (false, false)
    }

    fn ask(&mut self, asking: Asking) {
        let name = self.name.clone().unwrap_or_default();
        let content = match asking {
            Asking::Rename => DialogContent {
                id: DIALOG,
                title: "Rename Fruit".to_owned(),
                message: Some("Choose a new name for the fruit.".to_owned()),
                body: DialogBody::TextField {
                    text: name,
                    placeholder: "Name".to_owned(),
                    label: "Name".to_owned(),
                },
                buttons: vec![
                    button(CANCEL, "Cancel", DialogButtonKind::Cancel),
                    button(CONFIRM, "Rename", DialogButtonKind::Default),
                ],
            },
            Asking::ThrowAway => DialogContent {
                id: DIALOG,
                title: format!("Throw Away {name}?"),
                message: Some("It cannot be brought back.".to_owned()),
                body: DialogBody::Nothing,
                buttons: vec![
                    button(CANCEL, "Cancel", DialogButtonKind::Cancel),
                    button(CONFIRM, "Throw Away", DialogButtonKind::Destructive),
                ],
            },
        };
        let dialog = Dialog::show(content, self.theme, self.time);
        if let Some(content_type) = dialog.content_type() {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Start {
                    content_type,
                    scroller: None,
                }));
        }
        self.dialog = Some((asking, dialog));
    }

    fn answer(&mut self, asking: Asking, pressed: u32) {
        let Some((_, dialog)) = self.dialog.as_mut() else {
            return;
        };
        if pressed == CONFIRM {
            match asking {
                Asking::Rename => {
                    let name = dialog.text().unwrap_or_default().trim().to_owned();
                    if problem_with(&name).is_some() {
                        return;
                    }
                    self.name = Some(name);
                }
                Asking::ThrowAway => self.name = None,
            }
        }
        dialog.close(self.time);
        if asking == Asking::Rename {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Stop));
        }
    }

    fn check_name(&mut self) {
        if let Some((asking, dialog)) = self.dialog.as_mut() {
            Self::check_name_of(*asking, dialog);
        }
    }

    fn check_name_of(asking: Asking, dialog: &mut Dialog) {
        if asking != Asking::Rename {
            return;
        }
        let problem = problem_with(dialog.text().unwrap_or_default());
        dialog.set_accepts(problem.is_none());
        dialog.set_problem(problem.filter(|_| dialog.is_touched()));
    }

    pub fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.dialog
            .as_mut()
            .and_then(|(_, dialog)| dialog.text_input())
    }

    pub fn text_contains(&self, point: Point) -> bool {
        self.dialog
            .as_ref()
            .is_some_and(|(_, dialog)| dialog.text_contains(point))
    }

    pub fn field_selection(&self) -> Option<host_contract::InputSelection> {
        self.dialog
            .as_ref()
            .and_then(|(_, dialog)| dialog.field_selection())
    }

    pub fn shows_dialog(&self) -> bool {
        self.dialog
            .as_ref()
            .is_some_and(|(_, dialog)| dialog.is_open())
    }

    pub fn contains(&self, point: Point) -> bool {
        self.shows_dialog() || RENAME_BUTTON.contains(point) || THROW_AWAY_BUTTON.contains(point)
    }

    pub fn advance(&mut self, time: HostTime, fonts: &mut Fonts) {
        self.time = time;
        self.check_name();
        if let Some((_, dialog)) = self.dialog.as_mut() {
            dialog.place((self.area, self.area), fonts);
        }
        if self
            .dialog
            .as_ref()
            .is_some_and(|(_, dialog)| dialog.is_gone(time))
        {
            self.dialog = None;
        }
    }

    pub fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        if let Some((_, dialog)) = self.dialog.as_ref() {
            dialog.drain_requests(self.time, &mut self.requests);
        }
        requests.append(&mut self.requests);
    }

    pub fn draw(&self, fonts: &mut Fonts, display_list: &mut DisplayList) {
        let theme = &self.theme;
        let colours = TextColours {
            ink: theme.ink,
            highlight: theme.label_highlight,
        };
        let style = theme.sizes.menu_item;
        for (rect, words) in [
            (RENAME_BUTTON, "Rename…"),
            (THROW_AWAY_BUTTON, "Throw Away…"),
        ] {
            display_list.push(DisplayItem::FillRoundedRect {
                rect,
                corner_radius: f32::from(theme.sizes.menu_highlight_corner_radius),
                colour: theme.on_fill,
            });
            let label = fonts.lay_out_paragraph(Paragraph::plain(words, style), u16::MAX);
            label.draw(
                Point::new(rect.origin.x + 10.0, rect.origin.y + 5.0),
                colours,
                display_list,
            );
        }
        let name = fonts.lay_out_paragraph(Paragraph::plain(&self.name_words(), style), u16::MAX);
        name.draw(NAME_LINE, colours, display_list);
        if let Some((_, dialog)) = self.dialog.as_ref() {
            dialog.draw(self.time, display_list);
        }
    }

    pub fn describe(&self, descriptions: &mut ControlDescriptions) {
        if let Some((_, dialog)) = self.dialog.as_ref().filter(|(_, dialog)| dialog.is_open()) {
            dialog.describe(None, descriptions);
        }
        for (id, rect, label) in [
            (RENAME_ID, RENAME_BUTTON, "Rename…"),
            (THROW_AWAY_ID, THROW_AWAY_BUTTON, "Throw Away…"),
        ] {
            descriptions.push(described(id, Role::Button, label, rect));
        }
        descriptions.push(described(
            NAME_ID,
            Role::Text,
            &self.name_words(),
            Rect::new(NAME_LINE, Size::new(200.0, 18.0)),
        ));
    }
}

fn button(key: u32, label: &str, kind: DialogButtonKind) -> DialogButton {
    DialogButton {
        key,
        label: label.to_owned(),
        kind,
    }
}

fn described(id: ControlId, role: Role, label: &str, rect: Rect) -> ControlDescription {
    ControlDescription {
        id,
        parent: None,
        role,
        label: label.to_owned(),
        value: None,
        rect,
        states: ControlStates::NONE,
        place_in_set: None,
        problem: None,
    }
}
