use host_contract::{App, Frame, HostState, PasteControl, PlatformPasteControl, PlatformViewSlot};

use crate::TestHost;

/// The platform view slots of a frame in the app area, and how many surfaces a host draws the frame onto.
#[derive(Debug, Default)]
pub struct SlotsLaid {
    slots: Vec<PlatformViewSlot>,
    paste_control: Option<PlatformPasteControl>,
    surfaces_drawn: usize,
}

impl SlotsLaid {
    /// The slots `frame` holds in the app area, on a host in `state`, which must have the view each slot is for, in the
    /// sheet too.
    ///
    /// # Panics
    ///
    /// When the frame holds a slot for a view of the platform's the host does not lay.
    pub fn of(frame: &Frame, state: &HostState) -> Self {
        let split = frame.display_list.split_at_slots();
        let in_sheet = (frame.sheet.as_ref())
            .map(|sheet| sheet.display_list.slots())
            .unwrap_or_default();
        for slot in split.slots.iter().chain(&in_sheet) {
            let has_the_view = match slot {
                PlatformViewSlot::SelectionViews(_) => state.abilities.draws_selection,
                PlatformViewSlot::PasteControl(_) => {
                    state.abilities.paste_control == PasteControl::Platform
                }
            };
            assert!(
                has_the_view,
                "the app gave a slot for a view of the platform's that this host does not lay: {slot:?}"
            );
        }
        let over_selection_drawn = split
            .around_selection_views()
            .is_some_and(|(_, over)| !over.items().is_empty());
        Self {
            paste_control: frame.display_list.paste_control_slot(),
            slots: split.slots,
            surfaces_drawn: 1 + usize::from(over_selection_drawn),
        }
    }
}

impl<A: App> TestHost<A> {
    /// The platform view slots of the last frame in the app area, from back to front, where this host lays the
    /// platform's views: none before a frame is drawn.
    #[must_use]
    pub fn last_slots(&self) -> &[PlatformViewSlot] {
        &self.slots_laid.slots
    }

    /// How many surfaces the last frame is drawn onto, as the iOS host draws it: one under the platform's selection
    /// views, and one over them when the frame has a slot for them and draws something after it. None before a frame
    /// is drawn.
    #[must_use]
    pub const fn last_surfaces_drawn(&self) -> usize {
        self.slots_laid.surfaces_drawn
    }

    /// The platform's paste control as the last frame's slot for it lays it, if it has one.
    #[must_use]
    pub const fn last_paste_control_slot(&self) -> Option<PlatformPasteControl> {
        self.slots_laid.paste_control
    }
}
