use drawing::{Colour, DisplayItem, DisplayList, Layer};
use geometry::{Point, Rect, Turn, pixels_from_f64};
use host_contract::{Frame, HostEvent, HostEventKind, PointerPhase};
use host_test::{TestHost, ios_state};
use interface_kit::{
    Ease, Easing, Goal, GroupNumbers, KitApp, KitParts, LayersOff, Length, Motion, Placing, Style,
    View, animated, animation, column,
};
use reactive_values::Reactive;

use crate::timing_host::{FRAME_INTERVAL, send_finger};

/// How many frames of the test host the shape turns through in one turn, a little under the time the turn takes, so
/// that it moves in each.
pub const FRAMES_OF_A_TURN: u16 = 100;

const TURN_MILLIS: u16 = 1_700;
const SHAPE_SIDE: f32 = 40.0;
const SHAPE_CORNER: Point = Point::new(176.0, 400.0);
const RESTS_WITHIN: f64 = 0.001;
const SHAPE_COLOUR: Colour = Colour::opaque(60, 60, 60);
const KEY_APART_FROM_THE_NOTEBOOK_S_LAYERS: u64 = u64::MAX;

type TurningShapeHost = TestHost<KitApp<Turns, Reactive<Goal>, TurnOnceMore>>;

#[derive(Clone, Copy, Debug)]
struct Turns(u16);

#[derive(Clone, Copy, Debug)]
struct TurnOnceMore;

fn goal_of(turns: Turns) -> Goal {
    Goal {
        place: f64::from(turns.0),
        motion: Motion::Eased(Ease {
            millis: TURN_MILLIS,
            easing: Easing::Linear,
        }),
    }
}

fn turned_by(turns: f64) -> GroupNumbers {
    let middle = Point::new(SHAPE_SIDE / 2.0, SHAPE_SIDE / 2.0);
    GroupNumbers {
        turn: Turn::new(middle, pixels_from_f64(turns * 360.0)),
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
        animated("shape's turns", *goal, RESTS_WITHIN),
        |turns| turned_by(*turns),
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

/// The spinner of the scenarios of frame layers, since no page of the app shows one.
///
/// It is a small shape an app of the kit's animation view turns over a frame that stands still, so it declares its layer
/// as the kit makes the view do.
pub struct TurningShape {
    host: TurningShapeHost,
    frames_left_of_the_turn: u16,
}

impl std::fmt::Debug for TurningShape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TurningShape")
            .field("frames_left_of_the_turn", &self.frames_left_of_the_turn)
            .finish_non_exhaustive()
    }
}

impl TurningShape {
    /// The shape on an iPhone's screen as large and as fine as `still`'s, with the kinds of `layers_off` off.
    #[must_use]
    pub fn on_a_screen_like(still: &Frame, layers_off: LayersOff) -> Self {
        let mut state = ios_state(still.size);
        state.area.scale = still.scale;
        let app = KitApp::new(KitParts {
            model: Turns(0),
            make_values: |turns| Reactive::new("shape's goal", goal_of(*turns)),
            stamp_values: |turns, goal| goal.set(goal_of(*turns)),
            root,
            apply: |turns, TurnOnceMore| Turns(turns.0 + 1),
            other_events: |_, event| turn_at_a_press(event),
            keeps_last_frame: |_| false,
        })
        .with_layers_off(layers_off);
        Self {
            host: TestHost::new(app, state),
            frames_left_of_the_turn: 0,
        }
    }

    /// The next frame: `still` with the shape, turned a little further, in front of all that its root draws, as if it
    /// were the last view of the app's own tree.
    ///
    /// # Errors
    ///
    /// Returns why when the shape stopped turning, or `still` is not one group, its root.
    pub fn turned_over(&mut self, still: &Frame) -> Result<Frame, String> {
        if self.frames_left_of_the_turn == 0 {
            self.turn_once_more();
        }
        self.frames_left_of_the_turn -= 1;
        self.host.advance_time(FRAME_INTERVAL);
        let turned = self.host.refresh().ok_or("the shape stopped turning")?;
        Ok(Frame {
            display_list: drawn_over(&still.display_list, &turned.display_list)?,
            ..still.clone()
        })
    }

    fn turn_once_more(&mut self) {
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            send_finger(&mut self.host, phase, Point::new(1.0, 1.0));
        }
        self.frames_left_of_the_turn = FRAMES_OF_A_TURN;
    }
}

fn drawn_over(still: &DisplayList, turning: &DisplayList) -> Result<DisplayList, String> {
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
