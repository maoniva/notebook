use std::cell::{Cell, RefCell};

use drawing::{Colour, DisplayItem, DisplayList, Group};
use geometry::{Point, Rect, Scaling, Size};
use host_contract::{
    App, ClippedPlace, HostEventKind, PasteControl, PlatformPasteControl, PlatformViewSlot,
};
use interface_kit::{
    KitApp, LayerKind, LayersOff, View, column, component, leaf, paste_control_slot,
};
use reactive_values::Reactive;

use crate::own_text_input::{OneWord, OwnInputHolder};
use crate::support::drawn_layers;
use crate::view_tree::{
    Action, Model, Values, app_showing, at, frame_at, rect, sized, started_app_on, state,
};

const PASTE_CONTROL: PlatformPasteControl = PlatformPasteControl {
    place: ClippedPlace {
        rect: rect(10.0, 150.0, 60.0, 30.0),
        clip: rect(10.0, 150.0, 60.0, 30.0),
        clip_corner_radius: 8.0,
    },
    ink: Colour::opaque(0, 0, 0),
    fill: Colour::opaque(255, 255, 255),
    opacity: 200,
    scaling: Scaling::NONE,
    takes_presses: true,
};

fn holder(holds: bool) -> View<Action> {
    leaf(
        "own input holder",
        OwnInputHolder {
            holds: Cell::new(holds),
            document: RefCell::new(OneWord::default()),
        },
    )
    .layer(LayerKind::LeafContent)
}

fn pane_holding(holds: bool) -> View<Action> {
    column((holder(holds), column(()).style(sized(100.0, 20.0)))).layer(LayerKind::Pane)
}

fn holding_pane(_: &Values) -> View<Action> {
    column((
        column(()).style(sized(100.0, 40.0)),
        pane_holding(true),
        paste_control_slot(Reactive::new("paste control", Some(PASTE_CONTROL))),
    ))
}

fn not_holding_pane(_: &Values) -> View<Action> {
    column((
        column(()).style(sized(100.0, 40.0)),
        pane_holding(false),
        paste_control_slot(Reactive::new("paste control", Some(PASTE_CONTROL))),
    ))
}

fn iphone_like(draws_selection: bool, paste_control: PasteControl) -> host_contract::HostState {
    let mut host_state = state(Size::new(200.0, 300.0), 1.0);
    host_state.abilities.draws_selection = draws_selection;
    host_state.abilities.paste_control = paste_control;
    host_state
}

fn group(item: &DisplayItem) -> &Group {
    match item {
        DisplayItem::Group(group) => group,
        other => panic!("expected a group, found {other:?}"),
    }
}

fn root(display_list: &DisplayList) -> &Group {
    group(&display_list.items()[0])
}

#[test]
fn the_leaf_holding_the_text_input_is_followed_by_the_selection_views_slot_and_the_paste_control_s_ends_the_root()
 {
    let mut app = started_app_on(holding_pane, iphone_like(true, PasteControl::Platform));

    let frame = app.draw_frame(frame_at(0));

    assert_eq!(
        frame.display_list.slots(),
        vec![
            PlatformViewSlot::SelectionViews(ClippedPlace {
                rect: Rect::new(Point::new(0.0, 40.0), Size::new(200.0, 60.0)),
                clip: Rect::new(Point::new(0.0, 40.0), Size::new(200.0, 60.0)),
                clip_corner_radius: 0.0,
            }),
            PlatformViewSlot::PasteControl(PASTE_CONTROL),
        ]
    );
    let root = root(&frame.display_list);
    let pane = group(&root.items.items()[1]);
    assert!(matches!(
        pane.items.items()[1],
        DisplayItem::PlatformViewSlot(PlatformViewSlot::SelectionViews(_))
    ));
    assert!(matches!(
        root.items.items().last(),
        Some(DisplayItem::PlatformViewSlot(
            PlatformViewSlot::PasteControl(_)
        ))
    ));
}

