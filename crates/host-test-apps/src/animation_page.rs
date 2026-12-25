use drawing::{DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect, Size, Vector, pixels_from_f64};
use interface_kit::{
    Alignment, Animated, DragAxis, DragRelease, DrawContext, Ease, Easing, Goal, GroupNumbers,
    Length, Motion, Placing, Style, TextLook, Theme, View, animated, animation, button, column,
    shown_when, text,
};
use reactive_values::Reactive;

use crate::controls_app::ControlsAction;

/// A kind of move the animation page's buttons move its box by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveKind {
    /// An eased move of [`EASED_MOVE_MILLIS`], slow at both ends.
    Eased,
    /// The theme's spring.
    Spring,
    /// The theme's coast.
    Coast,
}

/// What the animation page does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnimationAction {
    /// The box moves to its other end by a kind of move.
    MoveBox(MoveKind),
    /// A drag let the box go: it springs to whichever end is nearer where a coast would take it.
    BoxReleased(DragRelease),
    /// A drag let the coasting box go: it coasts on at the drag's speed.
    CoastingBoxReleased(DragRelease),
    /// The meter's level goes to its other end.
    MoveLevel,
    /// The panel shows or hides its second line.
    Grow,
}

/// How long the eased move of the animation page takes, in milliseconds.
pub const EASED_MOVE_MILLIS: u16 = 300;

/// How far the animation page's box moves between its two ends.
pub const BOX_TRAVEL: f64 = 200.0;

const LEVEL_MILLIS: u16 = 200;

const BOX_RESTS_WITHIN: f64 = 0.1;
const LEVEL_RESTS_WITHIN: f64 = 0.001;
const METER_WIDTH: f32 = 200.0;

/// The goals of the animation page's values, kept in the app's model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimationGoals {
    box_goal: Goal,
    coasting_box_goal: Goal,
    level_goal: Goal,
    grown: bool,
}

impl AnimationGoals {
    /// The goals at first: every value at rest at its start.
    pub const START: Self = Self {
        box_goal: at_rest(0.0),
        coasting_box_goal: at_rest(0.0),
        level_goal: Goal {
            place: 0.25,
            motion: level_motion(),
        },
        grown: false,
    };

    /// The goals after `action`.
    #[must_use]
    pub fn apply(mut self, action: AnimationAction) -> Self {
        match action {
            AnimationAction::MoveBox(kind) => {
                self.box_goal = Goal {
                    place: other_end(self.box_goal.place),
                    motion: kind_motion(kind),
                };
            }
            AnimationAction::BoxReleased(release) => {
                let coasted = Theme::LIGHT
                    .coast
                    .resting_place(release.place, release.speed);
                self.box_goal = Goal {
                    place: if coasted < BOX_TRAVEL / 2.0 {
                        0.0
                    } else {
                        BOX_TRAVEL
                    },
                    motion: Motion::Spring(Theme::LIGHT.panel_spring),
                };
            }
            AnimationAction::CoastingBoxReleased(release) => {
                let coast = Theme::LIGHT.coast;
                self.coasting_box_goal = Goal {
                    place: coast.resting_place(release.place, release.speed),
                    motion: Motion::Coast(coast),
                };
            }
            AnimationAction::MoveLevel => {
                self.level_goal.place = if self.level_goal.place < 0.5 {
                    0.75
                } else {
                    0.25
                };
            }
            AnimationAction::Grow => self.grown = !self.grown,
        }
        self
    }
}

const fn at_rest(place: f64) -> Goal {
    Goal {
        place,
        motion: Motion::Coast(Theme::LIGHT.coast),
    }
}

const fn level_motion() -> Motion {
    Motion::Eased(Ease {
        millis: LEVEL_MILLIS,
        easing: Easing::Linear,
    })
}

fn other_end(place: f64) -> f64 {
    if place < BOX_TRAVEL / 2.0 {
        BOX_TRAVEL
    } else {
        0.0
    }
}

const fn kind_motion(kind: MoveKind) -> Motion {
    match kind {
        MoveKind::Eased => Motion::Eased(Ease {
            millis: EASED_MOVE_MILLIS,
            easing: Easing::CubicInOut,
        }),
        MoveKind::Spring => Motion::Spring(Theme::LIGHT.panel_spring),
        MoveKind::Coast => Motion::Coast(Theme::LIGHT.coast),
    }
}

/// The animation page's values: one reactive value for each goal.
#[derive(Clone, Copy, Debug)]
pub struct AnimationValues {
    box_goal: Reactive<Goal>,
    coasting_box_goal: Reactive<Goal>,
    level_goal: Reactive<Goal>,
    grown: Reactive<bool>,
}

impl AnimationValues {
    /// The values of `goals`, made in the current scope.
    #[must_use]
    pub fn new(goals: &AnimationGoals) -> Self {
        Self {
            box_goal: Reactive::new("box goal", goals.box_goal),
            coasting_box_goal: Reactive::new("coasting box goal", goals.coasting_box_goal),
            level_goal: Reactive::new("level goal", goals.level_goal),
            grown: Reactive::new("panel grown", goals.grown),
        }
    }

    /// Writes `goals` into the values.
    pub fn stamp(self, goals: &AnimationGoals) {
        self.box_goal.set(goals.box_goal);
        self.coasting_box_goal.set(goals.coasting_box_goal);
        self.level_goal.set(goals.level_goal);
        self.grown.set(goals.grown);
    }
}

