use geometry::{Point, Rect, Size, Vector};
use host_contract::HitKind;
use interface_kit::{
    Animated, ControlState, ControlStates, Ease, Easing, FloatingControlDrawing, Goal,
    GroupNumbers, Motion, Role, Style, Theme, View, animated, animation, bottom_fade, column,
    header_band, presses_button, shown_when,
};
use notebook_editor::SidebarArrangement;
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::controls::{InfoSidebarControl, InfoSidebarControls};
use crate::headers::InfoSidebarLook;
use crate::pressed_switch_label::PressedSwitchLabelDrawing;
use crate::theme::{PRESSED_SWITCH_LABEL_FADE_IN_MILLIS, PRESSED_SWITCH_LABEL_FADE_OUT_MILLIS};
use crate::views::placed_at;

const LABEL_RESTS_WITHIN: f64 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
struct ControlsLook {
    controls: InfoSidebarControls,
    content: Rect,
    theme: Theme,
}

struct ControlsProps<A> {
    look: Derived<Option<ControlsLook>>,
    arrangement: SidebarArrangement,
    header_rects: Derived<Vec<Rect>>,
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

/// The info sidebar controls over the sidebar's foot, with, above them, the label of the switch pressed last, which their shadows fall over. `header_rects` is where the
/// headers show, in the sidebar's coordinates.
///
/// Under them lies what is over the headers in `arrangement`: the header band beside the notebook view, or on a phone's
/// strip the paper the headers fade into. It is mounted with them, only while the sidebar shows, so that a closed one adds
/// no view for it.
pub fn info_sidebar_controls<A: Clone + 'static>(
    look: Reactive<InfoSidebarLook>,
    arrangement: SidebarArrangement,
    header_rects: Derived<Vec<Rect>>,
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
        ControlsProps {
            look,
            arrangement,
            header_rects,
            pressed,
        },
        controls_over_the_foot,
    )
    .style(Style::WHOLE_AREA)
}

fn controls_over_the_foot<A: Clone + 'static>(props: ControlsProps<A>) -> View<A> {
    let ControlsProps {
        look,
        arrangement,
        header_rects,
        pressed,
    } = props;
    let switches_show = derived("info sidebar switches show", move || {
        look.with(|look| look.is_some_and(|look| look.controls.switches.is_some()))
    });
    let over_the_headers = match arrangement {
        SidebarArrangement::Beside => {
            header_band(derived("info sidebar header band height", move || {
                look.with(|look| {
                    look.as_ref()
                        .map_or(0, |look| look.theme.sizes.header_band_height)
                })
            }))
        }
        SidebarArrangement::Strip => bottom_fade(derived("info sidebar bottom fade", move || {
            look.with(|look| look.as_ref()?.controls.bottom_fade)
        })),
    };
    column((
        over_the_headers,
        pressed_switch_label(look, header_rects),
        shown_when(switches_show, "info sidebar switches", props, switches)
            .style(Style::WHOLE_AREA),
        control_button(ControlProps {
            look,
            control: InfoSidebarControl::Appearance,
            pressed,
        }),
    ))
    .style(Style::WHOLE_AREA)
}

fn switches<A: Clone + 'static>(props: ControlsProps<A>) -> View<A> {
    let ControlsProps { look, pressed, .. } = props;
    let switch = |control| {
        control_button(ControlProps {
            look,
            control,
            pressed,
        })
    };
    column(Vec::from(InfoSidebarControl::SWITCHES.map(switch))).style(Style::WHOLE_AREA)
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
                    size: context.size(),
                    picture: shown.control.picture(),
                    picture_turned: 0.0,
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
    header_rects: Derived<Vec<Rect>>,
    come: Animated,
}

fn pressed_switch_label<A: 'static>(
    look: Derived<Option<ControlsLook>>,
    header_rects: Derived<Vec<Rect>>,
) -> View<A> {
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
        LabelProps {
            look,
            header_rects,
            come,
        },
        label_words,
    )
    .style(Style::WHOLE_AREA)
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

fn label_words<A: 'static>(props: LabelProps) -> View<A> {
    let look = props.look;
    let shown = derived("info sidebar label look", move || {
        look.with(|look| {
            let look = look.as_ref()?;
            let place = look.controls.label_place(look.content, &look.theme);
            let to_label = Vector::new(-place.origin.x, -place.origin.y);
            let drawing = PressedSwitchLabelDrawing {
                words: look.controls.label?.words,
                paper: look.controls.paper,
                size: place.size,
                over_headers: props.header_rects.with(|headers| {
                    headers
                        .iter()
                        .filter_map(|header| header.overlap(place))
                        .map(|part| part.moved_by(to_label))
                        .collect()
                }),
                theme: look.theme,
            };
            Some((place, drawing))
        })
    });
    let words = derived("info sidebar label words", move || {
        shown.with(|shown| {
            shown
                .as_ref()
                .map_or("", |(_, drawing)| drawing.words)
                .to_owned()
        })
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
                placed_at(shown.as_ref().map_or(NOWHERE, |(place, _)| *place))
            })
            .draw_from(shown, |shown, _, display_list| {
                if let Some((_, drawing)) = shown {
                    drawing.draw(display_list);
                }
            })
            .describe(Role::Text, words)
            .described_where_shown(),
    )
    .style(Style::WHOLE_AREA)
}

const NOWHERE: Rect = Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0));
