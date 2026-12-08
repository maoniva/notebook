use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    App, EventOutcome, Frame, HostEvent, HostEventKind, HostRequest, Modifiers, ScrollAxis,
    ScrollBar, ScrollDelta, ScrollEvent, ScrollPhase, Scroller, ScrollerMotion, ScrollerMove,
    ScrollerName, Scrolling,
};
use interface_kit::{
    DescribesControls, DrawContext, KitApp, KitParts, Length, Role, ScrollViewOptions, Style, View,
    column, row, scroll_view, shown_when,
};
use reactive_values::{CheckSwitch, Reactive, set_check_switch, set_time_limit_clock};

use crate::view_tree::{at, frame_at, never_kept, rect, state, stopped_clock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {}

pub struct NoModel;

const fn apply(model: NoModel, _: Action) -> NoModel {
    model
}

const fn no_values(_: &NoModel) {}

const fn no_stamp<V>(_: &NoModel, _: &V) {}

const fn no_other_events(_: &NoModel, _: &HostEvent) -> Option<Action> {
    None
}

fn started(root: fn(&()) -> View<Action>, scrolling: Scrolling) -> KitApp<NoModel, (), Action> {
    set_time_limit_clock(stopped_clock);
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: NoModel,
        make_values: no_values,
        stamp_values: no_stamp,
        root,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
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

fn scrolled_boxes<V>(_: &V) -> View<Action> {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HideAction {
    Hide,
}

pub struct BoxesShown(bool);

#[derive(Clone, Copy)]
pub struct ShownValues {
    shown: Reactive<bool>,
}

fn shown_values(model: &BoxesShown) -> ShownValues {
    ShownValues {
        shown: Reactive::new("boxes shown", model.0),
    }
}

fn stamp_shown(model: &BoxesShown, values: &ShownValues) {
    values.shown.set(model.0);
}

const fn hide(_: BoxesShown, HideAction::Hide: HideAction) -> BoxesShown {
    BoxesShown(false)
}

const fn hide_on_a_wake(_: &BoxesShown, event: &HostEvent) -> Option<HideAction> {
    match event.kind {
        HostEventKind::Wake => Some(HideAction::Hide),
        _ => None,
    }
}

fn boxes_in_view(_: ()) -> View<HideAction> {
    scroll_view(
        BOXES,
        column((column(()).named("box 1").style(tall_box()).draw(fill_box),)),
    )
    .style(Style {
        height: Length::Fixed(100.0),
        ..Style::COLUMN
    })
}

fn boxes_while_shown(values: &ShownValues) -> View<HideAction> {
    column((shown_when(values.shown, "boxes", (), boxes_in_view),))
}

#[test]
fn a_scroll_view_that_leaves_the_tree_removes_its_host_s_scroller() {
    set_time_limit_clock(stopped_clock);
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: BoxesShown(true),
        make_values: shown_values,
        stamp_values: stamp_shown,
        root: boxes_while_shown,
        apply: hide,
        other_events: hide_on_a_wake,
        keeps_last_frame: never_kept,
    });
    let mut host_state = state(Size::new(200.0, 200.0), 1.0);
    host_state.abilities.scrolling = Scrolling::HostScroller;
    app.handle_event(at(0, HostEventKind::Started(host_state)));
    app.draw_frame(frame_at(0));
    app.drain_requests(&mut Vec::new());

    app.handle_event(at(10, HostEventKind::Wake));
    app.draw_frame(frame_at(20));
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);

    assert_eq!(
        requests
            .into_iter()
            .filter(|request| matches!(
                request,
                HostRequest::SetScroller(_) | HostRequest::RemoveScroller(_)
            ))
            .collect::<Vec<_>>(),
        vec![HostRequest::RemoveScroller(ScrollerName("boxes"))]
    );
}

const SIDEWAYS: ScrollViewOptions = ScrollViewOptions {
    scroller: ScrollerName("sideways boxes"),
    axis: ScrollAxis::Horizontal,
    scroll_bar: ScrollBar::Hidden,
    line_length: 80.0,
};

const fn wide_box() -> Style {
    Style {
        width: Length::Fixed(80.0),
        height: Length::Fixed(40.0),
        ..Style::COLUMN
    }
}

fn sideways_boxes<V>(_: &V) -> View<Action> {
    column((scroll_view(
        SIDEWAYS,
        row((
            column(())
                .named("box 1")
                .style(wide_box())
                .describe(Role::Button, "Box 1"),
            column(())
                .named("box 2")
                .style(wide_box())
                .describe(Role::Button, "Box 2"),
            column(())
                .named("box 3")
                .style(wide_box())
                .describe(Role::Button, "Box 3"),
            column(())
                .named("box 4")
                .style(wide_box())
                .describe(Role::Button, "Box 4"),
            column(())
                .named("box 5")
                .style(wide_box())
                .describe(Role::Button, "Box 5"),
            column(())
                .named("box 6")
                .style(wide_box())
                .describe(Role::Button, "Box 6"),
        )),
    )
    .style(Style {
        width: Length::Fixed(200.0),
        height: Length::Fixed(40.0),
        ..Style::ROW
    }),))
}

#[test]
fn a_view_scrolled_wholly_out_of_a_sideways_scroll_view_is_described_at_the_edge_it_left_by() {
    let mut app = started(sideways_boxes, Scrolling::AppMomentum);
    app.draw_frame(frame_at(0));

    app.handle_event(at(
        10,
        HostEventKind::Scroll(ScrollEvent {
            delta: ScrollDelta::Lines(Vector::new(3.0, 0.0)),
            phase: ScrollPhase::Wheel,
            position: Point::new(100.0, 20.0),
            modifiers: Modifiers::NONE,
        }),
    ));
    app.draw_frame(frame_at(20));

    assert_eq!(
        app.control_descriptions()
            .as_slice()
            .iter()
            .filter(|description| description.label == "Box 1" || description.label == "Box 4")
            .map(|description| description.rect)
            .collect::<Vec<_>>(),
        vec![rect(0.0, 0.0, 0.0, 40.0), rect(0.0, 0.0, 80.0, 40.0)]
    );
}
