use std::cell::{Cell, RefCell};

use drawing::{Colour, DisplayItem, DisplayList, Group};
use geometry::{Point, Rect, Scaling, Size, Vector};
use host_contract::{
    App, ClippedPlace, Frame, HostEventKind, PasteControl, PlatformPasteControl, PlatformViewSlot,
    PointerPhase,
};
use interface_kit::{
    DrawContext, GroupNumbers, KitApp, LayerKind, LayersOff, Leaf, Placing, Style, View, column,
    component, leaf, paste_control_slot,
};
use reactive_values::Reactive;

use crate::own_text_input::{OneWord, OwnInputHolder};
use crate::support::{drawn_layers, fill_box, mouse};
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

fn moved_pane_holding_the_selection_views(values: &Values) -> View<Action> {
    column((
        column(())
            .style(sized(200.0, 40.0))
            .draw(fill_box)
            .on_press(Action::HideInner),
        column((
            holder(true),
            column(()).style(sized(100.0, 20.0)).draw(fill_box),
        ))
        .layer(LayerKind::Pane)
        .group_numbers_from(values.inner_shown, |at_rest| GroupNumbers {
            offset: Vector::new(if *at_rest { 0.0 } else { 30.0 }, 0.0),
            ..GroupNumbers::NONE
        }),
    ))
}

#[test]
fn a_moved_pane_holding_the_selection_views_hands_its_layer_on_so_no_content_number_changes() {
    let mut app = started_app_on(
        moved_pane_holding_the_selection_views,
        iphone_like(true, PasteControl::Platform),
    );

    let before = app.draw_frame(frame_at(0));
    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 5.0, 5.0)),
    ));
    let after = app.draw_frame(frame_at(20));

    let place_of_slot = |frame: &Frame| match frame.display_list.slots().as_slice() {
        [PlatformViewSlot::SelectionViews(place)] => place.rect.origin.x,
        slots => panic!("expected the selection views' slot, found {slots:?}"),
    };
    assert_eq!((place_of_slot(&before), place_of_slot(&after)), (0.0, 30.0));
    let covered: Vec<Rect> = (drawn_layers(&after).iter())
        .map(|(_, layer)| layer.covered)
        .collect();
    assert_eq!(
        covered,
        [
            rect(0.0, 0.0, 200.0, 40.0),
            rect(0.0, 0.0, 0.0, 0.0),
            rect(0.0, 60.0, 100.0, 20.0),
        ],
        "the root, the leaf's content and the box the pane hands its layer on to"
    );
    assert_eq!(drawn_layers(&after), drawn_layers(&before));
}

fn filled_box(width: f32, height: f32) -> View<Action> {
    column(()).style(sized(width, height)).draw(fill_box)
}

fn first_frame(root: fn(&Values) -> View<Action>) -> Frame {
    started_app_on(root, iphone_like(true, PasteControl::Platform)).draw_frame(frame_at(0))
}

fn offsets_and_covered_rects(frame: &Frame) -> Vec<(Vector, Rect)> {
    (drawn_layers(frame).into_iter())
        .map(|(offset, layer)| (offset, layer.covered))
        .collect()
}

const NOTHING: Rect = rect(0.0, 0.0, 0.0, 0.0);

fn pane_holding_the_selection_views_below_its_corner(_: &Values) -> View<Action> {
    column((column((
        column(()).style(sized(100.0, 30.0)),
        column((holder(true), filled_box(100.0, 20.0))),
    ))
    .layer(LayerKind::Pane),))
}

#[test]
fn a_layer_handed_on_covers_what_its_view_draws_where_its_parent_lies_away_from_the_pane_s_corner()
{
    let frame = first_frame(pane_holding_the_selection_views_below_its_corner);

    assert_eq!(
        offsets_and_covered_rects(&frame),
        [
            (Vector::new(0.0, 0.0), NOTHING),
            (Vector::new(0.0, 0.0), NOTHING),
            (Vector::new(0.0, 0.0), NOTHING),
            (Vector::new(0.0, -30.0), rect(0.0, 90.0, 100.0, 20.0)),
        ],
        "the root, the view above that draws nothing, the leaf's content, and the box, from the pane's corner"
    );
    let pane = group(&root(&frame.display_list).items.items()[0]);
    let below_the_corner = group(&pane.items.items()[1]);
    let layer_of_box = group(&below_the_corner.items.items()[2]);
    let filled = group(&layer_of_box.items.items()[0]);
    assert_eq!(filled.offset, Vector::new(0.0, 90.0));
}

fn layer_beside_the_selection_views(_: &Values) -> View<Action> {
    column((column((
        holder(true),
        column((filled_box(100.0, 20.0), filled_box(100.0, 20.0))).layer(LayerKind::LeafContent),
    ))
    .layer(LayerKind::Pane),))
}