#[test]
fn a_view_holding_a_slot_gets_no_layer_group_and_the_layers_inside_it_and_the_root_s_stay() {
    let mut app = started_app_on(holding_pane, iphone_like(true, PasteControl::Platform));

    let frame = app.draw_frame(frame_at(0));

    let root = root(&frame.display_list);
    let pane = group(&root.items.items()[1]);
    let holder = group(&pane.items.items()[0]);
    assert_eq!(
        (
            root.layer.is_some(),
            pane.layer.is_some(),
            holder.layer.is_some()
        ),
        (true, false, true)
    );
}

#[test]
fn a_host_without_the_platform_s_views_is_given_no_slot_and_every_declared_layer() {
    let mut app = started_app_on(holding_pane, iphone_like(false, PasteControl::Drawn));

    let frame = app.draw_frame(frame_at(0));

    assert_eq!(frame.display_list.slots(), Vec::new());
    let root = root(&frame.display_list);
    assert!(group(&root.items.items()[1]).layer.is_some());
}

#[test]
fn no_selection_views_slot_follows_a_leaf_that_holds_no_text_input() {
    let mut app = started_app_on(not_holding_pane, iphone_like(true, PasteControl::Platform));

    let frame = app.draw_frame(frame_at(0));

    assert_eq!(
        frame.display_list.slots(),
        vec![PlatformViewSlot::PasteControl(PASTE_CONTROL)]
    );
}

fn drawn_with_its_branch_left_out() -> KitApp<Model, Values, Action> {
    let mut app = started_app_on(holding_branch, iphone_like(true, PasteControl::Platform));
    for millis in 0..4 {
        app.draw_frame(frame_at(millis));
    }
    app
}

fn holding_branch(_: &Values) -> View<Action> {
    column((
        column(()).style(sized(100.0, 40.0)),
        component("holding branch", (), |()| pane_holding(true)),
    ))
}

#[test]
fn a_branch_holding_a_slot_keeps_it_and_stays_no_layer_in_frames_after_which_nothing_changed() {
    let mut app = drawn_with_its_branch_left_out();

    let frame = app.draw_frame(frame_at(10));

    assert_eq!(
        frame.display_list.slots(),
        vec![PlatformViewSlot::SelectionViews(ClippedPlace {
            rect: rect(0.0, 40.0, 200.0, 60.0),
            clip: rect(0.0, 40.0, 200.0, 60.0),
            clip_corner_radius: 0.0,
        })]
    );
    let root = root(&frame.display_list);
    assert_eq!(group(&root.items.items()[1]).layer, None);
}

#[test]
fn a_branch_holding_a_slot_moves_it_when_the_app_area_changes() {
    let mut app = drawn_with_its_branch_left_out();

    let mut narrower = iphone_like(true, PasteControl::Platform);
    narrower.area.size = Size::new(150.0, 300.0);
    app.handle_event(at(20, HostEventKind::StateChanged(narrower)));
    let frame = app.draw_frame(frame_at(30));

    assert_eq!(
        frame.display_list.slots(),
        vec![PlatformViewSlot::SelectionViews(ClippedPlace {
            rect: rect(0.0, 40.0, 150.0, 60.0),
            clip: rect(0.0, 40.0, 150.0, 60.0),
            clip_corner_radius: 0.0,
        })]
    );
}

#[test]
fn a_root_whose_layer_is_off_holds_the_slots_in_a_frame_with_no_layer_group() {
    let mut on = started_app_on(holding_pane, iphone_like(true, PasteControl::Platform));
    let mut off = app_showing(holding_pane).with_layers_off(LayersOff::EVERY_KIND);
    off.handle_event(at(
        0,
        HostEventKind::Started(iphone_like(true, PasteControl::Platform)),
    ));

    let (on, off) = (on.draw_frame(frame_at(0)), off.draw_frame(frame_at(0)));

    assert_eq!(off.display_list.slots().len(), 2);
    assert_eq!(off.display_list.slots(), on.display_list.slots());
    assert_eq!(drawn_layers(&off), []);
}
