use drawing::{Colour, DisplayItem, DisplayList, Layer};
use geometry::{Point, Rect, Turn, pixels_from_f64};
use host_contract::{HostEvent, HostEventKind, HostState, PointerPhase};
use host_test::TestHost;
use interface_kit::{
    Ease, Easing, Goal, GroupNumbers, KitApp, KitParts, LayersOff, Length, Motion, Placing, Style,
    View, animated, animation, column,
};
use reactive_values::Reactive;

use crate::timing_host::send_finger;

/// How many frames of the test host the shape turns through in one round, a little under the time the round takes, so
/// that it moves in each.
pub const FRAMES_OF_A_ROUND: u16 = 100;

const ROUND_MILLIS: u16 = 1_700;
const SHAPE_SIDE: f32 = 40.0;
const SHAPE_CORNER: Point = Point::new(176.0, 400.0);
const RESTS_WITHIN: f64 = 0.001;
const SHAPE_COLOUR: Colour = Colour::opaque(60, 60, 60);
const KEY_APART_FROM_THE_NOTEBOOK_S_LAYERS: u64 = u64::MAX;

/// The app of the turning shape, on a test host of its own.
pub type TurningShapeHost = TestHost<KitApp<Rounds, Reactive<Goal>, TurnOnceMore>>;

/// How many rounds the shape was asked to turn.
#[derive(Clone, Copy, Debug)]
pub struct Rounds(u16);

/// The shape turns one round more.
#[derive(Clone, Copy, Debug)]
pub struct TurnOnceMore;

fn goal_of(rounds: Rounds) -> Goal {
    Goal {
        place: f64::from(rounds.0),
        motion: Motion::Eased(Ease {
            millis: ROUND_MILLIS,
            easing: Easing::Linear,
        }),
    }
}

fn turned_by(rounds: f64) -> GroupNumbers {
    let middle = Point::new(SHAPE_SIDE / 2.0, SHAPE_SIDE / 2.0);
    GroupNumbers {
        turn: Turn::new(middle, pixels_from_f64(rounds * 360.0)),
        ..GroupNumbers::NONE
    }
}

fn root(goal: &Reactive<Goal>) -> View<TurnOnceMore> {
    let shape = column(())
        .named("shape")
        .style(Style {
            width: Length::Fixed(SHAPE_SIDE),
            height: Length::Fixed(SHAPE_SIDE / 4.0),
            ..Style::COLUMN
        })
        .draw(|context, display_list| {
            display_list.push(DisplayItem::FillRect {
                rect: Rect::new(Point::new(0.0, 0.0), context.size()),
                colour: SHAPE_COLOUR,
            });
        });
    column((animation(
        animated("shape's rounds", *goal, RESTS_WITHIN),
        |rounds| turned_by(*rounds),
        shape,
    )
    .style(Style {
        width: Length::Fixed(SHAPE_SIDE),
        height: Length::Fixed(SHAPE_SIDE),
        placing: Placing::At(SHAPE_CORNER),
        ..Style::COLUMN
    }),))
}

fn turn_at_a_press(event: &HostEvent) -> Option<TurnOnceMore> {
    match &event.kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            Some(TurnOnceMore)
        }
        _ => None,
    }
}

/// An app of the kit's animation view turning a small shape, which declares its layer as the kit makes it do.
pub fn turning_shape_app(state: HostState, layers_off: LayersOff) -> TurningShapeHost {
    let app = KitApp::new(KitParts {
        model: Rounds(0),
        make_values: |rounds| Reactive::new("shape's goal", goal_of(*rounds)),
        stamp_values: |rounds, goal| goal.set(goal_of(*rounds)),
        root,
        apply: |rounds, TurnOnceMore| Rounds(rounds.0 + 1),
        other_events: |_, event| turn_at_a_press(event),
        keeps_last_frame: |_| false,
    })
    .with_layers_off(layers_off);
    TestHost::new(app, state)
}

/// Asks the shape to turn one round more.
pub fn turn_once_more(host: &mut TurningShapeHost) {
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        send_finger(host, phase, Point::new(1.0, 1.0));
    }
}

/// The frame `still` with what `turning` draws inside its root in front of all that `still`'s root draws, as if the shape
/// were the last view of the app's own tree.
pub fn drawn_over(still: &DisplayList, turning: &DisplayList) -> Result<DisplayList, String> {
    let ([DisplayItem::Group(still_root)], [DisplayItem::Group(turning_root)]) =
        (still.items(), turning.items())
    else {
        return Err("a frame is not one group, its root".to_owned());
    };
    let mut root = still_root.clone();
    for item in turning_root.items.items() {
        root.items.push(apart_from_the_notebook_s(item.clone()));
    }
    let mut frame = DisplayList::new();
    frame.push(DisplayItem::Group(root));
    Ok(frame)
}

fn apart_from_the_notebook_s(item: DisplayItem) -> DisplayItem {
    match item {
        DisplayItem::Group(mut group) => {
            group.layer = group.layer.map(|layer| Layer {
                key: KEY_APART_FROM_THE_NOTEBOOK_S_LAYERS,
                ..layer
            });
            DisplayItem::Group(group)
        }
        other => other,
    }
}