#[test]
fn a_layer_beside_the_selection_views_stays_one_layer() {
    assert_eq!(
        offsets_and_covered_rects(&first_frame(layer_beside_the_selection_views)),
        [
            (Vector::new(0.0, 0.0), NOTHING),
            (Vector::new(0.0, 0.0), NOTHING),
            (Vector::new(0.0, 60.0), rect(0.0, 0.0, 100.0, 40.0)),
        ],
        "the root, the leaf's content and the layer of both boxes"
    );
}

fn layer_holding_the_selection_views_inside_a_pane(_: &Values) -> View<Action> {
    column((column((
        column(()).style(sized(100.0, 30.0)),
        column((holder(true), filled_box(100.0, 20.0))).layer(LayerKind::Animation),
    ))
    .layer(LayerKind::Pane),))
}

#[test]
fn a_layer_that_holds_the_selection_views_inside_a_pane_hands_the_pane_s_layer_on() {
    assert_eq!(
        offsets_and_covered_rects(&first_frame(
            layer_holding_the_selection_views_inside_a_pane
        )),
        [
            (Vector::new(0.0, 0.0), NOTHING),
            (Vector::new(0.0, 0.0), NOTHING),
            (Vector::new(0.0, 0.0), NOTHING),
            (Vector::new(0.0, 0.0), rect(0.0, 60.0, 100.0, 20.0)),
        ],
        "the root, the view above that draws nothing, the leaf's content, and the box, from the inner layer's corner"
    );
}

fn filled_pane_that_leaves_sight(values: &Values) -> View<Action> {
    column((
        filled_box(200.0, 300.0).on_press(Action::HideInner),
        column((holder(true),))
            .style(Style {
                placing: Placing::At(Point::new(150.0, 0.0)),
                ..sized(50.0, 100.0)
            })
            .draw(fill_box)
            .layer(LayerKind::Pane)
            .group_numbers_from(values.inner_shown, |in_sight| GroupNumbers {
                offset: Vector::new(if *in_sight { 0.0 } else { 50.0 }, 0.0),
                ..GroupNumbers::NONE
            }),
    ))
}

#[test]
fn a_pane_that_draws_and_holds_the_selection_views_raises_the_root_s_content_number_as_it_leaves_sight()
 {
    let mut app = started_app_on(
        filled_pane_that_leaves_sight,
        iphone_like(true, PasteControl::Platform),
    );

    let in_sight = drawn_layers(&app.draw_frame(frame_at(0)))[0].1;
    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 5.0, 200.0)),
    ));
    let gone = drawn_layers(&app.draw_frame(frame_at(20)))[0].1;
    let still_gone = drawn_layers(&app.draw_frame(frame_at(30)))[0].1;

    assert_eq!(gone.covered, in_sight.covered);
    assert!(gone.content_number > in_sight.content_number);
    assert_eq!(still_gone, gone);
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

#[test]
fn the_selection_views_slot_stays_at_the_view_of_a_leaf_whose_content_is_moved() {
    let frame = first_frame(|values| {
        column((
            filled_box(100.0, 40.0),
            holder(true).group_numbers_from(values.inner_shown, |_| GroupNumbers {
                content_offset: Vector::new(0.0, -500.0),
                ..GroupNumbers::NONE
            }),
        ))
    });

    assert_eq!(
        frame.display_list.slots(),
        vec![PlatformViewSlot::SelectionViews(ClippedPlace {
            rect: rect(0.0, 40.0, 200.0, 60.0),
            clip: rect(0.0, 40.0, 200.0, 60.0),
            clip_corner_radius: 0.0,
        })]
    );
}

struct HolderWhileAsked;

thread_local! {
    static HOLDER_ASKED: Cell<bool> = const { Cell::new(false) };
}

impl Leaf<Action> for HolderWhileAsked {
    fn measure(&self) -> Size {
        Size::new(100.0, 60.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn holds_own_text_input(&self) -> bool {
        HOLDER_ASKED.get()
    }
}

fn filled_layer_around_a_holder(_: &Values) -> View<Action> {
    column((
        filled_box(200.0, 300.0),
        column((leaf("holder while asked", HolderWhileAsked),))
            .style(Style {
                placing: Placing::At(Point::new(50.0, 50.0)),
                ..sized(100.0, 100.0)
            })
            .draw(fill_box)
            .layer(LayerKind::Pane),
    ))
}

#[test]
fn a_filled_layer_that_comes_to_hold_the_selection_views_or_no_longer_does_raises_the_root_s_content_number()
 {
    HOLDER_ASKED.set(false);
    let mut app = started_app_on(
        filled_layer_around_a_holder,
        iphone_like(true, PasteControl::Platform),
    );
    let mut root_s_number_while = |millis, holds| {
        HOLDER_ASKED.set(holds);
        drawn_layers(&app.draw_frame(frame_at(millis)))[0]
            .1
            .content_number
    };

    let apart = root_s_number_while(0, false);
    let folded_in = root_s_number_while(10, true);
    let still_folded_in = root_s_number_while(20, true);
    let apart_again = root_s_number_while(30, false);

    assert!(folded_in > apart, "{folded_in} after {apart}");
    assert_eq!(still_folded_in, folded_in);
    assert!(apart_again > folded_in, "{apart_again} after {folded_in}");
}
