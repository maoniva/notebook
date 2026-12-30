use std::cell::{Cell, RefCell};

use drawing::{Colour, DisplayItem, DisplayList, Group};
use geometry::{Point, Rect, Scaling, Size};
use host_contract::{
    App, ClippedPlace, HitKind, HostEventKind, LaidPlatformView, PasteControl, PasteControlColours,
    PlatformView, RoundedClip,
};
use interface_kit::{
    Animated, Goal, GroupNumbers, KitApp, LayerKind, Motion, PasteControlLook, Placing, Style,
    View, animated, animation, column, component, leaf,
};
use reactive_values::Reactive;

use crate::own_text_input::{OneWord, OwnInputHolder};
use crate::support::{SOME_KEY, paste_controls, slots_but_for_their_keys};
use crate::view_tree::{Action, Model, Values, at, frame_at, rect, sized, started_app_on, state};

const COLOURS: PasteControlColours = PasteControlColours {
    ink: Colour::opaque(0, 0, 0),
    fill: Colour::opaque(255, 255, 255),
};

const fn laid(view: PlatformView, rect: Rect) -> LaidPlatformView {
    LaidPlatformView {
        key: SOME_KEY,
        view,
        place: ClippedPlace {
            rect,
            clips: Vec::new(),
        },
        opacity: 255,
        scaling: Scaling::NONE,
        takes_presses: true,
    }
}

const fn laid_paste_control(rect: Rect) -> LaidPlatformView {
    laid(PlatformView::PasteControl(COLOURS), rect)
}

fn paste_button() -> View<Action> {
    let look = PasteControlLook {
        colours: COLOURS,
        takes_presses: true,
    };
    column(())
        .style(rigid(60.0, 30.0))
        .platform_paste_control_over(Reactive::new("paste control", Some(look)))
}

const fn rigid(width: f32, height: f32) -> Style {
    Style {
        shrink: 0.0,
        ..sized(width, height)
    }
}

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
        paste_button(),
    ))
}