const BUTTON_STYLE: Style = Style {
    width: Length::Fixed(64.0),
    height: Length::Fixed(28.0),
    align_children: Alignment::Centre,
    justify_children: Alignment::Centre,
    ..Style::ROW
};

const BOX_STYLE: Style = Style {
    width: Length::Fixed(60.0),
    height: Length::Fixed(40.0),
    ..Style::COLUMN
};

/// `style`, with the view placed at `x` and `y` in its parent.
pub const fn placed_at(x: f32, y: f32, style: Style) -> Style {
    Style {
        placing: Placing::At(Point::new(x, y)),
        ..style
    }
}

fn fill_with_row_fill(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: Theme::LIGHT.row_fill,
    });
}

/// The group numbers that move a view `place` pixels across, as a drag along its row does.
pub fn offset_across(place: f64) -> GroupNumbers {
    GroupNumbers {
        offset: Vector::new(pixels_from_f64(place), 0.0),
        ..GroupNumbers::NONE
    }
}

fn draw_meter(level: f64, context: &DrawContext, display_list: &mut DisplayList) {
    let size = context.size();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), size),
        colour: Theme::LIGHT.segment_track,
    });
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(
            Point::new(0.0, 0.0),
            Size::new(pixels_from_f64(level) * size.width, size.height),
        ),
        colour: Theme::LIGHT.ink,
    });
}

fn move_button(
    label: &'static str,
    name: &'static str,
    action: AnimationAction,
    x: f32,
) -> View<ControlsAction> {
    button(label)
        .named(name)
        .style(placed_at(x, 20.0, BUTTON_STYLE))
        .on_press(ControlsAction::Animation(action))
}

fn moving_box(name: &'static str) -> View<ControlsAction> {
    column(())
        .named(name)
        .style(BOX_STYLE)
        .draw(fill_with_row_fill)
}

fn grown_line(_: ()) -> View<ControlsAction> {
    text(TextLook::WORDS, "Grown").named("grown words")
}

fn growing_panel(grown: Reactive<bool>) -> View<ControlsAction> {
    column((
        column((
            text(TextLook::WORDS, "Panel").named("panel words"),
            shown_when(grown, "grown line", (), grown_line),
        ))
        .named("panel")
        .style(Style {
            width: Length::Fixed(200.0),
            padding: Insets::new(4.0, 4.0, 4.0, 4.0),
            gap: 4.0,
            ..Style::COLUMN
        })
        .draw(fill_with_row_fill),
        moving_box("glider")
            .style(Style {
                height: Length::Fixed(20.0),
                ..BOX_STYLE
            })
            .glides(Motion::Spring(Theme::LIGHT.panel_spring)),
    ))
    .named("panel and glider")
    .style(placed_at(
        20.0,
        220.0,
        Style {
            gap: 8.0,
            ..Style::COLUMN
        },
    ))
}

fn meter(level: Animated) -> View<ControlsAction> {
    column(())
        .named("meter")
        .style(placed_at(
            20.0,
            190.0,
            Style {
                width: Length::Fixed(METER_WIDTH),
                height: Length::Fixed(12.0),
                ..Style::COLUMN
            },
        ))
        .draw_from(level, |level, context, display_list| {
            draw_meter(*level, context, display_list);
        })
}

/// The animation page: buttons that move a box by each kind of move, the box and a coasting box that a drag moves, a
/// meter whose level an animated value drives, and a panel that grows over a box that glides.
pub fn animation_page(values: AnimationValues) -> View<ControlsAction> {
    let box_place = animated("box place", values.box_goal, BOX_RESTS_WITHIN);
    let coasting_place = animated(
        "coasting box place",
        values.coasting_box_goal,
        BOX_RESTS_WITHIN,
    );
    let level = animated("meter level", values.level_goal, LEVEL_RESTS_WITHIN);
    column(vec![
        move_button(
            "Ease",
            "ease button",
            AnimationAction::MoveBox(MoveKind::Eased),
            20.0,
        ),
        move_button(
            "Spring",
            "spring button",
            AnimationAction::MoveBox(MoveKind::Spring),
            92.0,
        ),
        move_button(
            "Coast",
            "coast button",
            AnimationAction::MoveBox(MoveKind::Coast),
            164.0,
        ),
        move_button("Level", "level button", AnimationAction::MoveLevel, 236.0),
        move_button("Grow", "grow button", AnimationAction::Grow, 308.0),
        animation(box_place, |place| offset_across(*place), moving_box("box"))
            .named("box animation")
            .style(placed_at(20.0, 70.0, Style::COLUMN))
            .drag(box_place, DragAxis::X, |release| {
                ControlsAction::Animation(AnimationAction::BoxReleased(release))
            }),
        animation(
            coasting_place,
            |place| offset_across(*place),
            moving_box("coasting box"),
        )
        .named("coasting box animation")
        .style(placed_at(20.0, 130.0, Style::COLUMN))
        .drag(coasting_place, DragAxis::X, |release| {
            ControlsAction::Animation(AnimationAction::CoastingBoxReleased(release))
        }),
        meter(level),
        growing_panel(values.grown),
    ])
    .named("animation page")
}
