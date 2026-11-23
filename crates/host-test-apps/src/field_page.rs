use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    ClipboardContent, ClipboardRepresentation, HostEvent, HostEventKind, HostRequest, HostState,
    PLAIN_TEXT_FORMAT, RequestId, ServiceRequest, ServiceResult, TextInputDocument,
    TextInputRequest,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlStates, FieldClipboard, FieldEnd,
    FieldHost, Role, TextField, TextFieldLook, TextFieldResponse, TextFieldShape, Theme,
};
use text_layout::{Fonts, Paragraph, TextColours};

/// Where the field page's text field lies, as tall as the theme's text field.
pub const FIELD_ORIGIN: Point = Point::new(20.0, 20.0);

/// How wide the field page's text field is.
pub const FIELD_WIDTH: f32 = 240.0;

const SAID_LINE: Point = Point::new(20.0, 72.0);
const SAID_ID: ControlId = ControlId::new("said", 0);

/// The field page: a rounded text field labelled "Name" with the placeholder "Untitled", which has the keyboard's
/// focus, and a line that says what Return or Escape last did.
#[derive(Debug)]
pub struct FieldPage {
    field: TextField,
    said: String,
    host: Option<FieldHost>,
    next_request: u64,
    paste: Option<RequestId>,
    requests: Vec<HostRequest>,
}

impl FieldPage {
    pub fn new() -> Self {
        let mut field = TextField::new(
            ControlId::new("name field", 0),
            "Name",
            TextFieldLook {
                shape: TextFieldShape::Rounded,
                leading: None,
                placeholder: "Untitled".to_owned(),
            },
            Theme::LIGHT,
        );
        field.set_focused(true);
        Self {
            field,
            said: "Nothing Submitted".to_owned(),
            host: None,
            next_request: 0,
            paste: None,
            requests: Vec::new(),
        }
    }

    pub fn follow_state(&mut self, state: HostState, theme: &Theme) {
        let started = self.host.is_none();
        self.host = Some(FieldHost {
            key_conventions: state.abilities.key_conventions,
            double_click_interval: state.preferences.double_click_interval,
            draws_caret: state.abilities.draws_caret,
            draws_selection: state.abilities.draws_selection,
        });
        self.field.set_theme(*theme);
        self.field.place(Rect::new(
            FIELD_ORIGIN,
            Size::new(FIELD_WIDTH, f32::from(theme.sizes.text_field_height)),
        ));
        if started {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Start {
                    content_type: self.field.content_type(),
                    scroller: None,
                }));
        }
    }

    pub fn handle_event(&mut self, event: &HostEvent, fonts: &mut Fonts) -> (bool, bool) {
        self.field.lay_out(fonts);
        if let HostEventKind::ServiceReply { id, result } = &event.kind {
            return self.take_reply(*id, result);
        }
        let Some(host) = self.host else {
            return (false, false);
        };
        let response = self.field.handle_event(event, host);
        self.follow(&response);
        (
            response.taken,
            response.redraw || response.finished.is_some(),
        )
    }

    fn take_reply(&mut self, id: RequestId, result: &ServiceResult) -> (bool, bool) {
        if self.paste != Some(id) {
            return (true, false);
        }
        self.paste = None;
        let ServiceResult::ClipboardRead(content) = result else {
            return (true, false);
        };
        let Some(text) = content.plain_text() else {
            return (true, false);
        };
        let response = self.field.paste(text);
        self.follow(&response);
        (true, true)
    }

    fn follow(&mut self, response: &TextFieldResponse) {
        match response.finished {
            Some(FieldEnd::Submitted) => self.said = format!("Submitted {}", self.field.text()),
            Some(FieldEnd::Cancelled) => "Cancelled".clone_into(&mut self.said),
            None => {}
        }
        match &response.clipboard {
            Some(FieldClipboard::Write(text)) => {
                let content = ClipboardContent {
                    representations: vec![ClipboardRepresentation::plain_text(text)],
                };
                self.ask(ServiceRequest::WriteClipboard(content));
            }
            Some(FieldClipboard::Read) => {
                let id = self.ask(ServiceRequest::ReadClipboard {
                    formats: vec![PLAIN_TEXT_FORMAT.to_owned()],
                });
                self.paste = Some(id);
            }
            None => {}
        }
        if let Some(changes) = response.tell_text_input {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Changed(changes)));
        }
    }

    fn ask(&mut self, service: ServiceRequest) -> RequestId {
        self.next_request += 1;
        let id = RequestId(self.next_request);
        self.requests.push(HostRequest::Service { id, service });
        id
    }

    pub fn text_input(&mut self) -> &mut dyn TextInputDocument {
        &mut self.field
    }

    pub const fn field_selection(&self) -> host_contract::InputSelection {
        self.field.selection()
    }

    pub fn contains(&self, point: Point) -> bool {
        self.field.contains(point)
    }

    pub fn text_contains(&self, point: Point) -> bool {
        self.field.text_contains(point)
    }

    pub fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        requests.append(&mut self.requests);
    }

    pub fn draw(&mut self, theme: &Theme, fonts: &mut Fonts, display_list: &mut DisplayList) {
        self.field.lay_out(fonts);
        self.field.draw(display_list);
        let said = fonts.lay_out_paragraph(
            Paragraph::plain(&self.said, theme.sizes.menu_item),
            u16::MAX,
        );
        said.draw(
            SAID_LINE,
            TextColours {
                ink: theme.ink,
                highlight: theme.label_highlight,
            },
            display_list,
        );
    }

    pub fn describe(&self, descriptions: &mut ControlDescriptions) {
        self.field.describe(None, None, descriptions);
        descriptions.push(ControlDescription {
            id: SAID_ID,
            parent: None,
            role: Role::Text,
            label: self.said.clone(),
            value: None,
            rect: Rect::new(SAID_LINE, Size::new(200.0, 18.0)),
            states: ControlStates::NONE,
            place_in_set: None,
            problem: None,
        });
    }
}
