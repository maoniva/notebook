use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    HostState, Key, KeyEvent, KeyState, Modifiers, NamedKey, TextInputDocument,
};
use host_test::{TestHost, linux_desktop_state};

const RECTANGLE_STEP: f32 = 10.0;
const RECTANGLE_COLOUR: Colour = Colour::opaque(200, 40, 40);

pub struct MovingRectangle {
    state: Option<HostState>,
    rectangle_left: f32,
    requests: Vec<HostRequest>,
}

impl MovingRectangle {
    pub const fn new() -> Self {
        Self {
            state: None,
            rectangle_left: 0.0,
            requests: Vec::new(),
        }
    }
}

impl App for MovingRectangle {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        match event.kind {
            HostEventKind::Started(state) | HostEventKind::StateChanged(state) => {
                self.state = Some(state);
                self.requests.push(HostRequest::Frame);
                EventOutcome::Handled
            }
            HostEventKind::Key(KeyEvent {
                key: Key::Named(NamedKey::ArrowRight),
                state: KeyState::Pressed,
                ..
            }) => {
                self.rectangle_left += RECTANGLE_STEP;
                self.requests.push(HostRequest::Frame);
                EventOutcome::Handled
            }
            _ => EventOutcome::Ignored,
        }
    }

    fn draw_frame(&mut self, _request: FrameRequest) -> Frame {
        let area = self.state.unwrap().area;
        let mut display_list = DisplayList::new();
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), area.size),
            colour: Colour::WHITE,
        });
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(self.rectangle_left, 4.0), Size::new(8.0, 8.0)),
            colour: RECTANGLE_COLOUR,
        });
        Frame {
            size: area.size,
            scale: area.scale,
            display_list,
            paste_control: None,
            over_selection: DisplayList::new(),
        }
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        None
    }

    fn hit_kind(&self, _point: Point) -> HitKind {
        HitKind::Background
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        requests.append(&mut self.requests);
    }
}

pub fn press(key: Key) -> KeyEvent {
    KeyEvent {
        key,
        state: KeyState::Pressed,
        repeat: false,
        modifiers: Modifiers::default(),
        text: None,
    }
}

fn rectangle_lefts(frame: &Frame) -> Vec<f32> {
    frame
        .display_list
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::FillRect { rect, colour } if *colour == RECTANGLE_COLOUR => {
                Some(rect.origin.x)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_key_press_goes_in_and_a_changed_frame_comes_out() {
    let mut host = TestHost::new(
        MovingRectangle::new(),
        linux_desktop_state(Size::new(40.0, 16.0)),
    );
    assert_eq!(rectangle_lefts(host.refresh().unwrap()), [0.0]);

    let outcome = host.send_key(press(Key::Named(NamedKey::ArrowRight)));

    assert_eq!(outcome, Some(EventOutcome::Handled));
    assert_eq!(rectangle_lefts(host.refresh().unwrap()), [10.0]);
}

#[test]
fn no_frame_is_drawn_while_nothing_changed() {
    let mut host = TestHost::new(
        MovingRectangle::new(),
        linux_desktop_state(Size::new(40.0, 16.0)),
    );
    host.refresh();

    host.send_key(press(Key::Named(NamedKey::ArrowLeft)));

    assert_eq!(host.refresh(), None);
}

#[test]
fn an_image_of_a_frame_shows_the_moved_rectangle() {
    let mut host = TestHost::new(
        MovingRectangle::new(),
        linux_desktop_state(Size::new(40.0, 16.0)),
    );
    host.send_key(press(Key::Named(NamedKey::ArrowRight)));
    let image = host_test::draw_image(host.refresh().unwrap());

    let pixel_at = |x: usize, y: usize| {
        let start = (y * usize::from(image.width()) + x) * 4;
        image.premultiplied_rgba()[start..start + 4].to_vec()
    };
    assert_eq!((image.width(), image.height()), (40, 16));
    assert_eq!(pixel_at(5, 8), [255, 255, 255, 255]);
    assert_eq!(pixel_at(14, 8), [200, 40, 40, 255]);
}
