use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    App, EventOutcome, Frame, HostEvent, HostEventKind, HostRequest, Modifiers, ScrollAxis,
    ScrollBar, ScrollDelta, ScrollEvent, ScrollPhase, Scroller, ScrollerMotion, ScrollerMove,
    ScrollerName, Scrolling,
};
use interface_kit::{
    DrawContext, KitApp, KitParts, Length, ScrollViewOptions, Style, View, column, scroll_view,
};
use reactive_values::{CheckSwitch, set_check_switch, set_time_limit_clock};

use crate::view_tree::{at, frame_at, rect, state, stopped_clock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {}

pub struct NoModel;

const fn apply(model: NoModel, _: Action) -> NoModel {
    model
}

const fn no_values(_: &NoModel) {}

const fn no_stamp(_: &NoModel, _: ()) {}

const fn no_other_events(_: &NoModel, _: &HostEvent) -> Option<Action> {
    None
}

fn started(root: fn(()) -> View<Action>, scrolling: Scrolling) -> KitApp<NoModel, (), Action> {
    set_time_limit_clock(stopped_clock);
    set_check_switch(CheckSwitch::On);
    let mut app = KitApp::new(KitParts {
        model: NoModel,
        make_values: no_values,
        stamp_values: no_stamp,
        root,
        apply,
        other_events: no_other_events,
    });
    let mut host_state = state(Size::new(200.0, 200.0), 1.0);
    host_state.abilities.scrolling = scrolling;
    app.handle_event(at(0, HostEventKind::Started(host_state)));
    app
}

const BOX: Colour = Colour::opaque(10, 20, 30);

fn fill_box(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: BOX,
    });
}

const fn tall_box() -> Style {
    Style {
        height: Length::Fixed(40.0),
        ..Style::COLUMN
    }
}

const BOXES: ScrollViewOptions = ScrollViewOptions {
    scroller: ScrollerName("boxes"),
    axis: ScrollAxis::Vertical,
    scroll_bar: ScrollBar::Shown,
    line_length: 40.0,
};

fn scrolled_boxes(_: ()) -> View<Action> {
    column((scroll_view(
        BOXES,
        column((
            column(()).named("box 1").style(tall_box()).draw(fill_box),
            column(()).named("box 2").style(tall_box()).draw(fill_box),
            column(()).named("box 3").style(tall_box()).draw(fill_box),
            column(()).named("box 4").style(tall_box()).draw(fill_box),
            column(()).named("box 5").style(tall_box()).draw(fill_box),
        )),
    )
    .named("boxes")
    .style(Style {
        width: Length::Fixed(200.0),
        height: Length::Fixed(100.0),
        ..Style::COLUMN
    }),))
}

pub const fn wheel_lines_at(lines: f32, x: f32, y: f32) -> HostEventKind {
    HostEventKind::Scroll(ScrollEvent {
        delta: ScrollDelta::Lines(Vector::new(0.0, lines)),
        phase: ScrollPhase::Wheel,
        position: Point::new(x, y),
        modifiers: Modifiers::NONE,
    })
}

#[derive(Debug, PartialEq)]
pub enum Drawn {
    Fill(Rect),
    Clip(Rect),
    Layer(Vector),
}

fn gather(items: &DisplayList, origin: Point, drawn: &mut Vec<Drawn>) {
    for item in items.items() {
        match item {
            DisplayItem::FillRect { rect, .. } => drawn.push(Drawn::Fill(Rect::new(
                Point::new(origin.x + rect.origin.x, origin.y + rect.origin.y),
                rect.size,
            ))),
            DisplayItem::Clip { rect, items, .. } => {
                drawn.push(Drawn::Clip(Rect::new(
                    Point::new(origin.x + rect.origin.x, origin.y + rect.origin.y),
                    rect.size,
                )));
                gather(items, origin, drawn);
            }
            DisplayItem::Group(group) => {
                if group.layer.is_some() && group.offset != Vector::new(0.0, 0.0) {
                    drawn.push(Drawn::Layer(group.offset));
                }
                gather(
                    &group.items,
                    Point::new(origin.x + group.offset.x, origin.y + group.offset.y),
                    drawn,
                );
            }
            _ => {}
        }
    }
}

pub fn drawn(frame: &Frame) -> Vec<Drawn> {
    let mut drawn = Vec::new();
    gather(&frame.display_list, Point::new(0.0, 0.0), &mut drawn);
    drawn
}

#[test]
fn a_wheel_s_line_over_a_scroll_view_moves_its_content_layer_and_draws_only_what_comes_into_its_region()
 {
    let mut app = started(scrolled_boxes, Scrolling::AppMomentum);
    app.draw_frame(frame_at(0));

    let outcome = app.handle_event(at(10, wheel_lines_at(1.0, 50.0, 50.0)));
    let frame = app.draw_frame(frame_at(20));

    assert_eq!(outcome, EventOutcome::Handled);
    assert_eq!(app.drawn_again(), &["box 4".to_owned()]);
    assert_eq!(
        drawn(&frame),
        vec![
            Drawn::Clip(rect(0.0, 0.0, 200.0, 100.0)),
            Drawn::Layer(Vector::new(0.0, -40.0)),
            Drawn::Fill(rect(0.0, 0.0, 200.0, 40.0)),
            Drawn::Fill(rect(0.0, 40.0, 200.0, 40.0)),
            Drawn::Fill(rect(0.0, 80.0, 200.0, 40.0)),
        ]
    );
}

#[test]
fn a_wheel_outside_the_scroll_view_moves_nothing() {
    let mut app = started(scrolled_boxes, Scrolling::AppMomentum);
    app.draw_frame(frame_at(0));

    let outcome = app.handle_event(at(10, wheel_lines_at(1.0, 50.0, 150.0)));

    assert_eq!(outcome, EventOutcome::Ignored);
}

#[test]
fn on_a_host_with_scrollers_the_scroll_view_describes_its_scroller_and_follows_its_moves() {
    let mut app = started(scrolled_boxes, Scrolling::HostScroller);
    app.draw_frame(frame_at(0));
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);

    app.handle_event(at(
        10,
        HostEventKind::ScrollerMoved {
            scroller: ScrollerName("boxes"),
            scroller_offset: 60.0,
            motion: ScrollerMotion::Dragging,
        },
    ));
    let frame = app.draw_frame(frame_at(20));

    assert_eq!(
        requests
            .into_iter()
            .filter(|request| matches!(request, HostRequest::SetScroller(_)))
            .collect::<Vec<_>>(),
        vec![HostRequest::SetScroller(Scroller {
            name: ScrollerName("boxes"),
            axis: ScrollAxis::Vertical,
            region: rect(0.0, 0.0, 200.0, 100.0),
            extent: 200.0,
            scroller_offset: 0.0,
            scroll_bar: ScrollBar::Shown,
            moved: ScrollerMove::Jump,
        })]
    );
    assert_eq!(drawn(&frame)[1], Drawn::Layer(Vector::new(0.0, -60.0)));
}
