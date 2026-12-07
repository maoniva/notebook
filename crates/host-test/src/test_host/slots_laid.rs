use host_contract::{App, Frame, HostState, PasteControl, PlatformPasteControl, PlatformViewSlot};

use crate::TestHost;

/// The platform view slots of a frame, each in the app area, and how many stretches between them draw something.
#[derive(Debug, Default)]
pub struct SlotsLaid {
    slots: Vec<PlatformViewSlot>,
    stretches_drawn: usize,
}

impl SlotsLaid {
    /// The slots `frame` holds, on a host in `state`, which must have the view each slot is for.
    ///
    /// # Panics
    ///
    /// When the frame holds a slot for a view of the platform's the host does not lay.
    pub fn of(frame: &Frame, state: HostState) -> Self {
        let split = frame.display_list.split_at_slots();
        for slot in &split.slots {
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
        let stretches_drawn = split
            .stretches
            .iter()
            .filter(|stretch| !stretch.items().is_empty())
            .count()
            .max(1);
        Self {
            slots: split.slots,
            stretches_drawn,
        }
    }
}

impl<A: App> TestHost<A> {
    /// The platform view slots of the last frame, from back to front, each in the app area, where this host lays the
    /// platform's views: none before a frame is drawn.
    #[must_use]
    pub fn last_slots(&self) -> &[PlatformViewSlot] {
        &self.slots_laid.slots
    }

    /// How many stretches between the last frame's slots draw something, each onto a surface of its own, as a host
    /// that lays the platform's views between them draws them: one with no slot, none before a frame is drawn.
    #[must_use]
    pub const fn last_stretches_drawn(&self) -> usize {
        self.slots_laid.stretches_drawn
    }

    /// The platform's paste control as the last frame's slot for it lays it, if it has one.
    #[must_use]
    pub fn last_paste_control_slot(&self) -> Option<PlatformPasteControl> {
        self.slots_laid.slots.iter().find_map(|slot| match slot {
            PlatformViewSlot::PasteControl(control) => Some(*control),
            PlatformViewSlot::SelectionViews(_) => None,
        })
    }
}