fn not_holding_pane(_: &Values) -> View<Action> {
    column((
        column(()).style(sized(100.0, 40.0)),
        pane_holding(false),
        paste_button(),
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
fn the_selection_views_slot_follows_the_leaf_holding_the_text_input_and_the_paste_control_s_lies_in_its_view()
 {
    let mut app = started_app_on(holding_pane, iphone_like(true, PasteControl::Platform));

    let frame = app.draw_frame(frame_at(0));

    assert_eq!(
        slots_but_for_their_keys(&frame.display_list),
        vec![
            laid(PlatformView::SelectionViews, rect(0.0, 40.0, 200.0, 60.0)),
            laid_paste_control(rect(0.0, 120.0, 60.0, 30.0)),
        ]
    );
    let root = root(&frame.display_list);
    let pane = group(&root.items.items()[1]);
    assert!(is_slot_of(
        &pane.items.items()[1],
        &PlatformView::SelectionViews
    ));
    let paste_button = group(&root.items.items()[2]);
    assert!(is_slot_of(
        &paste_button.items.items()[0],
        &PlatformView::PasteControl(COLOURS)
    ));
}

fn is_slot_of(item: &DisplayItem, view: &PlatformView) -> bool {
    matches!(item, DisplayItem::PlatformViewSlot(slot) if slot.view == *view)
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

    assert_eq!(slots_but_for_their_keys(&frame.display_list), Vec::new());
    let root = root(&frame.display_list);
    assert!(group(&root.items.items()[1]).layer.is_some());
}

#[test]
fn no_selection_views_slot_follows_a_leaf_that_holds_no_text_input() {
    let mut app = started_app_on(not_holding_pane, iphone_like(true, PasteControl::Platform));

    let frame = app.draw_frame(frame_at(0));

    assert_eq!(
        slots_but_for_their_keys(&frame.display_list),
        vec![laid_paste_control(rect(0.0, 120.0, 60.0, 30.0))]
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
        slots_but_for_their_keys(&frame.display_list),
        vec![laid(
            PlatformView::SelectionViews,
            rect(0.0, 40.0, 200.0, 60.0)
        )]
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
        slots_but_for_their_keys(&frame.display_list),
        vec![laid(
            PlatformView::SelectionViews,
            rect(0.0, 40.0, 150.0, 60.0)
        )]
    );
}

fn started_with_a_paste_control(
    root: fn(&Values) -> View<Action>,
) -> KitApp<Model, Values, Action> {
    let mut app = started_app_on(root, iphone_like(true, PasteControl::Platform));
    app.draw_frame(frame_at(0));
    app
}

fn half_come() -> Animated {
    let goal = Goal {
        place: 0.5,
        motion: Motion::Spring(interface_kit::Theme::LIGHT.panel_spring),
    };
    animated("coming", Reactive::new("coming goal", goal), 0.01)
}

fn coming_paste_button(_: &Values) -> View<Action> {
    column((animation(
        half_come(),
        |come| GroupNumbers {
            opacity: 100,
            scaling: Scaling::new(Point::new(20.0, 10.0), geometry::pixels_from_f64(*come)),
            ..GroupNumbers::NONE
        },
        paste_button(),
    ),))
}

#[test]
fn a_paste_control_fades_and_scales_by_the_group_around_it() {
    let mut app = started_with_a_paste_control(coming_paste_button);

    let frame = app.draw_frame(frame_at(1));

    assert_eq!(
        paste_controls(&frame),
        [LaidPlatformView {
            opacity: 100,
            scaling: Scaling::new(Point::new(20.0, 10.0), 0.5),
            ..laid_paste_control(rect(0.0, 0.0, 60.0, 30.0))
        }]
    );
}

fn paste_button_in_two_clips(_: &Values) -> View<Action> {
    column((column((column((paste_button(),))
        .style(rigid(80.0, 20.0))
        .clips_to_capsule(),))
    .style(sized(50.0, 100.0))
    .clips(),))
}

#[test]
fn a_paste_control_is_clipped_by_every_view_around_it_that_clips() {
    let mut app = started_with_a_paste_control(paste_button_in_two_clips);

    let frame = app.draw_frame(frame_at(1));

    let clip = |rect, corner_radius| RoundedClip {
        rect,
        corner_radius,
    };
    assert_eq!(
        paste_controls(&frame)[0].place.clips,
        [
            clip(rect(0.0, 0.0, 50.0, 100.0), 0.0),
            clip(rect(0.0, 0.0, 80.0, 20.0), 10.0),
        ]
    );
}

fn over_the_paste_button(over: View<Action>) -> View<Action> {
    column((
        paste_button(),
        column((over.style(sized(20.0, 30.0)),)).style(Style {
            placing: Placing::At(Point::new(0.0, 0.0)),
            ..Style::COLUMN
        }),
    ))
}

fn under_what_takes_a_finger(_: &Values) -> View<Action> {
    over_the_paste_button(column(()).hit_kind(HitKind::Control))
}

fn under_what_only_draws(_: &Values) -> View<Action> {
    over_the_paste_button(column(()).draw(|context, display_list| {
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), context.size()),
            colour: COLOURS.ink,
        });
    }))
}

#[test]
fn a_finger_on_a_view_over_the_paste_control_that_takes_one_is_that_view_s() {
    let app = started_with_a_paste_control(under_what_takes_a_finger);

    assert!(!app.leaves_finger_to_platform_view(Point::new(10.0, 10.0)));
    assert!(app.leaves_finger_to_platform_view(Point::new(40.0, 10.0)));
}

#[test]
fn a_finger_on_what_only_draws_over_the_paste_control_is_the_paste_control_s() {
    let app = started_with_a_paste_control(under_what_only_draws);

    assert!(app.leaves_finger_to_platform_view(Point::new(10.0, 10.0)));
}
