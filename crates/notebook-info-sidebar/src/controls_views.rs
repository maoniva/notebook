use geometry::{Point, Rect, Size};
use host_contract::HitKind;
use interface_kit::{
    Animated, ControlState, ControlStates, Ease, Easing, FloatingControlDrawing, Goal,
    GroupNumbers, Motion, Role, Theme, View, animated, animation, column, draw_glass,
    presses_button, shown_when,
};
use reactive_values::{Derived, Reactive, Readable, derived};
use text_layout::TextColours;

use crate::controls::{InfoSidebarControl, label_layout};
use crate::headers::InfoSidebarLook;
use crate::theme::{
    PRESSED_SWITCH_LABEL_FADE_IN_MILLIS, PRESSED_SWITCH_LABEL_FADE_OUT_MILLIS,
    PRESSED_SWITCH_LABEL_SIDE_PADDING, PRESSED_SWITCH_LABEL_VERTICAL_PADDING,
};
use crate::views::{WHOLE_AREA, placed_at};

const LABEL_RESTS_WITHIN: f64 = 1e-3;

struct ControlProps<A> {
    look: Reactive<InfoSidebarLook>,
    control: InfoSidebarControl,
    pressed: fn(InfoSidebarControl) -> A,
}

impl<A> Clone for ControlProps<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for ControlProps<A> {}

/// The info sidebar controls over the sidebar's foot, with the paper the headers fade into under them and, above them,
/// the label of the switch pressed last.
pub fn info_sidebar_controls<A: Clone + 'static>(
    look: Reactive<InfoSidebarLook>,
    pressed: fn(InfoSidebarControl) -> A,
) -> View<A> {
    let button = |control| {
        let shows = derived("info sidebar control shows", move || {
            look.with(|look| {
                look.controls
                    .is_some_and(|controls| controls.shows(control))
            })
        });
        shown_when(
            shows,
            "info sidebar control shown",
            ControlProps {
                look,
                control,
                pressed,
            },
            control_button,
        )
        .style(WHOLE_AREA)
    };
    let mut views = vec![controls_fade(look)];
    views.extend(InfoSidebarControl::FROM_THE_LEADING_SIDE.map(button));
    views.push(pressed_switch_label(look));
    column(views)
        .named("info sidebar controls")
        .style(WHOLE_AREA)
}

fn controls_fade<A: 'static>(look: Reactive<InfoSidebarLook>) -> View<A> {
    let fade = derived("info sidebar controls fade", move || {
        look.with(|look| Some(look.controls?.fade(look.content, &look.theme)))
    });
    column(())
        .named("info sidebar controls fade")
        .style_from(fade, |fade| {
            placed_at(fade.map_or(NOWHERE, |fade| fade.place))
        })
        .draw_from(fade, |fade, _, display_list| {
            if let Some(fade) = fade {
                fade.draw(display_list);
            }
        })
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ControlShown {
    control: InfoSidebarControl,
    on: bool,
    theme: Theme,
}

fn control_button<A: Clone + 'static>(props: ControlProps<A>) -> View<A> {
    let ControlProps {
        look,
        control,
        pressed,
    } = props;
    let place = derived("info sidebar control place", move || {
        look.with(|look| {
            (look.controls).map_or(NOWHERE, |controls| {
                controls.place_of(control, look.content, &look.theme)
            })
        })
    });
    let shown = derived("info sidebar control look", move || {
        look.with(|look| {
            look.controls.map(|controls| ControlShown {
                control,
                on: controls.is_on(control),
                theme: look.theme,
            })
        })
    });
    column(())
        .named(control.name())
        .style_from(place, |place| placed_at(*place))
        .draw_from(shown, |shown, context, display_list| {
            if let Some(shown) = shown {
                FloatingControlDrawing {
                    picture: shown.control.picture(),
                    on: shown.on,
                    held: context.held(),
                }
                .draw(&shown.theme, display_list);
            }
        })
        .hit_kind(HitKind::Control)
        .on_release(pressed(control))
        .on_keys(presses_button, pressed(control))
        .describe(Role::Button, control.label())
        .described_where_shown()
        .describe_states_from(shown, |shown| {
            ControlStates::NONE.with_if(ControlState::On, shown.is_some_and(|shown| shown.on))
        })
}

#[derive(Clone, Copy)]
struct LabelProps {
    look: Reactive<InfoSidebarLook>,
    come: Animated,
}

fn pressed_switch_label<A: 'static>(look: Reactive<InfoSidebarLook>) -> View<A> {
    let shown = derived("info sidebar label shown", move || {
        look.with(|look| {
            (look.controls.and_then(|controls| controls.label)).is_some_and(|label| label.shown)
        })
    });
    let come = animated(
        "info sidebar label come",
        derived("info sidebar label goal", move || label_goal(shown.get())),
        LABEL_RESTS_WITHIN,
    );
    let drawn: Derived<bool> = derived("info sidebar label drawn", move || {
        shown.get() || come.is_running()
    });
    shown_when(
        drawn,
        "info sidebar label",
        LabelProps { look, come },
        label_words,
    )
    .style(WHOLE_AREA)
}

const fn label_goal(shown: bool) -> Goal {
    let (place, millis) = if shown {
        (1.0, PRESSED_SWITCH_LABEL_FADE_IN_MILLIS)
    } else {
        (0.0, PRESSED_SWITCH_LABEL_FADE_OUT_MILLIS)
    };
    Goal {
        place,
        motion: Motion::Paced(Ease {
            millis,
            easing: Easing::Linear,
        }),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct LabelShown {
    words: &'static str,
    place: Rect,
    theme: Theme,
}

fn label_words<A: 'static>(props: LabelProps) -> View<A> {
    let look = props.look;
    let shown = derived("info sidebar label look", move || {
        look.with(|look| {
            let controls = look.controls?;
            Some(LabelShown {
                words: controls.label?.words,
                place: controls.label_place(look.content, &look.theme),
                theme: look.theme,
            })
        })
    });
    let words = derived("info sidebar label words", move || {
        shown.with(|shown| shown.map_or("", |shown| shown.words).to_owned())
    });
    animation(
        props.come,
        |come| GroupNumbers {
            opacity: geometry::opacity_nearest(come * 255.0),
            ..GroupNumbers::NONE
        },
        column(())
            .named("info sidebar label words")
            .style_from(shown, |shown| {
                placed_at(shown.map_or(NOWHERE, |shown| shown.place))
            })
            .draw_from(shown, |shown, _, display_list| {
                let Some(shown) = shown else {
                    return;
                };
                let theme = &shown.theme;
                draw_glass(
                    theme,
                    Rect::new(Point::new(0.0, 0.0), shown.place.size),
                    display_list,
                );
                label_layout(shown.words, theme).draw(
                    Point::new(
                        PRESSED_SWITCH_LABEL_SIDE_PADDING,
                        PRESSED_SWITCH_LABEL_VERTICAL_PADDING,
                    ),
                    TextColours {
                        ink: theme.ink,
                        highlight: theme.label_highlight,
                    },
                    display_list,
                );
            })
            .describe(Role::Text, words)
            .described_where_shown(),
    )
    .style(WHOLE_AREA)
}

const NOWHERE: Rect = Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0));
