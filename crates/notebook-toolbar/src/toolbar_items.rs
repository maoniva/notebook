use geometry::Size;
use host_contract::PointerKind;
use interface_kit::{BarButtonContent, BarItemSized, Theme, bar_size};
use text_layout::Fonts;

use crate::ToolbarState;
use crate::bar_controls::{BarControl, ControlStanding};
use crate::controls::{ControlFace, ControlGroup};

const DIVIDER_KEYS_START_AT: u64 = 1;
const HEADINGS_KEY: u64 = 100;
const BUTTON_KEYS_START_AT: u64 = 200;

/// One item of the toolbar's bar, as it shows now: a divider, a button, or the headings' segmented control.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolbarItem {
    pub(crate) key: u64,
    pub(crate) shown: ItemShown,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ItemShown {
    Divider,
    Button(ShownControl),
    Headings(Vec<ShownControl>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShownControl {
    pub control: BarControl,
    pub content: BarButtonContent,
    pub standing: ControlStanding,
}

impl ToolbarItem {
    pub(crate) fn controls(&self) -> &[ShownControl] {
        match &self.shown {
            ItemShown::Divider => &[],
            ItemShown::Button(control) => std::slice::from_ref(control),
            ItemShown::Headings(segments) => segments,
        }
    }

    pub(crate) const fn button(&self) -> Option<&ShownControl> {
        match &self.shown {
            ItemShown::Button(control) => Some(control),
            ItemShown::Divider | ItemShown::Headings(_) => None,
        }
    }

    pub(crate) fn chosen_heading(&self) -> Option<usize> {
        self.controls()
            .iter()
            .position(|segment| segment.standing.on)
    }

    fn sized(&self) -> BarItemSized<'_> {
        match &self.shown {
            ItemShown::Divider => BarItemSized::Divider,
            ItemShown::Button(control) => BarItemSized::Button(&control.content),
            ItemShown::Headings(segments) => BarItemSized::SegmentedControl {
                segments: u16::try_from(segments.len()).unwrap_or(u16::MAX),
            },
        }
    }
}

/// The items of the bar that can hold `controls`, from the leading end, as they show `state` in `theme`.
pub fn items_showing(
    fonts: &mut Fonts,
    theme: &Theme,
    controls: &[BarControl],
    state: ToolbarState,
) -> Vec<ToolbarItem> {
    let shown: Vec<(u64, ShownControl)> = (BUTTON_KEYS_START_AT..)
        .zip(controls)
        .filter(|(_, control)| control.shows_in_row(state))
        .map(|(key, control)| {
            let shown = ShownControl {
                control: *control,
                content: control.content(fonts, theme, state),
                standing: control.standing(state),
            };
            (key, shown)
        })
        .collect();
    let mut items = Vec::new();
    for group in shown.chunk_by(|(_, one), (_, next)| group_of(one) == group_of(next)) {
        let (_, first) = &group[0];
        if !items.is_empty() {
            items.push(ToolbarItem {
                key: DIVIDER_KEYS_START_AT + group_of(first) as u64,
                shown: ItemShown::Divider,
            });
        }
        if matches!(first.control.listed.face, ControlFace::Segment(_)) {
            items.push(ToolbarItem {
                key: HEADINGS_KEY,
                shown: ItemShown::Headings(
                    group.iter().map(|(_, control)| control.clone()).collect(),
                ),
            });
        } else {
            items.extend(group.iter().map(|(key, control)| ToolbarItem {
                key: *key,
                shown: ItemShown::Button(control.clone()),
            }));
        }
    }
    items
}

/// The width and height of a bar as wide as `items`.
pub fn size_of_items(theme: &Theme, items: &[ToolbarItem]) -> Size {
    let sized: Vec<BarItemSized<'_>> = items.iter().map(ToolbarItem::sized).collect();
    bar_size(theme, &sized)
}

/// The width and height of the bar of `items` in a room `room_width` wide: as wide as its items, at most the room, with
/// a mouse or a pen, and as wide as the room with a finger.
pub fn size_in_room(
    theme: &Theme,
    items: &[ToolbarItem],
    pointer: PointerKind,
    room_width: f32,
) -> Size {
    let of_items = size_of_items(theme, items);
    let width = match pointer {
        PointerKind::Finger if room_width.is_finite() => room_width,
        PointerKind::Finger | PointerKind::Mouse | PointerKind::Pen => {
            of_items.width.min(room_width)
        }
    };
    Size::new(width, of_items.height)
}

const fn group_of(shown: &ShownControl) -> ControlGroup {
    shown.control.listed.group
}
