use std::cell::RefCell;

use drawing::DisplayList;
use geometry::{Point, Size};
use host_contract::{
    App, EventOutcome, HitKind, HostEvent, HostEventKind, HostRequest, Key, KeyEvent, KeyState,
    Modifiers, NamedKey, PointerPhase,
};
use interface_kit::{
    ControlId, KitApp, KitParts, Length, Placing, Role, Style, View, ViewsSeen, WrappedControl,
    button, column, wrapped,
};
use reactive_values::set_time_limit_clock;

use crate::support::mouse;
use crate::view_tree::{BUTTON_STYLE, at, frame_at, never_kept, state, stopped_clock};

thread_local! {
    static TAKEN: RefCell<Vec<(&'static str, PointerPhase)>> = const { RefCell::new(Vec::new()) };
    static PRESSED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static FOCUS_HELD: RefCell<Option<ControlId>> = const { RefCell::new(None) };
    static VIEWS_SEEN: RefCell<Vec<ViewsSeen>> = const { RefCell::new(Vec::new()) };
}

struct Taker {
    name: &'static str,
    size: Size,
}

impl WrappedControl for Taker {
    fn handle_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        let HostEventKind::Pointer(pointer) = &event.kind else {
            return None;
        };
        let inside = pointer.position.x < self.size.width && pointer.position.y < self.size.height;
        inside.then(|| {
            TAKEN.with_borrow_mut(|taken| taken.push((self.name, pointer.phase)));
            EventOutcome::Handled
        })
    }

    fn draw(&mut self, _: &mut DisplayList) {}

    fn hit_kind(&self, _: Point) -> HitKind {
        HitKind::Control
    }

    fn drain_requests(&mut self, _: &mut Vec<HostRequest>) {}

    fn follow_views(&mut self, views: &ViewsSeen) {
        if self.name == "ground" {
            VIEWS_SEEN.with_borrow_mut(|seen| seen.push(views.clone()));
        }
    }

    fn keyboard_focus(&self) -> Option<ControlId> {
        if self.name == "ground" {
            FOCUS_HELD.with_borrow(Clone::clone)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Values;

const fn placed(x: f32, y: f32, width: f32, height: f32) -> Style {
    Style {
        placing: Placing::At(Point::new(x, y)),
        width: Length::Fixed(width),
        height: Length::Fixed(height),
        ..Style::COLUMN
    }
}

fn button_between_wrapped(_: &Values) -> View<&'static str> {
    column((
        wrapped(
            "ground",
            Taker {
                name: "ground",
                size: Size::new(300.0, 200.0),
            },
        )
        .style(placed(0.0, 0.0, 300.0, 200.0)),
        column((button("Press")
            .named("the button")
            .style(BUTTON_STYLE)
            .describe(Role::Button, "Press")
            .on_press("button"),))
        .style(placed(20.0, 20.0, 100.0, 40.0)),
        wrapped(
            "band",
            Taker {
                name: "band",
                size: Size::new(300.0, 30.0),
            },
        )
        .style(placed(0.0, 0.0, 300.0, 30.0)),
    ))
    .named("root")
}

fn apply(model: (), action: &'static str) {
    PRESSED.with_borrow_mut(|pressed| pressed.push(action));
    model
}

const fn no_other_events((): &(), _: &HostEvent) -> Option<&'static str> {
    None
}

fn started() -> KitApp<(), Values, &'static str> {
    set_time_limit_clock(stopped_clock);
    let mut app = KitApp::new(KitParts {
        model: (),
        make_values: |()| Values,
        stamp_values: |(), _| {},
        root: button_between_wrapped,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(300.0, 200.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

fn pointer(
    app: &mut KitApp<(), Values, &'static str>,
    millis: u64,
    phase: PointerPhase,
    x: f32,
    y: f32,
) {
    app.handle_event(at(millis, HostEventKind::Pointer(mouse(phase, x, y))));
}

fn key(app: &mut KitApp<(), Values, &'static str>, millis: u64, named: NamedKey) {
    app.handle_event(at(
        millis,
        HostEventKind::Key(KeyEvent {
            key: Key::Named(named),
            state: KeyState::Pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
            text: None,
        }),
    ));
}

#[test]
fn a_view_over_a_wrapped_control_takes_the_pointer_before_it_and_a_wrapped_control_over_the_view_before_both()
 {
    let mut app = started();

    pointer(&mut app, 10, PointerPhase::Down, 50.0, 38.0);
    pointer(&mut app, 20, PointerPhase::Up, 50.0, 38.0);
    pointer(&mut app, 30, PointerPhase::Down, 50.0, 25.0);
    pointer(&mut app, 40, PointerPhase::Down, 200.0, 150.0);

    assert_eq!(PRESSED.with_borrow(Clone::clone), vec!["button"]);
    assert_eq!(
        TAKEN.with_borrow(Clone::clone),
        vec![("band", PointerPhase::Down), ("ground", PointerPhase::Down)]
    );
}

#[test]
fn the_kit_s_focus_follows_the_control_a_wrapped_control_holds_it_on() {
    let mut app = started();
    FOCUS_HELD.with_borrow_mut(|held| *held = Some(ControlId::new("the button", 0)));

    key(&mut app, 10, NamedKey::Enter);

    assert_eq!(PRESSED.with_borrow(Clone::clone), vec!["button"]);
}

#[test]
fn a_wrapped_control_is_told_what_the_views_describe_and_where_they_took_the_focus() {
    let mut app = started();
    VIEWS_SEEN.with_borrow_mut(Vec::clear);

    key(&mut app, 10, NamedKey::Tab);

    let seen = VIEWS_SEEN.with_borrow(Clone::clone);
    let told = seen.first().expect("the ground is told after the key");
    assert_eq!(told.focused_by_views, Some(ControlId::new("the button", 0)));
    assert_eq!(
        told.descriptions
            .as_slice()
            .iter()
            .map(|description| description.id)
            .collect::<Vec<_>>(),
        vec![ControlId::new("the button", 0)]
    );
}
