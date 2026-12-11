use std::time::Duration;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Scaling, Size};
use host_contract::{
    App, Frame, HostEvent, HostEventKind, HostRequest, HostState, HostTime, Key, NamedKey,
    PasteControl, PlatformViewSlot, PointerPhase, ScrollAxis, ScrollBar, ScrollerMotion,
    ScrollerName, Scrolling,
};
use interface_kit::{
    ControlId, ControlSizes, DrawContext, Ease, Easing, Goal, KitApp, KitParts, Leaf, ListLook,
    ListRows, MenuContent, MenuEvents, MenuFrom, MenuItem, MenuShown, Motion, PasteControlLook,
    Picture, Role, RowGlide, RowSwipe, ScrollViewOptions, Style, View, animated, column, component,
    leaf, list, menu, scroll_view,
};
use part_timing::{part_timing_clock_counting_reads, set_part_timing_clock, take_timed_parts};
use reactive_values::{
    CheckSwitch, Reactive, Readable, derived, set_check_switch, set_time_limit_clock,
};

use crate::bar_segments::type_at;
use crate::scrolled_views::wheel_lines_at;
use crate::support::{finger_event_of, key, mouse};
use crate::view_tree::{at, drawn_fills, frame_at, never_kept, rect, sized, state, stopped_clock};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Model {
    shade_outside: u8,
    shade_inside: u8,
    height_above: f32,
    moved: bool,
    glided: bool,
    menu_open: bool,
}

#[derive(Clone, Copy, Debug)]
struct Values {
    shade_outside: Reactive<u8>,
    shade_inside: Reactive<u8>,
    height_above: Reactive<f32>,
    goal: Reactive<Goal>,
    rows: Reactive<Vec<u64>>,
    glided: Reactive<Option<RowGlide>>,
    menu_open: Reactive<bool>,
}

const fn goal_of(model: &Model) -> Goal {
    Goal {
        place: if model.moved { 100.0 } else { 0.0 },
        motion: Motion::Eased(Ease {
            millis: 100,
            easing: Easing::Linear,
        }),
    }
}

const ROW_GLIDE: RowGlide = RowGlide {
    key: 1,
    started: HostTime(Duration::from_millis(100)),
};

fn make_values(model: &Model) -> Values {
    Values {
        shade_outside: Reactive::new("shade outside", model.shade_outside),
        shade_inside: Reactive::new("shade inside", model.shade_inside),
        height_above: Reactive::new("height above", 10.0),
        goal: Reactive::new("goal", goal_of(model)),
        rows: Reactive::new("rows", vec![1]),
        glided: Reactive::new("glided", None),
        menu_open: Reactive::new("menu open", false),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.shade_outside.set(model.shade_outside);
    values.shade_inside.set(model.shade_inside);
    values.height_above.set(10.0 + model.height_above);
    values.goal.set(goal_of(model));
    values.glided.set(model.glided.then_some(ROW_GLIDE));
    values.menu_open.set(model.menu_open);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    ShadeOutside,
    ShadeInside,
    HeightAbove,
    Move,
    GlideRow,
    OpenMenu,
    CloseMenu,
}

const fn apply(mut model: Model, change: Change) -> Model {
    match change {
        Change::ShadeOutside => model.shade_outside += 1,
        Change::ShadeInside => model.shade_inside += 1,
        Change::HeightAbove => model.height_above += 5.0,
        Change::Move => model.moved = true,
        Change::GlideRow => model.glided = true,
        Change::OpenMenu => model.menu_open = true,
        Change::CloseMenu => model.menu_open = false,
    }
    model
}

fn change_of_key(_: &Model, event: &HostEvent) -> Option<Change> {
    let key = match &event.kind {
        HostEventKind::Key(key) => key,
        HostEventKind::Wake => return Some(Change::CloseMenu),
        _ => return None,
    };
    match &key.key {
        Key::Character(letter) => match letter.as_str() {
            "o" => Some(Change::ShadeOutside),
            "i" => Some(Change::ShadeInside),
            "h" => Some(Change::HeightAbove),
            "m" => Some(Change::Move),
            "g" => Some(Change::GlideRow),
            "p" => Some(Change::OpenMenu),
            _ => None,
        },
        Key::Named(_) => None,
    }
}

fn fill_shade(shade: u8, context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: Colour::opaque(shade, 0, 0),
    });
}

