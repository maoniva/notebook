use geometry::{Point, Rect, Size};
use host_contract::HitKind;
use interface_kit::{
    Animated, ControlState, ControlStates, Ease, Easing, FloatingControlDrawing, Goal,
    GroupNumbers, Motion, Role, Theme, View, animated, animation, column, draw_glass,
    presses_button, shown_when,
};
use reactive_values::{Derived, Reactive, Readable, derived};
use text_layout::TextColours;

use crate::controls::{InfoSidebarControl, InfoSidebarControls, label_layout};
use crate::headers::InfoSidebarLook;
use crate::theme::{
    PRESSED_SWITCH_LABEL_FADE_IN_MILLIS, PRESSED_SWITCH_LABEL_FADE_OUT_MILLIS,
    PRESSED_SWITCH_LABEL_SIDE_PADDING, PRESSED_SWITCH_LABEL_VERTICAL_PADDING,
};
use crate::views::{WHOLE_AREA, placed_at};

const LABEL_RESTS_WITHIN: f64 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
struct ControlsLook {
    controls: InfoSidebarControls,
    content: Rect,
    theme: Theme,
}

struct ControlsProps<A> {
    look: Derived<Option<ControlsLook>>,
    pressed: fn(InfoSidebarControl) -> A,
}

impl<A> Clone for ControlsProps<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for ControlsProps<A> {}

struct ControlProps<A> {
    look: Derived<Option<ControlsLook>>,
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
    let look = derived("info sidebar controls look", move || {
        look.with(|look| {
            Some(ControlsLook {
                controls: look.controls?,
                content: look.content,
                theme: look.theme,
            })
        })
    });
    shown_when(
        derived("info sidebar controls show", move || {
            look.with(Option::is_some)
        }),
        "info sidebar controls",
        ControlsProps { look, pressed },
        controls_over_the_foot,
    )
    .style(WHOLE_AREA)
}

fn controls_over_the_foot<A: Clone + 'static>(props: ControlsProps<A>) -> View<A> {
    let ControlsProps { look, pressed } = props;
    let switches_show = derived("info sidebar switches show", move || {
        look.with(|look| look.is_some_and(|look| look.controls.switches.is_some()))
    });
    column((
        controls_fade(look),
        shown_when(switches_show, "info sidebar switches", props, switches).style(WHOLE_AREA),
        control_button(ControlProps {
            look,
            control: InfoSidebarControl::Appearance,
            pressed,
        }),
        pressed_switch_label(look),
    ))
    .style(WHOLE_AREA)
}

fn switches<A: Clone + 'static>(props: ControlsProps<A>) -> View<A> {
    let ControlsProps { look, pressed } = props;
    let switch = |control| {
        control_button(ControlProps {
            look,
            control,
            pressed,
        })
    };
    column(Vec::from(InfoSidebarControl::SWITCHES.map(switch))).style(WHOLE_AREA)
}

fn controls_fade<A: 'static>(look: Derived<Option<ControlsLook>>) -> View<A> {
    let fade = derived("info sidebar controls fade", move || {
        look.with(|look| look.map(|look| look.controls.fade(look.content, &look.theme)))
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
            look.map_or(NOWHERE, |look| {
                look.controls.place_of(control, look.content, &look.theme)
            })
        })
    });
    let shown = derived("info sidebar control look", move || {
        look.with(|look| {
            look.map(|look| ControlShown {
                control,
                on: look.controls.is_on(control),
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
    look: Derived<Option<ControlsLook>>,
    come: Animated,
}

fn pressed_switch_label<A: 'static>(look: Derived<Option<ControlsLook>>) -> View<A> {
    let shown = derived("info sidebar label shown", move || {
        look.with(|look| {
            (look.and_then(|look| look.controls.label)).is_some_and(|label| label.shown)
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
            let look = look.as_ref()?;
            Some(LabelShown {
                words: look.controls.label?.words,
                place: look.controls.label_place(look.content, &look.theme),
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
