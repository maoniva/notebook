use host_contract::{App, Frame, HostState, LaidPlatformView, PasteControl, PlatformView};

use crate::TestHost;

/// The platform's views at the slots of a frame, in the app area and in the sheet, and how many surfaces a host draws
/// the app area onto.
#[derive(Debug, Default)]
pub struct SlotsLaid {
    slots: Vec<LaidPlatformView>,
    in_sheet: Vec<LaidPlatformView>,
    surfaces_drawn: usize,
}

impl SlotsLaid {
    /// The slots `frame` holds, on a host in `state`, which must have the view each slot is for.
    ///
    /// # Panics
    ///
    /// When the frame holds a slot for a view of the platform's the host does not lay.
    pub fn of(frame: &Frame, state: &HostState) -> Self {
        let slots = frame.display_list.slots();
        let in_sheet = (frame.sheet.as_ref())
            .map(|sheet| sheet.display_list.slots())
            .unwrap_or_default();
        for slot in slots.iter().chain(&in_sheet) {
            let has_the_view = match slot.view {
                PlatformView::SelectionViews => state.abilities.draws_selection,
                PlatformView::PasteControl(_) => {
                    state.abilities.paste_control == PasteControl::Platform
                }
            };
            assert!(
                has_the_view,
                "the app gave a slot for a view of the platform's that this host does not lay: {slot:?}"
            );
        }
        let over_selection_drawn = (frame.display_list)
            .around_selection_views()
            .is_some_and(|(_, over)| !over.items().is_empty());
        Self {
            slots,
            in_sheet,
            surfaces_drawn: 1 + usize::from(over_selection_drawn),
        }
    }
}

impl<A: App> TestHost<A> {
    /// The platform's views at the slots of the last frame in the app area, from back to front, where this host lays
    /// them: none before a frame is drawn.
    #[must_use]
    pub fn last_slots(&self) -> &[LaidPlatformView] {
        &self.slots_laid.slots
    }

    /// The platform's views at the slots of the last frame in the platform sheet, from back to front, from the sheet's
    /// own top left corner: none for a frame that draws no sheet.
    #[must_use]
    pub fn last_slots_in_sheet(&self) -> &[LaidPlatformView] {
        &self.slots_laid.in_sheet
    }

    /// How many surfaces the last frame is drawn onto, as the iOS host draws it: one under the platform's selection
    /// views, and one over them when the frame has a slot for them and draws something after it. None before a frame
    /// is drawn.
    #[must_use]
    pub const fn last_surfaces_drawn(&self) -> usize {
        self.slots_laid.surfaces_drawn
    }
}