fn fill_at_place(place: f64, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(
            Point::new(geometry::pixels_from_f64(place), 0.0),
            Size::new(1.0, 1.0),
        ),
        colour: Colour::opaque(0, 200, 0),
    });
}

fn branch(values: Values) -> View<Change> {
    column((column(())
        .named("branch leaf")
        .style(sized(40.0, 20.0))
        .draw_from(values.shade_inside, |shade, context, display_list| {
            fill_shade(*shade, context, display_list);
        }),))
}

fn beside_a_branch(values: &Values) -> View<Change> {
    beside(values, component("branch", *values, branch))
}

const fn above_style(height: f32) -> Style {
    sized(100.0, height)
}

fn beside(values: &Values, branch: View<Change>) -> View<Change> {
    column((
        column(())
            .named("outside")
            .style_from(values.height_above, |height| above_style(*height))
            .draw_from(values.shade_outside, |shade, context, display_list| {
                fill_shade(*shade, context, display_list);
            }),
        branch,
    ))
    .named("root view")
    .timed()
}

fn started(
    root: fn(&Values) -> View<Change>,
    scrolling: Scrolling,
) -> KitApp<Model, Values, Change> {
    started_with(root, |host_state| {
        host_state.abilities.scrolling = scrolling
    })
}

fn started_with(
    root: fn(&Values) -> View<Change>,
    set_abilities: impl FnOnce(&mut HostState),
) -> KitApp<Model, Values, Change> {
    set_time_limit_clock(stopped_clock);
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model::default(),
        make_values,
        stamp_values,
        root,
        apply,
        other_events: change_of_key,
        keeps_last_frame: never_kept,
    });
    let mut host_state = state(Size::new(200.0, 100.0), 1.0);
    set_abilities(&mut host_state);
    app.handle_event(at(0, HostEventKind::Started(host_state)));
    set_part_timing_clock(part_timing_clock_counting_reads);
    for millis in 1..4 {
        app.draw_frame(frame_at(millis));
    }
    app
}

const UPDATE: &str = "view_tree_update";
const PLACING: &str = "layout";
const DRAWING: &str = "display_list";

fn visits_drawing(
    app: &mut KitApp<Model, Values, Change>,
    millis: u64,
    view: &str,
) -> (Vec<&'static str>, Frame) {
    let _parts_before = take_timed_parts();
    let frame = app.draw_frame(frame_at(millis));
    let mut walk = None;
    let mut walks = Vec::new();
    for part in take_timed_parts() {
        if part.name == "root view" {
            walk = part.inside;
        }
        if part.name == view {
            walks.extend(walk);
        }
    }
    (walks, frame)
}

fn visits_of(
    app: &mut KitApp<Model, Values, Change>,
    millis: u64,
    view: &str,
) -> Vec<&'static str> {
    visits_drawing(app, millis, view).0
}

fn fills_of(frame: &Frame) -> Vec<(u8, Rect)> {
    drawn_fills(frame)
        .into_iter()
        .map(|(colour, rect)| (colour.red, rect))
        .collect()
}

#[test]
fn a_frame_after_a_change_outside_a_branch_visits_none_of_its_views_and_draws_it_as_before() {
    let mut app = started(beside_a_branch, Scrolling::AppMomentum);

    type_at(&mut app, 10, "o");
    let (visits, frame) = visits_drawing(&mut app, 20, "branch leaf");

    assert_eq!(visits, Vec::<&str>::new());
    assert_eq!(
        fills_of(&frame),
        [
            (1, rect(0.0, 0.0, 100.0, 10.0)),
            (0, rect(0.0, 10.0, 40.0, 20.0))
        ]
    );
}

#[test]
fn a_frame_after_a_change_of_what_a_branch_reads_visits_it_in_every_walk() {
    let mut app = started(beside_a_branch, Scrolling::AppMomentum);

    type_at(&mut app, 10, "i");
    let (visits, frame) = visits_drawing(&mut app, 20, "branch leaf");
    let after = visits_of(&mut app, 30, "branch leaf");

    assert_eq!(visits, [UPDATE, PLACING, DRAWING]);
    assert_eq!(after, Vec::<&str>::new());
    assert_eq!(fills_of(&frame)[1], (1, rect(0.0, 10.0, 40.0, 20.0)));
}

