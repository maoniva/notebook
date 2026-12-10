use geometry::Point;
use host_contract::{HostAbilities, PointerKind};
use interface_kit::{
    BarButtonContent, BarItemSized, BarScroll, BarSegment, Theme, View, bar_button, bar_divider,
    bar_segmented_control, bar_size, scrolled_bar,
};
use reactive_values::Reactive;
use text_layout::Fonts;

use crate::bar_controls::{BarControl, controls_for};
use crate::controls::ControlFace;
use crate::{TOOLBAR_ROW_SCROLLER, ToolbarState};

const NO_SEGMENT_SHOWING_YET: u32 = 0;

/// How the toolbar's bar looks while nothing changes it: its theme, the abilities of the host it is for, the state its
/// controls show, and the most room across it has.
#[derive(Clone, Copy, Debug)]
pub struct ToolbarBarLook {
    /// The theme, which the bar sizes for the host's primary pointer.
    pub theme: Theme,
    /// What the host does, which says which controls the bar holds.
    pub abilities: HostAbilities,
    /// What the controls show, and which of them apply.
    pub state: ToolbarState,
    /// The most the bar may be across, which with a finger is how wide it is.
    pub room_width: f32,
}

/// The names of the bar's controls for a look, from the leading end, each the name of its view.
///
/// # Panics
///
/// As [`toolbar_bar`] does.
#[must_use]
pub fn toolbar_control_names(look: &ToolbarBarLook) -> Vec<&'static str> {
    shown_controls(look)
        .iter()
        .map(|shown| shown.control.name)
        .collect()
}

/// The toolbar's bar with one look, as the kit's bar views at the app area's top left corner, each of whose controls sends
/// `press`.
///
/// Each control's view has the control's name, and the bar scrolls by the scroller [`TOOLBAR_ROW_SCROLLER`].
///
/// # Panics
///
/// If a control names no action from the action table.
pub fn toolbar_bar<A: Clone + 'static>(
    fonts: &mut Fonts,
    look: &ToolbarBarLook,
    press: &A,
) -> View<A> {
    let theme = look.theme.for_pointer(look.abilities.primary_pointer);
    let controls: Vec<ShownInBar> = shown_controls(look)
        .into_iter()
        .map(|control| ShownInBar {
            control,
            content: control.content(fonts, &theme, look.state),
        })
        .collect();
    let groups: Vec<&[ShownInBar]> = controls
        .chunk_by(|one, next| one.control.control.group == next.control.control.group)
        .collect();
    let mut sizes = Vec::new();
    let mut items = Vec::new();
    for (place, group) in groups.into_iter().enumerate() {
        if place > 0 {
            sizes.push(BarItemSized::Divider);
            items.push(bar_divider(theme));
        }
        if matches!(group[0].control.control.face, ControlFace::Segment(_)) {
            sizes.push(BarItemSized::SegmentedControl {
                segments: u16::try_from(group.len()).unwrap_or(u16::MAX),
            });
            items.push(segmented_control(group, &theme, look.state, press));
        } else {
            for shown in group {
                sizes.push(BarItemSized::Button(&shown.content));
                items.push(button(shown, &theme, look.state, press));
            }
        }
    }
    let whole_width = bar_size(&theme, &sizes).width;
    let width = match look.abilities.primary_pointer {
        PointerKind::Finger => look.room_width,
        PointerKind::Mouse | PointerKind::Pen => whole_width.min(look.room_width),
    };
    scrolled_bar(
        theme,
        Point::new(0.0, 0.0),
        u8::MAX,
        BarScroll {
            scroller: TOOLBAR_ROW_SCROLLER,
            width,
            offset_kept_in: None,
            leading_end_jump_count: 0,
        },
        items,
    )
}

struct ShownInBar {
    control: BarControl,
    content: BarButtonContent,
}

fn shown_controls(look: &ToolbarBarLook) -> Vec<BarControl> {
    controls_for(look.abilities)
        .into_iter()
        .filter(|control| control.shows_in_row(look.state))
        .collect()
}

fn button<A: Clone + 'static>(
    shown: &ShownInBar,
    theme: &Theme,
    state: ToolbarState,
    press: &A,
) -> View<A> {
    let (on, enabled) = shown.control.on_and_enabled(state);
    bar_button(
        shown.control.control.name,
        *theme,
        shown.content.clone(),
        on,
        enabled,
    )
    .on_release(press.clone())
}

fn segmented_control<A: Clone + 'static>(
    group: &[ShownInBar],
    theme: &Theme,
    state: ToolbarState,
    press: &A,
) -> View<A> {
    let chosen = group
        .iter()
        .position(|shown| shown.control.on_and_enabled(state).0);
    let segments = group
        .iter()
        .map(|shown| BarSegment {
            name: shown.control.control.name,
            content: shown.content.clone(),
            action: press.clone(),
        })
        .collect();
    bar_segmented_control(
        *theme,
        Reactive::new("toolbar heading", chosen),
        NO_SEGMENT_SHOWING_YET,
        segments,
    )
}