fn under_a_paste_control(values: &Values) -> View<Change> {
    let look = derived("paste control look", {
        let shade = values.shade_inside;
        move || {
            Some(PasteControlLook {
                ink: Colour::opaque(0, 0, 0),
                fill: Colour::opaque(255, 255, 255),
                opacity: shade.get(),
                scaling: Scaling::NONE,
                takes_presses: true,
            })
        }
    });
    beside(
        values,
        column((column(())
            .style(sized(40.0, 20.0))
            .platform_paste_control_over(look),)),
    )
}

#[test]
fn a_paste_control_that_changes_over_a_branch_the_frame_left_out_asks_for_a_frame_and_is_drawn_in_it()
 {
    let mut app = started_with(under_a_paste_control, |host_state| {
        host_state.abilities.paste_control = PasteControl::Platform;
    });
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests.clear();

    type_at(&mut app, 10, "i");
    app.drain_requests(&mut requests);
    let frame = app.draw_frame(frame_at(20));

    assert!(requests.contains(&HostRequest::Frame));
    let opacities: Vec<u8> = (frame.display_list.slots().into_iter())
        .filter_map(|slot| match slot {
            PlatformViewSlot::PasteControl(control) => Some(control.opacity),
            PlatformViewSlot::SelectionViews(_) => None,
        })
        .collect();
    assert_eq!(opacities, [1]);
}

fn plain_view_of_two(values: &Values) -> View<Change> {
    let shade_of = |name, shade: Reactive<u8>| {
        column(()).named(name).style(sized(40.0, 20.0)).draw_from(
            shade,
            |shade, context, display_list| {
                fill_shade(*shade, context, display_list);
            },
        )
    };
    beside(
        values,
        column((
            column((shade_of("first leaf", values.shade_inside),)),
            column((shade_of("second leaf", values.shade_outside),)),
        )),
    )
}

#[test]
fn a_frame_visits_only_the_plain_views_around_what_changed_and_draws_the_rest_as_before() {
    let mut app = started(plain_view_of_two, Scrolling::AppMomentum);

    type_at(&mut app, 10, "i");
    let (second_visits, frame) = visits_drawing(&mut app, 20, "second leaf");
    let first_visits_after = visits_of(&mut app, 30, "first leaf");
    type_at(&mut app, 40, "o");
    let (first_visits, later_frame) = visits_drawing(&mut app, 50, "first leaf");

    assert_eq!(second_visits, Vec::<&str>::new());
    assert_eq!(first_visits_after, Vec::<&str>::new());
    assert_eq!(first_visits, Vec::<&str>::new());
    assert_eq!(
        fills_of(&frame),
        [
            (0, rect(0.0, 0.0, 100.0, 10.0)),
            (1, rect(0.0, 10.0, 40.0, 20.0)),
            (0, rect(0.0, 30.0, 40.0, 20.0))
        ]
    );
    assert_eq!(
        fills_of(&later_frame),
        [
            (1, rect(0.0, 0.0, 100.0, 10.0)),
            (1, rect(0.0, 10.0, 40.0, 20.0)),
            (1, rect(0.0, 30.0, 40.0, 20.0))
        ]
    );
}

struct LeafOfUntrackedWidth {
    width: Reactive<u8>,
}

impl Leaf<Change> for LeafOfUntrackedWidth {
    fn measure(&self) -> Size {
        Size::new(f32::from(self.width.get_untracked_for_kit()), 10.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}
}

fn branch_of_an_untracked_width(values: &Values) -> View<Change> {
    let width = values.shade_inside;
    beside(
        values,
        column((leaf("untracked width", LeafOfUntrackedWidth { width }),)),
    )
}

#[test]
fn a_leaf_in_a_branch_the_frame_left_out_is_measured_again_by_the_check_for_missed_reads() {
    let mut app = started(branch_of_an_untracked_width, Scrolling::AppMomentum);
    type_at(&mut app, 10, "i");

    let message = crate::panic_message(|| {
        app.draw_frame(frame_at(20));
    });

    assert_eq!(
        message,
        "the derived value `untracked width` kept a result that differs from working it out again: a read went untracked"
    );
}

#[test]
fn a_frame_that_moves_a_branch_visits_it_and_draws_it_there() {
    let mut app = started(beside_a_branch, Scrolling::AppMomentum);

    type_at(&mut app, 10, "h");
    let (visits, frame) = visits_drawing(&mut app, 20, "branch leaf");

    assert_eq!(visits, [UPDATE, PLACING, DRAWING]);
    assert_eq!(fills_of(&frame)[1], (0, rect(0.0, 15.0, 40.0, 20.0)));
}

#[test]
fn a_frame_after_the_app_area_or_the_scale_changes_draws_a_branch_again() {
    let mut app = started(beside_a_branch, Scrolling::AppMomentum);

    let mut visits = Vec::new();
    let mut places = Vec::new();
    for (millis, size, scale) in [
        (10, Size::new(300.0, 100.0), 1.0),
        (30, Size::new(300.0, 100.0), 2.0),
    ] {
        app.handle_event(at(millis, HostEventKind::StateChanged(state(size, scale))));
        let (walks, frame) = visits_drawing(&mut app, millis + 5, "branch leaf");
        visits.push(walks);
        places.push(fills_of(&frame)[1].1);
        app.draw_frame(frame_at(millis + 10));
        app.draw_frame(frame_at(millis + 11));
    }

    assert_eq!(visits, [[UPDATE, PLACING, DRAWING]; 2]);
    assert_eq!(places, [rect(0.0, 10.0, 40.0, 20.0); 2]);
}

fn scrolled_branch(values: &Values) -> View<Change> {
    beside(
        values,
        scroll_view(
            ScrollViewOptions {
                scroller: ScrollerName("scrolled"),
                axis: ScrollAxis::Vertical,
                scroll_bar: ScrollBar::Shown,
                line_length: 10.0,
            },
            column((
                component("branch", *values, branch),
                column(()).style(sized(10.0, 500.0)),
            )),
        )
        .style(sized(100.0, 80.0)),
    )
}

fn places_of_shade(frame: &Frame, shade: u8) -> Vec<Rect> {
    let mut clipped = Vec::new();
    for item in crate::support::drawn(frame).items() {
        if let DisplayItem::Clip { items, .. } = item {
            clipped.extend(items.items().iter().filter_map(|item| match item {
                DisplayItem::FillRect { rect, colour } if colour.red == shade => Some(*rect),
                _ => None,
            }));
        }
    }
    clipped
}

#[test]
fn a_frame_that_scrolls_a_branch_visits_it_and_draws_it_where_the_scroll_put_it() {
    let mut app = started(scrolled_branch, Scrolling::AppMomentum);
    let before = visits_of(&mut app, 10, "branch leaf");

    app.handle_event(at(20, wheel_lines_at(1.0, 20.0, 50.0)));
    let (visits, frame) = visits_drawing(&mut app, 30, "branch leaf");

    assert_eq!(before, Vec::<&str>::new());
    assert_eq!(visits, [UPDATE, PLACING, DRAWING]);
    assert_eq!(places_of_shade(&frame, 0), [rect(0.0, 0.0, 40.0, 20.0)]);
}

fn branch_below_what_shows(values: Values) -> View<Change> {
    column((column(()).style(sized(10.0, 90.0)), branch(values))).style(sized(40.0, 300.0))
}

fn scrolled_branch_below_what_shows(values: &Values) -> View<Change> {
    beside(
        values,
        scroll_view(
            ScrollViewOptions {
                scroller: ScrollerName("scrolled"),
                axis: ScrollAxis::Vertical,
                scroll_bar: ScrollBar::Shown,
                line_length: 50.0,
            },
            component("branch", *values, branch_below_what_shows),
        )
        .style(sized(100.0, 80.0)),
    )
}

#[test]
fn a_view_scrolled_into_sight_in_a_branch_is_drawn_again_when_what_it_reads_changes() {
    let mut app = started(scrolled_branch_below_what_shows, Scrolling::AppMomentum);
    app.handle_event(at(10, wheel_lines_at(1.0, 20.0, 50.0)));
    for millis in 20..24 {
        app.draw_frame(frame_at(millis));
    }

    type_at(&mut app, 30, "i");
    let frame = app.draw_frame(frame_at(40));

    assert_eq!(places_of_shade(&frame, 1), [rect(0.0, 50.0, 40.0, 20.0)]);
}

fn moving_branch(values: Values) -> View<Change> {
    let place = animated("place", values.goal, 0.01);
    column((column(())
        .named("branch leaf")
        .style(sized(150.0, 20.0))
        .draw_from(place, |place, _, display_list| {
            fill_at_place(*place, display_list);
        }),))
}

fn beside_a_moving_branch(values: &Values) -> View<Change> {
    beside(values, component("moving branch", *values, moving_branch))
}

#[test]
fn a_branch_that_reads_the_frame_s_time_while_it_moves_is_visited_until_it_rests_and_then_no_more()
{
    let mut app = started(beside_a_moving_branch, Scrolling::AppMomentum);
    let before = visits_of(&mut app, 90, "branch leaf");

    type_at(&mut app, 100, "m");
    let mut moving = Vec::new();
    for millis in [150, 180, 200] {
        let (visits, frame) = visits_drawing(&mut app, millis, "branch leaf");
        let (_, mark) = drawn_fills(&frame)[1];
        moving.push((visits.contains(&DRAWING), mark.origin.x));
    }
    app.draw_frame(frame_at(210));
    let at_rest = visits_of(&mut app, 220, "branch leaf");

    assert_eq!(before, Vec::<&str>::new());
    assert_eq!(moving, [(true, 50.0), (true, 80.0), (true, 100.0)]);
    assert_eq!(at_rest, Vec::<&str>::new());
}

fn list_row(_: u64, _: Reactive<u64>, values: Values) -> View<Change> {
    column(()).draw_from(values.shade_inside, |shade, context, display_list| {
        fill_shade(*shade, context, display_list);
    })
}

fn list_branch(values: Values) -> View<Change> {
    list(
        "rows",
        values.rows,
        ListRows {
            key_of: |key| *key,
            props: values,
            set_up: list_row,
            on_press: None,
            on_menu: None,
        },
        ListLook {
            scroller: ScrollerName("rows"),
            room_above: 0.0,
            room_below: 0.0,
            sizes: ControlSizes::MOUSE,
        },
    )
    .glided_row(values.glided)
    .row_swipe(
        RowSwipe {
            label: "Glide",
            picture: Picture { steps: &[] },
            action: |_| Change::GlideRow,
        },
        true,
    )
    .style(sized(100.0, 80.0))
}

fn beside_a_list(values: &Values) -> View<Change> {
    beside(values, component("list branch", *values, list_branch))
}

#[test]
fn a_list_in_a_branch_is_left_out_at_rest_and_its_row_is_drawn_in_every_place_it_glides_through() {
    let mut app = started(beside_a_list, Scrolling::AppMomentum);
    let before = visits_of(&mut app, 90, "placed rows");

    type_at(&mut app, 100, "g");
    let tops = [100, 190, 280].map(|millis| {
        places_of_shade(&app.draw_frame(frame_at(millis)), 0)
            .first()
            .map(|place| place.origin.y)
    });
    app.draw_frame(frame_at(290));
    app.draw_frame(frame_at(291));
    let after = visits_of(&mut app, 300, "placed rows");

    assert_eq!(before, Vec::<&str>::new());
    assert_eq!(tops, [Some(68.0), Some(17.0), Some(10.0)]);
    assert_eq!(after, Vec::<&str>::new());
}

fn row_left(app: &mut KitApp<Model, Values, Change>, millis: u64) -> Option<f32> {
    places_of_shade(&app.draw_frame(frame_at(millis)), 0)
        .first()
        .map(|place| place.origin.x)
}

#[test]
fn a_swiped_row_in_a_branch_is_drawn_where_the_finger_moves_it_and_back_in_its_place() {
    let mut app = started(beside_a_list, Scrolling::AppMomentum);
    let finger = |app: &mut KitApp<Model, Values, Change>, millis, phase, x| {
        app.handle_event(at(
            millis,
            HostEventKind::Pointer(finger_event_of(1, phase, x, 20.0)),
        ));
    };

    let before = row_left(&mut app, 90);
    finger(&mut app, 100, PointerPhase::Down, 20.0);
    finger(&mut app, 110, PointerPhase::Move, 52.0);
    let swiped = row_left(&mut app, 120);
    finger(&mut app, 130, PointerPhase::Up, 52.0);
    row_left(&mut app, 140);
    row_left(&mut app, 5000);
    let sprung_back = row_left(&mut app, 5010);
    app.draw_frame(frame_at(5020));
    let after = visits_of(&mut app, 5030, "placed rows");

    assert_eq!(
        (before, swiped, sprung_back),
        (Some(8.0), Some(28.0), Some(8.0))
    );
    assert_eq!(after, Vec::<&str>::new());
}

fn host_scrolled_branch(values: Values) -> View<Change> {
    scroll_view(
        ScrollViewOptions {
            scroller: ScrollerName("scrolled"),
            axis: ScrollAxis::Vertical,
            scroll_bar: ScrollBar::Shown,
            line_length: 10.0,
        },
        column(())
            .named("branch leaf")
            .style(sized(40.0, 200.0))
            .draw_from(values.shade_inside, |shade, context, display_list| {
                fill_shade(*shade, context, display_list);
            }),
    )
    .style(sized(100.0, 80.0))
}

fn beside_a_host_scrolled_branch(values: &Values) -> View<Change> {
    beside(
        values,
        component("scrolled branch", *values, host_scrolled_branch),
    )
}

fn scroller_moved(
    app: &mut KitApp<Model, Values, Change>,
    millis: u64,
    scroller_offset: f64,
    motion: ScrollerMotion,
) -> Option<f32> {
    app.handle_event(at(
        millis,
        HostEventKind::ScrollerMoved {
            scroller: ScrollerName("scrolled"),
            scroller_offset,
            motion,
        },
    ));
    let frame = app.draw_frame(frame_at(millis + 1));
    app.drain_requests(&mut Vec::new());
    places_of_shade(&frame, 0)
        .first()
        .map(|place| place.origin.y)
}

#[test]
fn a_branch_whose_host_scroller_settles_past_its_end_is_visited_and_put_back_within_it() {
    let mut app = started(beside_a_host_scrolled_branch, Scrolling::HostScroller);
    app.drain_requests(&mut Vec::new());

    let dragged = scroller_moved(&mut app, 10, 150.0, ScrollerMotion::Dragging);
    let settled = scroller_moved(&mut app, 20, 150.0, ScrollerMotion::Settled);
    app.draw_frame(frame_at(30));
    app.draw_frame(frame_at(31));
    let after = visits_of(&mut app, 40, "branch leaf");

    assert_eq!((dragged, settled), (Some(-140.0), Some(-110.0)));
    assert_eq!(after, Vec::<&str>::new());
}

#[test]
fn a_branch_at_rest_is_laid_out_again_for_a_host_that_starts_to_scroll_itself() {
    let mut app = started(beside_a_host_scrolled_branch, Scrolling::AppMomentum);
    let scrollers_set = |app: &mut KitApp<Model, Values, Change>| {
        let mut requests = Vec::new();
        app.drain_requests(&mut requests);
        (requests.iter())
            .filter(|request| matches!(request, HostRequest::SetScroller(_)))
            .count()
    };
    let before = scrollers_set(&mut app);

    let mut host_state = state(Size::new(200.0, 100.0), 1.0);
    host_state.abilities.scrolling = Scrolling::HostScroller;
    app.handle_event(at(10, HostEventKind::StateChanged(host_state)));
    app.draw_frame(frame_at(20));

    assert_eq!((before, scrollers_set(&mut app)), (0, 1));
}

fn row_with_a_mark_on_hover(_: u64, _: Reactive<u64>, values: Values) -> View<Change> {
    column((column(())
        .style(sized(10.0, 10.0))
        .draw_from(values.shade_inside, |shade, context, display_list| {
            fill_shade(*shade, context, display_list);
        })
        .shown_while_row_hovered(),))
    .style(sized(100.0, 20.0))
}

fn beside_plain_rows(values: &Values) -> View<Change> {
    beside(values, component("plain rows", *values, plain_rows))
}

fn plain_rows(values: Values) -> View<Change> {
    list(
        "rows",
        Reactive::new("two rows", vec![1, 2]),
        ListRows {
            key_of: |key| *key,
            props: values,
            set_up: row_with_a_mark_on_hover,
            on_press: None,
            on_menu: None,
        },
        ListLook {
            scroller: ScrollerName("rows"),
            room_above: 0.0,
            room_below: 0.0,
            sizes: ControlSizes::MOUSE,
        },
    )
    .describe(Role::List, "Rows")
    .style(sized(100.0, 80.0))
}

#[test]
fn a_mark_shown_while_its_row_is_hovered_shows_in_the_row_the_pointer_is_over_and_goes_as_it_leaves()
 {
    let mut app = started(beside_plain_rows, Scrolling::AppMomentum);

    type_at(&mut app, 5, "o");

    let marks = [75.0, 30.0, 75.0, 95.0].map(|down| {
        app.handle_event(at(
            10,
            HostEventKind::Pointer(mouse(PointerPhase::Move, 50.0, down)),
        ));
        (places_of_shade(&app.draw_frame(frame_at(20)), 0).iter())
            .map(|place| place.origin.y)
            .collect::<Vec<f32>>()
    });

    assert_eq!(marks, [vec![68.0], vec![10.0], vec![68.0], vec![]]);
}

fn rings_among(display_list: &DisplayList) -> usize {
    (display_list.items().iter())
        .map(|item| match item {
            DisplayItem::StrokePath { .. } => 1,
            DisplayItem::Group(group) => rings_among(&group.items),
            DisplayItem::Clip { items, .. } => rings_among(items),
            _ => 0,
        })
        .sum()
}

#[test]
fn the_ring_is_drawn_on_the_undescribed_row_the_keys_are_on() {
    let mut app = started(beside_plain_rows, Scrolling::AppMomentum);
    let before = rings_among(&app.draw_frame(frame_at(10)).display_list);

    key(&mut app, 20, NamedKey::Tab);
    key(&mut app, 30, NamedKey::ArrowDown);
    let after = rings_among(&app.draw_frame(frame_at(40)).display_list);

    assert_eq!((before, after), (0, 1));
}

fn menu_view(values: Values) -> View<Change> {
    let shown = derived("menu shown", move || {
        let _open = reactive_values::Readable::get(&values.menu_open);
        MenuShown {
            content: MenuContent {
                id: ControlId::new("menu", 0),
                label: "Menu".to_owned(),
                items: vec![MenuItem::item(1, "Keep")],
            },
            from: MenuFrom::Point(Point::new(20.0, 20.0)),
            by_key: false,
        }
    });
    menu(
        shown,
        MenuEvents {
            chosen: |_| Change::CloseMenu,
            closed: || Change::CloseMenu,
        },
    )
}

fn branch_with_a_menu(values: Values) -> View<Change> {
    column((column(()).named("branch leaf").style(sized(40.0, 20.0)),)).overlay(
        values.menu_open,
        "menu",
        values,
        menu_view,
    )
}

fn beside_a_branch_with_a_menu(values: &Values) -> View<Change> {
    beside(
        values,
        component("menu branch", *values, branch_with_a_menu),
    )
}

fn overlays_of(frame: &Frame) -> usize {
    match &frame.display_list.items()[0] {
        DisplayItem::Group(root) => root.items.items().len() - 2,
        _ => 0,
    }
}

#[test]
fn a_branch_whose_overlay_is_going_is_visited_until_it_is_gone() {
    let mut app = started(beside_a_branch_with_a_menu, Scrolling::AppMomentum);

    type_at(&mut app, 100, "p");
    let open = overlays_of(&app.draw_frame(frame_at(110)));
    app.draw_frame(frame_at(1000));
    app.handle_event(at(1010, HostEventKind::Wake));
    let going = overlays_of(&app.draw_frame(frame_at(1011)));
    app.draw_frame(frame_at(3000));
    let gone = overlays_of(&app.draw_frame(frame_at(3010)));
    app.draw_frame(frame_at(3020));
    let after = visits_of(&mut app, 3030, "branch leaf");

    assert_eq!((open, going, gone), (1, 1, 0));
    assert_eq!(after, Vec::<&str>::new());
}
